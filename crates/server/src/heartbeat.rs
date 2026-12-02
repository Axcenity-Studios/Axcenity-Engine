//! `--master-url` (Pelican-ready operations): every [`EVERY`] a JSON
//! `POST` to a master server (a server list, a matchmaker), so it knows
//! this server is up and how full it is:
//!
//! ```json
//! {"name":"Castle","version":"1.0","protocol":39,"server_mode":"single","port":47800,
//!  "rooms_active":1,"room_slots_available":0,"players":3,"max_players":16}
//! ```
//!
//! It runs on a thread of its own: the frame only hands it the latest
//! numbers ([`Heartbeat::update`]), so a slow or unreachable master server
//! never holds a frame. A failure is logged once, and again only after a
//! beat gets through.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

/// How often a beat is sent.
pub const EVERY: Duration = Duration::from_secs(10);
/// How long one may take.
const TIMEOUT: Duration = Duration::from_secs(5);

/// What a beat says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beat {
    pub name: String,
    pub version: String,
    pub server_mode: String,
    pub port: u16,
    pub rooms_active: usize,
    pub room_slots_available: usize,
    pub players: usize,
    pub max_players: usize,
}

impl Beat {
    pub fn json(&self) -> Value {
        json!({
            "name": self.name,
            "version": self.version,
            "protocol": axcenity_net::PROTOCOL_VERSION,
            "server_mode": self.server_mode,
            "port": self.port,
            "rooms_active": self.rooms_active,
            "room_slots_available": self.room_slots_available,
            "players": self.players,
            "max_players": self.max_players,
        })
    }
}

/// The heartbeat's thread, and the numbers it sends.
pub struct Heartbeat {
    beat: Arc<Mutex<Beat>>,
    stop: Arc<AtomicBool>,
}

impl Heartbeat {
    /// Starts beating to `url`, the first beat once the frame has given
    /// numbers (or after [`EVERY`]).
    pub fn start(url: String, first: Beat) -> std::io::Result<Self> {
        let beat = Arc::new(Mutex::new(first));
        let stop = Arc::new(AtomicBool::new(false));
        let (sending, stopping) = (beat.clone(), stop.clone());
        std::thread::Builder::new()
            .name("heartbeat".to_owned())
            .spawn(move || {
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .user_agent(concat!("axcenity-server/", env!("CARGO_PKG_VERSION")))
                    .timeout_global(Some(TIMEOUT))
                    .build()
                    .into();
                let mut failing = false;
                while !stopping.load(Ordering::SeqCst) {
                    let body = sending.lock().map(|beat| beat.json()).unwrap_or_default();
                    let sent = agent
                        .post(&url)
                        .header("Content-Type", "application/json")
                        .send(body.to_string());
                    match sent {
                        Ok(_) if failing => {
                            failing = false;
                            log::info!("heartbeat: {url} answers again");
                        }
                        Ok(_) => {}
                        Err(err) if !failing => {
                            failing = true;
                            log::warn!("heartbeat: couldn't reach {url}: {err}");
                        }
                        Err(_) => {}
                    }
                    // Sleeps in short steps so stopping isn't held up.
                    let mut slept = Duration::ZERO;
                    while slept < EVERY && !stopping.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(100));
                        slept += Duration::from_millis(100);
                    }
                }
            })?;
        Ok(Self { beat, stop })
    }

    /// The numbers the next beat sends.
    pub fn update(&self, beat: Beat) {
        if let Ok(mut shared) = self.beat.lock() {
            *shared = beat;
        }
    }
}

impl Drop for Heartbeat {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Whether `url` is one a beat can go to: http or https, with a host.
pub fn valid_url(url: &str) -> bool {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"));
    rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    #[test]
    fn only_http_urls_with_a_host_are_taken() {
        assert!(valid_url("https://hub.example.com/api/heartbeat"));
        assert!(valid_url("http://127.0.0.1:8000/beat"));
        assert!(!valid_url("hub.example.com"));
        assert!(!valid_url("https://"));
        assert!(!valid_url("ftp://hub.example.com"));
    }

    #[test]
    fn it_posts_the_numbers_as_json() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/beat", listener.local_addr().unwrap());
        let heartbeat = Heartbeat::start(
            url,
            Beat {
                name: "Castle".to_owned(),
                server_mode: "instanced".to_owned(),
                port: 27015,
                rooms_active: 2,
                room_slots_available: 6,
                players: 5,
                max_players: 128,
                ..Beat::default()
            },
        )
        .unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        reader.read_line(&mut request_line).unwrap();
        assert!(request_line.starts_with("POST /beat "), "{request_line}");
        let mut length = 0;
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).unwrap();
            if header.trim().is_empty() {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["server_mode"], "instanced");
        assert_eq!(body["rooms_active"], 2);
        assert_eq!(body["room_slots_available"], 6);
        assert_eq!(body["players"], 5);
        assert_eq!(body["max_players"], 128);
        assert_eq!(body["port"], 27015);
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
        drop(heartbeat);
    }
}
