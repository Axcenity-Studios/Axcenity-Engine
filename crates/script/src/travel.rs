//! `game:GetService("TravelService")` (Roblox parity RP-04): a game's
//! server Scripts send players to another room of a multi-room server, or
//! to another server, with data for the room they arrive in.
//!
//! - `MoveToRoom(player, room?, data?)`: to the room `room` names (a room's
//!   ID, `"new"` for a new one, nil or `"any"` for any with a seat), with
//!   `data` (anything `HttpService:JSONEncode` takes, up to
//!   [`MAX_ARRIVAL_BYTES`]) for that room's `GetArrivalData`. The data
//!   never passes through the player's device, so it can be trusted.
//! - `SendToServer(player, link)`: to another server, by its join link. The
//!   device leaves and joins with a token of its own. Data for that server
//!   goes through `DatabaseService`, which a game's servers share.
//! - `GetArrivalData(player)`: what the room the player came from gave
//!   `MoveToRoom`, or nil.
//! - `MoveFailed(player, reason)` fires when a move can't be made (the room
//!   is full, there's no such room, this server has no rooms, a bad link);
//!   the player stays.
//!
//! As with `ReplayService`, scripts don't move anyone themselves: each call
//! queues a [`TravelRequest`] for the host's network step.

use std::collections::{BTreeSet, HashMap};

use axcenity_core::{ClassName, InstanceId};
use mlua::{FromLua, IntoLua, Lua, MetaMethod, UserData, UserDataMethods};

use crate::events::{LuaSignal, Owner};
use crate::instance::{LuaInstance, world};
use crate::sides;
use crate::types::type_name;

/// The service's name, as `GetService` takes it and its signal's owner.
pub const TRAVEL_SERVICE: &str = "TravelService";

/// The most arrival data a move carries, as JSON text.
pub const MAX_ARRIVAL_BYTES: usize = 64 * 1024;

/// What a Script asked of travel, for the host to do.
#[derive(Clone, Debug, PartialEq)]
pub enum TravelRequest {
    /// `MoveToRoom`: `to` as a room request's text (empty for any room,
    /// `new`, or a room's ID), and the data as JSON text.
    Room {
        player: InstanceId,
        to: String,
        data: Option<String>,
    },
    /// `SendToServer`: the server's join link.
    Server { player: InstanceId, link: String },
}

#[derive(Default)]
struct TravelState {
    requests: Vec<TravelRequest>,
    /// Each player's arrival data, as JSON text.
    arrivals: HashMap<InstanceId, String>,
}

fn with_state<T>(lua: &Lua, f: impl FnOnce(&mut TravelState) -> T) -> T {
    if lua.app_data_ref::<TravelState>().is_none() {
        lua.set_app_data(TravelState::default());
    }
    let mut state = lua.app_data_mut::<TravelState>().expect("set just above");
    f(&mut state)
}

/// The requests waiting, oldest first.
pub(crate) fn take_requests(lua: &Lua) -> Vec<TravelRequest> {
    lua.app_data_mut::<TravelState>()
        .map(|mut state| std::mem::take(&mut state.requests))
        .unwrap_or_default()
}

/// `player` arrived carrying `data` (JSON text), or nothing.
pub(crate) fn set_arrival(lua: &Lua, player: InstanceId, data: Option<String>) {
    with_state(lua, |state| match data {
        Some(data) => {
            state.arrivals.insert(player, data);
        }
        None => {
            state.arrivals.remove(&player);
        }
    });
}

fn player_arg(lua: &Lua, method: &str, value: &mlua::Value) -> mlua::Result<InstanceId> {
    if let Ok(LuaInstance(id)) = LuaInstance::from_lua(value.clone(), lua)
        && world(lua)?
            .get(id)
            .is_some_and(|i| i.class() == ClassName::Player)
    {
        return Ok(id);
    }
    Err(mlua::Error::runtime(format!(
        "TravelService:{method} needs a Player first, such as one from Players.PlayerAdded, \
         not a {}",
        type_name(lua, value)
    )))
}

/// `MoveToRoom`'s room: nil (any room) or text.
fn room_arg(lua: &Lua, value: &mlua::Value) -> mlua::Result<String> {
    match value {
        mlua::Value::Nil => Ok(String::new()),
        mlua::Value::String(text) => {
            let text = text.to_string_lossy();
            if text.len() > 128 {
                return Err(mlua::Error::runtime(
                    "TravelService:MoveToRoom's room is a room's ID, \"new\" or \"any\" (at most \
                     128 characters)",
                ));
            }
            Ok(text.trim().to_owned())
        }
        other => Err(mlua::Error::runtime(format!(
            "TravelService:MoveToRoom's room is a room's ID, \"new\", \"any\" or nil, not a {}",
            type_name(lua, other)
        ))),
    }
}

/// `MoveToRoom`'s data as JSON text, or `None` for nil.
fn data_arg(lua: &Lua, value: &mlua::Value) -> mlua::Result<Option<String>> {
    if matches!(value, mlua::Value::Nil) {
        return Ok(None);
    }
    let json = crate::http::to_json(lua, value, &mut BTreeSet::new()).map_err(|err| {
        mlua::Error::runtime(format!(
            "TravelService:MoveToRoom's data must be what JSONEncode takes: {err}"
        ))
    })?;
    let text = json.to_string();
    if text.len() > MAX_ARRIVAL_BYTES {
        return Err(mlua::Error::runtime(format!(
            "TravelService:MoveToRoom's data is {} bytes as JSON; at most {MAX_ARRIVAL_BYTES}",
            text.len()
        )));
    }
    Ok(Some(text))
}

/// `TravelService`, as Scripts see it.
#[derive(Clone, Copy)]
pub struct LuaTravelService;

impl UserData for LuaTravelService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method(
            "MoveToRoom",
            |lua, _, (player, room, data): (mlua::Value, mlua::Value, mlua::Value)| {
                sides::check(lua, TRAVEL_SERVICE)?;
                let player = player_arg(lua, "MoveToRoom", &player)?;
                let to = room_arg(lua, &room)?;
                let data = data_arg(lua, &data)?;
                with_state(lua, |state| {
                    state
                        .requests
                        .push(TravelRequest::Room { player, to, data })
                });
                Ok(())
            },
        );
        methods.add_method(
            "SendToServer",
            |lua, _, (player, link): (mlua::Value, mlua::Value)| {
                sides::check(lua, TRAVEL_SERVICE)?;
                let player = player_arg(lua, "SendToServer", &player)?;
                let link = match &link {
                    mlua::Value::String(text) if !text.to_string_lossy().trim().is_empty() => {
                        text.to_string_lossy().trim().to_owned()
                    }
                    other => {
                        return Err(mlua::Error::runtime(format!(
                            "TravelService:SendToServer needs the server's join link (text), \
                             not a {}",
                            type_name(lua, other)
                        )));
                    }
                };
                with_state(lua, |state| {
                    state.requests.push(TravelRequest::Server { player, link })
                });
                Ok(())
            },
        );
        methods.add_method("GetArrivalData", |lua, _, player: mlua::Value| {
            sides::check(lua, TRAVEL_SERVICE)?;
            let player = player_arg(lua, "GetArrivalData", &player)?;
            let Some(text) = with_state(lua, |state| state.arrivals.get(&player).cloned()) else {
                return Ok(mlua::Value::Nil);
            };
            let json: serde_json::Value = serde_json::from_str(&text)
                .map_err(|err| mlua::Error::runtime(format!("arrival data: {err}")))?;
            crate::http::from_json(lua, &json)
        });
        methods.add_meta_method(MetaMethod::Index, |lua, _, key: mlua::Value| {
            let name = match &key {
                mlua::Value::String(text) => text.to_string_lossy(),
                other => type_name(lua, other).to_string(),
            };
            match name.as_str() {
                "MoveFailed" => {
                    LuaSignal::named(Owner::Service(TRAVEL_SERVICE), "MoveFailed").into_lua(lua)
                }
                "Name" | "ClassName" => Ok(mlua::Value::String(lua.create_string(TRAVEL_SERVICE)?)),
                _ => Err(mlua::Error::runtime(format!(
                    "TravelService has no {name}; it has MoveToRoom, SendToServer, \
                     GetArrivalData and MoveFailed"
                ))),
            }
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok(TRAVEL_SERVICE));
    }
}
