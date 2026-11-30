//! The real backend: Valve's library through `ffi.rs`.

use std::cell::RefCell;
use std::ffi::CString;
use std::path::Path;

use crate::ffi::{
    self, Api, CONNECTION_STATUS_CHANGED, INIT_NO_STEAM_CLIENT, INIT_OK, INIT_VERSION_MISMATCH,
    INVALID_HANDLE, Interface, Pipe,
};
use crate::{
    Backend, Connection, ConnectionChange, ConnectionState, ListenSocket, Settings, StartError,
    SteamId,
};

pub(crate) struct RealSteam {
    api: Api,
    pipe: Pipe,
    user: Interface,
    friends: Interface,
    utils: Interface,
    apps: Interface,
    sockets: Interface,
    /// Connection changes from callbacks, until taken.
    changes: RefCell<Vec<ConnectionChange>>,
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
        );
        let (
            Some(user),
            Some(friends),
            Some(utils),
            Some(apps),
            Some(sockets),
            Some(networking_utils),
        ) = interfaces
        else {
            api.shutdown();
            return Err(StartError::Failed(
                "Steam started but didn't give all of its interfaces (user, friends, utils, \
                 apps, networking)"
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
            changes: RefCell::new(Vec::new()),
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
        self.api.dispatch(self.pipe, |id, bytes| {
            // The connection handle is the first 4 bytes on every system;
            // the rest is read back with GetConnectionInfo.
            if id == CONNECTION_STATUS_CHANGED && bytes.len() >= 4 {
                changed.push(u32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
            }
        });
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
