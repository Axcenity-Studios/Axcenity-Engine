//! `--health [address:]port` (EA07-12): a plain HTTP `GET /health` for a
//! service manager's, container's or load balancer's checks, answered on a
//! thread of its own so a slow checker never holds a frame:
//!
//! ```json
//! {"status":"ok","players":3,"frame_p99_ms":2.4,"tick_rate":60,"uptime_s":5012}
//! ```
//!
//! `frame_p99_ms` is the 99th percentile of the last 600 frames' work (not
//! the rest between them). A bare port listens on 127.0.0.1 only; a
//! container's probe needs `0.0.0.0:<port>`. Nothing else is served.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Frames the percentile is taken over: 10 s at 60 a second.
const FRAMES: usize = 600;
/// How often the answer is brought up to date.
const REFRESH: Duration = Duration::from_millis(250);
/// How long a checker may take to send its request.
const READ_TIMEOUT: Duration = Duration::from_secs(1);

/// What `GET /health` reports.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub players: usize,
    pub frame_p99_ms: f64,
    pub tick_rate: u32,
    pub uptime_s: u64,
}

impl Snapshot {
    fn json(&self) -> String {
        serde_json::json!({
            "status": "ok",
            "players": self.players,
            "frame_p99_ms": (self.frame_p99_ms * 100.0).round() / 100.0,
            "tick_rate": self.tick_rate,
            "uptime_s": self.uptime_s,
        })
        .to_string()
    }
}

/// `text` as the address to listen on: a bare port is 127.0.0.1's.
pub fn parse_address(text: &str) -> Option<SocketAddr> {
    match text.parse::<u16>() {
        Ok(port) => Some(SocketAddr::from((Ipv4Addr::LOCALHOST, port))),
        Err(_) => text.parse().ok(),
    }
}

/// The HTTP answer to a request whose first line is `request`.
pub fn response(request: &str, snapshot: &Snapshot) -> String {
    let mut words = request.split_whitespace();
    let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let path = path.split('?').next().unwrap_or("");
    let (status, body) = match (method, path) {
        ("GET" | "HEAD", "/health") => ("200 OK", snapshot.json()),
        ("GET" | "HEAD", _) => ("404 Not Found", r#"{"error":"not found"}"#.to_owned()),
        _ => (
            "405 Method Not Allowed",
            r#"{"error":"only GET"}"#.to_owned(),
        ),
    };
    let body = if method == "HEAD" { "" } else { body.as_str() };
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// The health check: its listener's thread and the frames it's measuring.
pub struct Health {
    address: SocketAddr,
    shared: Arc<Mutex<Snapshot>>,
    frames: Vec<f32>,
    next: usize,
    started: Instant,
    refreshed: Instant,
}

impl Health {
    /// Listens on `address` and answers on a thread of its own; until the
    /// first frame it reports no players at `tick_rate`.
    pub fn start(address: SocketAddr, tick_rate: u32) -> std::io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Mutex::new(Snapshot {
            tick_rate,
            ..Snapshot::default()
        }));
        let answering = shared.clone();
        std::thread::Builder::new()
            .name("health".to_owned())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let snapshot = answering.lock().map(|s| s.clone()).unwrap_or_default();
                    answer(stream, &snapshot);
                }
            })?;
        let now = Instant::now();
        Ok(Self {
            address,
            shared,
            frames: Vec::with_capacity(FRAMES),
            next: 0,
            started: now,
            refreshed: now,
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Notes a frame that took `work`, with `players` connected at
    /// `tick_rate`; the answer changes at most every [`REFRESH`].
    pub fn frame(&mut self, work: Duration, players: usize, tick_rate: u32) {
        let ms = work.as_secs_f32() * 1000.0;
        if self.frames.len() < FRAMES {
            self.frames.push(ms);
        } else {
            self.frames[self.next] = ms;
        }
        self.next = (self.next + 1) % FRAMES;
        if self.refreshed.elapsed() < REFRESH && self.frames.len() > 1 {
            return;
        }
        self.refreshed = Instant::now();
        let snapshot = Snapshot {
            players,
            frame_p99_ms: f64::from(percentile_99(&self.frames)),
            tick_rate,
            uptime_s: self.started.elapsed().as_secs(),
        };
        if let Ok(mut shared) = self.shared.lock() {
            *shared = snapshot;
        }
    }
}

/// The 99th percentile (nearest rank) of `frames`.
pub fn percentile_99(frames: &[f32]) -> f32 {
    if frames.is_empty() {
        return 0.0;
    }
    let mut sorted = frames.to_vec();
    sorted.sort_by(f32::total_cmp);
    let rank = (sorted.len() * 99).div_ceil(100).max(1);
    sorted[rank - 1]
}

fn answer(mut stream: TcpStream, snapshot: &Snapshot) {
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let _ = stream.set_write_timeout(Some(READ_TIMEOUT));
    let mut request = String::new();
    // Only the request line matters; the headers are left unread.
    if BufReader::new(&stream)
        .take(8 * 1024)
        .read_line(&mut request)
        .is_err()
    {
        return;
    }
    let _ = stream.write_all(response(&request, snapshot).as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_port_listens_on_this_machine_only() {
        assert_eq!(parse_address("8080"), "127.0.0.1:8080".parse().ok());
        assert_eq!(parse_address("0.0.0.0:9000"), "0.0.0.0:9000".parse().ok());
        assert_eq!(parse_address("[::]:9000"), "[::]:9000".parse().ok());
        assert_eq!(parse_address("eighty"), None);
    }

    #[test]
    fn only_get_health_answers_with_the_numbers() {
        let snapshot = Snapshot {
            players: 3,
            frame_p99_ms: 2.345,
            tick_rate: 60,
            uptime_s: 12,
        };
        let ok = response("GET /health HTTP/1.1\r\n", &snapshot);
        assert!(ok.starts_with("HTTP/1.1 200 OK\r\n"), "{ok}");
        let body: serde_json::Value =
            serde_json::from_str(ok.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["players"], 3);
        assert_eq!(body["frame_p99_ms"], 2.35);
        assert_eq!(body["status"], "ok");
        assert!(response("GET /health?x=1 HTTP/1.1", &snapshot).contains("200 OK"));
        assert!(response("GET / HTTP/1.1", &snapshot).contains("404 Not Found"));
        assert!(response("POST /health HTTP/1.1", &snapshot).contains("405"));
        assert!(response("", &snapshot).contains("405"));
        assert!(response("HEAD /health HTTP/1.1", &snapshot).ends_with("\r\n\r\n"));
    }

    #[test]
    fn the_percentile_is_the_slow_end_of_recent_frames() {
        let mut frames = vec![1.0; 99];
        frames.push(30.0);
        assert_eq!(percentile_99(&frames), 1.0);
        frames.push(40.0);
        assert_eq!(percentile_99(&frames), 30.0);
        assert_eq!(percentile_99(&[]), 0.0);
    }

    #[test]
    fn it_answers_over_tcp_from_its_own_thread() {
        let mut health = Health::start(parse_address("0").unwrap(), 60).unwrap();
        health.frame(Duration::from_millis(3), 2, 60);
        let mut stream = TcpStream::connect(health.address()).unwrap();
        stream
            .write_all(b"GET /health HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
        assert!(answer.contains(r#""players":2"#), "{answer}");
    }
}
