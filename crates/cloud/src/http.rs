//! HTTP for the Hub's API: JSON requests, file uploads and downloads.
//!
//! Every request goes through [`Http`], so tests answer from
//! `testing::FakeHub`. [`UreqHttp`] is the real one: HTTPS only, except
//! a development Hub on this computer (`http://127.0.0.1`, `localhost`).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axcenity_repo::Secret;

/// What a request sends.
#[derive(Debug)]
pub enum Body {
    Empty,
    Json(String),
    /// A file's bytes, streamed (its size is the `Content-Length`).
    File(PathBuf),
}

/// One request to the Hub.
#[derive(Debug)]
pub struct Request<'a> {
    pub method: &'a str,
    pub url: String,
    pub token: Option<&'a Secret>,
    pub body: Body,
    /// Write a successful answer's body here instead of returning it.
    pub save_to: Option<&'a Path>,
}

/// An answer: its status and body (empty when saved to a file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

/// Sends requests. An `Err` is for when no answer came at all.
pub trait Http: Send + Sync {
    fn send(&self, request: Request<'_>) -> Result<Reply, String>;
}

/// The most a JSON answer may be (a project's file list included).
const MAX_JSON: u64 = 64 * 1024 * 1024;

/// HTTPS with `ureq`. Every status is an answer, not an error.
pub struct UreqHttp {
    agent: ureq::Agent,
}

impl Default for UreqHttp {
    fn default() -> UreqHttp {
        let agent = ureq::Agent::config_builder()
            .user_agent(concat!("Axcenity/", env!("CARGO_PKG_VERSION")))
            .http_status_as_error(false)
            // Large files take as long as they take; a connection that goes
            // quiet this long is lost (the Hub checks a big upload before it
            // answers, hence the longer read).
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_per_write(Some(Duration::from_secs(120)))
            .timeout_per_read(Some(Duration::from_secs(300)))
            .build()
            .into();
        UreqHttp { agent }
    }
}

/// Whether `url` may be sent to: HTTPS, or plain HTTP to this computer.
pub fn allowed(url: &str) -> bool {
    url.starts_with("https://")
        || url.starts_with("http://127.0.0.1")
        || url.starts_with("http://localhost")
        || url.starts_with("http://[::1]")
}

impl Http for UreqHttp {
    fn send(&self, request: Request<'_>) -> Result<Reply, String> {
        if !allowed(&request.url) {
            return Err(format!("{} isn't https", request.url));
        }
        let auth = request
            .token
            .map(|token| format!("Token {}", token.expose()));
        macro_rules! headers {
            ($builder:expr) => {{
                let mut builder = $builder.header("Accept", "application/json");
                if let Some(auth) = &auth {
                    builder = builder.header("Authorization", auth.as_str());
                }
                builder
            }};
        }
        let url = request.url.as_str();
        let response = match (request.method, request.body) {
            ("GET", _) => headers!(self.agent.get(url)).call(),
            ("DELETE", _) => headers!(self.agent.delete(url)).call(),
            (method, body) => {
                let builder = match method {
                    "PUT" => self.agent.put(url),
                    "PATCH" => self.agent.patch(url),
                    _ => self.agent.post(url),
                };
                let builder = headers!(builder);
                match body {
                    Body::Empty => builder.send_empty(),
                    Body::Json(json) => builder
                        .header("Content-Type", "application/json")
                        .send(json),
                    Body::File(path) => {
                        let file = std::fs::File::open(&path)
                            .map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
                        builder
                            .header("Content-Type", "application/octet-stream")
                            .send(file)
                    }
                }
            }
        }
        .map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let mut body = response.into_body();
        if let (Some(path), 200) = (request.save_to, status) {
            let mut out = std::fs::File::create(path)
                .map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
            std::io::copy(&mut body.as_reader(), &mut out).map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
            return Ok(Reply {
                status,
                body: String::new(),
            });
        }
        let text = body
            .with_config()
            .limit(MAX_JSON)
            .read_to_string()
            .map_err(|e| e.to_string())?;
        Ok(Reply { status, body: text })
    }
}
