//! The two sides of a game: Scripts run on the server, LocalScripts on the
//! player's side (the client). Each side has its own Lua interpreter, so
//! they share no globals, and they talk only through RemoteEvents.
//!
//! Some APIs only make sense on one side, such as reading the keyboard.
//! [`SIDE_ONLY_APIS`] lists them with a message for using one on the wrong
//! side. Scripts get that message as an error, and the editor shows it as a
//! warning before the game even runs.

use axcenity_core::{ClassName, renames};
use mlua::Lua;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Where Scripts run. One per game.
    Server,
    /// Where LocalScripts run: the player's device.
    Client,
}

impl Side {
    /// The side a script of `class` runs on: Script on the server,
    /// LocalScript on the client. `None` for anything else.
    pub fn of_class(class: ClassName) -> Option<Side> {
        match class {
            ClassName::Script => Some(Side::Server),
            ClassName::LocalScript => Some(Side::Client),
            _ => None,
        }
    }

    /// The class of the scripts that run on this side.
    pub fn script_class(self) -> ClassName {
        match self {
            Side::Server => ClassName::Script,
            Side::Client => ClassName::LocalScript,
        }
    }

    fn other(self) -> Side {
        match self {
            Side::Server => Side::Client,
            Side::Client => Side::Server,
        }
    }

    fn place(self) -> &'static str {
        match self {
            Side::Server => "the server",
            Side::Client => "the player's side",
        }
    }
}

/// An API that only works on one side.
pub struct SideOnlyApi {
    /// What scripts write to use it, such as `InputService`.
    pub name: &'static str,
    /// The side it works on.
    pub side: Side,
    /// Finishes "... only works in a LocalScript, because".
    because: &'static str,
    /// What to do instead on the other side.
    instead: &'static str,
}

impl SideOnlyApi {
    /// What's wrong and what to do instead, for using it on the other side.
    pub fn message(&self) -> String {
        let wrong = self.side.other();
        format!(
            "{} only works in a {}, because {}. This is a {}, which runs on {}: {}.",
            self.name,
            self.side.script_class(),
            self.because,
            wrong.script_class(),
            wrong.place(),
            self.instead
        )
    }
}

/// Every API that only works on one side.
pub const SIDE_ONLY_APIS: &[SideOnlyApi] = &[
    SideOnlyApi {
        name: "InputService",
        side: Side::Client,
        because: "input comes from the player's keyboard",
        instead: "read the input in a ClientScript, and send it to the server with a NetworkEvent's FireServer",
    },
    SideOnlyApi {
        name: "ActionService",
        side: Side::Client,
        because: "its actions come from the player's keyboard, mouse and controllers",
        instead: "bind the action in a ClientScript, and send it to the server with a NetworkEvent's FireServer",
    },
    SideOnlyApi {
        name: "CurrentCamera",
        side: Side::Client,
        because: "each player has their own camera",
        instead: "move the camera from a ClientScript",
    },
    SideOnlyApi {
        name: "LocalPlayer",
        side: Side::Client,
        because: "it's the player whose device runs the script",
        instead: "OnServerEvent handlers get the player who sent the message as their first argument",
    },
    SideOnlyApi {
        name: "GetMouse",
        side: Side::Client,
        because: "the mouse belongs to the player's device",
        instead: "read the mouse in a ClientScript, and send what it points at to the server with a NetworkEvent's FireServer",
    },
    SideOnlyApi {
        name: "FireServer",
        side: Side::Client,
        because: "it sends a message from the player's side to the server",
        instead: "to reach ClientScripts, use FireClient or FireAllClients",
    },
    SideOnlyApi {
        name: "OnClientEvent",
        side: Side::Client,
        because: "it receives what Scripts send to the player",
        instead: "use OnServerEvent to receive what ClientScripts send",
    },
    SideOnlyApi {
        name: "InvokeServer",
        side: Side::Client,
        because: "it asks the server from the player's side",
        instead: "a Script can call a function on its own side directly, or use a ScriptFunction's Invoke",
    },
    SideOnlyApi {
        name: "OnClientInvoke",
        side: Side::Client,
        because: "it answers what Scripts ask the player with InvokeClient",
        instead: "set OnServerInvoke to answer what ClientScripts ask",
    },
    SideOnlyApi {
        name: "BeforeRender",
        side: Side::Client,
        because: "frames are drawn on the player's screen",
        instead: "use RunService.Update or BeforePhysics, which fire every frame on both sides",
    },
    SideOnlyApi {
        name: "BindToRenderStep",
        side: Side::Client,
        because: "frames are drawn on the player's screen",
        instead: "connect to RunService.Update or BeforePhysics, which fire every frame on both sides",
    },
    SideOnlyApi {
        name: "UnbindFromRenderStep",
        side: Side::Client,
        because: "functions are only bound to the render step on the player's side",
        instead: "disconnect the Update or BeforePhysics connection instead",
    },
    SideOnlyApi {
        name: "UserGameSettings",
        side: Side::Client,
        because: "graphics settings belong to the player's computer",
        instead: "change them from a ClientScript, such as one behind a settings menu",
    },
    SideOnlyApi {
        name: "XRService",
        side: Side::Client,
        because: "a VR headset is on the player's own head",
        instead: "read the head and hands in a ClientScript and send what the server needs through a NetworkEvent",
    },
    SideOnlyApi {
        name: "MenuIsOpen",
        side: Side::Client,
        because: "the game menu is on the player's screen",
        instead: "send a NetworkEvent to the player with FireClient, and open or close the menu from a ClientScript that listens",
    },
    SideOnlyApi {
        name: "TouchControlsEnabled",
        side: Side::Client,
        because: "the touch controls are on the player's screen",
        instead: "send a NetworkEvent to the player with FireClient, and set it from a ClientScript that listens",
    },
    SideOnlyApi {
        name: "EditTouchControls",
        side: Side::Client,
        because: "the touch controls are on the player's screen",
        instead: "call it from a ClientScript, such as one behind a settings menu",
    },
    SideOnlyApi {
        name: "LeaveGame",
        side: Side::Client,
        because: "it ends the game on the player's own device",
        instead: "to remove a player, call Kick on their Player",
    },
    SideOnlyApi {
        name: "RemoveDefaultLoadingScreen",
        side: Side::Client,
        because: "the loading screen is on the player's screen",
        instead: "send a NetworkEvent to the player with FireClient, and call it from a ClientScript that listens",
    },
    SideOnlyApi {
        name: "FireClient",
        side: Side::Server,
        because: "it sends a message from the server to a player",
        instead: "to reach Scripts, use FireServer",
    },
    SideOnlyApi {
        name: "FireAllClients",
        side: Side::Server,
        because: "it sends a message from the server to every player",
        instead: "to reach Scripts, use FireServer",
    },
    SideOnlyApi {
        name: "InvokeClient",
        side: Side::Server,
        because: "it asks a player's device from the server",
        instead: "a ClientScript can call a function on its own side directly, or use a ScriptFunction's Invoke",
    },
    SideOnlyApi {
        name: "OnServerInvoke",
        side: Side::Server,
        because: "it answers what ClientScripts ask with InvokeServer",
        instead: "call InvokeServer from a ClientScript to ask the server",
    },
    SideOnlyApi {
        name: "LoadCharacter",
        side: Side::Server,
        because: "the server gives each player their character",
        instead: "ask the server with a NetworkEvent's FireServer, and call it there",
    },
    SideOnlyApi {
        name: "SendMessage",
        side: Side::Client,
        because: "a message is sent by the player on a device",
        instead: "use DisplaySystemMessage to show one from the server",
    },
    SideOnlyApi {
        name: "OnIncomingMessage",
        side: Side::Server,
        because: "the server decides what every player sees",
        instead: "set it in a Script",
    },
    SideOnlyApi {
        name: "Kick",
        side: Side::Server,
        because: "only the server can take a player out of the game",
        instead: "ask the server with a NetworkEvent's FireServer, and call it there",
    },
    SideOnlyApi {
        name: "SetNetworkOwner",
        side: Side::Server,
        because: "the server decides which device simulates each part",
        instead: "ask the server with a NetworkEvent's FireServer, and call it there",
    },
    SideOnlyApi {
        name: "GetNetworkOwner",
        side: Side::Server,
        because: "the server decides which device simulates each part",
        instead: "ask the server with a NetworkFunction's InvokeServer",
    },
    SideOnlyApi {
        name: "SetNetworkOwnershipAuto",
        side: Side::Server,
        because: "the server decides which device simulates each part",
        instead: "ask the server with a NetworkEvent's FireServer, and call it there",
    },
    SideOnlyApi {
        name: "GetNetworkOwnershipAuto",
        side: Side::Server,
        because: "the server decides which device simulates each part",
        instead: "ask the server with a NetworkFunction's InvokeServer",
    },
    SideOnlyApi {
        name: "ShieldService",
        side: Side::Server,
        because: "Shield's exceptions, orders and evidence belong to the server, and a player's \
                  device is never trusted with them",
        instead: "send what happened to the server with a NetworkEvent's FireServer, and decide \
                  there",
    },
    SideOnlyApi {
        name: "HttpService:Request",
        side: Side::Server,
        because: "HTTP requests go out from the game's server to the hosts its allowlist names, \
                  and a player's device is never trusted with that",
        instead: "ask the server with a NetworkFunction's InvokeServer, and make the request \
                  there",
    },
    SideOnlyApi {
        name: "HubService",
        side: Side::Server,
        because: "it's the game's servers talking to each other, which a player's device is never \
                  part of",
        instead: "ask the server with a NetworkEvent's FireServer, and publish there",
    },
    SideOnlyApi {
        name: "DatabaseService",
        side: Side::Server,
        because: "a game's lasting data is shared by its servers, and a player's device is \
                  never trusted with it",
        instead: "ask the server with a NetworkFunction's InvokeServer, and read or write it \
                  there",
    },
    SideOnlyApi {
        name: "TravelService",
        side: Side::Server,
        because: "the server decides where its players go, and a player's device is never \
                  trusted to move itself between rooms or servers",
        instead: "ask the server with a NetworkEvent's FireServer, and move the player there",
    },
    SideOnlyApi {
        name: "OnServerEvent",
        side: Side::Server,
        because: "it receives what ClientScripts send to the server",
        instead: "use OnClientEvent to receive what Scripts send",
    },
];

/// The side-only API called `name`, if it is one. An old name, such as
/// `UserInputService`, finds the API by its name now (`InputService`).
pub fn side_only(name: &str) -> Option<&'static SideOnlyApi> {
    let name = renames::service(name)
        .or_else(|| renames::run_service(name))
        .unwrap_or(name);
    SIDE_ONLY_APIS.iter().find(|api| api.name == name)
}

/// Fails with the API's message if `name` is a side-only API for the other
/// side than the one `lua` runs. Every other name passes.
pub(crate) fn check(lua: &Lua, name: &str) -> mlua::Result<()> {
    let Some(api) = side_only(name) else {
        return Ok(());
    };
    // Each interpreter keeps its side in its app data (see `context.rs`).
    let side = lua.app_data_ref::<Side>().map(|side| *side);
    if side == Some(api.side) {
        Ok(())
    } else {
        Err(mlua::Error::runtime(api.message()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_name_both_kinds_of_script_and_what_to_do() {
        let message = side_only("InputService").unwrap().message();
        assert_eq!(
            message,
            "InputService only works in a ClientScript, because input comes from the \
             player's keyboard. This is a Script, which runs on the server: read the input in \
             a ClientScript, and send it to the server with a NetworkEvent's FireServer."
        );
        let message = side_only("OnServerEvent").unwrap().message();
        assert!(
            message.starts_with("OnServerEvent only works in a Script")
                && message.contains("This is a ClientScript, which runs on the player's side"),
            "{message}"
        );
    }
}
