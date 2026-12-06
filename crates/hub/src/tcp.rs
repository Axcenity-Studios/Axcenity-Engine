//! The hub over TCP: a server's `--hub` listens, and other servers of the
//! game connect. Each side writes JSON lines: the server's first line is
//! [`Hello`] with the hub's secret, then [`Request`]s; the hub's are
//! [`Event`]s. A line longer than [`MAX_LINE`] closes the connection.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Event, Hub, Json, Request};

/// The longest line either side reads.
pub const MAX_LINE: usize = crate::MAX_DATA_BYTES * 2 + 4096;
/// The shortest secret a hub takes.
pub const MIN_SECRET: usize = 12;
/// How long a server waits before connecting again.
const RETRY: Duration = Duration::from_secs(2);
/// How long a new connection has to say hello.
const HELLO_TIME: Duration = Duration::from_secs(5);
/// A server that takes longer than this to read what the hub writes is
/// dropped, so a stuck one can't make the hub hold its events forever.
const PEER_WRITE_TIME: Duration = Duration::from_secs(5);
/// How long a server's frame may wait writing to a hub that isn't reading
/// before it lets the connection go (and connects again).
const SERVER_WRITE_TIME: Duration = Duration::from_millis(200);

/// A server's first line to the hub.
#[derive(Serialize, Deserialize)]
struct Hello {
    secret: String,
    name: String,
}

/// Reads one line of at most [`MAX_LINE`] bytes; `None` at the end, a
/// read error, or a line too long.
fn read_line(reader: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    let read = reader.take(MAX_LINE as u64 + 1).read_line(&mut line).ok()?;
    if read == 0 || line.len() > MAX_LINE || !line.ends_with('\n') {
        return None;
    }
    Some(line)
}

fn same(a: &str, b: &str) -> bool {
    // Every byte is looked at, so the time taken doesn't say how much of
    // a wrong secret was right.
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut differ = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        differ |= usize::from(a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(1));
    }
    differ == 0
}

/// A hub taking servers over TCP; it stops when dropped.
pub struct Listener {
    address: SocketAddr,
    stop: Arc<AtomicBool>,
}

impl Listener {
    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Hub {
    /// Takes other servers of the game at `address`, each proving it knows
    /// `secret` (at least [`MIN_SECRET`] characters).
    pub fn listen(&self, address: SocketAddr, secret: &str) -> std::io::Result<Listener> {
        if secret.chars().count() < MIN_SECRET {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("the hub's secret must be at least {MIN_SECRET} characters"),
            ));
        }
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let stop = Arc::new(AtomicBool::new(false));
        let hub = self.clone();
        let secret = secret.to_owned();
        let stopping = stop.clone();
        std::thread::Builder::new()
            .name("hub-listen".to_owned())
            .spawn(move || {
                let mut expired_at = std::time::Instant::now();
                while !stopping.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, from)) => {
                            let (hub, secret, stop) =
                                (hub.clone(), secret.clone(), stopping.clone());
                            let _ = std::thread::Builder::new()
                                .name("hub-peer".to_owned())
                                .spawn(move || serve(hub, stream, from, &secret, stop));
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        Err(err) => {
                            log::warn!("hub: {err}");
                            std::thread::sleep(Duration::from_millis(200));
                        }
                    }
                    if expired_at.elapsed() > Duration::from_millis(250) {
                        hub.expire();
                        expired_at = std::time::Instant::now();
                    }
                }
            })?;
        Ok(Listener { address, stop })
    }
}

/// One server's connection to the hub, until it closes.
fn serve(hub: Hub, stream: TcpStream, from: SocketAddr, secret: &str, stop: Arc<AtomicBool>) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(HELLO_TIME));
    let Ok(writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let hello = read_line(&mut reader).and_then(|line| serde_json::from_str::<Hello>(&line).ok());
    let Some(hello) = hello.filter(|hello| same(&hello.secret, secret)) else {
        log::warn!("hub: refused a server at {from}: wrong secret");
        return;
    };
    let _ = reader.get_ref().set_read_timeout(None);
    let (peer, events) = hub.join(&hello.name);
    log::info!("hub: {} joined from {from}", hello.name);
    let writing = std::thread::Builder::new()
        .name("hub-peer-write".to_owned())
        .spawn(move || write_events(writer, events));
    // Until the server closes the connection (or sends what isn't a
    // request); the listener stopping leaves it to the process's end.
    while !stop.load(Ordering::Relaxed) {
        let Some(request) =
            read_line(&mut reader).and_then(|line| serde_json::from_str::<Request>(&line).ok())
        else {
            break;
        };
        if let Err(err) = hub.handle(peer, request) {
            log::warn!("hub: {}: {err}", hello.name);
        }
    }
    hub.leave(peer);
    let _ = reader.get_ref().shutdown(std::net::Shutdown::Both);
    if let Ok(writing) = writing {
        let _ = writing.join();
    }
    log::info!("hub: {} left", hello.name);
}

/// Writes what the hub tells a peer until it leaves.
fn write_events(mut writer: TcpStream, events: Receiver<Event>) {
    let _ = writer.set_write_timeout(Some(PEER_WRITE_TIME));
    for event in events {
        let Ok(mut line) = serde_json::to_string(&event) else {
            continue;
        };
        line.push('\n');
        if writer.write_all(line.as_bytes()).is_err() {
            // Ends the reading side too, so the server leaves the hub.
            let _ = writer.shutdown(std::net::Shutdown::Both);
            break;
        }
    }
}

/// A server's side of a connection to a hub over TCP.
pub(crate) struct Remote {
    shared: Arc<Shared>,
}

struct Shared {
    stop: AtomicBool,
    /// The connection now, if any.
    writer: Mutex<Option<TcpStream>>,
    /// What's sent again after connecting again.
    topics: Mutex<std::collections::BTreeSet<String>>,
    presence: Mutex<std::collections::BTreeMap<String, (Json, Option<u64>)>>,
}

impl Remote {
    pub(crate) fn start(address: &str, secret: &str, name: &str) -> (Remote, Receiver<Event>) {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            writer: Mutex::new(None),
            topics: Mutex::default(),
            presence: Mutex::default(),
        });
        let (events, received) = mpsc::channel();
        let (address, secret, name) = (address.to_owned(), secret.to_owned(), name.to_owned());
        let running = shared.clone();
        let _ = std::thread::Builder::new()
            .name("hub-client".to_owned())
            .spawn(move || run(&running, &address, &secret, &name, &events));
        (Remote { shared }, received)
    }

    pub(crate) fn send(&self, request: Request) {
        // Kept for a reconnect: subscriptions, and this server's presence
        // (with when it runs out, so it isn't set again afterwards).
        match &request {
            Request::Subscribe { topic } => {
                lock(&self.shared.topics).insert(topic.clone());
            }
            Request::Unsubscribe { topic } => {
                lock(&self.shared.topics).remove(topic);
            }
            Request::SetPresence { key, data, seconds } => {
                let until = seconds.map(|s| crate::now() + (s * 1000.0) as u64);
                lock(&self.shared.presence).insert(key.clone(), (data.clone(), until));
            }
            Request::RemovePresence { key } => {
                lock(&self.shared.presence).remove(key);
            }
            Request::Publish { .. } | Request::Call { .. } => {}
        }
        write_request(&self.shared, &request);
    }

    pub(crate) fn is_connected(&self) -> bool {
        lock(&self.shared.writer).is_some()
    }

    pub(crate) fn stop(&self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(stream) = lock(&self.shared.writer).take() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn write_request(shared: &Shared, request: &Request) {
    let Ok(mut line) = serde_json::to_string(request) else {
        return;
    };
    line.push('\n');
    let mut writer = lock(&shared.writer);
    if let Some(stream) = writer.as_mut()
        && stream.write_all(line.as_bytes()).is_err()
    {
        let _ = stream.shutdown(std::net::Shutdown::Both);
        *writer = None;
    }
}

/// Connects, and again whenever the connection is lost, until stopped.
fn run(shared: &Shared, address: &str, secret: &str, name: &str, events: &Sender<Event>) {
    let mut warned = false;
    while !shared.stop.load(Ordering::Relaxed) {
        match connect(address) {
            Ok(stream) => {
                warned = false;
                session(shared, stream, secret, name, events);
            }
            Err(err) if !warned => {
                log::warn!("hub: can't reach {address}: {err}; trying again");
                warned = true;
            }
            Err(_) => {}
        }
        let mut waited = Duration::ZERO;
        while waited < RETRY && !shared.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
            waited += Duration::from_millis(50);
        }
    }
}

fn connect(address: &str) -> std::io::Result<TcpStream> {
    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "no address");
    for address in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, Duration::from_secs(3)) {
            Ok(stream) => return Ok(stream),
            Err(err) => last = err,
        }
    }
    Err(last)
}

/// One connection: hello, what's kept, then the hub's events until it
/// closes.
fn session(shared: &Shared, stream: TcpStream, secret: &str, name: &str, events: &Sender<Event>) {
    let _ = stream.set_nodelay(true);
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let _ = writer.set_write_timeout(Some(SERVER_WRITE_TIME));
    let hello = Hello {
        secret: secret.to_owned(),
        name: name.to_owned(),
    };
    let Ok(mut line) = serde_json::to_string(&hello) else {
        return;
    };
    line.push('\n');
    if writer.write_all(line.as_bytes()).is_err() {
        return;
    }
    *lock(&shared.writer) = Some(writer);
    let topics: Vec<String> = lock(&shared.topics).iter().cloned().collect();
    for topic in topics {
        write_request(shared, &Request::Subscribe { topic });
    }
    let now = crate::now();
    let presence: Vec<(String, Json, Option<u64>)> = lock(&shared.presence)
        .iter()
        .filter(|(_, (_, until))| until.is_none_or(|until| until > now))
        .map(|(key, (data, until))| (key.clone(), data.clone(), *until))
        .collect();
    for (key, data, until) in presence {
        let seconds = until.map(|until| (until - now) as f64 / 1000.0);
        write_request(shared, &Request::SetPresence { key, data, seconds });
    }
    let mut reader = BufReader::new(stream);
    while let Some(line) = read_line(&mut reader) {
        match serde_json::from_str::<Event>(&line) {
            Ok(event) => {
                if events.send(event).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    *lock(&shared.writer) = None;
    // Whatever the hub held of anyone is unknown now; the next connection
    // starts with `Reset` and the hub's presence again.
    let _ = events.send(Event::Lost);
}
