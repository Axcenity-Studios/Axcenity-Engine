//! Steam for Axcenity games (player-hosted multiplayer SH2–SH4, ADR-0054).
//!
//! Steam is optional and loaded at run time: a game whose project names a
//! Steam App ID looks for the developer's copy of Valve's `steam_api`
//! library ([`find_library`]), and plays without Steam when it isn't there
//! or Steam isn't running ([`StartError`]). Axcenity never links or ships
//! the library.
//!
//! [`Steam`] is the handle the engine keeps. It talks to a [`Backend`]:
//! the real one over the flat C API, or [`FakeSteamNetwork`]'s accounts in
//! one process for tests. Everything runs on the main thread: callbacks are
//! dispatched by hand in [`Steam::run_frame`].

mod fake;
mod ffi;
mod find;
mod real;

#[cfg(test)]
mod sdk_tests;
#[cfg(test)]
mod tests;

use std::fmt;
use std::path::PathBuf;

pub use fake::{FakeSteam, FakeSteamNetwork};
pub use find::{Platform, default_places, find_library, find_library_for, library_file_name};

/// A Steam account (or lobby): its SteamID64.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SteamId(pub u64);

impl SteamId {
    /// The account's number, the SteamID's low 32 bits: unique per account
    /// and small enough for a Luau number, which a SteamID64 isn't.
    pub fn account_id(self) -> u32 {
        self.0 as u32
    }
}

impl fmt::Display for SteamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A connection over Steam Networking Sockets (`HSteamNetConnection`).
pub type Connection = u32;
/// A peer-to-peer listen socket (`HSteamListenSocket`).
pub type ListenSocket = u32;

/// Where a connection is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    /// Finding a route: directly, or through Steam Datagram Relay.
    Connecting,
    Connected,
    /// Ended, with Steam's or the other end's why.
    Closed(String),
}

/// A connection's state changed (`SteamNetConnectionStatusChangedCallback_t`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionChange {
    pub connection: Connection,
    /// Who's at the other end, as Steam checked it.
    pub peer: SteamId,
    /// It came to this account's listen socket (a player joining a host).
    pub incoming: bool,
    pub state: ConnectionState,
}

/// What happened with lobbies (`ISteamMatchmaking`, player-hosted SH4),
/// gathered by [`Backend::run_frame`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyEvent {
    /// The lobby [`Backend::create_lobby`] asked for, or why there's none.
    Created(Result<SteamId, String>),
    /// This account entered `lobby` (its own, or one it asked to join), or
    /// why it couldn't.
    Entered {
        lobby: SteamId,
        result: Result<(), String>,
    },
    /// The player asked Steam to join `lobby`: they accepted an invite or
    /// chose Join Game on a friend (`GameLobbyJoinRequested_t`, or
    /// `GameRichPresenceJoinRequested_t` with `+connect_lobby <id>`).
    JoinRequested { lobby: SteamId },
}

/// The lobby in a Steam launch or connect line: `+connect_lobby <id>`, as
/// Steam starts a game from an invite and puts in rich presence `connect`.
pub fn lobby_in_command_line(line: &str) -> Option<SteamId> {
    let mut words = line.split_whitespace();
    while let Some(word) = words.next() {
        if word == "+connect_lobby" {
            return words
                .next()?
                .parse::<u64>()
                .ok()
                .filter(|&id| id != 0)
                .map(SteamId);
        }
    }
    None
}

/// What the engine asks of Steam. The real backend calls Valve's library;
/// the fake one ([`FakeSteam`]) answers in memory.
pub trait Backend {
    /// The signed-in account.
    fn user(&self) -> SteamId;
    /// Its Steam name.
    fn name(&self) -> String;
    /// The game's App ID, as Steam knows it.
    fn app_id(&self) -> u32;
    /// Steam's work for this frame: its callbacks.
    fn run_frame(&self);
    /// Rich presence `key` (`"connect"`, `"status"`): what friends see.
    fn set_rich_presence(&self, key: &str, value: &str);
    fn clear_rich_presence(&self);
    /// What Steam started the game with (`+connect_lobby <id>` from an
    /// invite), or empty.
    fn launch_command_line(&self) -> String;

    /// Listens for peer-to-peer connections (virtual port 0).
    fn listen(&self) -> Result<ListenSocket, String>;
    fn stop_listening(&self, socket: ListenSocket);
    /// Starts connecting to `host`'s listen socket.
    fn connect(&self, host: SteamId) -> Result<Connection, String>;
    /// Accepts an incoming connection that is [`ConnectionState::Connecting`].
    fn accept(&self, connection: Connection) -> bool;
    /// Closes a connection, telling the other end `reason`.
    fn close(&self, connection: Connection, reason: &str);
    /// Sends one packet, unreliably and at once.
    fn send(&self, connection: Connection, packet: &[u8]) -> bool;
    /// Every packet that arrived on `connection`.
    fn receive(&self, connection: Connection) -> Vec<Vec<u8>>;
    /// The connection changes since the last call (gathered by
    /// [`run_frame`](Self::run_frame)).
    fn take_connection_changes(&self) -> Vec<ConnectionChange>;

    /// Asks for a friends-only lobby for at most `max_members`; the answer
    /// is a [`LobbyEvent::Created`], then [`LobbyEvent::Entered`].
    fn create_lobby(&self, max_members: u32);
    /// Asks to enter `lobby`; the answer is a [`LobbyEvent::Entered`].
    fn join_lobby(&self, lobby: SteamId);
    fn leave_lobby(&self, lobby: SteamId);
    /// Sets the lobby's `key` (only its owner can); false if refused.
    fn set_lobby_data(&self, lobby: SteamId, key: &str, value: &str) -> bool;
    /// The lobby's `key`, or empty, for a lobby this account is in.
    fn lobby_data(&self, lobby: SteamId, key: &str) -> String;
    fn lobby_owner(&self, lobby: SteamId) -> SteamId;
    /// Opens the Steam overlay's dialog for inviting friends to `lobby`.
    fn invite_friends(&self, lobby: SteamId);
    /// The lobby events since the last call.
    fn take_lobby_events(&self) -> Vec<LobbyEvent>;
}

/// How to start Steam.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// The game's Steam App ID (480 is Valve's test game, Spacewar).
    pub app_id: u32,
    /// Folders to look for the library in ([`default_places`]).
    pub places: Vec<PathBuf>,
    /// A built game: if Steam didn't start it, ask Steam to (and quit).
    /// Otherwise (a project run in the player) the App ID is given to Steam
    /// directly.
    pub through_steam: bool,
}

/// Why Steam didn't start; the game plays without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    /// No `steam_api` library in any of the places.
    NoLibrary { places: Vec<PathBuf> },
    /// Steam is starting the game itself; this copy should quit.
    Restarting,
    /// The library is there but Steam didn't start: why.
    Failed(String),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::NoLibrary { places } => {
                let places: Vec<String> = places
                    .iter()
                    .map(|place| place.display().to_string())
                    .collect();
                write!(
                    f,
                    "no {} beside the game or in AXCENITY_STEAM_SDK (looked in {}): copy it \
                     from your Steamworks SDK's redistributable_bin",
                    library_file_name(),
                    if places.is_empty() {
                        "nowhere".to_owned()
                    } else {
                        places.join(", ")
                    }
                )
            }
            StartError::Restarting => write!(f, "Steam is starting the game"),
            StartError::Failed(why) => write!(f, "{why}"),
        }
    }
}

/// Steam, started: the handle the engine keeps (share it with an `Rc`).
pub struct Steam {
    backend: Box<dyn Backend>,
}

impl Steam {
    /// Finds and loads the library, and starts Steam for `settings.app_id`.
    pub fn start(settings: &Settings) -> Result<Steam, StartError> {
        let Some(path) = find_library(&settings.places) else {
            return Err(StartError::NoLibrary {
                places: settings.places.clone(),
            });
        };
        let backend = real::RealSteam::start(&path, settings)?;
        Ok(Steam::with_backend(Box::new(backend)))
    }

    /// Steam over `backend`, such as a [`FakeSteam`].
    pub fn with_backend(backend: Box<dyn Backend>) -> Steam {
        Steam { backend }
    }

    pub fn user(&self) -> SteamId {
        self.backend.user()
    }

    pub fn name(&self) -> String {
        self.backend.name()
    }

    pub fn app_id(&self) -> u32 {
        self.backend.app_id()
    }

    /// Steam's work for this frame; hosts call it once a frame.
    pub fn run_frame(&self) {
        self.backend.run_frame();
    }

    pub fn set_rich_presence(&self, key: &str, value: &str) {
        self.backend.set_rich_presence(key, value);
    }

    pub fn clear_rich_presence(&self) {
        self.backend.clear_rich_presence();
    }

    pub fn launch_command_line(&self) -> String {
        self.backend.launch_command_line()
    }

    pub fn listen(&self) -> Result<ListenSocket, String> {
        self.backend.listen()
    }

    pub fn stop_listening(&self, socket: ListenSocket) {
        self.backend.stop_listening(socket);
    }

    pub fn connect(&self, host: SteamId) -> Result<Connection, String> {
        self.backend.connect(host)
    }

    pub fn accept(&self, connection: Connection) -> bool {
        self.backend.accept(connection)
    }

    pub fn close(&self, connection: Connection, reason: &str) {
        self.backend.close(connection, reason);
    }

    pub fn send(&self, connection: Connection, packet: &[u8]) -> bool {
        self.backend.send(connection, packet)
    }

    pub fn receive(&self, connection: Connection) -> Vec<Vec<u8>> {
        self.backend.receive(connection)
    }

    pub fn take_connection_changes(&self) -> Vec<ConnectionChange> {
        self.backend.take_connection_changes()
    }

    pub fn create_lobby(&self, max_members: u32) {
        self.backend.create_lobby(max_members);
    }

    pub fn join_lobby(&self, lobby: SteamId) {
        self.backend.join_lobby(lobby);
    }

    pub fn leave_lobby(&self, lobby: SteamId) {
        self.backend.leave_lobby(lobby);
    }

    pub fn set_lobby_data(&self, lobby: SteamId, key: &str, value: &str) -> bool {
        self.backend.set_lobby_data(lobby, key, value)
    }

    pub fn lobby_data(&self, lobby: SteamId, key: &str) -> String {
        self.backend.lobby_data(lobby, key)
    }

    pub fn lobby_owner(&self, lobby: SteamId) -> SteamId {
        self.backend.lobby_owner(lobby)
    }

    pub fn invite_friends(&self, lobby: SteamId) {
        self.backend.invite_friends(lobby);
    }

    pub fn take_lobby_events(&self) -> Vec<LobbyEvent> {
        self.backend.take_lobby_events()
    }

    /// One line for the log: who's signed in to which game.
    pub fn describe(&self) -> String {
        format!(
            "Steam: signed in as {} (account {}), App ID {}",
            self.name(),
            self.user().account_id(),
            self.app_id()
        )
    }
}
