//! Valve's flat Steamworks API (`steam_api_flat.h`), loaded at run time.
//! Every `unsafe` line of the crate is here.
//!
//! Only the functions Axcenity calls are bound. Their names carry the
//! interface versions of the SDK the binding was written against (the one
//! packaged with steamworks-rs 0.12); a library without one of them is
//! refused with which. Struct layouts follow the SDK's packing: 8 on
//! Windows, 4 on Linux and macOS (`VALVE_CALLBACK_PACK_*` in
//! `steamclientpublic.h`); `sdk_tests.rs` checks them against the headers.

#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_void};
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
use libloading::Library;

/// A web page (wasm32) loads no native libraries, so Steam is never there.
#[cfg(target_arch = "wasm32")]
struct Library;

#[cfg(target_arch = "wasm32")]
impl Library {
    unsafe fn new(_path: &Path) -> Result<Library, &'static str> {
        Err("a web page can't load native libraries")
    }

    unsafe fn get<T>(&self, _symbol: &[u8]) -> Result<&T, ()> {
        Err(())
    }
}

/// `HSteamPipe`.
pub(crate) type Pipe = i32;
/// An interface pointer (`ISteamUser*` and so on).
pub(crate) type Interface = *mut c_void;

/// `CallbackMsg_t`: one dispatched callback.
#[cfg_attr(windows, repr(C))]
#[cfg_attr(not(windows), repr(C, packed(4)))]
#[derive(Clone, Copy)]
pub(crate) struct CallbackMsg {
    pub user: i32,
    pub callback: i32,
    pub param: *mut u8,
    pub size: i32,
}

impl CallbackMsg {
    pub(crate) fn empty() -> CallbackMsg {
        CallbackMsg {
            user: 0,
            callback: 0,
            param: std::ptr::null_mut(),
            size: 0,
        }
    }
}

/// `SteamErrMsg`: `char[1024]`.
pub(crate) type ErrMsg = [c_char; 1024];

/// `ESteamAPIInitResult`.
pub(crate) const INIT_OK: i32 = 0;
pub(crate) const INIT_NO_STEAM_CLIENT: i32 = 2;
pub(crate) const INIT_VERSION_MISMATCH: i32 = 3;

macro_rules! api {
    ($( $field:ident = $symbol:literal : fn($($arg:ty),*) $(-> $ret:ty)? ;)*) => {
        /// The bound functions, and the library that holds them.
        pub(crate) struct Api {
            $( pub $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?, )*
            // Last, so the functions are never used after it's gone (they
            // aren't dropped, but the library is unloaded with this).
            _library: Library,
        }

        impl Api {
            /// Every symbol bound, for the SDK check.
            #[cfg(test)]
            pub(crate) const SYMBOLS: &'static [&'static str] = &[$($symbol),*];

            fn bind(library: Library) -> Result<Api, String> {
                // SAFETY: each symbol is Valve's exported flat function, and
                // its Rust type is the C signature in `steam_api_flat.h` (or
                // `steam_api.h`) for the SDK named in the module docs.
                unsafe {
                    $(
                        let $field = *library
                            .get::<unsafe extern "C" fn($($arg),*) $(-> $ret)?>(
                                concat!($symbol, "\0").as_bytes(),
                            )
                            .map_err(|_| missing($symbol))?;
                    )*
                    Ok(Api { $($field,)* _library: library })
                }
            }
        }
    };
}

api! {
    init_flat = "SteamAPI_InitFlat": fn(*mut ErrMsg) -> i32;
    shutdown = "SteamAPI_Shutdown": fn();
    restart_app_if_necessary = "SteamAPI_RestartAppIfNecessary": fn(u32) -> bool;
    pipe = "SteamAPI_GetHSteamPipe": fn() -> Pipe;
    dispatch_init = "SteamAPI_ManualDispatch_Init": fn();
    dispatch_run_frame = "SteamAPI_ManualDispatch_RunFrame": fn(Pipe);
    dispatch_next = "SteamAPI_ManualDispatch_GetNextCallback": fn(Pipe, *mut CallbackMsg) -> bool;
    dispatch_free = "SteamAPI_ManualDispatch_FreeLastCallback": fn(Pipe);
    dispatch_call_result = "SteamAPI_ManualDispatch_GetAPICallResult": fn(Pipe, u64, *mut c_void, i32, i32, *mut bool) -> bool;

    user = "SteamAPI_SteamUser_v023": fn() -> Interface;
    user_steam_id = "SteamAPI_ISteamUser_GetSteamID": fn(Interface) -> u64;

    friends = "SteamAPI_SteamFriends_v018": fn() -> Interface;
    persona_name = "SteamAPI_ISteamFriends_GetPersonaName": fn(Interface) -> *const c_char;
    set_rich_presence = "SteamAPI_ISteamFriends_SetRichPresence": fn(Interface, *const c_char, *const c_char) -> bool;
    clear_rich_presence = "SteamAPI_ISteamFriends_ClearRichPresence": fn(Interface);
    invite_dialog = "SteamAPI_ISteamFriends_ActivateGameOverlayInviteDialog": fn(Interface, u64);

    matchmaking = "SteamAPI_SteamMatchmaking_v009": fn() -> Interface;
    create_lobby = "SteamAPI_ISteamMatchmaking_CreateLobby": fn(Interface, i32, i32) -> u64;
    join_lobby = "SteamAPI_ISteamMatchmaking_JoinLobby": fn(Interface, u64) -> u64;
    leave_lobby = "SteamAPI_ISteamMatchmaking_LeaveLobby": fn(Interface, u64);
    lobby_data = "SteamAPI_ISteamMatchmaking_GetLobbyData": fn(Interface, u64, *const c_char) -> *const c_char;
    set_lobby_data = "SteamAPI_ISteamMatchmaking_SetLobbyData": fn(Interface, u64, *const c_char, *const c_char) -> bool;
    lobby_owner = "SteamAPI_ISteamMatchmaking_GetLobbyOwner": fn(Interface, u64) -> u64;

    utils = "SteamAPI_SteamUtils_v010": fn() -> Interface;
    app_id = "SteamAPI_ISteamUtils_GetAppID": fn(Interface) -> u32;

    apps = "SteamAPI_SteamApps_v008": fn() -> Interface;
    launch_command_line = "SteamAPI_ISteamApps_GetLaunchCommandLine": fn(Interface, *mut c_char, i32) -> i32;

    sockets = "SteamAPI_SteamNetworkingSockets_SteamAPI_v012": fn() -> Interface;
    listen_p2p = "SteamAPI_ISteamNetworkingSockets_CreateListenSocketP2P": fn(Interface, i32, i32, *const c_void) -> u32;
    close_listen = "SteamAPI_ISteamNetworkingSockets_CloseListenSocket": fn(Interface, u32) -> bool;
    connect_p2p = "SteamAPI_ISteamNetworkingSockets_ConnectP2P": fn(Interface, *const Identity, i32, i32, *const c_void) -> u32;
    accept = "SteamAPI_ISteamNetworkingSockets_AcceptConnection": fn(Interface, u32) -> i32;
    close_connection = "SteamAPI_ISteamNetworkingSockets_CloseConnection": fn(Interface, u32, i32, *const c_char, bool) -> bool;
    send_message = "SteamAPI_ISteamNetworkingSockets_SendMessageToConnection": fn(Interface, u32, *const c_void, u32, i32, *mut i64) -> i32;
    receive_messages = "SteamAPI_ISteamNetworkingSockets_ReceiveMessagesOnConnection": fn(Interface, u32, *mut *mut MessageHead, i32) -> i32;
    connection_info = "SteamAPI_ISteamNetworkingSockets_GetConnectionInfo": fn(Interface, u32, *mut ConnectionInfo) -> bool;
    release_message = "SteamAPI_SteamNetworkingMessage_t_Release": fn(*mut MessageHead);
    identity_set_steam_id = "SteamAPI_SteamNetworkingIdentity_SetSteamID64": fn(*mut Identity, u64);
    identity_steam_id = "SteamAPI_SteamNetworkingIdentity_GetSteamID64": fn(*mut Identity) -> u64;
    networking_utils = "SteamAPI_SteamNetworkingUtils_SteamAPI_v004": fn() -> Interface;
    init_relay_access = "SteamAPI_ISteamNetworkingUtils_InitRelayNetworkAccess": fn(Interface);
}

/// `SteamNetworkingIdentity`: 136 bytes, packed to 1 in the SDK. Only
/// Steam's own functions read and write it.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Identity {
    pub kind: i32,
    pub size: i32,
    pub data: [u8; 128],
}

impl Identity {
    pub(crate) fn empty() -> Identity {
        Identity {
            kind: 0,
            size: 0,
            data: [0; 128],
        }
    }
}

/// `SteamNetConnectionInfo_t`: 696 bytes, the same offsets on every system
/// (8-byte aligned on Windows, 4 elsewhere).
#[cfg_attr(windows, repr(C))]
#[cfg_attr(not(windows), repr(C, packed(4)))]
#[derive(Clone, Copy)]
pub(crate) struct ConnectionInfo {
    pub identity: Identity,
    pub user_data: i64,
    pub listen_socket: u32,
    pub address: [u8; 18],
    pub pad: u16,
    pub pop_remote: u32,
    pub pop_relay: u32,
    pub state: i32,
    pub end_reason: i32,
    pub end_debug: [c_char; 128],
    pub description: [c_char; 128],
    pub flags: i32,
    pub reserved: [u32; 63],
}

impl ConnectionInfo {
    pub(crate) fn empty() -> ConnectionInfo {
        ConnectionInfo {
            identity: Identity::empty(),
            user_data: 0,
            listen_socket: 0,
            address: [0; 18],
            pad: 0,
            pop_remote: 0,
            pop_relay: 0,
            state: 0,
            end_reason: 0,
            end_debug: [0; 128],
            description: [0; 128],
            flags: 0,
            reserved: [0; 63],
        }
    }
}

/// The start of `SteamNetworkingMessage_t`: its data and size (the same on
/// every system). The rest is Steam's.
#[repr(C)]
pub(crate) struct MessageHead {
    pub data: *const u8,
    pub size: i32,
}

/// `SteamNetConnectionStatusChangedCallback_t`'s id; its connection handle
/// is its first 4 bytes on every system.
pub(crate) const CONNECTION_STATUS_CHANGED: i32 = 1221;

/// Callbacks and call results the backend reads (`k_iCallback`).
pub(crate) const LOBBY_ENTER: i32 = 504;
pub(crate) const LOBBY_CREATED: i32 = 513;
pub(crate) const GAME_LOBBY_JOIN_REQUESTED: i32 = 333;
pub(crate) const GAME_RICH_PRESENCE_JOIN_REQUESTED: i32 = 337;
pub(crate) const CALL_COMPLETED: i32 = 703;

/// `LobbyCreated_t`'s size: an `EResult`, then the lobby's `uint64` at 8
/// on Windows (8-byte packing), at 4 elsewhere.
pub(crate) const LOBBY_CREATED_SIZE: usize = if cfg!(windows) { 16 } else { 12 };
/// `LobbyEnter_t`'s size: the lobby (0), permissions (8), locked (12),
/// the response (16), padded to the packing.
pub(crate) const LOBBY_ENTER_SIZE: usize = if cfg!(windows) { 24 } else { 20 };

/// `k_ELobbyTypeFriendsOnly`: friends and invitees see it.
pub(crate) const LOBBY_FRIENDS_ONLY: i32 = 1;
/// `k_EChatRoomEnterResponseSuccess`.
pub(crate) const ENTER_SUCCESS: u32 = 1;

/// `ESteamNetworkingConnectionState`.
pub(crate) const STATE_NONE: i32 = 0;
pub(crate) const STATE_CONNECTING: i32 = 1;
pub(crate) const STATE_FINDING_ROUTE: i32 = 2;
pub(crate) const STATE_CONNECTED: i32 = 3;
pub(crate) const STATE_CLOSED_BY_PEER: i32 = 4;
pub(crate) const STATE_PROBLEM_DETECTED_LOCALLY: i32 = 5;

/// `k_HSteamNetConnection_Invalid`, `k_HSteamListenSocket_Invalid`.
pub(crate) const INVALID_HANDLE: u32 = 0;
/// `k_nSteamNetworkingSend_UnreliableNoNagle`: renet does its own
/// reliability, so its packets go at once and may be lost.
pub(crate) const SEND_UNRELIABLE_NO_NAGLE: i32 = 1;
/// `k_EResultOK`.
pub(crate) const RESULT_OK: i32 = 1;
/// `k_ESteamNetConnectionEnd_App_Generic`.
pub(crate) const END_APP: i32 = 1000;

fn missing(symbol: &str) -> String {
    format!(
        "this Steam library has no {symbol}: it's from a Steamworks SDK this Axcenity doesn't \
         know. Use the steam_api library of the SDK named in the Steam guide"
    )
}

impl Api {
    /// Loads the library at `path` and binds every function.
    pub(crate) fn load(path: &Path) -> Result<Api, String> {
        // SAFETY: loading runs the library's initialisers. It is Valve's
        // steam_api, which the developer put there; its initialisers only
        // set up the library.
        let library = unsafe { Library::new(path) }
            .map_err(|err| format!("can't load {}: {err}", path.display()))?;
        Api::bind(library)
    }
}

/// Text Steam owns, copied; empty for a null pointer.
pub(crate) fn text(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: Steam returns NUL-terminated UTF-8 that stays valid until the
    // next call into the same interface; it's copied at once.
    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

/// The calls the real backend makes, each one `unsafe` only here. Each
/// interface pointer came from its accessor after a successful init.
impl Api {
    pub(crate) fn init(&self) -> (i32, String) {
        let mut message: ErrMsg = [0; 1024];
        // SAFETY: `message` is the 1024 bytes SteamErrMsg names.
        let result = unsafe { (self.init_flat)(&mut message) };
        let message = text(message.as_ptr());
        (result, message)
    }

    pub(crate) fn shutdown(&self) {
        // SAFETY: called once, after a successful init.
        unsafe { (self.shutdown)() }
    }

    pub(crate) fn restart_app_if_necessary(&self, app_id: u32) -> bool {
        // SAFETY: allowed before init.
        unsafe { (self.restart_app_if_necessary)(app_id) }
    }

    pub(crate) fn start_dispatch(&self) -> Pipe {
        // SAFETY: after a successful init, before any callback is read.
        unsafe {
            (self.dispatch_init)();
            (self.pipe)()
        }
    }

    /// Runs a frame of Steam's work, then hands each pending callback's id
    /// and bytes to `each`, freeing it after.
    pub(crate) fn dispatch(&self, pipe: Pipe, mut each: impl FnMut(i32, &[u8])) {
        // SAFETY: `pipe` is the one `start_dispatch` returned. A callback's
        // bytes are valid until `dispatch_free`, which follows each one.
        unsafe {
            (self.dispatch_run_frame)(pipe);
            let mut message = CallbackMsg::empty();
            while (self.dispatch_next)(pipe, &mut message) {
                let (id, param, size) = (message.callback, message.param, message.size);
                let bytes = if param.is_null() || size <= 0 {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(param, size as usize)
                };
                each(id, bytes);
                (self.dispatch_free)(pipe);
            }
        }
    }

    /// The result of the finished call `call` (from a
    /// `SteamAPICallCompleted_t` being dispatched), whose callback is
    /// `expected` and `size` bytes; `None` if it failed.
    pub(crate) fn call_result(
        &self,
        pipe: Pipe,
        call: u64,
        expected: i32,
        size: usize,
    ) -> Option<Vec<u8>> {
        let mut bytes = vec![0u8; size];
        let mut failed = false;
        // SAFETY: called while that `SteamAPICallCompleted_t` is the
        // current callback (before it's freed), as `steam_api.h` does;
        // `bytes` is `size` writable bytes, the callback's own size.
        let ok = unsafe {
            (self.dispatch_call_result)(
                pipe,
                call,
                bytes.as_mut_ptr().cast(),
                size as i32,
                expected,
                &mut failed,
            )
        };
        (ok && !failed).then_some(bytes)
    }

    pub(crate) fn invite_dialog(&self, friends: Interface, lobby: u64) {
        // SAFETY: `friends` is ISteamFriends.
        unsafe { (self.invite_dialog)(friends, lobby) }
    }

    pub(crate) fn create_lobby(&self, matchmaking: Interface, max_members: i32) -> u64 {
        // SAFETY: `matchmaking` is ISteamMatchmaking.
        unsafe { (self.create_lobby)(matchmaking, LOBBY_FRIENDS_ONLY, max_members) }
    }

    pub(crate) fn join_lobby(&self, matchmaking: Interface, lobby: u64) -> u64 {
        // SAFETY: `matchmaking` is ISteamMatchmaking.
        unsafe { (self.join_lobby)(matchmaking, lobby) }
    }

    pub(crate) fn leave_lobby(&self, matchmaking: Interface, lobby: u64) {
        // SAFETY: `matchmaking` is ISteamMatchmaking.
        unsafe { (self.leave_lobby)(matchmaking, lobby) }
    }

    pub(crate) fn lobby_data(&self, matchmaking: Interface, lobby: u64, key: &CStr) -> String {
        // SAFETY: `matchmaking` is ISteamMatchmaking; `key` is
        // NUL-terminated; the answer is copied at once.
        text(unsafe { (self.lobby_data)(matchmaking, lobby, key.as_ptr()) })
    }

    pub(crate) fn set_lobby_data(
        &self,
        matchmaking: Interface,
        lobby: u64,
        key: &CStr,
        value: &CStr,
    ) -> bool {
        // SAFETY: `matchmaking` is ISteamMatchmaking; both strings are
        // NUL-terminated.
        unsafe { (self.set_lobby_data)(matchmaking, lobby, key.as_ptr(), value.as_ptr()) }
    }

    pub(crate) fn lobby_owner(&self, matchmaking: Interface, lobby: u64) -> u64 {
        // SAFETY: `matchmaking` is ISteamMatchmaking.
        unsafe { (self.lobby_owner)(matchmaking, lobby) }
    }

    /// An interface from its accessor; `None` if Steam gave none.
    pub(crate) fn interface(
        &self,
        accessor: unsafe extern "C" fn() -> Interface,
    ) -> Option<Interface> {
        // SAFETY: accessors take nothing and are valid after init.
        let pointer = unsafe { accessor() };
        (!pointer.is_null()).then_some(pointer)
    }

    pub(crate) fn steam_id(&self, user: Interface) -> u64 {
        // SAFETY: `user` is ISteamUser.
        unsafe { (self.user_steam_id)(user) }
    }

    pub(crate) fn persona_name(&self, friends: Interface) -> String {
        // SAFETY: `friends` is ISteamFriends.
        text(unsafe { (self.persona_name)(friends) })
    }

    pub(crate) fn set_rich_presence(&self, friends: Interface, key: &CStr, value: &CStr) -> bool {
        // SAFETY: `friends` is ISteamFriends; both strings are NUL-terminated.
        unsafe { (self.set_rich_presence)(friends, key.as_ptr(), value.as_ptr()) }
    }

    pub(crate) fn clear_rich_presence(&self, friends: Interface) {
        // SAFETY: `friends` is ISteamFriends.
        unsafe { (self.clear_rich_presence)(friends) }
    }

    pub(crate) fn app_id(&self, utils: Interface) -> u32 {
        // SAFETY: `utils` is ISteamUtils.
        unsafe { (self.app_id)(utils) }
    }

    pub(crate) fn init_relay_access(&self, utils: Interface) {
        // SAFETY: `utils` is ISteamNetworkingUtils.
        unsafe { (self.init_relay_access)(utils) }
    }

    pub(crate) fn listen_p2p(&self, sockets: Interface) -> u32 {
        // SAFETY: `sockets` is ISteamNetworkingSockets; no options.
        unsafe { (self.listen_p2p)(sockets, 0, 0, std::ptr::null()) }
    }

    pub(crate) fn close_listen(&self, sockets: Interface, socket: u32) {
        // SAFETY: `sockets` is ISteamNetworkingSockets.
        unsafe { (self.close_listen)(sockets, socket) };
    }

    pub(crate) fn connect_p2p(&self, sockets: Interface, to: u64) -> u32 {
        let mut identity = Identity::empty();
        // SAFETY: `sockets` is ISteamNetworkingSockets; `identity` is a
        // SteamNetworkingIdentity that Steam fills, then reads; no options.
        unsafe {
            (self.identity_set_steam_id)(&mut identity, to);
            (self.connect_p2p)(sockets, &identity, 0, 0, std::ptr::null())
        }
    }

    pub(crate) fn accept(&self, sockets: Interface, connection: u32) -> bool {
        // SAFETY: `sockets` is ISteamNetworkingSockets.
        unsafe { (self.accept)(sockets, connection) == RESULT_OK }
    }

    pub(crate) fn close_connection(&self, sockets: Interface, connection: u32, reason: &CStr) {
        // SAFETY: `sockets` is ISteamNetworkingSockets; `reason` is
        // NUL-terminated. Lingering sends what's queued first.
        unsafe { (self.close_connection)(sockets, connection, END_APP, reason.as_ptr(), true) };
    }

    pub(crate) fn send(&self, sockets: Interface, connection: u32, packet: &[u8]) -> bool {
        // SAFETY: `sockets` is ISteamNetworkingSockets; Steam copies the
        // bytes before it returns.
        unsafe {
            (self.send_message)(
                sockets,
                connection,
                packet.as_ptr().cast(),
                packet.len() as u32,
                SEND_UNRELIABLE_NO_NAGLE,
                std::ptr::null_mut(),
            ) == RESULT_OK
        }
    }

    /// Every message waiting on `connection`, copied.
    pub(crate) fn receive(&self, sockets: Interface, connection: u32) -> Vec<Vec<u8>> {
        const BATCH: usize = 64;
        let mut packets = Vec::new();
        loop {
            let mut messages: [*mut MessageHead; BATCH] = [std::ptr::null_mut(); BATCH];
            // SAFETY: `sockets` is ISteamNetworkingSockets; Steam fills up
            // to BATCH pointers to messages we then own. Each message's
            // data is valid until it's released, which follows the copy.
            let count = unsafe {
                (self.receive_messages)(sockets, connection, messages.as_mut_ptr(), BATCH as i32)
            };
            if count <= 0 {
                break;
            }
            for &message in &messages[..count as usize] {
                // SAFETY: as above; `message` is one Steam just gave us.
                unsafe {
                    let head = &*message;
                    if !head.data.is_null() && head.size > 0 {
                        packets.push(
                            std::slice::from_raw_parts(head.data, head.size as usize).to_vec(),
                        );
                    }
                    (self.release_message)(message);
                }
            }
            if (count as usize) < BATCH {
                break;
            }
        }
        packets
    }

    /// What Steam says of `connection`: its state, peer, listen socket and
    /// why it ended.
    pub(crate) fn connection_info(
        &self,
        sockets: Interface,
        connection: u32,
    ) -> Option<(i32, u64, u32, String)> {
        let mut info = ConnectionInfo::empty();
        // SAFETY: `sockets` is ISteamNetworkingSockets; `info` is a whole
        // SteamNetConnectionInfo_t for Steam to fill.
        unsafe {
            if !(self.connection_info)(sockets, connection, &mut info) {
                return None;
            }
            let mut identity = info.identity;
            let peer = (self.identity_steam_id)(&mut identity);
            let end_debug = info.end_debug;
            let mut debug = end_debug;
            debug[127] = 0;
            Some((info.state, peer, info.listen_socket, text(debug.as_ptr())))
        }
    }

    pub(crate) fn launch_command_line(&self, apps: Interface) -> String {
        let mut buffer = vec![0 as c_char; 1024];
        // SAFETY: `apps` is ISteamApps; Steam writes at most the length
        // given, NUL-terminated.
        let written =
            unsafe { (self.launch_command_line)(apps, buffer.as_mut_ptr(), buffer.len() as i32) };
        if written <= 0 {
            return String::new();
        }
        *buffer.last_mut().unwrap() = 0;
        text(buffer.as_ptr())
    }
}

/// Tells Steam which game this is when it isn't started by Steam (a
/// project run in the player), as Steam itself does when it starts a game:
/// the `SteamAppId` environment variable, read by `SteamAPI_InitFlat`.
pub(crate) fn set_app_id_for_this_process(app_id: u32) {
    // SAFETY: called on the main thread while Steam starts, before init
    // and before any thread that could read the environment at the same
    // time is started by this crate. The player starts Steam before its
    // window, renderer and audio threads.
    unsafe { std::env::set_var("SteamAppId", app_id.to_string()) };
}
