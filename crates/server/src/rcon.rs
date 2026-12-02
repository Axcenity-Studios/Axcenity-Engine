//! `--rcon-password` (Pelican-ready operations): the console's commands
//! over TCP, for a panel or a script on another machine. Plain lines, so
//! `nc` works:
//!
//! ```text
//! > auth <password>
//! < ok
//! > status
//! < {"uptime_s":12,"players":3,...}
//! <
//! ```
//!
//! The first line must be `auth <password>`; a wrong one is answered
//! `error: wrong password` and the connection closed. Every reply after it
//! ends with an empty line. An address that gets the password wrong
//! [`MOST_FAILURES`] times in a minute is turned away for a minute.
//! Connections are read on threads of their own and their commands handed
//! to the frame through [`Rcon::requests`], so a slow or silent client
//! never holds a frame. The password goes over the wire as typed: keep
//! the port on a private network (a panel's internal one, a VPN) or
//! behind a firewall.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Wrong passwords from one address in [`FAILURE_WINDOW`] before it's
/// turned away for that long.
pub const MOST_FAILURES: usize = 5;
const FAILURE_WINDOW: Duration = Duration::from_secs(60);
/// Connections open at once; more are told so and closed.
const MOST_CONNECTIONS: usize = 8;
/// A connection with nothing to say for this long is closed.
const IDLE: Duration = Duration::from_secs(300);
/// How long a connection waits for the server's frame to answer.
const ANSWER_WAIT: Duration = Duration::from_secs(10);
/// The longest line read.
const MOST_LINE_BYTES: u64 = 4096;

/// A command from a connection, and where its answer goes.
pub struct Request {
    pub line: String,
    reply: mpsc::Sender<String>,
}

impl Request {
    /// Sends the command's answer back.
    pub fn answer(self, text: String) {
        let _ = self.reply.send(text);
    }
}

/// The RCON listener.
pub struct Rcon {
    address: SocketAddr,
    requests: mpsc::Receiver<Request>,
}

impl Rcon {
    /// Listens on `address` for connections that know `password`.
    pub fn start(address: SocketAddr, password: String) -> std::io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        let address = listener.local_addr()?;
        let (sender, requests) = mpsc::channel();
        let shared = Arc::new(Shared {
            password,
            failures: Mutex::new(HashMap::new()),
            open: AtomicUsize::new(0),
        });
        std::thread::Builder::new()
            .name("rcon".to_owned())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    let shared = shared.clone();
                    let sender = sender.clone();
                    let _ = std::thread::Builder::new()
                        .name("rcon connection".to_owned())
                        .spawn(move || serve(stream, &shared, &sender));
                }
            })?;
        Ok(Self { address, requests })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The commands that came since the last call.
    pub fn requests(&self) -> Vec<Request> {
        self.requests.try_iter().collect()
    }
}

struct Shared {
    password: String,
    /// When each address last got the password wrong, recent ones only.
    failures: Mutex<HashMap<IpAddr, Vec<Instant>>>,
    open: AtomicUsize,
}

impl Shared {
    /// Whether `ip` got the password wrong too often lately.
    fn turned_away(&self, ip: IpAddr) -> bool {
        let Ok(mut failures) = self.failures.lock() else {
            return true;
        };
        let now = Instant::now();
        failures.retain(|_, times| {
            times.retain(|at| now.duration_since(*at) < FAILURE_WINDOW);
            !times.is_empty()
        });
        failures
            .get(&ip)
            .is_some_and(|times| times.len() >= MOST_FAILURES)
    }

    fn failed(&self, ip: IpAddr) {
        if let Ok(mut failures) = self.failures.lock() {
            failures.entry(ip).or_default().push(Instant::now());
        }
    }
}

/// Keeps count of open connections while one is served.
struct Open<'a>(&'a AtomicUsize);

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn serve(stream: TcpStream, shared: &Shared, requests: &mpsc::Sender<Request>) {
    let _open = Open(&shared.open);
    let open = shared.open.fetch_add(1, Ordering::SeqCst) + 1;
    let Ok(peer) = stream.peer_addr() else {
        return;
    };
    let _ = stream.set_read_timeout(Some(IDLE));
    let _ = stream.set_write_timeout(Some(ANSWER_WAIT));
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut say = |text: &str| writer.write_all(text.as_bytes()).is_ok();
    if open > MOST_CONNECTIONS {
        say("error: too many RCON connections\n");
        return;
    }
    if shared.turned_away(peer.ip()) {
        say("error: too many wrong passwords; try again in a minute\n");
        return;
    }
    let mut reader = BufReader::new(stream);
    let Some(first) = read_line(&mut reader) else {
        return;
    };
    let given = first.strip_prefix("auth ").unwrap_or_default();
    if !same(given.as_bytes(), shared.password.as_bytes()) {
        shared.failed(peer.ip());
        log::warn!("RCON: wrong password from {}", peer.ip());
        // A pause makes guessing slow even below the limit.
        std::thread::sleep(Duration::from_millis(500));
        say("error: wrong password\n");
        return;
    }
    if !say("ok\n") {
        return;
    }
    while let Some(line) = read_line(&mut reader) {
        if line.trim().is_empty() {
            continue;
        }
        let (reply, answer) = mpsc::channel();
        let sent = requests.send(Request {
            line: line.clone(),
            reply,
        });
        let text = match sent {
            Ok(()) => answer
                .recv_timeout(ANSWER_WAIT)
                .unwrap_or_else(|_| "error: the server didn't answer".to_owned()),
            Err(_) => return,
        };
        if !say(&reply_text(&text)) {
            return;
        }
    }
}

/// A line without its line ending, or `None` at the end, on an error or
/// for a line too long.
fn read_line(reader: &mut BufReader<TcpStream>) -> Option<String> {
    let mut line = String::new();
    let read = reader
        .by_ref()
        .take(MOST_LINE_BYTES)
        .read_line(&mut line)
        .ok()?;
    if read == 0 || !line.ends_with('\n') {
        return None;
    }
    Some(line.trim_end_matches(['\r', '\n']).to_owned())
}

/// An answer as it goes on the wire: its lines without blank ones (an
/// empty line ends it), then an empty line.
pub fn reply_text(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        out.push_str(line);
        out.push('\n');
    }
    out.push('\n');
    out
}

/// Whether `a` and `b` are the same, taking as long whichever byte differs.
fn same(a: &[u8], b: &[u8]) -> bool {
    let mut difference = a.len() ^ b.len();
    for (index, &byte) in b.iter().enumerate() {
        difference |= usize::from(byte ^ a.get(index).copied().unwrap_or(0));
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connect(rcon: &Rcon) -> (TcpStream, BufReader<TcpStream>) {
        let stream = TcpStream::connect(rcon.address()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let reader = BufReader::new(stream.try_clone().unwrap());
        (stream, reader)
    }

    fn line(reader: &mut BufReader<TcpStream>) -> String {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        line
    }

    /// Answers every request with `answer(line)` on a thread, as the
    /// server's frame does.
    fn answering(rcon: Rcon, answer: fn(&str) -> String) {
        std::thread::spawn(move || {
            loop {
                for request in rcon.requests() {
                    let text = answer(&request.line);
                    request.answer(text);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
    }

    #[test]
    fn passwords_compare_whole() {
        assert!(same(b"moat", b"moat"));
        assert!(!same(b"moa", b"moat"));
        assert!(!same(b"moatx", b"moat"));
        assert!(!same(b"Moat", b"moat"));
        assert!(!same(b"", b"moat"));
    }

    #[test]
    fn replies_end_with_one_empty_line() {
        assert_eq!(reply_text("a\n\nb"), "a\nb\n\n");
        assert_eq!(reply_text(""), "\n");
    }

    #[test]
    fn commands_go_to_the_frame_after_the_password() {
        let rcon = Rcon::start("127.0.0.1:0".parse().unwrap(), "moat".to_owned()).unwrap();
        let address = rcon.address();
        answering(rcon, |line| format!("you said {line}"));
        let (mut stream, mut reader) = connect(&Rcon {
            address,
            requests: mpsc::channel().1,
        });
        stream.write_all(b"auth moat\nstatus\n").unwrap();
        assert_eq!(line(&mut reader), "ok\n");
        assert_eq!(line(&mut reader), "you said status\n");
        assert_eq!(line(&mut reader), "\n");
        stream.write_all(b"rooms list\r\n").unwrap();
        assert_eq!(line(&mut reader), "you said rooms list\n");
    }

    #[test]
    fn a_wrong_password_closes_and_too_many_turn_the_address_away() {
        let rcon = Rcon::start("127.0.0.1:0".parse().unwrap(), "moat".to_owned()).unwrap();
        let address = rcon.address();
        answering(rcon, |_| "answered".to_owned());
        let probe = || Rcon {
            address,
            requests: mpsc::channel().1,
        };
        for _ in 0..MOST_FAILURES {
            let (mut stream, mut reader) = connect(&probe());
            stream.write_all(b"auth drawbridge\nstatus\n").unwrap();
            assert_eq!(line(&mut reader), "error: wrong password\n");
            // Closed: the command after it was never read.
            assert_eq!(line(&mut reader), "");
        }
        let (mut stream, mut reader) = connect(&probe());
        stream.write_all(b"auth moat\n").unwrap();
        assert!(line(&mut reader).contains("too many wrong passwords"));
    }
}
