//! Server scripts' outbound HTTP (Roblox parity RP-05,
//! `HttpService:Request`): webhooks and a game's own back end.
//!
//! An HTTP request from a game server is a way into the network the server
//! sits in (server-side request forgery) and a way out for its data, so
//! every request passes these checks:
//!
//! - [`Rules`]: the game's allowlist (`multiplayer.http_allow` in
//!   `axcenity.json`). A request goes only to a host it names: `api.example.com`,
//!   `*.example.com` (its subdomains), with `:port` for another port than
//!   443, `http://` to allow plain HTTP to that host, or an IP address.
//!   An empty allowlist allows nothing.
//! - [`GuardedResolver`]: after DNS, every address must be public. A
//!   private, loopback, link-local or other special address is refused
//!   unless the URL is that IP address and the allowlist names it, so a
//!   name that resolves (or rebinds) to `127.0.0.1` gets nowhere.
//! - No proxy, no redirects followed (a 3xx comes back to the script), no
//!   user names in URLs, a fixed `User-Agent`, and a list of headers a
//!   script may not set.
//! - Caps: [`TIMEOUT`] for the whole request, [`MAX_REQUEST_BYTES`] and
//!   [`MAX_RESPONSE_BYTES`], [`MAX_IN_FLIGHT`] at once and
//!   [`PER_MINUTE`].
//!
//! [`Fetcher`] runs requests on [`WORKERS`] threads: `submit` and `poll`
//! never block a frame.

use std::net::IpAddr;
use std::time::Duration;

mod address;
mod fetcher;

#[cfg(test)]
mod tests;

pub use address::is_public;
pub use fetcher::{Fetcher, GuardedResolver};

/// The longest a request may take, start to end.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// The largest body a script may send.
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;
/// The largest body a response may bring back.
pub const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
/// How many requests one server may have going at once.
pub const MAX_IN_FLIGHT: usize = 16;
/// How many requests one server may start a minute.
pub const PER_MINUTE: usize = 500;
/// Threads that run requests, for each server.
pub const WORKERS: usize = 4;
/// The most headers a script may send, and their total size.
pub const MAX_HEADERS: usize = 32;
pub const MAX_HEADER_BYTES: usize = 8 * 1024;
/// The most entries an allowlist may have.
pub const MAX_ALLOWED: usize = 100;

/// The methods a script may use.
pub const METHODS: &[&str] = &["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"];

/// Headers a script may not set: the transport's own, and ones that would
/// turn the request into something else.
const FORBIDDEN_HEADERS: &[&str] = &[
    "host",
    "content-length",
    "transfer-encoding",
    "connection",
    "keep-alive",
    "upgrade",
    "te",
    "trailer",
    "expect",
    "user-agent",
    "forwarded",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-proto",
    "x-real-ip",
];

/// A request as a script asked for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// What came back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// A 2xx status.
    pub fn success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// A host the allowlist names.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Host {
    Name(String),
    /// `*.example.com`: subdomains of `example.com`, not itself.
    Subdomains(String),
    Ip(IpAddr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Allowed {
    host: Host,
    port: Option<u16>,
    /// Plain HTTP allowed too (`http://` in front).
    http: bool,
}

/// The game's allowlist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    allowed: Vec<Allowed>,
}

/// Where a URL goes, once it parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub https: bool,
    pub host: String,
    pub port: u16,
}

fn default_port(https: bool) -> u16 {
    if https { 443 } else { 80 }
}

/// Splits `host[:port]` (IPv6 in brackets) into a lower-case host and the
/// port, if one is given.
fn host_and_port(text: &str) -> Result<(String, Option<u16>), String> {
    let (host, port) = if let Some(rest) = text.strip_prefix('[') {
        let (host, after) = rest
            .split_once(']')
            .ok_or_else(|| format!("`{text}`: an IPv6 address ends with ]"))?;
        let port = match after {
            "" => None,
            _ => Some(
                after
                    .strip_prefix(':')
                    .ok_or_else(|| format!("`{text}`: a port follows a colon"))?,
            ),
        };
        (host.to_owned(), port)
    } else {
        match text.rsplit_once(':') {
            Some((host, port)) => (host.to_owned(), Some(port)),
            None => (text.to_owned(), None),
        }
    };
    let port = match port {
        None => None,
        Some(port) => Some(
            port.parse::<u16>()
                .ok()
                .filter(|port| *port != 0)
                .ok_or_else(|| format!("`{text}`: the port must be 1 to 65535"))?,
        ),
    };
    let host = host.to_ascii_lowercase();
    let valid = !host.is_empty()
        && host.len() <= 253
        && (host.parse::<IpAddr>().is_ok()
            || host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b'*'));
    if !valid {
        return Err(format!(
            "`{text}`: a host is a name such as api.example.com or an IP address (write other alphabets in their xn-- form)"
        ));
    }
    Ok((host, port))
}

impl Rules {
    /// The allowlist from its entries, as the manifest has them.
    pub fn parse<S: AsRef<str>>(entries: &[S]) -> Result<Rules, String> {
        if entries.len() > MAX_ALLOWED {
            return Err(format!(
                "the HTTP allowlist has at most {MAX_ALLOWED} entries"
            ));
        }
        let mut allowed = Vec::new();
        for entry in entries {
            let entry = entry.as_ref().trim();
            let (http, rest) = if let Some(rest) = entry.strip_prefix("https://") {
                (false, rest)
            } else if let Some(rest) = entry.strip_prefix("http://") {
                (true, rest)
            } else {
                (false, entry)
            };
            let rest = rest.strip_suffix('/').unwrap_or(rest);
            if rest.contains(['/', '?', '#', '@']) {
                return Err(format!(
                    "`{entry}`: name a host (and port), such as api.example.com or *.example.com:8443, not a path or a user"
                ));
            }
            let (host, port) = host_and_port(rest)?;
            let host = if let Some(suffix) = host.strip_prefix("*.") {
                if suffix.contains('*') || !suffix.contains('.') {
                    return Err(format!(
                        "`{entry}`: a wildcard covers one domain's subdomains, such as *.example.com"
                    ));
                }
                Host::Subdomains(suffix.to_owned())
            } else if host.contains('*') {
                return Err(format!(
                    "`{entry}`: a wildcard only goes first, as in *.example.com"
                ));
            } else if let Ok(ip) = host.parse::<IpAddr>() {
                Host::Ip(ip)
            } else {
                Host::Name(host)
            };
            allowed.push(Allowed { host, port, http });
        }
        Ok(Rules { allowed })
    }

    pub fn is_empty(&self) -> bool {
        self.allowed.is_empty()
    }

    /// Where `url` goes, if the allowlist lets a request go there.
    pub fn check_url(&self, url: &str) -> Result<Target, String> {
        let (https, rest) = if let Some(rest) = url.strip_prefix("https://") {
            (true, rest)
        } else if let Some(rest) = url.strip_prefix("http://") {
            (false, rest)
        } else {
            return Err("the URL must start with https:// (or http://)".to_owned());
        };
        if url.len() > 8 * 1024 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("the URL has spaces or control characters, or is over 8 KB".to_owned());
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.contains('@') {
            return Err("a URL may not carry a user name or password".to_owned());
        }
        let (host, port) = host_and_port(authority)?;
        if host.contains('*') {
            return Err("the URL's host can't have a *".to_owned());
        }
        let port = port.unwrap_or(default_port(https));
        let ip = host.parse::<IpAddr>().ok();
        let host_fits = |allowed: &Host| match allowed {
            Host::Name(name) => *name == host,
            Host::Subdomains(suffix) => {
                ip.is_none()
                    && host.len() > suffix.len() + 1
                    && host.ends_with(suffix.as_str())
                    && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
            }
            Host::Ip(allowed) => ip == Some(*allowed),
        };
        let fits = self.allowed.iter().any(|allowed| {
            host_fits(&allowed.host)
                && allowed.port.unwrap_or(default_port(https)) == port
                && (https || allowed.http)
        });
        if !fits {
            if self.allowed.is_empty() {
                return Err(format!(
                    "{host} isn't in the game's HTTP allowlist, which is empty: add it to multiplayer.http_allow in axcenity.json"
                ));
            }
            return Err(format!(
                "{}{host}:{port} isn't in the game's HTTP allowlist (multiplayer.http_allow in axcenity.json)",
                if https { "" } else { "http://" }
            ));
        }
        Ok(Target { https, host, port })
    }

    /// Whether `host` may be reached at a private address: only when it
    /// is that IP address and the allowlist names it.
    pub fn private_ok(&self, host: &str) -> bool {
        let host = host.trim_start_matches('[').trim_end_matches(']');
        let Ok(ip) = host.parse::<IpAddr>() else {
            return false;
        };
        self.allowed
            .iter()
            .any(|allowed| allowed.host == Host::Ip(ip))
    }

    /// Everything about `request` that can be checked before it goes.
    pub fn check(&self, request: &Request) -> Result<Target, String> {
        if !METHODS.contains(&request.method.as_str()) {
            return Err(format!(
                "the method `{}` isn't one of {}",
                request.method,
                METHODS.join(", ")
            ));
        }
        let target = self.check_url(&request.url)?;
        if matches!(request.method.as_str(), "GET" | "HEAD") && !request.body.is_empty() {
            return Err(format!("a {} request has no body", request.method));
        }
        if request.body.len() > MAX_REQUEST_BYTES {
            return Err(format!(
                "the body is {} bytes; at most {MAX_REQUEST_BYTES}",
                request.body.len()
            ));
        }
        if request.headers.len() > MAX_HEADERS {
            return Err(format!("at most {MAX_HEADERS} headers"));
        }
        let mut bytes = 0;
        for (name, value) in &request.headers {
            bytes += name.len() + value.len();
            let token = !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
            if !token {
                return Err(format!("`{name}` isn't a header name"));
            }
            let lower = name.to_ascii_lowercase();
            if FORBIDDEN_HEADERS.contains(&lower.as_str()) || lower.starts_with("proxy-") {
                return Err(format!("a script can't set the {name} header"));
            }
            if value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
                return Err(format!("the {name} header's value has a line break"));
            }
        }
        if bytes > MAX_HEADER_BYTES {
            return Err(format!(
                "the headers add up to over {MAX_HEADER_BYTES} bytes"
            ));
        }
        Ok(target)
    }
}
