//! The transport: renet's two channels (reliable-ordered and unreliable)
//! over UDP, through netcode's connection handshake and timeouts, or in
//! memory (the loopback) with the same [`Server`] and [`Client`] interface.
//!
//! Each frame a host calls `update` (receive), reads and sends messages,
//! then `flush` (send). Times are real seconds since the last update.
//!
//! The loopback can pretend to be a worse network ([`Conditions`]: delay,
//! jitter and loss), for the editor's Play settings and for tests.
//!
//! A server on the network is secured unless it's for a LAN (MP4,
//! `secure.rs`): its token port hands out connect tokens and netcode
//! encrypts every packet. A [`Client::join`] gets a token first, on a
//! thread, and connects unsecured only when no token port answers and it
//! has never seen that server secured.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, UNIX_EPOCH};

use renet::{
    ChannelConfig, ClientId, ConnectionConfig, DisconnectReason, RenetClient, RenetServer, SendType,
};
use renet_netcode::{
    ClientAuthentication, NetcodeClientTransport, NetcodeDisconnectReason, ServerAuthentication,
    ServerConfig,
};

use axcenity_steam::{ConnectionState, Steam, SteamId};

use crate::host_socket::{HostSocket, relayed_player};
use crate::relayed::{Fetched, RelayEvent, RelayLink, Route, fetch_by_code};
use crate::secure::{
    Claim, FetchError, Secured, TokenPort, TokenRequest, TokenRules, Trust, fetch_token,
};

/// Netcode's id for every Axcenity game. It never changes: games and
/// engine versions are told apart by the join handshake, which can say
/// why it refuses (netcode would drop the packets without a word).
pub(crate) const NETCODE_PROTOCOL_ID: u64 = u64::from_be_bytes(*b"AXCENITY");

/// How many bytes each channel may hold waiting to be sent or read.
pub(crate) const CHANNEL_MEMORY: usize = 5 * 1024 * 1024;

/// How many bytes of reliable messages may wait for room in one
/// connection's channel before the server gives up on it: a player that
/// far behind won't catch up.
const MAX_BACKLOG: usize = 64 * 1024 * 1024;

/// A channel messages go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Arrives once and in order, sent again until it does.
    ReliableOrdered,
    /// May be lost or come out of order; the newest state of something.
    Unreliable,
}

impl From<Channel> for u8 {
    fn from(channel: Channel) -> u8 {
        match channel {
            Channel::ReliableOrdered => 0,
            Channel::Unreliable => 1,
        }
    }
}

fn connection_config() -> ConnectionConfig {
    let channels = vec![
        ChannelConfig {
            channel_id: Channel::ReliableOrdered.into(),
            max_memory_usage_bytes: CHANNEL_MEMORY,
            send_type: SendType::ReliableOrdered {
                resend_time: Duration::from_millis(300),
            },
        },
        ChannelConfig {
            channel_id: Channel::Unreliable.into(),
            max_memory_usage_bytes: CHANNEL_MEMORY,
            send_type: SendType::Unreliable,
        },
    ];
    ConnectionConfig {
        available_bytes_per_tick: 60_000,
        server_channels_config: channels.clone(),
        client_channels_config: channels,
    }
}

/// Netcode's clock: both ends use the time since 1970, so a connection
/// request's expiry means the same on each.
fn now() -> Duration {
    axcenity_platform::system_now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// A network as bad as this, emulated on the loopback (Phase 67's Play
/// settings): each packet arrives `latency` late, give or take up to
/// `jitter`, and `loss` of them (0 to 1) never arrive. Both directions.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Conditions {
    pub latency: Duration,
    pub jitter: Duration,
    pub loss: f64,
}

/// How a connection is doing, as renet measures it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinkStats {
    /// The round trip, in seconds.
    pub rtt: f64,
    /// The share of packets lost, 0 to 1.
    pub packet_loss: f64,
    pub bytes_sent_per_second: f64,
    pub bytes_received_per_second: f64,
}

impl From<renet::NetworkInfo> for LinkStats {
    fn from(info: renet::NetworkInfo) -> LinkStats {
        LinkStats {
            rtt: info.rtt,
            packet_loss: info.packet_loss,
            bytes_sent_per_second: info.bytes_sent_per_second,
            bytes_received_per_second: info.bytes_received_per_second,
        }
    }
}

/// A packet on its way, due when the receiving end's clock reaches `due`.
struct InFlight {
    due: Duration,
    bytes: Vec<u8>,
}

/// One direction of a loopback: the packets on their way, and the
/// receiving end's clock.
#[derive(Default)]
struct Lane {
    packets: RefCell<VecDeque<InFlight>>,
    clock: Cell<Duration>,
    /// Every byte put on it (lost ones too), for measuring bandwidth.
    bytes: Cell<u64>,
}

impl Lane {
    /// Puts `packets` on their way, late or lost as `pipe` says.
    fn send(&self, pipe: &Pipe, packets: Vec<Vec<u8>>) {
        let conditions = pipe.conditions.get();
        let mut queue = self.packets.borrow_mut();
        for bytes in packets {
            self.bytes.set(self.bytes.get() + bytes.len() as u64);
            if conditions.loss > 0.0 && pipe.random() < conditions.loss {
                continue;
            }
            let jitter = conditions.jitter.as_secs_f64() * (pipe.random() * 2.0 - 1.0);
            let delay = (conditions.latency.as_secs_f64() + jitter).max(0.0);
            queue.push_back(InFlight {
                due: self.clock.get() + Duration::from_secs_f64(delay),
                bytes,
            });
        }
    }

    /// Advances the receiving end's clock by `elapsed` and takes the
    /// packets due by then, in the order they arrive.
    fn arrive(&self, elapsed: Duration) -> Vec<Vec<u8>> {
        let now = self.clock.get() + elapsed;
        self.clock.set(now);
        let mut queue = self.packets.borrow_mut();
        let (due, later): (VecDeque<InFlight>, VecDeque<InFlight>) =
            queue.drain(..).partition(|packet| packet.due <= now);
        *queue = later;
        let mut due: Vec<InFlight> = due.into();
        due.sort_by_key(|packet| packet.due);
        due.into_iter().map(|packet| packet.bytes).collect()
    }
}

/// The two lanes between a loopback client and its server.
#[derive(Default)]
struct Pipe {
    to_server: Lane,
    to_client: Lane,
    closed: Cell<Option<Closed>>,
    conditions: Cell<Conditions>,
    /// xorshift's state, for loss and jitter.
    seed: Cell<u64>,
}

impl Pipe {
    fn new(conditions: Conditions, seed: u64) -> Pipe {
        Pipe {
            conditions: Cell::new(conditions),
            seed: Cell::new(seed | 1),
            ..Pipe::default()
        }
    }

    /// A number from 0 up to 1.
    fn random(&self) -> f64 {
        let mut x = self.seed.get();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Closed {
    ByClient,
    ByServer,
}

/// A connection's id on its server.
pub type ConnectionId = ClientId;

/// Something that happened to a server's connections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerEvent {
    Connected(ConnectionId),
    Disconnected { id: ConnectionId, reason: String },
}

/// Loopback connections' ids count down from here; UDP clients choose
/// theirs at random.
const FIRST_LOOPBACK: ClientId = u64::MAX;

/// Steam connections' ids count up from here (SH3), above any UDP
/// client's (those stay under `FIRST_LOOPBACK / 2`).
const FIRST_STEAM: ClientId = FIRST_LOOPBACK / 2 + 1;

/// What a host tells a Steam player it closes the connection on.
const SERVER_CLOSED: &str = "The server closed the connection.";

/// WebSocket connections' ids count up from here (browser plan W6), above
/// Steam's.
const FIRST_WEBSOCKET: ClientId = FIRST_STEAM + (1 << 61);

/// A host's peer-to-peer listen socket on Steam (player-hosted SH3): Steam
/// finds each player's route (direct or through Steam Datagram Relay) and
/// says which account is on each connection; renet's packets ride its
/// unreliable messages.
struct SteamListen {
    steam: Rc<Steam>,
    socket: axcenity_steam::ListenSocket,
    /// Each open connection's renet id and account, by Steam's handle.
    peers: BTreeMap<axcenity_steam::Connection, (ClientId, SteamId)>,
    next_id: ClientId,
    /// At most this many connections at once; more are closed as full.
    max_connections: usize,
}

impl SteamListen {
    /// Takes in what Steam says: new connections accepted (or refused when
    /// full), connected ones added to renet, closed ones taken out, and the
    /// packets that arrived.
    fn update(&mut self, renet: &mut RenetServer) {
        for change in self.steam.take_connection_changes() {
            if !change.incoming {
                continue;
            }
            match change.state {
                ConnectionState::Connecting => {
                    if self.peers.len() >= self.max_connections {
                        self.steam.close(change.connection, "The server is full.");
                    } else if !self.steam.accept(change.connection) {
                        self.steam.close(
                            change.connection,
                            "The server couldn't take the connection.",
                        );
                    }
                }
                ConnectionState::Connected => {
                    if !self.peers.contains_key(&change.connection) {
                        let id = self.next_id;
                        self.next_id += 1;
                        self.peers.insert(change.connection, (id, change.peer));
                        renet.add_connection(id);
                    }
                }
                ConnectionState::Closed(_) => {
                    if let Some((id, _)) = self.peers.remove(&change.connection) {
                        renet.remove_connection(id);
                    }
                }
            }
        }
        for (&connection, &(id, _)) in &self.peers {
            for packet in self.steam.receive(connection) {
                let _ = renet.process_packet_from(&packet, id);
            }
        }
    }

    /// Sends renet's packets, and closes the connections renet ended.
    fn flush(&mut self, renet: &mut RenetServer, closing: &[ClientId]) {
        for (&connection, &(id, _)) in &self.peers {
            if let Ok(packets) = renet.get_packets_to_send(id) {
                for packet in packets {
                    self.steam.send(connection, &packet);
                }
            }
        }
        self.peers.retain(|&connection, &mut (id, _)| {
            if closing.contains(&id) {
                self.steam.close(connection, SERVER_CLOSED);
                renet.remove_connection(id);
                return false;
            }
            true
        });
    }

    fn steam_id_of(&self, id: ClientId) -> Option<SteamId> {
        self.peers
            .values()
            .find(|(peer, _)| *peer == id)
            .map(|(_, account)| *account)
    }

    fn close_all(&mut self, renet: &mut RenetServer) {
        for (connection, (id, _)) in std::mem::take(&mut self.peers) {
            self.steam.close(connection, SERVER_CLOSED);
            renet.remove_connection(id);
        }
        self.steam.stop_listening(self.socket);
    }
}

/// The listening end: connections arrive over UDP (unless it's in memory
/// only) and from loopback clients.
pub struct Server {
    renet: RenetServer,
    udp: Option<HostSocket>,
    /// A secured server's token port and certificate fingerprint.
    tokens: Option<(TokenPort, String)>,
    /// Its link to a relay (MP5).
    relay: Option<RelayLink>,
    /// Its listen socket on Steam (SH3).
    steam: Option<SteamListen>,
    /// Its WebSocket port for players in web pages (browser plan W6).
    websocket: Option<crate::websocket::Listen>,
    loopbacks: Vec<(ClientId, Rc<Pipe>)>,
    next_loopback: ClientId,
    /// What the loopback emulates.
    conditions: Conditions,
    /// Reliable messages waiting for room in their connection's channel.
    backlogs: BTreeMap<ConnectionId, Backlog>,
    /// A room's server on a multi-room host: its connections come from the
    /// router, which owns the socket (`rooms`).
    routed: Option<Box<crate::rooms::link::Routed>>,
}

/// A connection's reliable messages that didn't fit in its channel yet,
/// oldest first (engineering audit EA07-14). renet drops a connection
/// whose reliable channel holds more than [`CHANNEL_MEMORY`] unacknowledged,
/// so a big join snapshot or a burst of script changes waits here and goes
/// out as acknowledgements make room, in order.
#[derive(Default)]
struct Backlog {
    messages: VecDeque<Vec<u8>>,
    bytes: usize,
}

impl Server {
    /// Listens on UDP `port` of every address of this computer (0 picks a
    /// free one: see [`Self::port`]), for at most `max_connections` at
    /// once. An error when the port is taken.
    pub fn listen(port: u16, max_connections: usize) -> io::Result<Server> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let address = socket.local_addr()?;
        let config = ServerConfig {
            current_time: now(),
            max_clients: max_connections.clamp(1, 1024),
            protocol_id: NETCODE_PROTOCOL_ID,
            public_addresses: vec![address],
            // Direct address or LAN play, with no account service to hand
            // out tokens: netcode's packets aren't encrypted.
            authentication: ServerAuthentication::Unsecure,
        };
        let udp = HostSocket::new(config, socket)?;
        Ok(Server {
            udp: Some(udp),
            ..Server::in_memory()
        })
    }

    /// [`Self::listen`], secured (MP4): only players with a connect token
    /// from its token port (TCP, the same port) get in, and netcode
    /// encrypts every packet. The token port checks `rules` first.
    pub fn listen_secure(
        port: u16,
        max_connections: usize,
        secured: Secured,
        rules: TokenRules,
    ) -> io::Result<Server> {
        let (socket, tokens) = bind_game_and_token_ports(port, &secured, rules)?;
        let port = socket.local_addr()?.port();
        let config = ServerConfig {
            current_time: now(),
            max_clients: max_connections.clamp(1, 1024),
            protocol_id: NETCODE_PROTOCOL_ID,
            public_addresses: Secured::public_addresses(port),
            authentication: ServerAuthentication::Secure {
                private_key: secured.key,
            },
        };
        let udp = HostSocket::new(config, socket)?;
        Ok(Server {
            udp: Some(udp),
            tokens: Some((tokens, secured.cert.fingerprint())),
            ..Server::in_memory()
        })
    }

    /// Who connection `id`'s token was for (R21.3), once; `None` when it
    /// had no token (unsecured, loopback or Steam).
    pub(crate) fn take_claim(&self, id: ConnectionId) -> Option<Claim> {
        if let Some(routed) = &self.routed {
            return routed.claim(id);
        }
        self.tokens.as_ref()?.0.take_claim(id)
    }

    /// A room's server on a multi-room host: the router sends it
    /// connections and their messages in plain text over `port`, and takes
    /// what it sends (`rooms::Router`).
    pub fn routed(port: crate::rooms::RoomPort) -> Server {
        Server {
            routed: Some(Box::new(crate::rooms::link::Routed::new(port))),
            ..Server::in_memory()
        }
    }

    /// Whether this is a room's server whose router has gone (the host is
    /// stopping).
    pub fn is_router_gone(&self) -> bool {
        self.routed
            .as_ref()
            .is_some_and(|routed| routed.is_router_gone())
    }

    /// Whether connection `id` is a loopback client: one in this process
    /// (the editor's Play with several players, tests), as trusted as the
    /// host itself.
    pub fn is_loopback(&self, id: ConnectionId) -> bool {
        if let Some(routed) = &self.routed {
            return routed.info(id).is_some_and(|info| info.loopback);
        }
        self.loopbacks.iter().any(|(loopback, _)| *loopback == id)
    }

    /// How connection `id` reached this server, for Shield's hosting
    /// requirements (Phase 3): Steam, the host's own process, a secured
    /// connection (directly or through the relay, both with a token), or
    /// an unsecured one from the local network or further.
    pub fn link_of(&self, id: ConnectionId) -> axcenity_shield::Link {
        if let Some(routed) = &self.routed {
            return routed
                .info(id)
                .map_or_else(|| unsecured_link(None), |info| info.link);
        }
        if self.steam_id_of(id).is_some() {
            axcenity_shield::Link::Steam
        } else if self.is_websocket(id) {
            unsecured_link(self.address_of(id))
        } else if self.is_loopback(id) {
            axcenity_shield::Link::Host
        } else if self.tokens.is_some() {
            axcenity_shield::Link::Secured
        } else {
            unsecured_link(self.address_of(id))
        }
    }

    /// A secured server's certificate fingerprint, which join links carry.
    pub fn fingerprint(&self) -> Option<&str> {
        if let Some(routed) = &self.routed {
            return routed.fingerprint();
        }
        self.tokens
            .as_ref()
            .map(|(_, fingerprint)| fingerprint.as_str())
    }

    /// Also takes players through the relay at `relay` (MP5), which gives
    /// the game a join code (see [`Self::relay_events`]). Only a secured
    /// server: the relay passes on its token port's TLS.
    pub fn start_relay(&mut self, relay: SocketAddr, game: &str) -> io::Result<()> {
        let (Some(udp), Some((tokens, _))) = (&mut self.udp, &self.tokens) else {
            return Err(io::Error::other(
                "only a secured server on the network can use a relay",
            ));
        };
        let link = RelayLink::start(relay, game.to_owned(), udp.socket_clone()?, tokens.handle())?;
        udp.set_relay(Some(relay));
        self.relay = Some(link);
        Ok(())
    }

    /// Also takes players over Steam (player-hosted SH3): a peer-to-peer
    /// listen socket for the signed-in account, for at most
    /// `max_connections` at once. Steam encrypts and authenticates these
    /// connections, so they need no token.
    pub fn start_steam(&mut self, steam: Rc<Steam>, max_connections: usize) -> io::Result<()> {
        let socket = steam.listen().map_err(io::Error::other)?;
        self.steam = Some(SteamListen {
            steam,
            socket,
            peers: BTreeMap::new(),
            next_id: FIRST_STEAM,
            max_connections: max_connections.max(1),
        });
        Ok(())
    }

    /// Also takes players in web pages (browser plan W6): WebSockets on
    /// TCP `port` (0 picks a free one: see [`Self::websocket_port`]), at
    /// most `max_connections` at once. They aren't encrypted by the engine
    /// (`websocket.rs`), so Shield counts them as unsecured.
    pub fn start_websocket(&mut self, port: u16, max_connections: usize) -> io::Result<()> {
        self.websocket = Some(crate::websocket::Listen::bind(
            port,
            max_connections,
            FIRST_WEBSOCKET,
        )?);
        Ok(())
    }

    /// The TCP port players in web pages join on, if it takes them.
    pub fn websocket_port(&self) -> Option<u16> {
        self.websocket.as_ref().map(crate::websocket::Listen::port)
    }

    /// Whether connection `id` came over a WebSocket.
    fn is_websocket(&self, id: ConnectionId) -> bool {
        self.websocket.as_ref().is_some_and(|listen| listen.has(id))
    }

    /// Whether it listens on Steam.
    pub fn is_on_steam(&self) -> bool {
        self.steam.is_some()
    }

    /// The Steam account on a connection that came over Steam, as Steam
    /// checked it.
    pub fn steam_id_of(&self, id: ConnectionId) -> Option<SteamId> {
        self.steam.as_ref()?.steam_id_of(id)
    }

    /// What the relay link reported since the last call.
    pub fn relay_events(&self) -> Vec<RelayEvent> {
        self.relay
            .as_ref()
            .map(RelayLink::take_events)
            .unwrap_or_default()
    }

    /// Tokens its token port handed out; 0 unsecured.
    pub fn tokens_issued(&self) -> usize {
        self.tokens.as_ref().map_or(0, |(port, _)| port.issued())
    }

    /// What the token port did since the last call, for the host's log.
    pub fn take_token_log(&self) -> Vec<String> {
        self.tokens
            .as_ref()
            .map(|(port, _)| port.take_log())
            .unwrap_or_default()
    }

    /// A server only loopback clients can reach.
    pub fn in_memory() -> Server {
        Server {
            renet: RenetServer::new(connection_config()),
            udp: None,
            tokens: None,
            relay: None,
            steam: None,
            websocket: None,
            loopbacks: Vec::new(),
            next_loopback: FIRST_LOOPBACK,
            conditions: Conditions::default(),
            backlogs: BTreeMap::new(),
            routed: None,
        }
    }

    /// Makes every loopback connection, and those to come, as bad as
    /// `conditions`. UDP connections are as the network is.
    pub fn emulate(&mut self, conditions: Conditions) {
        self.conditions = conditions;
        for (_, pipe) in &self.loopbacks {
            pipe.conditions.set(conditions);
        }
    }

    /// Makes its UDP socket's datagrams, in and out, as bad as
    /// `conditions` (engineering audit EA07-10: `axcenity-server
    /// --emulate`), so real processes see a real network's round trips and
    /// loss. Loopback connections keep [`Self::emulate`]'s.
    pub fn emulate_udp(&mut self, conditions: Conditions) {
        if let Some(udp) = &mut self.udp {
            udp.emulate(conditions);
        }
    }

    /// How the connection `id` is doing.
    pub fn stats(&self, id: ConnectionId) -> Option<LinkStats> {
        if let Some(routed) = &self.routed {
            return routed.stats(id);
        }
        self.renet.network_info(id).ok().map(LinkStats::from)
    }

    /// Every byte sent to the loopback connection `id` so far.
    pub fn loopback_bytes_sent(&self, id: ConnectionId) -> Option<u64> {
        self.loopbacks
            .iter()
            .find(|(loopback, _)| *loopback == id)
            .map(|(_, pipe)| pipe.to_client.bytes.get())
    }

    /// Connections renet has open, whether or not they've said who they
    /// are yet.
    /// Waits up to `timeout` for a packet on the server's UDP socket,
    /// returning early (true) when one arrives; an in-memory server just
    /// sleeps. For a host resting between frames (PI-1b): see
    /// `HostSocket::wait_for_packet`.
    pub fn wait_for_packet(&mut self, timeout: Duration) -> io::Result<bool> {
        if let Some(routed) = &mut self.routed {
            return Ok(routed.wait(timeout));
        }
        match &self.udp {
            Some(udp) => udp.wait_for_packet(timeout),
            None => {
                std::thread::sleep(timeout);
                Ok(false)
            }
        }
    }

    pub fn connection_count(&self) -> usize {
        if let Some(routed) = &self.routed {
            return routed.connection_count();
        }
        self.renet.connected_clients()
    }

    /// The UDP port it listens on; `None` in memory.
    pub fn port(&self) -> Option<u16> {
        if let Some(routed) = &self.routed {
            return routed.port();
        }
        self.udp.as_ref()?.local_port()
    }

    /// A client in this process, connected at once: the same interface as
    /// a UDP client, its packets carried in memory.
    pub fn connect_loopback(&mut self) -> Client {
        let id = self.next_loopback;
        self.next_loopback -= 1;
        let renet = self.renet.new_local_client(id);
        let pipe = Rc::new(Pipe::new(self.conditions, id));
        self.loopbacks.push((id, pipe.clone()));
        Client {
            renet,
            link: Link::Loopback(pipe),
            secured: false,
            route: None,
            ended: None,
        }
    }

    /// Receives: advances the connections by `elapsed` and takes in every
    /// packet that arrived, then returns who connected and who left.
    pub fn update(&mut self, elapsed: Duration) -> Vec<ServerEvent> {
        if let Some(routed) = &mut self.routed {
            return routed.update();
        }
        self.renet.update(elapsed);
        if let Some(udp) = &mut self.udp
            && let Err(err) = udp.update(elapsed, &mut self.renet)
        {
            log::warn!("network: {err}");
        }
        if let Some(steam) = &mut self.steam {
            steam.update(&mut self.renet);
        }
        if let Some(websocket) = &mut self.websocket {
            websocket.update(&mut self.renet);
        }
        let renet = &mut self.renet;
        self.loopbacks.retain(|(id, pipe)| {
            if pipe.closed.get() == Some(Closed::ByClient) {
                renet.remove_connection(*id);
                return false;
            }
            for packet in pipe.to_server.arrive(elapsed) {
                let _ = renet.process_packet_from(&packet, *id);
            }
            true
        });
        let mut events = Vec::new();
        while let Some(event) = self.renet.get_event() {
            events.push(match event {
                renet::ServerEvent::ClientConnected { client_id } => {
                    ServerEvent::Connected(client_id)
                }
                renet::ServerEvent::ClientDisconnected { client_id, reason } => {
                    ServerEvent::Disconnected {
                        id: client_id,
                        reason: renet_reason(&reason),
                    }
                }
            });
        }
        events
    }

    /// Sends everything queued, to every connection.
    pub fn flush(&mut self) {
        if let Some(routed) = &mut self.routed {
            routed.flush();
            return;
        }
        self.send_backlogs();
        // Steam's and the loopback's packets go first: the UDP socket sends
        // whatever is left for every connection, and drops what isn't one
        // of its own.
        let closing = self.renet.disconnections_id();
        if let Some(steam) = &mut self.steam {
            steam.flush(&mut self.renet, &closing);
        }
        if let Some(websocket) = &mut self.websocket {
            websocket.flush(&mut self.renet, &closing);
        }
        let renet = &mut self.renet;
        self.loopbacks.retain(|(id, pipe)| {
            if let Ok(packets) = renet.get_packets_to_send(*id) {
                pipe.to_client.send(pipe, packets);
            }
            if closing.contains(id) {
                pipe.closed.set(Some(Closed::ByServer));
                renet.remove_connection(*id);
                return false;
            }
            true
        });
        if let Some(udp) = &mut self.udp {
            udp.send_packets(&mut self.renet);
        }
    }

    /// Queues `message` for connection `id`. A reliable message that
    /// doesn't fit in the channel yet, or that would overtake one waiting,
    /// waits for room (see [`Backlog`]); one that can never fit, or a
    /// connection that falls [`MAX_BACKLOG`] behind, is disconnected, and
    /// the reason is logged.
    pub fn send(&mut self, id: ConnectionId, channel: Channel, message: Vec<u8>) {
        // The router's real server keeps the backlog.
        if let Some(routed) = &mut self.routed {
            routed.send(id, channel, message);
            return;
        }
        if !self.renet.is_connected(id) {
            return;
        }
        if channel != Channel::ReliableOrdered {
            self.renet.send_message(id, channel, message);
            return;
        }
        if message.len() > CHANNEL_MEMORY {
            log::warn!(
                "a message of {} bytes can't go to {} at once (at most {CHANNEL_MEMORY}): disconnecting it",
                message.len(),
                self.describe(id).unwrap_or_else(|| "a player".to_owned())
            );
            self.disconnect(id);
            return;
        }
        let waiting = self
            .backlogs
            .get(&id)
            .is_some_and(|backlog| !backlog.messages.is_empty());
        if !waiting && self.renet.can_send_message(id, channel, message.len()) {
            self.renet.send_message(id, channel, message);
            return;
        }
        let backlog = self.backlogs.entry(id).or_default();
        backlog.bytes += message.len();
        backlog.messages.push_back(message);
        if backlog.bytes > MAX_BACKLOG {
            log::warn!(
                "{} fell more than {} MB behind: disconnecting it",
                self.describe(id).unwrap_or_else(|| "a player".to_owned()),
                MAX_BACKLOG / (1024 * 1024)
            );
            self.backlogs.remove(&id);
            self.disconnect(id);
        }
    }

    /// Bytes of reliable messages waiting for room for connection `id`.
    pub fn backlog_of(&self, id: ConnectionId) -> usize {
        self.backlogs.get(&id).map_or(0, |backlog| backlog.bytes)
    }

    /// Moves waiting reliable messages into their channels while they fit,
    /// oldest first, and forgets the backlogs of connections that ended.
    fn send_backlogs(&mut self) {
        let renet = &mut self.renet;
        self.backlogs.retain(|&id, backlog| {
            if !renet.is_connected(id) {
                return false;
            }
            while let Some(message) = backlog.messages.front() {
                if !renet.can_send_message(id, Channel::ReliableOrdered, message.len()) {
                    break;
                }
                let message = backlog.messages.pop_front().expect("checked above");
                backlog.bytes -= message.len();
                renet.send_message(id, Channel::ReliableOrdered, message);
            }
            !backlog.messages.is_empty()
        });
    }

    pub fn receive(&mut self, id: ConnectionId, channel: Channel) -> Option<Vec<u8>> {
        if let Some(routed) = &mut self.routed {
            return routed.receive(id, channel);
        }
        self.renet
            .receive_message(id, channel)
            .map(|bytes| bytes.to_vec())
    }

    /// A room's server on a multi-room host asks the router to move
    /// connection `id` to the room `to` asks for, with `arrival` (JSON
    /// text) for that room's scripts. False when this server has no rooms
    /// (or no such connection). Its [`ServerEvent::Disconnected`] follows,
    /// or a refusal in [`Self::take_refused_moves`].
    pub fn move_to_room(
        &mut self,
        id: ConnectionId,
        to: crate::rooms::RoomRequest,
        arrival: Option<String>,
    ) -> bool {
        match &mut self.routed {
            Some(routed) => routed.move_to(id, to, arrival),
            None => false,
        }
    }

    /// Moves the router refused since the last take, and why.
    pub fn take_refused_moves(&mut self) -> Vec<(ConnectionId, String)> {
        self.routed
            .as_mut()
            .map(|routed| routed.take_refused_moves())
            .unwrap_or_default()
    }

    /// What connection `id` carried from the room it was moved from, on a
    /// room's server.
    pub fn arrival(&self, id: ConnectionId) -> Option<&str> {
        self.routed.as_ref()?.arrival(id)
    }

    /// Whether this is a room's server on a multi-room host.
    pub fn is_routed(&self) -> bool {
        self.routed.is_some()
    }

    /// Closes a connection; its [`ServerEvent::Disconnected`] follows.
    pub fn disconnect(&mut self, id: ConnectionId) {
        if let Some(routed) = &mut self.routed {
            routed.disconnect(id);
            return;
        }
        self.renet.disconnect(id);
    }

    /// Where a UDP connection comes from; `None` for a loopback one (a
    /// relayed player's is its number at the relay, in `fd61:7872::/32`).
    pub fn address_of(&self, id: ConnectionId) -> Option<SocketAddr> {
        if let Some(routed) = &self.routed {
            return routed.info(id)?.address;
        }
        if let Some(address) = self
            .websocket
            .as_ref()
            .and_then(|listen| listen.address_of(id))
        {
            return Some(address);
        }
        self.udp.as_ref()?.client_addr(id)
    }

    /// Where a connection comes from, for the log: its address, or "the
    /// relay".
    pub fn describe(&self, id: ConnectionId) -> Option<String> {
        if let Some(routed) = &self.routed {
            return routed.info(id)?.describe.clone();
        }
        if let Some(account) = self.steam_id_of(id) {
            return Some(format!("Steam account {}", account.account_id()));
        }
        let address = self.address_of(id)?;
        Some(match relayed_player(address) {
            Some(player) => format!("the relay (player {player})"),
            None => address.to_string(),
        })
    }

    /// Closes every connection now, telling each, for a host that stops.
    pub fn shut_down(&mut self) {
        if let Some(routed) = &mut self.routed {
            routed.disconnect_all();
            return;
        }
        self.renet.disconnect_all();
        if let Some(udp) = &mut self.udp {
            udp.disconnect_all(&mut self.renet);
        }
        self.flush();
        if let Some(mut steam) = self.steam.take() {
            steam.close_all(&mut self.renet);
        }
        if let Some(mut websocket) = self.websocket.take() {
            websocket.close_all(&mut self.renet);
        }
    }
}

enum Link {
    Udp(Box<NetcodeClientTransport>, SocketAddr),
    Loopback(Rc<Pipe>),
    /// A connection to a host's Steam account (SH3).
    Steam {
        steam: Rc<Steam>,
        connection: axcenity_steam::Connection,
    },
    /// A WebSocket to a host that takes players in web pages (W6).
    WebSocket(Box<crate::websocket::Socket>),
    /// Getting a connect token from the server's token port on a thread.
    Fetching {
        answer: Receiver<Result<Fetched, FetchError>>,
        server: SocketAddr,
        /// What to do if no token port answers.
        fallback: Fallback,
    },
}

/// What a join does when nothing answers on the server's token port.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fallback {
    /// Connect unsecured, as to a LAN game.
    Unsecured,
    /// Fail: the server was secured before (or the join pins it).
    WasSecured,
    /// Fail: the join has a password and the server is on the internet, so
    /// an unsecured `Hello` would carry it in plain text (EA07-6).
    KeepsPassword,
}

/// The joining end, over UDP or the loopback.
pub struct Client {
    renet: RenetClient,
    link: Link,
    /// Encrypted with a connect token (or still getting one).
    secured: bool,
    /// How it reached the server, once it has a token.
    route: Option<Route>,
    /// Why the connection ended, once it has.
    ended: Option<String>,
}

impl Client {
    /// Starts connecting, unsecured, to the server at `address`
    /// (`"host:port"`): LAN play. An error for an address that can't be
    /// looked up, or no socket.
    pub fn connect(address: &str) -> io::Result<Client> {
        let server = resolve(address)?;
        Ok(Client {
            renet: RenetClient::new(connection_config()),
            link: unsecured(server)?,
            secured: false,
            route: None,
            ended: None,
        })
    }

    /// Starts joining the server at `address`: a connect token from its
    /// token port first (on a thread; `request` with the address filled
    /// in), checked by `trust`, then an encrypted connection. When nothing
    /// answers on the token port and `trust` doesn't expect the server to
    /// be secured, it connects unsecured, as to a LAN game, unless that
    /// would send a password in plain text to a server on the internet
    /// (`may_join_unsecured`).
    pub fn join(
        address: &str,
        request: impl FnOnce(SocketAddr) -> TokenRequest,
        trust: Trust,
    ) -> io::Result<Client> {
        let server = resolve(address)?;
        let request = request(server);
        let expects_secured = match &trust {
            Trust::Pinned(_) => true,
            Trust::Remember(path) => crate::secure::is_known(path, server),
            Trust::Any => false,
        };
        let fallback = if expects_secured {
            Fallback::WasSecured
        } else if may_join_unsecured(server.ip(), request.password.as_deref()) {
            Fallback::Unsecured
        } else {
            Fallback::KeepsPassword
        };
        let (send, answer) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("token fetch".to_owned())
            .spawn(move || {
                let fetched = fetch_token(server, &request, &trust).map(|token| Fetched {
                    token,
                    socket: None,
                    route: Route::Direct,
                });
                let _ = send.send(fetched);
            })?;
        Ok(Client {
            renet: RenetClient::new(connection_config()),
            link: Link::Fetching {
                answer,
                server,
                fallback,
            },
            secured: true,
            route: None,
            ended: None,
        })
    }

    /// Starts joining the game with `code` on the relay at `relay`
    /// (`"host:port"`, MP5): a direct path if one opens when `punch`,
    /// otherwise through the relay; a connect token through the relay
    /// either way.
    pub fn join_code(
        relay: &str,
        code: &str,
        request: impl FnOnce(SocketAddr) -> TokenRequest + Send + 'static,
        trust: Trust,
        punch: bool,
    ) -> io::Result<Client> {
        let relay = resolve(relay)?;
        let code = code.to_owned();
        let (send, answer) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("join by code".to_owned())
            .spawn(move || {
                let _ = send.send(fetch_by_code(relay, &code, request, &trust, punch));
            })?;
        Ok(Client {
            renet: RenetClient::new(connection_config()),
            link: Link::Fetching {
                answer,
                server: relay,
                fallback: Fallback::WasSecured,
            },
            secured: true,
            route: None,
            ended: None,
        })
    }

    /// Starts joining the game hosted by the Steam account `host` (SH3):
    /// Steam finds the way, directly or through its relay network, and
    /// encrypts the connection.
    pub fn join_steam(steam: Rc<Steam>, host: SteamId) -> io::Result<Client> {
        let connection = steam.connect(host).map_err(io::Error::other)?;
        let mut renet = RenetClient::new(connection_config());
        renet.set_connecting();
        Ok(Client {
            renet,
            link: Link::Steam { steam, connection },
            secured: true,
            route: Some(Route::Steam),
            ended: None,
        })
    }

    /// Starts joining the host at the WebSocket address `url` (`ws://…`,
    /// or `wss://…` through a web server; browser plan W6): how a web page
    /// joins, as browsers can't send UDP. Unsecured by the engine.
    pub fn connect_websocket(url: &str) -> io::Result<Client> {
        let socket = crate::websocket::Socket::connect(url)?;
        let mut renet = RenetClient::new(connection_config());
        renet.set_connecting();
        Ok(Client {
            renet,
            link: Link::WebSocket(Box::new(socket)),
            secured: false,
            route: None,
            ended: None,
        })
    }

    /// How it reached the server: `None` on the loopback, while getting a
    /// token, and unsecured.
    pub fn route(&self) -> Option<Route> {
        self.route
    }

    /// Whether the connection is encrypted with a token (or still getting
    /// one); `false` unsecured and on the loopback.
    pub fn is_secured(&self) -> bool {
        self.secured
    }

    /// While getting a token: takes the answer once it's in.
    fn fetched(&mut self) {
        let Link::Fetching {
            answer,
            server,
            fallback,
        } = &self.link
        else {
            return;
        };
        let (server, fallback) = (*server, *fallback);
        let got = match answer.try_recv() {
            Ok(got) => got,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(FetchError::Refused(
                "Getting a connect token failed.".to_owned(),
            )),
        };
        let link = match got {
            Ok(fetched) => {
                self.route = Some(fetched.route);
                secured(fetched.token, fetched.socket)
            }
            Err(FetchError::NoTokenPort(_)) if fallback == Fallback::Unsecured => {
                self.secured = false;
                unsecured(server)
            }
            Err(FetchError::NoTokenPort(why)) if fallback == Fallback::KeepsPassword => {
                self.ended = Some(format!(
                    "The server isn't answering on its token port ({why}), so the connection \
                     can't be secured, and your password isn't sent unsecured over the \
                     internet. Check the address and that the server's port is open for TCP \
                     as well as UDP."
                ));
                return;
            }
            Err(FetchError::NoTokenPort(why)) => {
                self.ended = Some(format!(
                    "The server isn't answering on its token port ({why}). It was secured \
                     before: if it's on your LAN now, join it from a LAN search."
                ));
                return;
            }
            Err(FetchError::Refused(reason)) => {
                self.ended = Some(reason);
                return;
            }
        };
        match link {
            Ok(link) => self.link = link,
            Err(err) => self.ended = Some(format!("The connection failed: {err}.")),
        }
    }

    /// Receives: advances the connection by `elapsed` and takes in every
    /// packet that arrived.
    pub fn update(&mut self, elapsed: Duration) {
        self.fetched();
        if self.ended.is_some() && matches!(self.link, Link::Fetching { .. }) {
            return;
        }
        self.renet.update(elapsed);
        match &mut self.link {
            Link::Fetching { .. } => {}
            Link::Udp(transport, server) => {
                if let Err(err) = transport.update(elapsed, &mut self.renet)
                    && self.ended.is_none()
                {
                    let reason = match transport.disconnect_reason() {
                        Some(reason) => netcode_reason(reason, *server),
                        None => match self.renet.disconnect_reason() {
                            Some(reason) => renet_reason(&reason),
                            None => format!("The connection failed: {err}."),
                        },
                    };
                    self.ended = Some(reason);
                }
            }
            Link::Steam { steam, connection } => {
                for change in steam.take_connection_changes() {
                    if change.connection != *connection {
                        continue;
                    }
                    match change.state {
                        ConnectionState::Connecting => {}
                        ConnectionState::Connected => self.renet.set_connected(),
                        ConnectionState::Closed(why) => {
                            if self.ended.is_none() {
                                self.renet.disconnect_due_to_transport();
                                self.ended = Some(why);
                            }
                        }
                    }
                }
                for packet in steam.receive(*connection) {
                    self.renet.process_packet(&packet);
                }
            }
            Link::WebSocket(socket) => {
                match socket.state() {
                    crate::websocket::State::Connecting => {}
                    crate::websocket::State::Open => {
                        if !self.renet.is_connected() && self.ended.is_none() {
                            self.renet.set_connected();
                        }
                    }
                    crate::websocket::State::Closed(why) => {
                        if self.ended.is_none() {
                            self.renet.disconnect_due_to_transport();
                            self.ended = Some(why);
                        }
                    }
                }
                for packet in socket.receive() {
                    self.renet.process_packet(&packet);
                }
            }
            Link::Loopback(pipe) => {
                if pipe.closed.get() == Some(Closed::ByServer) && self.ended.is_none() {
                    self.renet.disconnect_due_to_transport();
                    self.ended = Some("The server closed the connection.".to_owned());
                }
                for packet in pipe.to_client.arrive(elapsed) {
                    self.renet.process_packet(&packet);
                }
            }
        }
    }

    /// Sends everything queued.
    pub fn flush(&mut self) {
        if self.ended.is_some() {
            return;
        }
        match &mut self.link {
            Link::Fetching { .. } => {}
            Link::Udp(transport, _) => {
                // A failure here shows in the next update.
                let _ = transport.send_packets(&mut self.renet);
            }
            Link::Loopback(pipe) => {
                let packets = self.renet.get_packets_to_send();
                pipe.to_server.send(pipe, packets);
            }
            Link::Steam { steam, connection } => {
                if self.renet.is_connected() {
                    for packet in self.renet.get_packets_to_send() {
                        steam.send(*connection, &packet);
                    }
                }
            }
            Link::WebSocket(socket) => {
                if self.renet.is_connected() {
                    socket.send(self.renet.get_packets_to_send());
                }
            }
        }
    }

    pub fn is_connected(&self) -> bool {
        self.ended.is_none() && self.renet.is_connected()
    }

    /// How the connection is doing.
    pub fn stats(&self) -> LinkStats {
        self.renet.network_info().into()
    }

    /// Why the connection ended; `None` while connecting or connected.
    pub fn ended(&self) -> Option<&str> {
        self.ended.as_deref()
    }

    pub fn send(&mut self, channel: Channel, message: Vec<u8>) {
        if self.is_connected() {
            self.renet.send_message(channel, message);
        }
    }

    pub fn receive(&mut self, channel: Channel) -> Option<Vec<u8>> {
        self.renet
            .receive_message(channel)
            .map(|bytes| bytes.to_vec())
    }

    /// Leaves, telling the server at once.
    pub fn disconnect(&mut self) {
        if self.ended.is_some() {
            return;
        }
        self.flush();
        match &mut self.link {
            Link::Fetching { .. } => {}
            Link::Udp(transport, _) => transport.disconnect(),
            Link::Loopback(pipe) => pipe.closed.set(Some(Closed::ByClient)),
            Link::Steam { steam, connection } => steam.close(*connection, "They left the game."),
            Link::WebSocket(socket) => socket.close(),
        }
        self.renet.disconnect();
        self.ended = Some("You left the game.".to_owned());
    }
}

/// An unsecured UDP link to `server`.
fn unsecured(server: SocketAddr) -> io::Result<Link> {
    let authentication = ClientAuthentication::Unsecure {
        protocol_id: NETCODE_PROTOCOL_ID,
        client_id: fresh_client_id(),
        server_addr: server,
        user_data: None,
    };
    udp_link(server, authentication)
}

/// A UDP link encrypted with `token`, to the first address it lists, from
/// `socket` (the one a hole was punched or a relay bound from) or a new one.
fn secured(token: renet_netcode::ConnectToken, socket: Option<UdpSocket>) -> io::Result<Link> {
    let server =
        token.server_addresses[0].ok_or_else(|| io::Error::other("a token with no server"))?;
    let authentication = ClientAuthentication::Secure {
        connect_token: token,
    };
    match socket {
        Some(socket) => udp_link_on(server, authentication, socket),
        None => udp_link(server, authentication),
    }
}

fn udp_link(server: SocketAddr, authentication: ClientAuthentication) -> io::Result<Link> {
    let local: SocketAddr = match server {
        SocketAddr::V4(_) => (Ipv4Addr::UNSPECIFIED, 0).into(),
        SocketAddr::V6(_) => (Ipv6Addr::UNSPECIFIED, 0).into(),
    };
    udp_link_on(server, authentication, UdpSocket::bind(local)?)
}

fn udp_link_on(
    server: SocketAddr,
    authentication: ClientAuthentication,
    socket: UdpSocket,
) -> io::Result<Link> {
    let transport = NetcodeClientTransport::new(now(), authentication, socket)
        .map_err(|err| io::Error::other(err.to_string()))?;
    Ok(Link::Udp(Box::new(transport), server))
}

/// Whether a join may fall back to an unsecured connection to a server at
/// `ip` when its token port doesn't answer: always without a password, and
/// with one only on this computer or a local network, so an attacker who
/// blocks the token port can't make a player send their password in plain
/// text over the internet (REM-P0-07, EA07-6).
pub(crate) fn may_join_unsecured(ip: IpAddr, password: Option<&str>) -> bool {
    password.is_none_or(str::is_empty) || is_local_network(ip)
}

/// Where an unsecured connection from `address` comes from: the local
/// network for this computer and private addresses, else the internet. A
/// relayed player's address is private but stands for someone anywhere.
pub(crate) fn unsecured_link(address: Option<SocketAddr>) -> axcenity_shield::Link {
    match address {
        Some(address) if relayed_player(address).is_none() && is_local_network(address.ip()) => {
            axcenity_shield::Link::LocalNetwork
        }
        _ => axcenity_shield::Link::Internet,
    }
}

/// This computer, a private network (10/8, 172.16/12, 192.168/16, IPv6
/// fc00::/7), a link-local address, or a carrier-grade NAT or Tailscale
/// address (100.64/10).
pub(crate) fn is_local_network(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_local_network(IpAddr::V4(v4)),
            None => {
                let first = v6.segments()[0];
                v6.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
            }
        },
    }
}

/// `"host:port"` as an address, IPv4 first (servers listen on IPv4).
pub(crate) fn resolve(address: &str) -> io::Result<SocketAddr> {
    let found: Vec<SocketAddr> = address
        .to_socket_addrs()
        .map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("\"{address}\" isn't an address and port, such as \"192.168.1.20:47800\" ({err})"),
            )
        })?
        .collect();
    found
        .iter()
        .find(|address| address.is_ipv4())
        .or(found.first())
        .copied()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("\"{address}\" has no address"),
            )
        })
}

/// A client id no other client is likely to have: netcode tells clients
/// apart by it.
fn fresh_client_id() -> u64 {
    let nanos = now().as_nanos() as u64;
    let mixed = nanos ^ (u64::from(axcenity_platform::process_id()) << 32);
    // SplitMix64's finish, so close times give far-apart ids.
    let mut z = mixed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) % (FIRST_LOOPBACK / 2)
}

fn netcode_reason(reason: NetcodeDisconnectReason, server: SocketAddr) -> String {
    match reason {
        NetcodeDisconnectReason::ConnectTokenExpired
        | NetcodeDisconnectReason::ConnectionRequestTimedOut
        | NetcodeDisconnectReason::ConnectionResponseTimedOut => {
            format!("No game answered at {server}.")
        }
        NetcodeDisconnectReason::ConnectionTimedOut => {
            "The connection timed out: nothing came from the server for 15 seconds.".to_owned()
        }
        NetcodeDisconnectReason::ConnectionDenied => "The server is full.".to_owned(),
        NetcodeDisconnectReason::DisconnectedByClient => "You left the game.".to_owned(),
        NetcodeDisconnectReason::DisconnectedByServer => {
            "The server closed the connection.".to_owned()
        }
    }
}

fn renet_reason(reason: &DisconnectReason) -> String {
    match reason {
        DisconnectReason::DisconnectedByClient => "They left the game.".to_owned(),
        DisconnectReason::DisconnectedByServer => "The server closed the connection.".to_owned(),
        DisconnectReason::Transport => "The connection was lost.".to_owned(),
        other => format!("The connection failed: {other}."),
    }
}

/// How many free numbers port 0 tries before giving up.
const ANY_PORT_TRIES: usize = 8;

/// Binds the game's UDP socket and its token port's TCP listener to one
/// number: players look for the token port at the game's port. For port 0
/// (any free one), UDP picks the number and another program may already hold
/// it for TCP, so a few more numbers are tried (QA-026).
pub(crate) fn bind_game_and_token_ports(
    port: u16,
    secured: &Secured,
    rules: TokenRules,
) -> io::Result<(UdpSocket, TokenPort)> {
    let mut tries = if port == 0 { ANY_PORT_TRIES } else { 1 };
    loop {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        let picked = socket.local_addr()?.port();
        tries -= 1;
        match TokenPort::start(picked, secured, rules.clone()) {
            Ok(tokens) => return Ok((socket, tokens)),
            Err(err) if tries > 0 && err.kind() == io::ErrorKind::AddrInUse => continue,
            Err(err) => return Err(err),
        }
    }
}
