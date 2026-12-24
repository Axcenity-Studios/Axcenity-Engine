//! Browser players' connections (browser plan W6): browsers can't send
//! UDP, so a host can also listen for WebSockets (`Server::start_websocket`)
//! and a web page joins with a `ws://` or `wss://` address. Each WebSocket
//! binary message carries one of renet's packets, as Steam's messages do,
//! so everything above the transport is the same game.
//!
//! The connection isn't encrypted by the engine: `ws://` is for this
//! computer and the local network; on the internet a web server in front
//! (Caddy, nginx) ends `wss://` with a real certificate and passes the
//! connection on, as browsers on an `https://` page only open `wss://`.
//! Shield counts these players as unsecured (`LocalNetwork` or `Internet`
//! by their address).
//!
//! A host accepts on a non-blocking listener in its frame and does each
//! WebSocket handshake on a short thread of its own, so a slow or silent
//! caller never holds the frame. Desktop clients (tests, a desktop player
//! joining a browser host's port) connect the same way; in a web page the
//! browser's own `WebSocket` does.

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use desktop::{Listen, Socket};
#[cfg(target_arch = "wasm32")]
pub(crate) use web::Socket;

/// Whether `address` is a WebSocket address (`ws://…` or `wss://…`).
pub fn is_websocket(address: &str) -> bool {
    let address = address.trim();
    address.starts_with("ws://") || address.starts_with("wss://")
}

/// Whether a password may go to `url` in the join's `Hello`: always over
/// `wss://` (TLS), and over `ws://` only to this computer or a local
/// network address, as for an unsecured UDP join (EA07-6).
pub(crate) fn may_send_password(url: &str) -> bool {
    let url = url.trim();
    if url.starts_with("wss://") {
        return true;
    }
    let host = url
        .trim_start_matches("ws://")
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    // `[::1]:47801`, `192.168.1.5:47801` or `localhost:47801`.
    let host = match host.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => host,
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(crate::transport::is_local_network)
}

/// Where a client's WebSocket is.
pub(crate) enum State {
    Connecting,
    Open,
    /// Closed, and why, worded for the player.
    Closed(String),
}

fn closed_text(why: &str) -> String {
    if why.is_empty() {
        "The server closed the connection.".to_owned()
    } else {
        format!("The connection closed: {why}.")
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::collections::BTreeMap;
    use std::io;
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
    use std::time::Duration;

    use renet::{ClientId, RenetServer};
    use tungstenite::{Message, WebSocket};

    use super::State;

    /// How long a caller has to finish the WebSocket handshake.
    const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

    /// Whether a socket error only means "nothing yet".
    fn waiting(error: &tungstenite::Error) -> bool {
        matches!(error, tungstenite::Error::Io(error) if matches!(
            error.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
        ))
    }

    struct Peer {
        socket: WebSocket<TcpStream>,
        address: SocketAddr,
    }

    /// A host's WebSocket port.
    pub(crate) struct Listen {
        listener: TcpListener,
        port: u16,
        /// Handshakes done on their threads: the socket, or nothing when
        /// the caller failed.
        arrived: Receiver<Option<(WebSocket<TcpStream>, SocketAddr)>>,
        send_arrived: Sender<Option<(WebSocket<TcpStream>, SocketAddr)>>,
        handshaking: usize,
        peers: BTreeMap<ClientId, Peer>,
        next_id: ClientId,
        max_connections: usize,
    }

    impl Listen {
        /// Listens on TCP `port` of every address (0 picks a free one),
        /// giving connections renet ids from `first_id` up.
        pub(crate) fn bind(
            port: u16,
            max_connections: usize,
            first_id: ClientId,
        ) -> io::Result<Listen> {
            let listener = TcpListener::bind(("::", port))
                .or_else(|_| TcpListener::bind(("0.0.0.0", port)))?;
            listener.set_nonblocking(true)?;
            let port = listener.local_addr()?.port();
            let (send_arrived, arrived) = mpsc::channel();
            Ok(Listen {
                listener,
                port,
                arrived,
                send_arrived,
                handshaking: 0,
                peers: BTreeMap::new(),
                next_id: first_id,
                max_connections,
            })
        }

        pub(crate) fn port(&self) -> u16 {
            self.port
        }

        /// Takes new connections (handshaken on threads), and the packets
        /// that arrived; closed connections leave renet.
        pub(crate) fn update(&mut self, renet: &mut RenetServer) {
            loop {
                match self.listener.accept() {
                    Ok((stream, address)) => {
                        if self.peers.len() + self.handshaking >= self.max_connections {
                            // Full: closing the TCP connection says so.
                            continue;
                        }
                        self.handshaking += 1;
                        let send = self.send_arrived.clone();
                        let started = std::thread::Builder::new()
                            .name("websocket handshake".to_owned())
                            .spawn(move || {
                                let _ = send
                                    .send(handshake(stream).ok().map(|socket| (socket, address)));
                            });
                        if started.is_err() {
                            self.handshaking -= 1;
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    Err(error) => {
                        log::debug!("network: a WebSocket connection failed: {error}");
                        break;
                    }
                }
            }
            while let Ok(arrived) = self.arrived.try_recv() {
                self.handshaking -= 1;
                if let Some((socket, address)) = arrived {
                    let id = self.next_id;
                    self.next_id += 1;
                    self.peers.insert(id, Peer { socket, address });
                    renet.add_connection(id);
                }
            }
            let mut gone = Vec::new();
            for (&id, peer) in &mut self.peers {
                loop {
                    match peer.socket.read() {
                        Ok(Message::Binary(bytes)) => {
                            let _ = renet.process_packet_from(&bytes, id);
                        }
                        Ok(Message::Close(_)) => {
                            gone.push(id);
                            break;
                        }
                        Ok(_) => {}
                        Err(error) if waiting(&error) => break,
                        Err(_) => {
                            gone.push(id);
                            break;
                        }
                    }
                }
            }
            for id in gone {
                self.peers.remove(&id);
                renet.remove_connection(id);
            }
        }

        /// Sends renet's packets, and closes the connections renet ended.
        pub(crate) fn flush(&mut self, renet: &mut RenetServer, closing: &[ClientId]) {
            for (&id, peer) in &mut self.peers {
                if let Ok(packets) = renet.get_packets_to_send(id) {
                    for packet in packets {
                        // Queued in the socket when the OS's buffer is full.
                        let _ = peer.socket.write(Message::binary(packet));
                    }
                }
                let _ = peer.socket.flush();
            }
            self.peers.retain(|id, peer| {
                if closing.contains(id) {
                    let _ = peer.socket.close(None);
                    let _ = peer.socket.flush();
                    renet.remove_connection(*id);
                    return false;
                }
                true
            });
        }

        pub(crate) fn address_of(&self, id: ClientId) -> Option<SocketAddr> {
            self.peers.get(&id).map(|peer| peer.address)
        }

        pub(crate) fn has(&self, id: ClientId) -> bool {
            self.peers.contains_key(&id)
        }

        pub(crate) fn close_all(&mut self, renet: &mut RenetServer) {
            for (id, mut peer) in std::mem::take(&mut self.peers) {
                let _ = peer.socket.close(None);
                let _ = peer.socket.flush();
                renet.remove_connection(id);
            }
        }
    }

    /// The server's half of the handshake, blocking (on its own thread),
    /// then the socket made non-blocking for the frame.
    fn handshake(stream: TcpStream) -> io::Result<WebSocket<TcpStream>> {
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
        stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
        let socket =
            tungstenite::accept(stream).map_err(|error| io::Error::other(error.to_string()))?;
        socket.get_ref().set_nonblocking(true)?;
        Ok(socket)
    }

    /// A client's WebSocket, connected on a thread (`ws://` only).
    pub(crate) struct Socket {
        connecting: Option<Receiver<io::Result<WebSocket<TcpStream>>>>,
        socket: Option<WebSocket<TcpStream>>,
        closed: Option<String>,
    }

    impl Socket {
        pub(crate) fn connect(url: &str) -> io::Result<Socket> {
            let Some(rest) = url.trim().strip_prefix("ws://") else {
                return Err(io::Error::other(
                    "a desktop player joins WebSocket hosts by ws:// only; wss:// is for web pages",
                ));
            };
            let host = rest
                .split(['/', '?', '#'])
                .next()
                .unwrap_or_default()
                .to_owned();
            let url = url.trim().to_owned();
            let (send, connecting) = mpsc::channel();
            std::thread::Builder::new()
                .name("websocket connect".to_owned())
                .spawn(move || {
                    let connected = (|| {
                        let stream = TcpStream::connect(&host)?;
                        stream.set_nodelay(true)?;
                        stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
                        let (socket, _) = tungstenite::client::client(url, stream)
                            .map_err(|error| io::Error::other(error.to_string()))?;
                        socket.get_ref().set_nonblocking(true)?;
                        Ok(socket)
                    })();
                    let _ = send.send(connected);
                })?;
            Ok(Socket {
                connecting: Some(connecting),
                socket: None,
                closed: None,
            })
        }

        pub(crate) fn state(&mut self) -> State {
            if let Some(connecting) = &self.connecting {
                match connecting.try_recv() {
                    Ok(Ok(socket)) => {
                        self.socket = Some(socket);
                        self.connecting = None;
                    }
                    Ok(Err(error)) => {
                        self.closed = Some(format!("The connection failed: {error}."));
                        self.connecting = None;
                    }
                    Err(TryRecvError::Empty) => return State::Connecting,
                    Err(TryRecvError::Disconnected) => {
                        self.closed = Some("The connection failed.".to_owned());
                        self.connecting = None;
                    }
                }
            }
            match (&self.closed, &self.socket) {
                (Some(why), _) => State::Closed(why.clone()),
                (None, Some(_)) => State::Open,
                (None, None) => State::Connecting,
            }
        }

        pub(crate) fn receive(&mut self) -> Vec<Vec<u8>> {
            let mut packets = Vec::new();
            let Some(socket) = &mut self.socket else {
                return packets;
            };
            loop {
                match socket.read() {
                    Ok(Message::Binary(bytes)) => packets.push(bytes.to_vec()),
                    Ok(Message::Close(frame)) => {
                        let why = frame
                            .map(|frame| frame.reason.to_string())
                            .unwrap_or_default();
                        self.closed = Some(super::closed_text(&why));
                        break;
                    }
                    Ok(_) => {}
                    Err(error) if waiting(&error) => break,
                    Err(error) => {
                        self.closed = Some(format!("The connection failed: {error}."));
                        break;
                    }
                }
            }
            packets
        }

        pub(crate) fn send(&mut self, packets: Vec<Vec<u8>>) {
            if let Some(socket) = &mut self.socket {
                for packet in packets {
                    let _ = socket.write(Message::binary(packet));
                }
                let _ = socket.flush();
            }
        }

        pub(crate) fn close(&mut self) {
            if let Some(socket) = &mut self.socket {
                let _ = socket.close(None);
                let _ = socket.flush();
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::io;
    use std::rc::Rc;

    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    use super::State;

    #[derive(Default)]
    struct Shared {
        open: bool,
        closed: Option<String>,
        packets: VecDeque<Vec<u8>>,
    }

    /// The page's `WebSocket`: its events fill `shared` between frames.
    pub(crate) struct Socket {
        socket: web_sys::WebSocket,
        shared: Rc<RefCell<Shared>>,
        // Kept alive as long as the socket can call them.
        _handlers: Vec<Closure<dyn FnMut(web_sys::Event)>>,
    }

    impl Socket {
        pub(crate) fn connect(url: &str) -> io::Result<Socket> {
            let socket = web_sys::WebSocket::new(url.trim())
                .map_err(|error| io::Error::other(format!("{error:?}")))?;
            socket.set_binary_type(web_sys::BinaryType::Arraybuffer);
            let shared = Rc::new(RefCell::new(Shared::default()));
            let on = |shared: &Rc<RefCell<Shared>>,
                      handle: fn(&mut Shared, web_sys::Event)|
             -> Closure<dyn FnMut(web_sys::Event)> {
                let shared = Rc::clone(shared);
                Closure::new(move |event: web_sys::Event| handle(&mut shared.borrow_mut(), event))
            };
            let opened = on(&shared, |shared, _| shared.open = true);
            let message = on(&shared, |shared, event| {
                if let Some(event) = event.dyn_ref::<web_sys::MessageEvent>()
                    && let Ok(buffer) = event.data().dyn_into::<js_sys::ArrayBuffer>()
                {
                    shared
                        .packets
                        .push_back(js_sys::Uint8Array::new(&buffer).to_vec());
                }
            });
            let closed = on(&shared, |shared, event| {
                let why = event
                    .dyn_ref::<web_sys::CloseEvent>()
                    .map(|event| event.reason())
                    .unwrap_or_default();
                shared.closed.get_or_insert_with(|| {
                    if shared.open {
                        super::closed_text(&why)
                    } else {
                        "The connection failed: nothing answered at that address, or it isn't \
                         a game's WebSocket port."
                            .to_owned()
                    }
                });
            });
            socket.set_onopen(Some(opened.as_ref().unchecked_ref()));
            socket.set_onmessage(Some(message.as_ref().unchecked_ref()));
            socket.set_onclose(Some(closed.as_ref().unchecked_ref()));
            Ok(Socket {
                socket,
                shared,
                _handlers: vec![opened, message, closed],
            })
        }

        pub(crate) fn state(&mut self) -> State {
            let shared = self.shared.borrow();
            match (&shared.closed, shared.open) {
                (Some(why), _) => State::Closed(why.clone()),
                (None, true) => State::Open,
                (None, false) => State::Connecting,
            }
        }

        pub(crate) fn receive(&mut self) -> Vec<Vec<u8>> {
            self.shared.borrow_mut().packets.drain(..).collect()
        }

        pub(crate) fn send(&mut self, packets: Vec<Vec<u8>>) {
            for packet in packets {
                let _ = self.socket.send_with_u8_array(&packet);
            }
        }

        pub(crate) fn close(&mut self) {
            let _ = self.socket.close();
        }
    }

    impl Drop for Socket {
        fn drop(&mut self) {
            self.socket.set_onopen(None);
            self.socket.set_onmessage(None);
            self.socket.set_onclose(None);
            let _ = self.socket.close();
        }
    }
}

/// A host's WebSocket port can't be opened in a web page.
#[cfg(target_arch = "wasm32")]
pub(crate) struct Listen;

#[cfg(target_arch = "wasm32")]
impl Listen {
    pub(crate) fn bind(_: u16, _: usize, _: renet::ClientId) -> std::io::Result<Listen> {
        Err(std::io::Error::other("a web page can't host players"))
    }
    pub(crate) fn port(&self) -> u16 {
        0
    }
    pub(crate) fn update(&mut self, _: &mut renet::RenetServer) {}
    pub(crate) fn flush(&mut self, _: &mut renet::RenetServer, _: &[renet::ClientId]) {}
    pub(crate) fn address_of(&self, _: renet::ClientId) -> Option<std::net::SocketAddr> {
        None
    }
    pub(crate) fn has(&self, _: renet::ClientId) -> bool {
        false
    }
    pub(crate) fn close_all(&mut self, _: &mut renet::RenetServer) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_goes_over_ws_only_to_this_computer_or_the_local_network() {
        assert!(may_send_password("wss://play.example.com/game"));
        assert!(may_send_password("ws://localhost:47801"));
        assert!(may_send_password("ws://127.0.0.1:47801"));
        assert!(may_send_password("ws://192.168.1.20:47801/"));
        assert!(may_send_password("ws://[::1]:47801"));
        assert!(!may_send_password("ws://203.0.113.7:47801"));
        assert!(!may_send_password("ws://play.example.com:47801"));
    }

    #[test]
    fn websocket_addresses_are_told_apart() {
        assert!(is_websocket(" ws://127.0.0.1:47801"));
        assert!(is_websocket("wss://play.example.com/game"));
        assert!(!is_websocket("127.0.0.1:47800"));
        assert!(!is_websocket("axcenity://join/127.0.0.1:47800"));
    }
}
