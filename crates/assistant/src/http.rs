//! Sending requests to a provider. Everything goes through [`Http`], so
//! tests answer from memory; [`UreqHttp`] is the real one.

use std::fmt;
use std::time::Duration;

/// One request: a JSON body to a URL, with the provider's headers.
pub struct Request {
    pub method: &'static str,
    pub url: String,
    /// Names and values; the key's header among them, so never print them.
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<String>,
}

impl fmt::Debug for Request {
    // Headers carry the key: only their names are shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| *name).collect();
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("url", &self.url)
            .field("headers", &names)
            .field("body", &self.body.as_ref().map(String::len))
            .finish()
    }
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// An answer: its status and body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

/// Sends requests. An `Err` is for when no answer came at all.
pub trait Http: Send + Sync {
    fn send(&self, request: Request) -> Result<Response, String>;
}

/// The most an answer may be.
const MAX_BODY: u64 = 32 * 1024 * 1024;

/// HTTPS (and plain HTTP to this computer or the local network) with
/// `ureq`. Every status is an answer, not an error.
pub struct UreqHttp {
    agent: ureq::Agent,
}

impl Default for UreqHttp {
    fn default() -> UreqHttp {
        let agent = ureq::Agent::config_builder()
            .user_agent(concat!("Axcenity/", env!("CARGO_PKG_VERSION")))
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            // A big model thinking over a long task can take minutes before
            // it says anything; a local model on a slow computer too.
            .timeout_per_read(Some(Duration::from_secs(600)))
            .build()
            .into();
        UreqHttp { agent }
    }
}

/// Whether `url` may be sent to: HTTPS anywhere, plain HTTP only to this
/// computer or the local network (where model servers such as Ollama run).
pub fn allowed(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if let Some(inside) = host.strip_prefix('[') {
        inside.split(']').next().unwrap_or_default()
    } else {
        host.split(':').next().unwrap_or_default()
    };
    local_host(host)
}

/// This computer, or a private network's address or name.
pub fn local_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".local") || host == "::1" {
        return true;
    }
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        return ip.is_loopback() || ip.is_private() || ip.is_link_local();
    }
    false
}

impl Http for UreqHttp {
    fn send(&self, request: Request) -> Result<Response, String> {
        if !allowed(&request.url) {
            return Err(format!(
                "{} isn't https: only servers on this computer or your own network may use plain http",
                request.url
            ));
        }
        let url = request.url.as_str();
        let response = if request.method == "GET" {
            let mut builder = self.agent.get(url).header("Accept", "application/json");
            for (name, value) in &request.headers {
                builder = builder.header(*name, value.as_str());
            }
            builder.call()
        } else {
            let mut builder = self
                .agent
                .post(url)
                .header("Accept", "application/json")
                .header("Content-Type", "application/json");
            for (name, value) in &request.headers {
                builder = builder.header(*name, value.as_str());
            }
            builder.send(request.body.unwrap_or_default())
        }
        .map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        let body = response
            .into_body()
            .with_config()
            .limit(MAX_BODY)
            .read_to_string()
            .map_err(|error| error.to_string())?;
        Ok(Response { status, body })
    }
}
