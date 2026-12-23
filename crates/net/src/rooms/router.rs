//! The multi-room host's one real server and who is in which room (see the
//! module's notes in `rooms/mod.rs`).

use std::collections::{BTreeMap, HashMap};
use std::io;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use web_time::Instant;

use crate::handshake::{GameInfo, Message};
use crate::secure::{Secured, ServerCert, TokenRules};
use crate::session::HANDSHAKE_TIMEOUT;
use crate::transport::{Channel, ConnectionId, Server, ServerEvent};

use super::link::{ConnectionInfo, FromRoom, RoomPort, ToRoom};
use super::manager::{
    PlaceError, Placement, RoomId, RoomInfo, RoomManager, RoomRequest, RoomRules,
};

/// A refused connection stays open this long, so the reason arrives
/// before it closes (as `session::REFUSAL_GRACE`).
const REFUSAL_GRACE: Duration = Duration::from_secs(1);
/// How often rooms hear how their connections are doing.
const STATS_EVERY: Duration = Duration::from_millis(500);
/// Connections beyond the rooms' seats, for players still joining or
/// being refused (as `game::SPARE_CONNECTIONS`, a few per room).
const SPARE_PER_ROOM: usize = 2;

/// What the router is started with.
pub struct RouterSettings {
    pub game: GameInfo,
    /// The UDP port (and the token port's, TCP, the same number); `None`
    /// for one only loopback clients reach (tests).
    pub port: Option<u16>,
    pub password: Option<String>,
    /// The server certificate: secured (connect tokens, encryption) when
    /// given, as `Network::host`.
    pub certificate: Option<ServerCert>,
    /// Cool-offs and bans every room shares with the token port.
    pub turn_away: crate::TurnAway,
    pub rules: RoomRules,
}

/// Why a device's own request to change room is refused when the game
/// moves players itself (`RoomRules::players_change_rooms` off).
pub const PLAYERS_DONT_CHANGE_ROOMS: &str = "This game moves players between rooms itself.";

/// A room the router opened, for the host to start on a thread of its
/// own (`Server::routed` over `port`).
pub struct NewRoom {
    pub info: RoomInfo,
    pub port: RoomPort,
}

/// Something the router did, for the host's log.
#[derive(Clone, Debug, PartialEq)]
pub enum RouterEvent {
    /// A connection went to a room (after its `Hello`).
    Placed { id: ConnectionId, room: RoomId },
    /// A player moved room.
    Moved {
        id: ConnectionId,
        from: RoomId,
        to: RoomId,
    },
    /// A move asked for couldn't be made. `room` is where the player stays
    /// and `who` the connection as the log names it (its address or
    /// account), so the host's log says whose move it was.
    MoveRefused {
        id: ConnectionId,
        room: Option<RoomId>,
        who: Option<String>,
        reason: String,
    },
    /// A connection was turned away before any room had it.
    Refused { id: ConnectionId, reason: String },
    /// A room closes: empty past the idle timeout, finished, or closed by
    /// hand. Its thread stops once its server sees it.
    Closing(RoomId),
    /// A room's server is gone.
    Closed(RoomId),
}

/// Where a connection is.
#[derive(Clone, Debug, PartialEq)]
enum State {
    /// Connected, waiting for its `Hello`; `reserved` is the room a move
    /// already took a seat in.
    Greeting {
        reserved: Option<RoomId>,
    },
    InRoom(RoomId),
    /// Refused before a room had it, or closed by its room: closed at
    /// `until`, so the last messages arrive first.
    Refusing {
        until: Duration,
    },
    /// Its room closed it; the server's `Disconnected` follows.
    Closing,
}

struct Seat {
    state: State,
    /// When it connected or last moved, for the handshake's timeout.
    since: Duration,
    info: ConnectionInfo,
}

/// The multi-room host's one real server, its seats and its rooms' links.
pub struct Router {
    server: Server,
    manager: RoomManager,
    rooms: HashMap<RoomId, Sender<ToRoom>>,
    outbox: Sender<FromRoom>,
    from_rooms: Receiver<FromRoom>,
    seats: BTreeMap<ConnectionId, Seat>,
    new_rooms: Vec<NewRoom>,
    events: Vec<RouterEvent>,
    clock: Duration,
    stats_at: Duration,
}

impl Router {
    /// Listens on `settings.port` (UDP, and TCP for connect tokens when
    /// secured) and opens the rooms the mode starts with
    /// ([`Self::take_new_rooms`]).
    pub fn new(settings: RouterSettings) -> io::Result<Router> {
        let manager = RoomManager::new(settings.rules.clone());
        Router::with_manager(settings, manager)
    }

    /// With `manager`, for tests that name rooms themselves.
    pub fn with_manager(settings: RouterSettings, manager: RoomManager) -> io::Result<Router> {
        let rules = manager.rules();
        let connections = rules.max_rooms * (rules.players_per_room + SPARE_PER_ROOM);
        let server = match (settings.port, settings.certificate) {
            (None, _) => Server::in_memory(),
            (Some(port), Some(certificate)) => Server::listen_secure(
                port,
                connections,
                Secured::new(certificate),
                TokenRules {
                    game: settings.game.clone(),
                    password: settings.password.clone(),
                    turn_away: settings.turn_away.clone(),
                },
            )?,
            (Some(port), None) => Server::listen(port, connections)?,
        };
        let (outbox, from_rooms) = mpsc::channel();
        let mut router = Router {
            server,
            manager,
            rooms: HashMap::new(),
            outbox,
            from_rooms,
            seats: BTreeMap::new(),
            new_rooms: Vec::new(),
            events: Vec::new(),
            clock: Duration::ZERO,
            stats_at: Duration::ZERO,
        };
        for room in router.manager.start(Instant::now()) {
            router.open(&room);
        }
        Ok(router)
    }

    /// The real server, for loopback clients in tests and the port.
    pub fn server_mut(&mut self) -> &mut Server {
        &mut self.server
    }

    pub fn port(&self) -> Option<u16> {
        self.server.port()
    }

    pub fn fingerprint(&self) -> Option<&str> {
        self.server.fingerprint()
    }

    pub fn manager(&self) -> &RoomManager {
        &self.manager
    }

    /// Rooms opened since the last call, for the host to start.
    pub fn take_new_rooms(&mut self) -> Vec<NewRoom> {
        std::mem::take(&mut self.new_rooms)
    }

    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<RouterEvent> {
        std::mem::take(&mut self.events)
    }

    /// What the token port did since the last call, for the log.
    pub fn take_token_log(&self) -> Vec<String> {
        self.server.take_token_log()
    }

    /// The room connection `id` is in.
    pub fn room_of(&self, id: ConnectionId) -> Option<&RoomId> {
        match &self.seats.get(&id)?.state {
            State::InRoom(room) => Some(room),
            _ => None,
        }
    }

    /// Connections in each room.
    pub fn connections_in(&self, room: &str) -> Vec<ConnectionId> {
        self.seats
            .iter()
            .filter(|(_, seat)| matches!(&seat.state, State::InRoom(r) if r == room))
            .map(|(id, _)| *id)
            .collect()
    }

    /// Opens a room by hand (`rooms create`); `template` is the game's
    /// override for it.
    pub fn create_room(&mut self, template: Option<String>) -> Result<RoomId, PlaceError> {
        let room = self.manager.create(template, Instant::now())?;
        self.open(&room);
        Ok(room)
    }

    /// Closes `room` now (`rooms close`): its server tells its players and
    /// closes their connections. False when it isn't open.
    pub fn close_room(&mut self, room: &str) -> bool {
        if !self.manager.remove(room) {
            return false;
        }
        self.rooms.remove(room);
        self.events.push(RouterEvent::Closing(room.to_owned()));
        true
    }

    /// Takes no one new into `room`, which closes once empty (its match is
    /// over). False when it isn't open.
    pub fn finish_room(&mut self, room: &str) -> bool {
        self.manager.finish(room)
    }

    /// Closes every room, for a host that stops: keep calling
    /// [`Self::update`] until [`Self::is_empty`] so their goodbyes go out.
    pub fn close_all(&mut self) {
        let rooms: Vec<RoomId> = self.rooms.keys().cloned().collect();
        for room in rooms {
            self.close_room(&room);
        }
    }

    /// Whether every room's server is gone.
    pub fn is_empty(&self) -> bool {
        self.rooms.is_empty() && self.manager.rooms().is_empty()
    }

    /// Closes every connection, telling each: the last step of stopping.
    pub fn shut_down(&mut self) {
        self.server.shut_down();
    }

    /// Waits up to `timeout` for a packet on the socket (between updates).
    pub fn wait_for_packet(&mut self, timeout: Duration) -> io::Result<bool> {
        self.server.wait_for_packet(timeout)
    }

    /// Receives on the socket, sends rooms what's theirs, takes in what
    /// they sent, closes idle rooms, and sends.
    pub fn update(&mut self, elapsed: Duration) {
        self.clock += elapsed;
        let now = Instant::now();
        for event in self.server.update(elapsed) {
            match event {
                ServerEvent::Connected(id) => {
                    let info = self.info_of(id);
                    self.seats.insert(
                        id,
                        Seat {
                            state: State::Greeting { reserved: None },
                            since: self.clock,
                            info,
                        },
                    );
                }
                ServerEvent::Disconnected { id, reason } => {
                    if let Some(seat) = self.seats.remove(&id) {
                        match seat.state {
                            State::InRoom(room) => {
                                self.to_room(&room, ToRoom::Disconnected { id, reason });
                                self.manager.leave(&room, now);
                            }
                            State::Greeting {
                                reserved: Some(room),
                            } => self.manager.leave(&room, now),
                            _ => {}
                        }
                    }
                }
            }
        }
        let ids: Vec<ConnectionId> = self.seats.keys().copied().collect();
        for id in ids {
            while let Some(bytes) = self.server.receive(id, Channel::ReliableOrdered) {
                self.take_from_player(id, bytes, now);
            }
            while let Some(bytes) = self.server.receive(id, Channel::Unreliable) {
                if let Some(room) = self.room_of(id).cloned() {
                    self.to_room(
                        &room,
                        ToRoom::Message {
                            id,
                            channel: Channel::Unreliable,
                            bytes,
                        },
                    );
                }
            }
        }
        self.take_from_rooms(now);
        self.time_out();
        for room in self.manager.closing(now) {
            self.rooms.remove(&room);
            self.events.push(RouterEvent::Closing(room));
        }
        if self.clock >= self.stats_at {
            self.stats_at = self.clock + STATS_EVERY;
            self.send_stats();
        }
        self.server.flush();
    }

    fn info_of(&self, id: ConnectionId) -> ConnectionInfo {
        ConnectionInfo {
            address: self.server.address_of(id),
            link: self.server.link_of(id),
            claim: self.server.take_claim(id),
            loopback: self.server.is_loopback(id),
            describe: self.server.describe(id),
            arrival: None,
        }
    }

    fn open(&mut self, room: &RoomId) {
        let Some(info) = self.manager.room(room).cloned() else {
            return;
        };
        let (sender, inbox) = mpsc::channel();
        self.rooms.insert(room.clone(), sender);
        self.new_rooms.push(NewRoom {
            info,
            port: RoomPort {
                room: room.clone(),
                inbox,
                outbox: self.outbox.clone(),
                port: self.server.port(),
                fingerprint: self.server.fingerprint().map(str::to_owned),
            },
        });
    }

    fn to_room(&self, room: &str, message: ToRoom) {
        if let Some(sender) = self.rooms.get(room) {
            let _ = sender.send(message);
        }
    }

    fn send_message(&mut self, id: ConnectionId, message: &Message) {
        self.server
            .send(id, Channel::ReliableOrdered, message.to_bytes());
    }

    /// A reliable message from connection `id`.
    fn take_from_player(&mut self, id: ConnectionId, bytes: Vec<u8>, now: Instant) {
        let Some(state) = self.seats.get(&id).map(|seat| seat.state.clone()) else {
            return;
        };
        match state {
            State::Greeting { reserved } => {
                // Until its `Hello`, nothing (a late message for the room
                // it left) goes anywhere.
                let Some(Message::Hello { room, rejoin, .. }) = Message::from_bytes(&bytes) else {
                    return;
                };
                // A seat a move reserved in a room that has since closed
                // is no seat: any room will do.
                let request = match &reserved {
                    Some(_) => RoomRequest::Any,
                    None => RoomRequest::from_text(&room),
                };
                let reserved = reserved.filter(|room| self.rooms.contains_key(room));
                let room = match reserved {
                    Some(room) => room,
                    None => match self.place(&request, rejoin, now) {
                        Ok(room) => room,
                        Err(err) => {
                            self.refuse(id, err.for_player());
                            return;
                        }
                    },
                };
                self.enter(id, &room, bytes);
            }
            State::InRoom(room) => {
                if is_transfer(&bytes) {
                    if let Some(Message::TransferRoom { to }) = Message::from_bytes(&bytes) {
                        if self.manager.rules().players_change_rooms {
                            self.transfer(id, &room, &to, None, now);
                        } else {
                            // The game's scripts move players; a device
                            // that asks by itself is modified (RP-04).
                            self.refuse_move(id, None, PLAYERS_DONT_CHANGE_ROOMS.to_owned());
                        }
                    }
                    return;
                }
                self.to_room(
                    &room,
                    ToRoom::Message {
                        id,
                        channel: Channel::ReliableOrdered,
                        bytes,
                    },
                );
            }
            State::Refusing { .. } | State::Closing => {}
        }
    }

    /// A seat for a joining player: the room asked for, or (rejoining a
    /// room that has closed) any room.
    fn place(
        &mut self,
        request: &RoomRequest,
        rejoin: u64,
        now: Instant,
    ) -> Result<RoomId, PlaceError> {
        let placed = match self.manager.place(request, None, now) {
            Err(PlaceError::NoSuchRoom(_)) if rejoin != 0 => {
                self.manager.place(&RoomRequest::Any, None, now)
            }
            placed => placed,
        }?;
        if let Placement::Opened(room) = &placed {
            self.open(room);
        }
        Ok(placed.room().clone())
    }

    /// Connection `id` joins `room`, its seat taken: the device hears which
    /// room, then the room gets the connection and its `Hello`.
    fn enter(&mut self, id: ConnectionId, room: &RoomId, hello: Vec<u8>) {
        let name = self
            .manager
            .room(room)
            .map(|info| info.name.clone())
            .unwrap_or_default();
        self.send_message(
            id,
            &Message::InRoom {
                room: room.clone(),
                name,
            },
        );
        let Some(seat) = self.seats.get_mut(&id) else {
            return;
        };
        seat.state = State::InRoom(room.clone());
        let info = Box::new(seat.info.clone());
        self.to_room(room, ToRoom::Connected { id, info });
        self.to_room(
            room,
            ToRoom::Message {
                id,
                channel: Channel::ReliableOrdered,
                bytes: hello,
            },
        );
        self.events.push(RouterEvent::Placed {
            id,
            room: room.clone(),
        });
    }

    /// Turns connection `id` away with `reason`, closing it a moment later.
    fn refuse(&mut self, id: ConnectionId, reason: String) {
        self.send_message(
            id,
            &Message::Refused {
                reason: reason.clone(),
            },
        );
        if let Some(seat) = self.seats.get_mut(&id) {
            seat.state = State::Refusing {
                until: self.clock + REFUSAL_GRACE,
            };
        }
        self.events.push(RouterEvent::Refused { id, reason });
    }

    /// A move of connection `id` can't be made: its device hears why when
    /// it asked, its room's server when that asked (`by_room`).
    fn refuse_move(&mut self, id: ConnectionId, by_room: Option<&RoomId>, reason: String) {
        match by_room {
            Some(room) => self.to_room(
                room,
                ToRoom::MoveRefused {
                    id,
                    reason: reason.clone(),
                },
            ),
            None => self.send_message(
                id,
                &Message::TransferRefused {
                    reason: reason.clone(),
                },
            ),
        }
        let room = match self.seats.get(&id).map(|seat| &seat.state) {
            Some(State::InRoom(room)) => Some(room.clone()),
            _ => by_room.cloned(),
        };
        let who = self.server.describe(id);
        self.events.push(RouterEvent::MoveRefused {
            id,
            room,
            who,
            reason,
        });
    }

    /// Moves connection `id` from `from` to the room `to` asks for, or
    /// says why not and leaves it where it is. `by_room` is the arrival
    /// data when the room's server asked (`TravelService:MoveToRoom`);
    /// `None` when the device did.
    fn transfer(
        &mut self,
        id: ConnectionId,
        from: &RoomId,
        to: &RoomRequest,
        by_room: Option<Option<String>>,
        now: Instant,
    ) {
        let asked_by = by_room.as_ref().map(|_| from);
        if matches!(to, RoomRequest::Id(room) if room == from) {
            let reason = "You're in that room already.".to_owned();
            self.refuse_move(id, asked_by, reason);
            return;
        }
        let placed = match self.manager.place(to, Some(from), now) {
            Ok(placed) => placed,
            Err(err) => {
                let reason = err.for_player();
                self.refuse_move(id, asked_by, reason);
                return;
            }
        };
        if let Placement::Opened(room) = &placed {
            self.open(room);
        }
        let room = placed.room().clone();
        self.manager.leave(from, now);
        self.to_room(
            from,
            ToRoom::Disconnected {
                id,
                reason: "moved to another room".to_owned(),
            },
        );
        let name = self
            .manager
            .room(&room)
            .map(|info| info.name.clone())
            .unwrap_or_default();
        self.send_message(
            id,
            &Message::Transferred {
                room: room.clone(),
                name,
            },
        );
        if let Some(seat) = self.seats.get_mut(&id) {
            seat.state = State::Greeting {
                reserved: Some(room.clone()),
            };
            seat.since = self.clock;
            // Only the room it goes to now reads what it carries.
            seat.info.arrival = by_room.flatten();
        }
        self.events.push(RouterEvent::Moved {
            id,
            from: from.clone(),
            to: room,
        });
    }

    /// Takes in what rooms sent: messages for their own connections only.
    fn take_from_rooms(&mut self, now: Instant) {
        while let Ok(message) = self.from_rooms.try_recv() {
            match message {
                FromRoom::Send { room, messages } => {
                    for (id, channel, bytes) in messages {
                        if self.room_of(id) == Some(&room) {
                            self.server.send(id, channel, bytes);
                        }
                    }
                }
                FromRoom::Disconnect { room, id } => {
                    if self.room_of(id) == Some(&room) {
                        // Closed a moment later, so what the room sent it
                        // last (why it was kicked) arrives first.
                        if let Some(seat) = self.seats.get_mut(&id) {
                            seat.state = State::Refusing {
                                until: self.clock + REFUSAL_GRACE,
                            };
                        }
                        self.manager.leave(&room, now);
                    }
                }
                FromRoom::Move {
                    room,
                    id,
                    to,
                    arrival,
                } => {
                    if self.room_of(id) == Some(&room) {
                        self.transfer(id, &room, &to, Some(arrival), now);
                    }
                }
                FromRoom::Gone { room } => {
                    self.rooms.remove(&room);
                    self.manager.remove(&room);
                    // Anyone it left behind has nowhere to be.
                    for id in self.connections_in(&room) {
                        if let Some(seat) = self.seats.get_mut(&id) {
                            seat.state = State::Closing;
                        }
                        self.server.disconnect(id);
                    }
                    self.events.push(RouterEvent::Closed(room));
                }
            }
        }
    }

    /// Closes connections that never said `Hello` in time, and refused
    /// ones whose reason has had time to arrive.
    fn time_out(&mut self) {
        let clock = self.clock;
        let mut closing = Vec::new();
        for (id, seat) in &mut self.seats {
            let close = match seat.state {
                State::Greeting { .. } => clock.saturating_sub(seat.since) > HANDSHAKE_TIMEOUT,
                State::Refusing { until } => clock >= until,
                _ => false,
            };
            if close {
                if let State::Greeting {
                    reserved: Some(room),
                } = &seat.state
                {
                    self.manager.leave(room, Instant::now());
                }
                seat.state = State::Closing;
                closing.push(*id);
            }
        }
        for id in closing {
            self.server.disconnect(id);
        }
    }

    fn send_stats(&self) {
        let mut by_room: HashMap<&RoomId, Vec<_>> = HashMap::new();
        for (id, seat) in &self.seats {
            if let State::InRoom(room) = &seat.state
                && let Some(stats) = self.server.stats(*id)
            {
                by_room.entry(room).or_default().push((*id, stats));
            }
        }
        for (room, stats) in by_room {
            self.to_room(room, ToRoom::Stats(stats));
        }
    }
}

/// Whether `bytes` is a `TransferRoom` message: its first bytes (postcard's
/// variant number) say so, so the router decodes nothing else it forwards.
fn is_transfer(bytes: &[u8]) -> bool {
    static TRANSFER: OnceLock<Vec<u8>> = OnceLock::new();
    let start = TRANSFER.get_or_init(|| {
        let mut bytes = Message::TransferRoom {
            to: RoomRequest::Any,
        }
        .encode(false);
        bytes.truncate(2);
        bytes
    });
    match bytes.first() {
        // `AXCENITY_NET_JSON=1`'s messages, for debugging only.
        Some(&2) => matches!(
            Message::from_bytes(bytes),
            Some(Message::TransferRoom { .. })
        ),
        _ => bytes.starts_with(start),
    }
}

#[cfg(test)]
pub(crate) fn transfer_peek(bytes: &[u8]) -> bool {
    is_transfer(bytes)
}
