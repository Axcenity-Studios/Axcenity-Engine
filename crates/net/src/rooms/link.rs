//! What passes between the [`Router`](super::Router) and a room's own
//! `transport::Server` ([`Server::routed`](crate::Server::routed)): the
//! connections the router sends the room and their messages, in plain
//! text. Netcode (decryption, replay protection) and renet (sequence
//! numbers, acknowledgements, resends) stay with the router's one real
//! server, once per connection, so a room never sees a packet and moving
//! a player between rooms never restarts either.

use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, Sender};

use crate::secure::Claim;
use crate::transport::{Channel, ConnectionId, LinkStats};

use super::manager::RoomId;

/// What a room is told about a connection the router sends it.
#[derive(Clone, Debug)]
pub struct ConnectionInfo {
    pub(crate) address: Option<SocketAddr>,
    pub(crate) link: axcenity_shield::Link,
    /// Who its connect token was for: kept by the router for the whole
    /// connection, so every room it moves to sees the same proof.
    pub(crate) claim: Option<Claim>,
    pub(crate) loopback: bool,
    pub(crate) describe: Option<String>,
    /// What the room it came from gave it to carry (JSON text), when that
    /// room's server moved it here with data (`TravelService:MoveToRoom`).
    pub(crate) arrival: Option<String>,
}

/// From the router to a room.
#[derive(Debug)]
pub enum ToRoom {
    /// A connection is the room's now; its `Hello` follows.
    Connected {
        id: ConnectionId,
        info: Box<ConnectionInfo>,
    },
    /// A message from it.
    Message {
        id: ConnectionId,
        channel: Channel,
        bytes: Vec<u8>,
    },
    /// It's no longer the room's: it left the server or moved room.
    Disconnected { id: ConnectionId, reason: String },
    /// How the room's connections are doing.
    Stats(Vec<(ConnectionId, LinkStats)>),
    /// A move the room asked for ([`FromRoom::Move`]) can't be made, and
    /// why; the connection stays in the room.
    MoveRefused { id: ConnectionId, reason: String },
}

/// From a room to the router.
#[derive(Debug)]
pub enum FromRoom {
    /// Messages for the room's connections, in order.
    Send {
        room: RoomId,
        messages: Vec<(ConnectionId, Channel, Vec<u8>)>,
    },
    /// The room closes this connection (a refusal, a kick, shutting down).
    Disconnect { room: RoomId, id: ConnectionId },
    /// The room's server is gone.
    Gone { room: RoomId },
    /// The room's server moves this connection to the room `to` asks for,
    /// carrying `arrival` (JSON text) for that room's scripts.
    Move {
        room: RoomId,
        id: ConnectionId,
        to: super::manager::RoomRequest,
        arrival: Option<String>,
    },
}

/// A room's end of its link to the router, for
/// [`Server::routed`](crate::Server::routed). `Send`, so the room's thread
/// can take it.
pub struct RoomPort {
    pub(crate) room: RoomId,
    pub(crate) inbox: Receiver<ToRoom>,
    pub(crate) outbox: Sender<FromRoom>,
    /// The router's UDP port and certificate fingerprint, for the room's
    /// log and join links.
    pub(crate) port: Option<u16>,
    pub(crate) fingerprint: Option<String>,
}

impl RoomPort {
    pub fn room(&self) -> &RoomId {
        &self.room
    }
}

/// A connection a room has, as its routed server keeps it.
struct RoutedConnection {
    info: ConnectionInfo,
    /// Messages that came, by channel (reliable, unreliable).
    reliable: std::collections::VecDeque<Vec<u8>>,
    unreliable: std::collections::VecDeque<Vec<u8>>,
    stats: Option<LinkStats>,
}

/// The inside of a routed `transport::Server`: connections and their
/// messages come from the router, and what the room sends goes back to it
/// in one batch a flush.
pub(crate) struct Routed {
    port: RoomPort,
    connections: std::collections::BTreeMap<ConnectionId, RoutedConnection>,
    /// What came while waiting ([`Self::wait`]), taken in by the next update.
    waiting: std::collections::VecDeque<ToRoom>,
    outgoing: Vec<(ConnectionId, Channel, Vec<u8>)>,
    /// Connections the room closed, for their events at the next update.
    closed: Vec<ConnectionId>,
    /// The router went away (the server stops).
    router_gone: bool,
    /// Moves the room asked for that the router refused, and why.
    refused_moves: Vec<(ConnectionId, String)>,
}

impl Routed {
    pub(crate) fn new(port: RoomPort) -> Routed {
        Routed {
            port,
            connections: std::collections::BTreeMap::new(),
            waiting: std::collections::VecDeque::new(),
            outgoing: Vec::new(),
            closed: Vec::new(),
            router_gone: false,
            refused_moves: Vec::new(),
        }
    }

    pub(crate) fn port(&self) -> Option<u16> {
        self.port.port
    }

    pub(crate) fn fingerprint(&self) -> Option<&str> {
        self.port.fingerprint.as_deref()
    }

    /// Whether the router is gone: the room should stop.
    pub(crate) fn is_router_gone(&self) -> bool {
        self.router_gone
    }

    /// Takes in what the router sent: messages are queued by connection,
    /// and who came and went is returned.
    pub(crate) fn update(&mut self) -> Vec<crate::transport::ServerEvent> {
        use crate::transport::ServerEvent;
        let mut events: Vec<ServerEvent> = self
            .closed
            .drain(..)
            .map(|id| ServerEvent::Disconnected {
                id,
                reason: "The server closed the connection.".to_owned(),
            })
            .collect();
        let mut arrived: Vec<ToRoom> = self.waiting.drain(..).collect();
        loop {
            match self.port.inbox.try_recv() {
                Ok(message) => arrived.push(message),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.router_gone = true;
                    break;
                }
            }
        }
        for message in arrived {
            match message {
                ToRoom::Connected { id, info } => {
                    self.connections.insert(
                        id,
                        RoutedConnection {
                            info: *info,
                            reliable: Default::default(),
                            unreliable: Default::default(),
                            stats: None,
                        },
                    );
                    events.push(ServerEvent::Connected(id));
                }
                ToRoom::Message { id, channel, bytes } => {
                    if let Some(connection) = self.connections.get_mut(&id) {
                        match channel {
                            Channel::ReliableOrdered => connection.reliable.push_back(bytes),
                            Channel::Unreliable => connection.unreliable.push_back(bytes),
                        }
                    }
                }
                ToRoom::Disconnected { id, reason } => {
                    if self.connections.remove(&id).is_some() {
                        events.push(ServerEvent::Disconnected { id, reason });
                    }
                }
                ToRoom::MoveRefused { id, reason } => {
                    if self.connections.contains_key(&id) {
                        self.refused_moves.push((id, reason));
                    }
                }
                ToRoom::Stats(stats) => {
                    for (id, stats) in stats {
                        if let Some(connection) = self.connections.get_mut(&id) {
                            connection.stats = Some(stats);
                        }
                    }
                }
            }
        }
        events
    }

    /// Waits up to `timeout` for something from the router; true when it
    /// came.
    pub(crate) fn wait(&mut self, timeout: std::time::Duration) -> bool {
        match self.port.inbox.recv_timeout(timeout) {
            Ok(message) => {
                self.waiting.push_back(message);
                true
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => false,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                self.router_gone = true;
                false
            }
        }
    }

    pub(crate) fn receive(&mut self, id: ConnectionId, channel: Channel) -> Option<Vec<u8>> {
        let connection = self.connections.get_mut(&id)?;
        match channel {
            Channel::ReliableOrdered => connection.reliable.pop_front(),
            Channel::Unreliable => connection.unreliable.pop_front(),
        }
    }

    pub(crate) fn send(&mut self, id: ConnectionId, channel: Channel, bytes: Vec<u8>) {
        if self.connections.contains_key(&id) {
            self.outgoing.push((id, channel, bytes));
        }
    }

    /// Hands what was sent to the router.
    pub(crate) fn flush(&mut self) {
        if self.outgoing.is_empty() {
            return;
        }
        let messages = std::mem::take(&mut self.outgoing);
        let _ = self.port.outbox.send(FromRoom::Send {
            room: self.port.room.clone(),
            messages,
        });
    }

    /// Closes connection `id`: what was sent to it goes first.
    pub(crate) fn disconnect(&mut self, id: ConnectionId) {
        if self.connections.remove(&id).is_some() {
            self.flush();
            let _ = self.port.outbox.send(FromRoom::Disconnect {
                room: self.port.room.clone(),
                id,
            });
            self.closed.push(id);
        }
    }

    /// Asks the router to move connection `id` to the room `to` asks for,
    /// with `arrival` for that room; what was sent to it goes first. Its
    /// `Disconnected` follows when it goes, or a refusal
    /// ([`Self::take_refused_moves`]) when it can't.
    pub(crate) fn move_to(
        &mut self,
        id: ConnectionId,
        to: super::manager::RoomRequest,
        arrival: Option<String>,
    ) -> bool {
        if !self.connections.contains_key(&id) {
            return false;
        }
        self.flush();
        let _ = self.port.outbox.send(FromRoom::Move {
            room: self.port.room.clone(),
            id,
            to,
            arrival,
        });
        true
    }

    /// Moves the router refused since the last take, and why.
    pub(crate) fn take_refused_moves(&mut self) -> Vec<(ConnectionId, String)> {
        std::mem::take(&mut self.refused_moves)
    }

    /// What connection `id` carried from the room it was moved from.
    pub(crate) fn arrival(&self, id: ConnectionId) -> Option<&str> {
        self.connections.get(&id)?.info.arrival.as_deref()
    }

    pub(crate) fn disconnect_all(&mut self) {
        let ids: Vec<ConnectionId> = self.connections.keys().copied().collect();
        for id in ids {
            self.disconnect(id);
        }
    }

    pub(crate) fn connection_count(&self) -> usize {
        self.connections.len()
    }

    pub(crate) fn info(&self, id: ConnectionId) -> Option<&ConnectionInfo> {
        self.connections.get(&id).map(|connection| &connection.info)
    }

    /// Who connection `id`'s token was for: the router keeps it for the
    /// whole connection, so a room it moves to sees it too.
    pub(crate) fn claim(&self, id: ConnectionId) -> Option<Claim> {
        self.connections.get(&id)?.info.claim.clone()
    }

    pub(crate) fn stats(&self, id: ConnectionId) -> Option<LinkStats> {
        let connection = self.connections.get(&id)?;
        Some(connection.stats.unwrap_or_default())
    }
}

impl Drop for Routed {
    fn drop(&mut self) {
        self.flush();
        let _ = self.port.outbox.send(FromRoom::Gone {
            room: self.port.room.clone(),
        });
    }
}
