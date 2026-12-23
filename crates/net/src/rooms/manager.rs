//! Which room each player goes to, and when rooms open and close: the
//! multi-room server's rules with no threads or sockets, so they're tested
//! on their own (`manager_tests.rs`).
//!
//! A seat is taken when the [`Router`](super::Router) sends a player to a
//! room ([`RoomManager::place`]) and given back when they leave or move
//! ([`RoomManager::leave`]), so a room counts players still joining too
//! and never takes more than its cap.

use std::time::Duration;
use web_time::Instant;

use serde::{Deserialize, Serialize};

/// A room's ID: a random UUID (version 4), as text.
pub type RoomId = String;

/// How a multi-room server uses its rooms (`--server-mode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMode {
    /// Players arrive in a lobby room that never closes, and go to match
    /// rooms from there ([`RoomRequest::Any`] or [`RoomRequest::New`]).
    Lobby,
    /// Rooms open as players arrive and close once empty for the idle
    /// timeout.
    #[default]
    Instanced,
    /// Rooms never close by themselves: the world stays as players left it
    /// until the server stops.
    Persistent,
}

impl ServerMode {
    pub fn parse(text: &str) -> Option<ServerMode> {
        match text.trim().to_ascii_lowercase().as_str() {
            "lobby" => Some(ServerMode::Lobby),
            "instanced" => Some(ServerMode::Instanced),
            "persistent" => Some(ServerMode::Persistent),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ServerMode::Lobby => "lobby",
            ServerMode::Instanced => "instanced",
            ServerMode::Persistent => "persistent",
        }
    }
}

/// Which room a player asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomRequest {
    /// Any room with a seat (quick join): the lobby in lobby mode, else
    /// the oldest room that isn't full, else a new one.
    #[default]
    Any,
    /// A new room of their own.
    New,
    /// That room.
    Id(RoomId),
}

impl RoomRequest {
    /// The request a `Hello`'s `room` field holds: empty or `any`, `new`,
    /// or a room's ID.
    pub fn from_text(text: &str) -> RoomRequest {
        match text.trim() {
            "" => RoomRequest::Any,
            text if text.eq_ignore_ascii_case("any") => RoomRequest::Any,
            text if text.eq_ignore_ascii_case("new") => RoomRequest::New,
            id => RoomRequest::Id(id.to_owned()),
        }
    }

    pub fn as_text(&self) -> &str {
        match self {
            RoomRequest::Any => "",
            RoomRequest::New => "new",
            RoomRequest::Id(id) => id,
        }
    }
}

/// What kind of room it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomKind {
    /// Where players arrive in lobby mode.
    Lobby,
    /// A match, or the only kind in the other modes.
    Match,
}

/// The rules the manager keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomRules {
    pub mode: ServerMode,
    /// Rooms open at once, the lobby among them (`--max-rooms`).
    pub max_rooms: usize,
    /// Players in a room at most (`--players-per-room`).
    pub players_per_room: usize,
    /// How long an empty room stays open (`--idle-room-timeout`).
    pub idle_timeout: Duration,
    /// Whether a player's device may ask to change room by itself
    /// (`--players-change-rooms`). Off, only the game's server scripts
    /// move players (`TravelService:MoveToRoom`), and a device that asks is
    /// refused.
    pub players_change_rooms: bool,
}

impl Default for RoomRules {
    fn default() -> Self {
        RoomRules {
            mode: ServerMode::Instanced,
            max_rooms: 8,
            players_per_room: 16,
            idle_timeout: Duration::from_secs(30),
            players_change_rooms: false,
        }
    }
}

/// One room as the manager sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomInfo {
    pub id: RoomId,
    pub name: String,
    pub kind: RoomKind,
    /// Players in it or on their way (seats taken).
    pub players: usize,
    /// When it last had a player; when it opened, until one came.
    pub last_occupied: Instant,
    /// Never closes when idle (the lobby, persistent rooms).
    pub pinned: bool,
    /// Takes no one new: its match is over, and it closes once empty.
    pub finished: bool,
    /// Its game's own settings for it (`rooms create`'s override), if any.
    pub template: Option<String>,
}

impl RoomInfo {
    fn has_seat(&self, cap: usize) -> bool {
        !self.finished && self.players < cap
    }
}

/// Where [`RoomManager::place`] put a player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placement {
    /// In a room that's open.
    Existing(RoomId),
    /// In a room just made for them: start it.
    Opened(RoomId),
}

impl Placement {
    pub fn room(&self) -> &RoomId {
        match self {
            Placement::Existing(id) | Placement::Opened(id) => id,
        }
    }
}

/// Why a player couldn't be placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// Every room is full and no more may open (`ServerFull`).
    ServerFull,
    /// The room asked for is full or its match is over.
    RoomFull(RoomId),
    /// No room has that ID.
    NoSuchRoom(RoomId),
}

impl PlaceError {
    /// The reason a player sees.
    pub fn for_player(&self) -> String {
        match self {
            PlaceError::ServerFull => "The server is full.".to_owned(),
            PlaceError::RoomFull(_) => "That room is full.".to_owned(),
            PlaceError::NoSuchRoom(_) => "That room isn't open.".to_owned(),
        }
    }
}

/// The rooms open, and who's in them.
pub struct RoomManager {
    rules: RoomRules,
    /// Rooms in the order they opened.
    rooms: Vec<RoomInfo>,
    /// Names given so far, to number new rooms.
    opened: usize,
    /// Makes room IDs; random unless a test gives its own.
    ids: Box<dyn FnMut() -> RoomId + Send>,
}

impl RoomManager {
    pub fn new(rules: RoomRules) -> RoomManager {
        RoomManager::with_ids(rules, Box::new(fresh_room_id))
    }

    /// With IDs from `ids`, for tests.
    pub fn with_ids(rules: RoomRules, ids: Box<dyn FnMut() -> RoomId + Send>) -> RoomManager {
        let rules = RoomRules {
            max_rooms: rules.max_rooms.max(1),
            players_per_room: rules.players_per_room.max(1),
            ..rules
        };
        RoomManager {
            rules,
            rooms: Vec::new(),
            opened: 0,
            ids,
        }
    }

    pub fn rules(&self) -> &RoomRules {
        &self.rules
    }

    /// The rooms that open as the server starts: the lobby in lobby mode,
    /// the world in persistent mode, none for instanced.
    pub fn start(&mut self, now: Instant) -> Vec<RoomId> {
        match self.rules.mode {
            ServerMode::Lobby => vec![self.open(RoomKind::Lobby, None, now)],
            ServerMode::Persistent => vec![self.open(RoomKind::Match, None, now)],
            ServerMode::Instanced => Vec::new(),
        }
    }

    /// The rooms open, oldest first.
    pub fn rooms(&self) -> &[RoomInfo] {
        &self.rooms
    }

    pub fn room(&self, id: &str) -> Option<&RoomInfo> {
        self.rooms.iter().find(|room| room.id == id)
    }

    /// Seats left in rooms that may still open, for the heartbeat.
    pub fn room_slots_available(&self) -> usize {
        self.rules.max_rooms.saturating_sub(self.rooms.len())
    }

    /// Every player counted in a room.
    pub fn players(&self) -> usize {
        self.rooms.iter().map(|room| room.players).sum()
    }

    /// Takes a seat for a player asking for `request`, coming from room
    /// `from` (a transfer) or from outside: a room with one, else a new
    /// room while fewer than `max_rooms` are open.
    pub fn place(
        &mut self,
        request: &RoomRequest,
        from: Option<&str>,
        now: Instant,
    ) -> Result<Placement, PlaceError> {
        let cap = self.rules.players_per_room;
        let placement = match request {
            RoomRequest::Id(id) => {
                let room = self
                    .rooms
                    .iter()
                    .find(|room| room.id == *id)
                    .ok_or_else(|| PlaceError::NoSuchRoom(id.clone()))?;
                if !room.has_seat(cap) {
                    return Err(PlaceError::RoomFull(id.clone()));
                }
                Placement::Existing(id.clone())
            }
            RoomRequest::New => Placement::Opened(self.open_if_room(RoomKind::Match, now)?),
            RoomRequest::Any => {
                // Arriving in lobby mode, a lobby; leaving the lobby, or
                // in the other modes, a match.
                let kind = if self.rules.mode == ServerMode::Lobby && from.is_none() {
                    RoomKind::Lobby
                } else {
                    RoomKind::Match
                };
                let open = self.rooms.iter().find(|room| {
                    room.kind == kind && room.has_seat(cap) && Some(room.id.as_str()) != from
                });
                match open {
                    Some(room) => Placement::Existing(room.id.clone()),
                    None => Placement::Opened(self.open_if_room(kind, now)?),
                }
            }
        };
        let room = self
            .rooms
            .iter_mut()
            .find(|room| room.id == *placement.room())
            .expect("placed in a room that's open");
        room.players += 1;
        room.last_occupied = now;
        Ok(placement)
    }

    /// Gives back a seat in `room`: the player left, moved or was refused.
    pub fn leave(&mut self, room: &str, now: Instant) {
        if let Some(room) = self.rooms.iter_mut().find(|r| r.id == room) {
            room.players = room.players.saturating_sub(1);
            room.last_occupied = now;
        }
    }

    /// Opens a room by hand (`rooms create`), even with players waiting
    /// nowhere; `template` is the game's override for it.
    pub fn create(&mut self, template: Option<String>, now: Instant) -> Result<RoomId, PlaceError> {
        let id = self.open_if_room(RoomKind::Match, now)?;
        if let Some(room) = self.rooms.iter_mut().find(|room| room.id == id) {
            room.template = template;
        }
        Ok(id)
    }

    /// Takes no one new into `room`; it closes once empty
    /// ([`Self::closing`]). False when it isn't open.
    pub fn finish(&mut self, room: &str) -> bool {
        match self.rooms.iter_mut().find(|r| r.id == room) {
            Some(room) => {
                room.finished = true;
                true
            }
            None => false,
        }
    }

    /// Forgets `room` (it closed); false when it wasn't open.
    pub fn remove(&mut self, room: &str) -> bool {
        let before = self.rooms.len();
        self.rooms.retain(|r| r.id != room);
        self.rooms.len() != before
    }

    /// The rooms to close now, forgotten here: empty past the idle timeout
    /// (unless pinned), or finished and empty.
    pub fn closing(&mut self, now: Instant) -> Vec<RoomId> {
        let timeout = self.rules.idle_timeout;
        let mut closing = Vec::new();
        self.rooms.retain(|room| {
            let idle = now.saturating_duration_since(room.last_occupied);
            let close = room.players == 0 && (room.finished || (!room.pinned && idle >= timeout));
            if close {
                closing.push(room.id.clone());
            }
            !close
        });
        closing
    }

    fn open_if_room(&mut self, kind: RoomKind, now: Instant) -> Result<RoomId, PlaceError> {
        if self.rooms.len() >= self.rules.max_rooms {
            return Err(PlaceError::ServerFull);
        }
        Ok(self.open(kind, None, now))
    }

    fn open(&mut self, kind: RoomKind, template: Option<String>, now: Instant) -> RoomId {
        self.opened += 1;
        let pinned = match self.rules.mode {
            ServerMode::Persistent => true,
            // The first lobby always stays; more open as it fills.
            ServerMode::Lobby => kind == RoomKind::Lobby && self.opened == 1,
            ServerMode::Instanced => false,
        };
        let name = match kind {
            RoomKind::Lobby => format!("Lobby {}", self.opened),
            RoomKind::Match => format!("Room {}", self.opened),
        };
        let id = (self.ids)();
        self.rooms.push(RoomInfo {
            id: id.clone(),
            name,
            kind,
            players: 0,
            last_occupied: now,
            pinned,
            finished: false,
            template,
        });
        id
    }
}

/// A random room ID: a version 4 UUID as text.
pub fn fresh_room_id() -> RoomId {
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    if ring::rand::SystemRandom::new().fill(&mut bytes).is_err() {
        // No system randomness: the time and a count are unique enough for
        // a name inside one process.
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = axcenity_platform::system_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos() as u64);
        bytes[..8].copy_from_slice(&nanos.to_le_bytes());
        bytes[8..].copy_from_slice(&n.to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}
