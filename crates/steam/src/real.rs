//! The real backend: Valve's library through `ffi.rs`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::path::Path;

use crate::ffi::{
    self, Api, CALL_COMPLETED, CONNECTION_STATUS_CHANGED, ENTER_SUCCESS, GAME_LOBBY_JOIN_REQUESTED,
    GAME_RICH_PRESENCE_JOIN_REQUESTED, INIT_NO_STEAM_CLIENT, INIT_OK, INIT_VERSION_MISMATCH,
    INVALID_HANDLE, Interface, LOBBY_CREATED, LOBBY_CREATED_SIZE, LOBBY_ENTER, LOBBY_ENTER_SIZE,
    Pipe,
};
use crate::{
    Backend, Connection, ConnectionChange, ConnectionState, ListenSocket, LobbyEvent, Settings,
    StartError, SteamId, lobby_in_command_line,
};

pub(crate) struct RealSteam {
    api: Api,
    pipe: Pipe,
    user: Interface,
    friends: Interface,
    utils: Interface,
    apps: Interface,
    sockets: Interface,
    matchmaking: Interface,
    /// Connection changes from callbacks, until taken.
    changes: RefCell<Vec<ConnectionChange>>,
    /// Lobby events from callbacks and call results, until taken.
    lobby_events: RefCell<Vec<LobbyEvent>>,
    /// Calls waiting for their results: the callback each answers with.
    calls: RefCell<BTreeMap<u64, i32>>,
    /// Lobbies being entered: each one's `LobbyEnter_t` is told once,
    /// though Steam sends it both as a callback and as a call result.
    entering: RefCell<BTreeSet<u64>>,
}

impl RealSteam {
    /// Loads the library at `path` and starts Steam.
    pub(crate) fn start(path: &Path, settings: &Settings) -> Result<RealSteam, StartError> {
        let api = Api::load(path).map_err(StartError::Failed)?;
        if settings.through_steam {
            if api.restart_app_if_necessary(settings.app_id) {
                return Err(StartError::Restarting);
            }
        } else {
            ffi::set_app_id_for_this_process(settings.app_id);
        }
        let (result, message) = api.init();
        if result != INIT_OK {
            return Err(StartError::Failed(match result {
                INIT_NO_STEAM_CLIENT => {
                    "Steam isn't running (or isn't signed in): start Steam, then the game"
                        .to_owned()
                }
                INIT_VERSION_MISMATCH => {
                    "Steam needs an update before it can run this game's Steam library".to_owned()
                }
                _ if message.is_empty() => format!("Steam didn't start (error {result})"),
                _ => format!("Steam didn't start: {message}"),
            }));
        }
        let pipe = api.start_dispatch();
        let interfaces = (
            api.interface(api.user),
            api.interface(api.friends),
            api.interface(api.utils),
            api.interface(api.apps),
            api.interface(api.sockets),
            api.interface(api.networking_utils),
            api.interface(api.matchmaking),
        );
        let (
            Some(user),
            Some(friends),
            Some(utils),
            Some(apps),
            Some(sockets),
            Some(networking_utils),
            Some(matchmaking),
        ) = interfaces
        else {
            api.shutdown();
            return Err(StartError::Failed(
                "Steam started but didn't give all of its interfaces (user, friends, utils, \
                 apps, networking, matchmaking)"
                    .to_owned(),
            ));
        };
        // Start finding the relay network now, so the first connection
        // doesn't wait for it.
        api.init_relay_access(networking_utils);
        Ok(RealSteam {
            api,
            pipe,
            user,
            friends,
            utils,
            apps,
            sockets,
            matchmaking,
            changes: RefCell::new(Vec::new()),
            lobby_events: RefCell::new(Vec::new()),
            calls: RefCell::new(BTreeMap::new()),
            entering: RefCell::new(BTreeSet::new()),
        })
    }
}

impl Drop for RealSteam {
    fn drop(&mut self) {
        self.api.shutdown();
    }
}

impl Backend for RealSteam {
    fn user(&self) -> SteamId {
        SteamId(self.api.steam_id(self.user))
    }

    fn name(&self) -> String {
        self.api.persona_name(self.friends)
    }

    fn app_id(&self) -> u32 {
        self.api.app_id(self.utils)
    }

    fn run_frame(&self) {
        let mut changed = Vec::new();
        let mut lobbies = Vec::new();
        self.api.dispatch(self.pipe, |id, bytes| match id {
            // The connection handle is the first 4 bytes on every system;
            // the rest is read back with GetConnectionInfo.
            CONNECTION_STATUS_CHANGED if bytes.len() >= 4 => {
                changed.push(u32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
            }
            CALL_COMPLETED if bytes.len() >= 12 => {
                let call = u64_at(bytes, 0);
                let Some(expected) = self.calls.borrow_mut().remove(&call) else {
                    return;
                };
                let size = match expected {
                    LOBBY_CREATED => LOBBY_CREATED_SIZE,
                    _ => LOBBY_ENTER_SIZE,
                };
                match self.api.call_result(self.pipe, call, expected, size) {
                    Some(result) => lobbies.push((expected, result)),
                    None if expected == LOBBY_CREATED => lobbies.push((LOBBY_CREATED, Vec::new())),
                    None => {}
                }
            }
            LOBBY_ENTER | GAME_LOBBY_JOIN_REQUESTED | GAME_RICH_PRESENCE_JOIN_REQUESTED => {
                lobbies.push((id, bytes.to_vec()));
            }
            _ => {}
        });
        for (id, bytes) in lobbies {
            if let Some(event) = self.lobby_event(id, &bytes) {
                self.lobby_events.borrow_mut().push(event);
            }
        }
        for connection in changed {
            if let Some(change) = self.change_of(connection) {
                self.changes.borrow_mut().push(change);
            }
        }
    }

    fn set_rich_presence(&self, key: &str, value: &str) {
        let (Ok(key), Ok(value)) = (CString::new(key), CString::new(value)) else {
            return;
        };
        if !self.api.set_rich_presence(self.friends, &key, &value) {
            log::warn!("Steam refused rich presence {key:?}");
        }
    }

    fn clear_rich_presence(&self) {
        self.api.clear_rich_presence(self.friends);
    }

    fn launch_command_line(&self) -> String {
        self.api.launch_command_line(self.apps)
    }

    fn listen(&self) -> Result<ListenSocket, String> {
        match self.api.listen_p2p(self.sockets) {
            INVALID_HANDLE => Err("Steam wouldn't open a listen socket".to_owned()),
            socket => Ok(socket),
        }
    }

    fn stop_listening(&self, socket: ListenSocket) {
        self.api.close_listen(self.sockets, socket);
    }

    fn connect(&self, host: SteamId) -> Result<Connection, String> {
        match self.api.connect_p2p(self.sockets, host.0) {
            INVALID_HANDLE => Err(format!("Steam wouldn't connect to {host}")),
            connection => Ok(connection),
        }
    }

    fn accept(&self, connection: Connection) -> bool {
        self.api.accept(self.sockets, connection)
    }

    fn close(&self, connection: Connection, reason: &str) {
        let reason = CString::new(reason.replace('\0', " ")).unwrap_or_default();
        self.api.close_connection(self.sockets, connection, &reason);
    }

    fn send(&self, connection: Connection, packet: &[u8]) -> bool {
        self.api.send(self.sockets, connection, packet)
    }

    fn receive(&self, connection: Connection) -> Vec<Vec<u8>> {
        self.api.receive(self.sockets, connection)
    }

    fn take_connection_changes(&self) -> Vec<ConnectionChange> {
        std::mem::take(&mut *self.changes.borrow_mut())
    }

    fn create_lobby(&self, max_members: u32) {
        let max = max_members.clamp(1, 250) as i32;
        match self.api.create_lobby(self.matchmaking, max) {
            0 => self.lobby_events.borrow_mut().push(LobbyEvent::Created(Err(
                "Steam wouldn't make a lobby".to_owned(),
            ))),
            call => {
                self.calls.borrow_mut().insert(call, LOBBY_CREATED);
            }
        }
    }

    fn join_lobby(&self, lobby: SteamId) {
        self.entering.borrow_mut().insert(lobby.0);
        match self.api.join_lobby(self.matchmaking, lobby.0) {
            0 => {
                self.entering.borrow_mut().remove(&lobby.0);
                self.lobby_events.borrow_mut().push(LobbyEvent::Entered {
                    lobby,
                    result: Err("Steam wouldn't join that lobby.".to_owned()),
                });
            }
            call => {
                self.calls.borrow_mut().insert(call, LOBBY_ENTER);
            }
        }
    }

    fn leave_lobby(&self, lobby: SteamId) {
        self.entering.borrow_mut().remove(&lobby.0);
        self.api.leave_lobby(self.matchmaking, lobby.0);
    }

    fn set_lobby_data(&self, lobby: SteamId, key: &str, value: &str) -> bool {
        let (Ok(key), Ok(value)) = (CString::new(key), CString::new(value)) else {
            return false;
        };
        self.api
            .set_lobby_data(self.matchmaking, lobby.0, &key, &value)
    }

    fn lobby_data(&self, lobby: SteamId, key: &str) -> String {
        let Ok(key) = CString::new(key) else {
            return String::new();
        };
        self.api.lobby_data(self.matchmaking, lobby.0, &key)
    }

    fn lobby_owner(&self, lobby: SteamId) -> SteamId {
        SteamId(self.api.lobby_owner(self.matchmaking, lobby.0))
    }

    fn invite_friends(&self, lobby: SteamId) {
        self.api.invite_dialog(self.friends, lobby.0);
    }

    fn take_lobby_events(&self) -> Vec<LobbyEvent> {
        std::mem::take(&mut *self.lobby_events.borrow_mut())
    }
}

/// The little-endian `u64` at `at` (Steam runs on little-endian systems).
fn u64_at(bytes: &[u8], at: usize) -> u64 {
    bytes
        .get(at..at + 8)
        .map_or(0, |b| u64::from_le_bytes(b.try_into().expect("8 bytes")))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes(b.try_into().expect("4 bytes")))
}

/// Why Steam couldn't make a lobby, from `LobbyCreated_t`'s `EResult`.
fn lobby_not_created(result: u32) -> String {
    match result {
        3 => "Steam isn't connected to its servers, so there's no lobby".to_owned(),
        15 => "Steam refused a lobby: this App ID doesn't allow lobbies".to_owned(),
        16 => "Steam's servers didn't answer, so there's no lobby".to_owned(),
        25 => "Steam refused a lobby: this account made too many".to_owned(),
        result => format!("Steam couldn't make a lobby (EResult {result})"),
    }
}

/// Why a lobby couldn't be entered, from `EChatRoomEnterResponse`.
fn lobby_not_entered(response: u32) -> String {
    match response {
        2 => "That Steam lobby is gone: its game has ended.".to_owned(),
        3 => "Steam didn't allow joining that lobby.".to_owned(),
        4 => "That Steam lobby is full.".to_owned(),
        6 => "You're banned from that Steam lobby.".to_owned(),
        7 => "Limited Steam accounts can't join lobbies.".to_owned(),
        10 => "Someone in that Steam lobby blocked you.".to_owned(),
        response => format!("Steam couldn't enter that lobby (response {response})."),
    }
}

impl RealSteam {
    /// The event in a lobby callback or call result, read by offset.
    fn lobby_event(&self, id: i32, bytes: &[u8]) -> Option<LobbyEvent> {
        match id {
            LOBBY_CREATED => {
                if bytes.len() < LOBBY_CREATED_SIZE {
                    return Some(LobbyEvent::Created(Err(
                        "Steam's lobby answer didn't arrive".to_owned(),
                    )));
                }
                let result = u32_at(bytes, 0);
                let lobby = u64_at(bytes, if cfg!(windows) { 8 } else { 4 });
                if result != ffi::RESULT_OK as u32 || lobby == 0 {
                    return Some(LobbyEvent::Created(Err(lobby_not_created(result))));
                }
                // Its LobbyEnter_t follows, as for a lobby joined.
                self.entering.borrow_mut().insert(lobby);
                Some(LobbyEvent::Created(Ok(SteamId(lobby))))
            }
            LOBBY_ENTER if bytes.len() >= 20 => {
                let lobby = u64_at(bytes, 0);
                if !self.entering.borrow_mut().remove(&lobby) {
                    return None;
                }
                let response = u32_at(bytes, 16);
                Some(LobbyEvent::Entered {
                    lobby: SteamId(lobby),
                    result: if response == ENTER_SUCCESS {
                        Ok(())
                    } else {
                        Err(lobby_not_entered(response))
                    },
                })
            }
            GAME_LOBBY_JOIN_REQUESTED if bytes.len() >= 8 => Some(LobbyEvent::JoinRequested {
                lobby: SteamId(u64_at(bytes, 0)),
            }),
            GAME_RICH_PRESENCE_JOIN_REQUESTED if bytes.len() > 8 => {
                let connect = &bytes[8..];
                let end = connect
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(connect.len());
                let connect = String::from_utf8_lossy(&connect[..end]);
                lobby_in_command_line(&connect).map(|lobby| LobbyEvent::JoinRequested { lobby })
            }
            _ => None,
        }
    }
}

impl RealSteam {
    /// A connection's change, from what Steam says of it now.
    fn change_of(&self, connection: Connection) -> Option<ConnectionChange> {
        let (state, peer, listen_socket, why) =
            self.api.connection_info(self.sockets, connection)?;
        let state = match state {
            ffi::STATE_CONNECTING | ffi::STATE_FINDING_ROUTE => ConnectionState::Connecting,
            ffi::STATE_CONNECTED => ConnectionState::Connected,
            ffi::STATE_CLOSED_BY_PEER | ffi::STATE_PROBLEM_DETECTED_LOCALLY => {
                // Steam keeps a closed connection until it's closed here too.
                self.api.close_connection(self.sockets, connection, c"");
                ConnectionState::Closed(if why.is_empty() {
                    "The connection was lost.".to_owned()
                } else {
                    why
                })
            }
            ffi::STATE_NONE => return None,
            _ => return None,
        };
        Some(ConnectionChange {
            connection,
            peer: SteamId(peer),
            incoming: listen_socket != INVALID_HANDLE,
            state,
        })
    }
}
