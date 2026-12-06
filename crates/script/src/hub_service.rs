//! `game:GetService("HubService")` (Roblox parity RP-03): a game's servers
//! talking to each other through the hub (`axcenity_hub`). Server only.
//!
//! - `Publish(topic, data)` sends `data` (anything `JSONEncode` takes, up
//!   to 64 KB) to every server subscribed to `topic`, this one included.
//! - `Subscribe(topic, function(data, info) end)` hears them; `info` has
//!   `From` (the server's name) and `Sent` (seconds since 1970). It gives a
//!   Connection to `Disconnect`.
//! - `SetPresence(key, data, seconds?)`, `RemovePresence(key)`,
//!   `GetPresence(key)` and `GetAllPresence()`: values every server sees,
//!   such as where a player is. One goes when its time runs out, when it's
//!   removed, or when the server that set it stops. `PresenceChanged(key,
//!   data)` fires on each change.
//!
//! Sending never waits: it goes at once. Subscriptions and this server's
//! presence are sent again when a lost hub is reached again; messages
//! published meanwhile are lost. What the hub says arrives in [`poll`],
//! each frame.
//! The host gives the link with `ScriptRuntime::set_hub`; without one,
//! the server talks only to itself.

use std::collections::{BTreeMap, BTreeSet};

use axcenity_hub::{Event as HubEvent, HubClient, Presence, Request};
use mlua::{IntoLua, Lua, MetaMethod, Table, UserData, UserDataMethods, Value};

use crate::events::{self, Event, LuaSignal, Owner};
use crate::http::{from_json, to_json};
use crate::sides;
use crate::types::type_name;

/// The service's name, as `GetService` takes it and its signals' owner.
pub const HUB_SERVICE: &str = "HubService";

/// The owner of each topic's signal, by the topic's number.
const TOPIC: &str = "HubTopic";

/// The server side's link to the hub, and the presence it knows.
pub(crate) struct HubLink {
    client: Option<HubClient>,
    name: String,
    presence: BTreeMap<String, Presence>,
}

impl Default for HubLink {
    fn default() -> Self {
        HubLink {
            client: None,
            name: "this server".to_owned(),
            presence: BTreeMap::new(),
        }
    }
}

impl HubLink {
    /// The client, made on first use when the host gave none: a hub of
    /// this server's own.
    fn client(&mut self) -> &HubClient {
        let name = self.name.clone();
        self.client
            .get_or_insert_with(|| axcenity_hub::Hub::new().connect(&name))
    }

    /// Sends memory store call `id` (RP-03b); its answer comes in
    /// [`poll`]. A hub that can't be reached now is an error at once.
    pub(crate) fn call(&mut self, id: u64, call: axcenity_hub::Call) -> mlua::Result<()> {
        let client = self.client();
        if !client.is_connected() {
            return Err(mlua::Error::runtime("the hub can't be reached now"));
        }
        client
            .send(Request::Call { id, call })
            .map_err(|err| mlua::Error::runtime(err.to_string()))
    }
}

/// Uses `client` (named `name` to other servers) from now on.
pub(crate) fn set(lua: &Lua, client: Option<HubClient>, name: &str) {
    if lua.app_data_ref::<HubLink>().is_none() {
        lua.set_app_data(HubLink::default());
    }
    let mut link = lua.app_data_mut::<HubLink>().expect("set just above");
    link.client = client;
    link.name = name.to_owned();
    link.presence.clear();
}

pub(crate) fn with_link<T>(lua: &Lua, f: impl FnOnce(&mut HubLink) -> T) -> T {
    if lua.app_data_ref::<HubLink>().is_none() {
        lua.set_app_data(HubLink::default());
    }
    let mut link = lua.app_data_mut::<HubLink>().expect("set just above");
    f(&mut link)
}

fn send(lua: &Lua, method: &str, request: Request) -> mlua::Result<()> {
    with_link(lua, |link| link.client().send(request))
        .map_err(|err| mlua::Error::runtime(format!("HubService:{method}: {err}")))
}

fn text(lua: &Lua, method: &str, what: &str, value: &Value) -> mlua::Result<String> {
    match value {
        Value::String(text) => Ok(text.to_string_lossy()),
        other => Err(mlua::Error::runtime(format!(
            "HubService:{method} needs {what} (text), not a {}",
            type_name(lua, other)
        ))),
    }
}

fn json(lua: &Lua, method: &str, value: &Value) -> mlua::Result<axcenity_hub::Json> {
    to_json(lua, value, &mut BTreeSet::new()).map_err(|err| {
        mlua::Error::runtime(format!(
            "HubService:{method}'s data must be what JSONEncode takes: {err}"
        ))
    })
}

fn info(lua: &Lua, pairs: &[(&str, Value)]) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    for (name, value) in pairs {
        table.raw_set(*name, value.clone())?;
    }
    Ok(table)
}

fn presence_info(lua: &Lua, presence: &Presence) -> mlua::Result<Table> {
    info(
        lua,
        &[
            (
                "Server",
                Value::String(lua.create_string(&presence.server)?),
            ),
            (
                "Expires",
                presence
                    .expires
                    .map_or(Value::Nil, |ms| Value::Number(ms as f64 / 1000.0)),
            ),
        ],
    )
}

/// Takes in what the hub said: messages fire their topics' handlers,
/// presence changes update what's known and fire `PresenceChanged`.
pub(crate) fn poll(lua: &Lua) {
    let Some(events) = lua
        .app_data_mut::<HubLink>()
        .and_then(|link| link.client.as_ref().map(HubClient::poll))
    else {
        return;
    };
    for event in events {
        // Data that left a server as JSON always reads back.
        let _ = take(lua, event);
    }
    crate::hub_memory::time_out(lua);
}

fn take(lua: &Lua, event: HubEvent) -> mlua::Result<()> {
    let event_is_lost = matches!(event, HubEvent::Lost);
    match event {
        HubEvent::Reply { id, answer } => crate::hub_memory::answer(lua, id, answer),
        HubEvent::Reset | HubEvent::Lost => {
            if event_is_lost {
                // What it was asked won't be answered.
                crate::hub_memory::fail_all(lua, "the hub was lost before it answered");
            }
            let gone: Vec<String> = with_link(lua, |link| {
                std::mem::take(&mut link.presence).into_keys().collect()
            });
            for key in gone {
                events::fire(
                    lua,
                    Owner::Service(HUB_SERVICE),
                    "PresenceChanged",
                    (key, Value::Nil),
                );
            }
        }
        HubEvent::Message {
            topic,
            data,
            from,
            sent,
        } => {
            let Some(id) = events::known_name_id(lua, &topic) else {
                return Ok(());
            };
            let data = from_json(lua, &data)?;
            let info = info(
                lua,
                &[
                    ("From", Value::String(lua.create_string(&from)?)),
                    ("Sent", Value::Number(sent as f64 / 1000.0)),
                ],
            )?;
            events::fire_event(
                lua,
                Owner::Object(TOPIC, u64::from(id)),
                Event::Named("Message"),
                (data, info),
            );
        }
        HubEvent::Presence { key, presence } => {
            let data = match &presence {
                Some(presence) => from_json(lua, &presence.data)?,
                None => Value::Nil,
            };
            with_link(lua, |link| match presence {
                Some(presence) => {
                    link.presence.insert(key.clone(), presence);
                }
                None => {
                    link.presence.remove(&key);
                }
            });
            events::fire(
                lua,
                Owner::Service(HUB_SERVICE),
                "PresenceChanged",
                (key, data),
            );
        }
    }
    Ok(())
}

/// `HubService`, as Scripts see it.
#[derive(Clone, Copy)]
pub struct LuaHubService;

impl UserData for LuaHubService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("Publish", |lua, _, (topic, data): (Value, Value)| {
            sides::check(lua, HUB_SERVICE)?;
            let topic = text(lua, "Publish", "a topic", &topic)?;
            let data = json(lua, "Publish", &data)?;
            send(lua, "Publish", Request::Publish { topic, data })
        });
        methods.add_method("Subscribe", |lua, _, (topic, callback): (Value, Value)| {
            sides::check(lua, HUB_SERVICE)?;
            let topic = text(lua, "Subscribe", "a topic", &topic)?;
            send(
                lua,
                "Subscribe",
                Request::Subscribe {
                    topic: topic.clone(),
                },
            )?;
            let signal = LuaSignal {
                owner: Owner::Object(TOPIC, u64::from(events::name_id(lua, &topic))),
                event: Event::Named("Message"),
            };
            events::connect(lua, &signal, "HubService:Subscribe", callback, false)
        });
        methods.add_method(
            "SetPresence",
            |lua, _, (key, data, seconds): (Value, Value, Option<f64>)| {
                sides::check(lua, HUB_SERVICE)?;
                let key = text(lua, "SetPresence", "a key", &key)?;
                if matches!(data, Value::Nil) {
                    return Err(mlua::Error::runtime(
                        "HubService:SetPresence needs data; to take a key away, use RemovePresence",
                    ));
                }
                let data = json(lua, "SetPresence", &data)?;
                send(
                    lua,
                    "SetPresence",
                    Request::SetPresence { key, data, seconds },
                )
            },
        );
        methods.add_method("RemovePresence", |lua, _, key: Value| {
            sides::check(lua, HUB_SERVICE)?;
            let key = text(lua, "RemovePresence", "a key", &key)?;
            send(lua, "RemovePresence", Request::RemovePresence { key })
        });
        methods.add_method("GetPresence", |lua, _, key: Value| {
            sides::check(lua, HUB_SERVICE)?;
            let key = text(lua, "GetPresence", "a key", &key)?;
            let now = axcenity_hub::now();
            let Some(presence) = with_link(lua, |link| {
                link.presence
                    .get(&key)
                    .filter(|p| p.expires.is_none_or(|at| at > now))
                    .cloned()
            }) else {
                return Ok((Value::Nil, Value::Nil));
            };
            Ok((
                from_json(lua, &presence.data)?,
                Value::Table(presence_info(lua, &presence)?),
            ))
        });
        methods.add_method("GetSortedMap", |lua, _, name: Value| {
            crate::hub_memory::sorted_map(lua, &name)
        });
        methods.add_method(
            "GetQueue",
            |lua, _, (name, hidden): (Value, Option<f64>)| {
                crate::hub_memory::queue(lua, &name, hidden)
            },
        );
        methods.add_method("GetAllPresence", |lua, _, ()| {
            sides::check(lua, HUB_SERVICE)?;
            let now = axcenity_hub::now();
            let all: Vec<(String, axcenity_hub::Json)> = with_link(lua, |link| {
                link.presence
                    .iter()
                    .filter(|(_, p)| p.expires.is_none_or(|at| at > now))
                    .map(|(key, p)| (key.clone(), p.data.clone()))
                    .collect()
            });
            let table = lua.create_table()?;
            for (key, data) in all {
                table.raw_set(key, from_json(lua, &data)?)?;
            }
            Ok(table)
        });
        methods.add_meta_method(MetaMethod::Index, |lua, _, key: Value| {
            let name = match &key {
                Value::String(text) => text.to_string_lossy(),
                other => type_name(lua, other).to_string(),
            };
            match name.as_str() {
                "PresenceChanged" => {
                    LuaSignal::named(Owner::Service(HUB_SERVICE), "PresenceChanged").into_lua(lua)
                }
                "ServerName" => {
                    let name = with_link(lua, |link| link.name.clone());
                    Ok(Value::String(lua.create_string(name)?))
                }
                "IsConnected" => Ok(Value::Boolean(with_link(lua, |link| {
                    link.client().is_connected()
                }))),
                "Name" | "ClassName" => Ok(Value::String(lua.create_string(HUB_SERVICE)?)),
                _ => Err(mlua::Error::runtime(format!(
                    "HubService has no {name}; it has Publish, Subscribe, SetPresence, \
                     RemovePresence, GetPresence, GetAllPresence, GetSortedMap, GetQueue, \
                     PresenceChanged, ServerName and IsConnected"
                ))),
            }
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok(HUB_SERVICE));
    }
}
