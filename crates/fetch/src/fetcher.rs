//! Running requests off the frame: [`Fetcher`] hands them to worker
//! threads, each with a `ureq` agent that resolves through
//! [`GuardedResolver`].

use std::collections::VecDeque;
use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::{
    MAX_IN_FLIGHT, MAX_RESPONSE_BYTES, PER_MINUTE, Request, Response, Rules, TIMEOUT, WORKERS,
    is_public,
};

/// Why the resolver refused an address.
#[derive(Debug)]
struct Refused(String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Resolves as usual, then refuses the request if any address is private
/// (unless the URL is an IP address the allowlist names). The connection
/// goes to the addresses checked here, so a name can't change its answer
/// between the check and the connection.
#[derive(Debug)]
pub struct GuardedResolver {
    rules: Arc<Rules>,
    inner: DefaultResolver,
}

impl GuardedResolver {
    pub fn new(rules: Arc<Rules>) -> GuardedResolver {
        GuardedResolver {
            rules,
            inner: DefaultResolver::default(),
        }
    }
}

impl Resolver for GuardedResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let host = uri.host().unwrap_or_default();
        let addresses = self.inner.resolve(uri, config, timeout)?;
        if !self.rules.private_ok(host)
            && let Some(private) = addresses.iter().find(|address| !is_public(address.ip()))
        {
            return Err(ureq::Error::Other(Box::new(Refused(format!(
                "{host} is at {}, a private address; to reach a server on your own network, put its IP address in the allowlist and use that in the URL",
                private.ip()
            )))));
        }
        Ok(addresses)
    }
}

type Job = (u64, Request);
type Done = (u64, Result<Response, String>);

/// One server's outbound HTTP.
pub struct Fetcher {
    rules: Arc<Rules>,
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    in_flight: usize,
    started: VecDeque<Instant>,
    /// [`MAX_IN_FLIGHT`] and [`PER_MINUTE`] (tests lower them).
    limits: (usize, usize),
}

impl Fetcher {
    /// Requests allowed by `rules`, on [`WORKERS`] threads started now.
    pub fn new(rules: Rules) -> Fetcher {
        let rules = Arc::new(rules);
        let (jobs, queue) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel();
        let queue = Arc::new(Mutex::new(queue));
        for n in 0..WORKERS {
            let queue = queue.clone();
            let finished = finished.clone();
            let agent = agent(rules.clone());
            let _ = std::thread::Builder::new()
                .name(format!("http-{n}"))
                .spawn(move || {
                    loop {
                        let job = queue
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .recv();
                        let Ok((id, request)) = job else {
                            return;
                        };
                        if finished.send((id, run(&agent, request))).is_err() {
                            return;
                        }
                    }
                });
        }
        Fetcher {
            rules,
            jobs: Some(jobs),
            done,
            in_flight: 0,
            started: VecDeque::new(),
            limits: (MAX_IN_FLIGHT, PER_MINUTE),
        }
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// Starts `request`, answered under `id` in [`Fetcher::poll`]; an error
    /// says why it can't go (the allowlist, a cap).
    pub fn submit(&mut self, id: u64, request: Request) -> Result<(), String> {
        self.rules.check(&request)?;
        let (max_in_flight, per_minute) = self.limits;
        if self.in_flight >= max_in_flight {
            return Err(format!(
                "this server has {max_in_flight} HTTP requests going already; wait for one to finish"
            ));
        }
        let now = Instant::now();
        while self
            .started
            .front()
            .is_some_and(|at| now.duration_since(*at).as_secs() >= 60)
        {
            self.started.pop_front();
        }
        if self.started.len() >= per_minute {
            return Err(format!(
                "this server made {per_minute} HTTP requests in the last minute; that's the most"
            ));
        }
        let Some(jobs) = &self.jobs else {
            return Err("HTTP is shut down".to_owned());
        };
        jobs.send((id, request))
            .map_err(|_| "HTTP is shut down".to_owned())?;
        self.started.push_back(now);
        self.in_flight += 1;
        Ok(())
    }

    /// The requests that finished since the last poll.
    pub fn poll(&mut self) -> Vec<(u64, Result<Response, String>)> {
        let done: Vec<_> = self.done.try_iter().collect();
        self.in_flight = self.in_flight.saturating_sub(done.len());
        done
    }

    #[cfg(test)]
    pub(crate) fn set_limits(&mut self, in_flight: usize, per_minute: usize) {
        self.limits = (in_flight, per_minute);
    }

    /// How many requests are going.
    pub fn in_flight(&self) -> usize {
        self.in_flight
    }
}

impl Drop for Fetcher {
    fn drop(&mut self) {
        // The workers end once the queue is gone and their request is.
        self.jobs = None;
    }
}

fn agent(rules: Arc<Rules>) -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .proxy(None)
        .user_agent(concat!("Axcenity-Server/", env!("CARGO_PKG_VERSION")))
        .max_response_header_size(64 * 1024)
        .build();
    ureq::Agent::with_parts(config, DefaultConnector::new(), GuardedResolver::new(rules))
}

fn run(agent: &ureq::Agent, request: Request) -> Result<Response, String> {
    let mut builder = ureq::http::Request::builder()
        .method(request.method.as_str())
        .uri(request.url.as_str());
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    let request = builder
        .body(request.body)
        .map_err(|err| format!("the request isn't valid: {err}"))?;
    let response = agent.run(request).map_err(describe)?;
    let status = response.status();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect();
    let body = response
        .into_body()
        .with_config()
        .limit(MAX_RESPONSE_BYTES as u64)
        .read_to_vec()
        .map_err(|err| match err {
            ureq::Error::BodyExceedsLimit(_) => {
                format!("the response is over {MAX_RESPONSE_BYTES} bytes")
            }
            other => describe(other),
        })?;
    Ok(Response {
        status: status.as_u16(),
        reason: status.canonical_reason().unwrap_or_default().to_owned(),
        headers,
        body,
    })
}

/// A short reason for a failed request, for the script and the log.
fn describe(err: ureq::Error) -> String {
    match err {
        ureq::Error::Other(inner) => inner.to_string(),
        ureq::Error::Timeout(_) => format!("no answer in {} seconds", TIMEOUT.as_secs()),
        ureq::Error::HostNotFound => "the host wasn't found".to_owned(),
        ureq::Error::ConnectionFailed => "the connection failed".to_owned(),
        ureq::Error::Io(io) => format!("the connection failed: {io}"),
        other => other.to_string(),
    }
}
