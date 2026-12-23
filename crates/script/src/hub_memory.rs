//! `HubService:GetSortedMap(name)` and `HubService:GetQueue(name)`
//! (Roblox parity RP-03b): the hub's memory store, which every server of
//! the game shares, for data that changes fast and needn't last.
//!
//! - A `SortedMap`: `Get(key)`, `Set(key, value, seconds, sortKey?)`,
//!   `Update(key, change, seconds)` (read, change, write only if no other
//!   server wrote in between, else again), `Remove(key)` and
//!   `GetRange(direction, count, after?)`, in sort key order a page at a
//!   time.
//! - A `Queue`: `Add(value, seconds, priority?)`, `Read(count,
//!   waitSeconds?)` (hides what it took for the queue's hidden time and
//!   gives a read ID) and `Remove(readId)` once it's done; items not
//!   removed come back.
//!
//! Each call pauses the script until the hub answers, as `DatabaseService`
//! does: the Lua in [`CALLS`] yields, and [`answer`] resumes it when the
//! hub's reply arrives. A call the hub doesn't answer in
//! [`CALL_TIMEOUT`] (or that was waiting when the hub was lost) is an
//! error at the script's line.

use std::collections::BTreeMap;
use std::time::Duration;
use web_time::Instant;

use axcenity_core::InstanceId;
use axcenity_hub::{Answer, Call, Entry, SortKey};
use mlua::{
    Function, IntoLua, Lua, MetaMethod, MultiValue, Table, Thread, UserData, UserDataMethods, Value,
};

use crate::hub_service::HUB_SERVICE;
use crate::scheduler;
use crate::sides;

/// How long a call waits for the hub before it's an error.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a queue hides what a read took, unless `GetQueue` is told.
pub const DEFAULT_HIDDEN_SECONDS: f64 = 30.0;

/// How many times `Update` reads and writes again when another server
/// wrote in between.
pub const UPDATE_TRIES: u32 = 10;

/// A sorted map from `GetSortedMap`.
#[derive(Clone)]
pub struct LuaSortedMap {
    name: String,
}

/// A queue from `GetQueue`.
#[derive(Clone)]
pub struct LuaQueue {
    name: String,
    hidden: f64,
}

pub(crate) fn sorted_map(lua: &Lua, name: &Value) -> mlua::Result<LuaSortedMap> {
    sides::check(lua, HUB_SERVICE)?;
    Ok(LuaSortedMap {
        name: name_of(lua, "GetSortedMap", "a map name", name)?,
    })
}

pub(crate) fn queue(lua: &Lua, name: &Value, hidden: Option<f64>) -> mlua::Result<LuaQueue> {
    sides::check(lua, HUB_SERVICE)?;
    let hidden = hidden.unwrap_or(DEFAULT_HIDDEN_SECONDS);
    if !(hidden > 0.0 && hidden <= axcenity_hub::MAX_HIDDEN_SECONDS) {
        return Err(mlua::Error::runtime(format!(
            "HubService:GetQueue: a read hides items for more than 0 and at most {} seconds",
            axcenity_hub::MAX_HIDDEN_SECONDS
        )));
    }
    Ok(LuaQueue {
        name: name_of(lua, "GetQueue", "a queue name", name)?,
        hidden,
    })
}

fn name_of(lua: &Lua, method: &str, what: &str, value: &Value) -> mlua::Result<String> {
    let name = match value {
        Value::String(text) => text.to_str()?.to_owned(),
        Value::Integer(n) => n.to_string(),
        Value::Number(n) if n.fract() == 0.0 => (*n as i64).to_string(),
        other => {
            return Err(mlua::Error::runtime(format!(
                "HubService:{method} needs {what} (text), not a {}",
                crate::types::type_name(lua, other)
            )));
        }
    };
    if name.is_empty() || name.len() > axcenity_hub::MAX_NAME_BYTES {
        return Err(mlua::Error::runtime(format!(
            "HubService:{method}: {what} must be 1 to {} bytes of text",
            axcenity_hub::MAX_NAME_BYTES
        )));
    }
    Ok(name)
}

/// The scripts paused in a call, by the call's ID.
#[derive(Default)]
struct Waiting {
    next: u64,
    calls: BTreeMap<u64, Paused>,
}

struct Paused {
    thread: Thread,
    script: Option<InstanceId>,
    kind: Kind,
    since: Instant,
}

#[derive(Clone, Copy)]
enum Kind {
    Get,
    Set,
    SetIf,
    Remove,
    Range,
    Add,
    Read,
    Take,
}

/// The Lua that pauses a script in each call and makes its answer values
/// or an error at the script's line; `Update` loops over `get` and
/// `set_if` here, since it calls back into Lua, and `Read` waits here.
const CALLS: &str = r#"
local running, yield, error, ask, tries, type, tostring, wait, pcall, random = ...

local BACKOFF = 0.05
local POLL = 0.25
local updating = {}

local function finish(method, ok, ...)
    if ok then
        return ...
    end
    error(method .. ": " .. tostring((...)), 3)
end

local function call(method, kind, ...)
    local _, is_main = running()
    if is_main then
        error(method .. " can only pause a script", 3)
    end
    ask(kind, ...)
    return finish(method, yield())
end

local map = {}

function map.Get(self, key)
    local value, sortKey = call("Get", "get", self, key)
    return value, sortKey
end

function map.Set(self, key, value, seconds, sortKey)
    return call("Set", "set", self, key, value, seconds, sortKey)
end

function map.Remove(self, key)
    return call("Remove", "remove", self, key)
end

function map.GetRange(self, direction, count, after)
    return call("GetRange", "range", self, direction, count, after)
end

function map.Update(self, key, change, seconds)
    if type(change) ~= "function" then
        error("Update: give a function that takes the value and sort key and returns new ones", 2)
    end
    -- One Update of a key at a time on this server, so its scripts take
    -- turns instead of failing each other; other servers are what
    -- `set_if` is for.
    local turn = tostring(self) .. "\0" .. tostring(key)
    while updating[turn] do
        wait()
    end
    updating[turn] = true
    local function attempt()
        for attempt = 1, tries do
            local value, sortKey, version = call("Update", "get", self, key)
            local newValue, newSortKey = change(value, sortKey)
            if newValue == nil then
                return true, nil
            end
            local done = call("Update", "set_if", self, key, newValue, seconds, newSortKey, version or 0)
            if done then
                return true, newValue, newSortKey
            end
            wait(random() * BACKOFF * attempt)
        end
        return false
    end
    local ok, finished, newValue, newSortKey = pcall(attempt)
    updating[turn] = nil
    if not ok then
        error(finished, 0)
    end
    if finished and newValue == nil then
        return nil
    elseif finished then
        return newValue, newSortKey
    end
    error("Update: `" .. tostring(key) .. "` kept changing on other servers; it was tried "
        .. tries .. " times", 2)
end

local queue = {}

function queue.Add(self, value, seconds, priority)
    return call("Add", "add", self, value, seconds, priority)
end

function queue.Read(self, count, waitSeconds)
    if waitSeconds ~= nil and type(waitSeconds) ~= "number" then
        error("Read: waitSeconds must be a number", 2)
    end
    local waited = 0
    while true do
        local values, readId = call("Read", "read", self, count)
        if readId ~= nil or waitSeconds == nil or waited >= waitSeconds then
            return values, readId
        end
        waited += wait(POLL)
    end
end

function queue.Remove(self, readId)
    return call("Remove", "take", self, readId)
end

return map, queue
"#;

struct Calls {
    map: Table,
    queue: Table,
}

fn calls(lua: &Lua) -> mlua::Result<(Table, Table)> {
    if let Some(calls) = lua.app_data_ref::<Calls>() {
        return Ok((calls.map.clone(), calls.queue.clone()));
    }
    let coroutine: Table = lua.globals().raw_get("coroutine")?;
    let math: Table = lua.globals().raw_get("math")?;
    let ask = lua.create_function(|lua, args: MultiValue| ask(lua, args))?;
    let (wait, pcall) = crate::database::task_functions(lua)?;
    let (map, queue): (Table, Table) = lua.load(CALLS).set_name("=[engine]").call((
        coroutine.raw_get::<Function>("running")?,
        coroutine.raw_get::<Function>("yield")?,
        lua.globals().raw_get::<Function>("error")?,
        ask,
        UPDATE_TRIES,
        lua.globals().raw_get::<Function>("type")?,
        lua.globals().raw_get::<Function>("tostring")?,
        wait,
        pcall,
        math.raw_get::<Function>("random")?,
    ))?;
    lua.set_app_data(Calls {
        map: map.clone(),
        queue: queue.clone(),
    });
    Ok((map, queue))
}

fn member(lua: &Lua, queue: bool, member: &str) -> mlua::Result<Function> {
    sides::check(lua, HUB_SERVICE)?;
    let (maps, queues) = calls(lua)?;
    let (table, kind) = if queue {
        (queues, "Queue")
    } else {
        (maps, "SortedMap")
    };
    match table.raw_get::<Value>(member)? {
        Value::Function(function) => Ok(function),
        _ => Err(mlua::Error::runtime(format!(
            "{member} is not a valid member of a {kind}"
        ))),
    }
}

impl UserData for LuaSortedMap {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, _, name: String| {
            member(lua, false, &name)
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("SortedMap {}", this.name))
        });
    }
}

impl UserData for LuaQueue {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, _, name: String| {
            member(lua, true, &name)
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Queue {}", this.name))
        });
    }
}

fn number(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Integer(n)) => Some(*n as f64),
        Some(Value::Number(n)) => Some(*n),
        _ => None,
    }
}

fn json(lua: &Lua, value: Option<&Value>) -> mlua::Result<axcenity_hub::Json> {
    let value = value.unwrap_or(&Value::Nil);
    if value.is_nil() {
        return Err(mlua::Error::runtime(
            "the value can't be nil; to take a key away, use Remove",
        ));
    }
    crate::http::to_json(lua, value, &mut Default::default())
        .map_err(|why| mlua::Error::runtime(format!("the value {why}")))
}

fn sort_key(lua: &Lua, value: Option<&Value>) -> mlua::Result<Option<SortKey>> {
    match value {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::String(text)) => Ok(Some(SortKey::Text(text.to_str()?.to_owned()))),
        Some(Value::Integer(n)) => Ok(Some(SortKey::Number(*n as f64))),
        Some(Value::Number(n)) => Ok(Some(SortKey::Number(*n))),
        Some(other) => Err(mlua::Error::runtime(format!(
            "a sort key is a number or text, not a {}",
            crate::types::type_name(lua, other)
        ))),
    }
}

fn sort_value(lua: &Lua, sort: Option<SortKey>) -> mlua::Result<Value> {
    match sort {
        None => Ok(Value::Nil),
        Some(SortKey::Number(n)) => Ok(Value::Number(n)),
        Some(SortKey::Text(text)) => text.into_lua(lua),
    }
}

fn seconds(value: Option<&Value>) -> mlua::Result<f64> {
    number(value).ok_or_else(|| {
        mlua::Error::runtime("give how many seconds it stays, such as 60 (at most 30 days)")
    })
}

/// The map's or queue's name (and a queue's hidden time) from the `self`
/// a method was called on.
fn owner(value: Option<&Value>) -> mlua::Result<(String, f64)> {
    if let Some(Value::UserData(data)) = value {
        if let Ok(map) = data.borrow::<LuaSortedMap>() {
            return Ok((map.name.clone(), 0.0));
        }
        if let Ok(queue) = data.borrow::<LuaQueue>() {
            return Ok((queue.name.clone(), queue.hidden));
        }
    }
    Err(mlua::Error::runtime(
        "call it with a colon: map:Get(key), queue:Read(5)",
    ))
}

/// Called from [`CALLS`] with the running thread: sends the call to the
/// hub and remembers who waits for it.
fn ask(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let args: Vec<Value> = args.into_iter().collect();
    let kind = match args.first() {
        Some(Value::String(kind)) => kind.to_str()?.to_owned(),
        _ => return Err(mlua::Error::runtime("no memory store call")),
    };
    let (name, hidden) = owner(args.get(1))?;
    let key = |what: &str| name_of(lua, "SortedMap", what, args.get(2).unwrap_or(&Value::Nil));
    let (kind, call) = match kind.as_str() {
        "get" => (
            Kind::Get,
            Call::MapGet {
                map: name,
                key: key("a key")?,
            },
        ),
        "set" | "set_if" => {
            let expect = if kind == "set_if" {
                Some(number(args.get(6)).unwrap_or(0.0).max(0.0) as u64)
            } else {
                None
            };
            (
                if expect.is_some() {
                    Kind::SetIf
                } else {
                    Kind::Set
                },
                Call::MapSet {
                    map: name,
                    key: key("a key")?,
                    value: json(lua, args.get(3))?,
                    seconds: seconds(args.get(4))?,
                    sort: sort_key(lua, args.get(5))?,
                    expect,
                },
            )
        }
        "remove" => (
            Kind::Remove,
            Call::MapRemove {
                map: name,
                key: key("a key")?,
            },
        ),
        "range" => {
            let descending = match args.get(2) {
                Some(Value::String(direction)) => match &*direction.to_str()? {
                    "Ascending" => false,
                    "Descending" => true,
                    other => {
                        return Err(mlua::Error::runtime(format!(
                            "the direction is \"Ascending\" or \"Descending\", not \"{other}\""
                        )));
                    }
                },
                _ => {
                    return Err(mlua::Error::runtime(
                        "give the direction, \"Ascending\" or \"Descending\"",
                    ));
                }
            };
            let count = number(args.get(3)).ok_or_else(|| {
                mlua::Error::runtime("give how many, such as GetRange(\"Ascending\", 10)")
            })?;
            let after = match args.get(4) {
                None | Some(Value::Nil) => None,
                Some(Value::Table(after)) => {
                    let key: Value = after.raw_get("Key")?;
                    let sort: Value = after.raw_get("SortKey")?;
                    Some((
                        sort_key(lua, Some(&sort))?,
                        name_of(lua, "GetRange", "the Key to start after", &key)?,
                    ))
                }
                Some(_) => {
                    return Err(mlua::Error::runtime(
                        "start after an item: a table with its Key and SortKey, such as the last one of the page before",
                    ));
                }
            };
            (
                Kind::Range,
                Call::MapRange {
                    map: name,
                    count: count.max(0.0) as usize,
                    descending,
                    after,
                },
            )
        }
        "add" => (
            Kind::Add,
            Call::QueueAdd {
                queue: name,
                value: json(lua, args.get(2))?,
                seconds: seconds(args.get(3))?,
                priority: number(args.get(4)).unwrap_or(0.0),
            },
        ),
        "read" => {
            let count = number(args.get(2))
                .ok_or_else(|| mlua::Error::runtime("give how many, such as Read(5)"))?;
            (
                Kind::Read,
                Call::QueueRead {
                    queue: name,
                    count: count.max(0.0) as usize,
                    hidden,
                },
            )
        }
        "take" => (
            Kind::Take,
            Call::QueueRemove {
                queue: name,
                read: name_of(
                    lua,
                    "Remove",
                    "the read ID Read gave",
                    args.get(2).unwrap_or(&Value::Nil),
                )?,
            },
        ),
        other => {
            return Err(mlua::Error::runtime(format!(
                "no memory store call `{other}`"
            )));
        }
    };
    // What the hub would refuse is an error here and now.
    axcenity_hub::check_call(&call).map_err(mlua::Error::runtime)?;
    let id = next_id(lua);
    crate::hub_service::with_link(lua, |link| link.call(id, call))?;
    if lua.app_data_ref::<Waiting>().is_none() {
        lua.set_app_data(Waiting::default());
    }
    let mut waiting = lua.app_data_mut::<Waiting>().expect("set just above");
    waiting.calls.insert(
        id,
        Paused {
            thread: lua.current_thread(),
            script: scheduler::running_script(lua),
            kind,
            since: Instant::now(),
        },
    );
    Ok(())
}

fn entry_table(lua: &Lua, entry: Entry) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.raw_set("Key", entry.key)?;
    table.raw_set("Value", crate::http::from_json(lua, &entry.value)?)?;
    table.raw_set("SortKey", sort_value(lua, entry.sort)?)?;
    Ok(table)
}

/// The values a call returns for `answer`.
fn values(lua: &Lua, kind: Kind, answer: Answer) -> mlua::Result<Vec<Value>> {
    Ok(match (kind, answer) {
        (_, Answer::Refused { reason }) => return Err(mlua::Error::runtime(reason)),
        (Kind::Get, Answer::Item { entry: Some(entry) }) => vec![
            crate::http::from_json(lua, &entry.value)?,
            sort_value(lua, entry.sort)?,
            Value::Number(entry.version as f64),
        ],
        (Kind::Get, Answer::Item { entry: None }) => vec![Value::Nil, Value::Nil, Value::Nil],
        (Kind::Set, Answer::Written { .. }) => vec![],
        (Kind::SetIf, Answer::Written { .. }) => vec![Value::Boolean(true)],
        (Kind::SetIf, Answer::Conflict { .. }) => vec![Value::Boolean(false)],
        (Kind::Remove, Answer::Removed { existed }) => vec![Value::Boolean(existed)],
        (Kind::Range, Answer::Range { entries }) => {
            let list = lua.create_table()?;
            for (index, entry) in entries.into_iter().enumerate() {
                list.raw_set(index + 1, entry_table(lua, entry)?)?;
            }
            vec![Value::Table(list)]
        }
        (Kind::Add, Answer::Added) => vec![],
        (Kind::Read, Answer::Read { read, values }) => {
            let list = lua.create_table()?;
            for (index, value) in values.iter().enumerate() {
                list.raw_set(index + 1, crate::http::from_json(lua, value)?)?;
            }
            vec![
                Value::Table(list),
                read.map_or(Ok(Value::Nil), |r| r.into_lua(lua))?,
            ]
        }
        (Kind::Take, Answer::QueueRemoved { count }) => vec![Value::Number(count as f64)],
        _ => return Err(mlua::Error::runtime("the hub answered something else")),
    })
}

fn resume(lua: &Lua, paused: Paused, outcome: mlua::Result<Vec<Value>>) {
    let answer = match outcome {
        Ok(values) => {
            let mut answer = vec![Value::Boolean(true)];
            answer.extend(values);
            answer
        }
        Err(err) => vec![
            Value::Boolean(false),
            crate::errors::error_message(&err)
                .into_lua(lua)
                .unwrap_or(Value::Nil),
        ],
    };
    scheduler::resume_as(
        lua,
        &paused.thread,
        MultiValue::from_vec(answer),
        paused.script,
    );
}

fn take_waiting(lua: &Lua, which: impl Fn(u64, &Paused) -> bool) -> Vec<Paused> {
    let Some(mut waiting) = lua.app_data_mut::<Waiting>() else {
        return Vec::new();
    };
    let ids: Vec<u64> = waiting
        .calls
        .iter()
        .filter(|(id, paused)| which(**id, paused))
        .map(|(id, _)| *id)
        .collect();
    ids.into_iter()
        .filter_map(|id| waiting.calls.remove(&id))
        .collect()
}

/// The hub answered call `id`: its script goes on.
pub(crate) fn answer(lua: &Lua, id: u64, answer: Answer) {
    for paused in take_waiting(lua, |call, _| call == id) {
        let outcome = values(lua, paused.kind, answer.clone());
        resume(lua, paused, outcome);
    }
}

/// The hub was lost: no call waiting on it will be answered.
pub(crate) fn fail_all(lua: &Lua, why: &str) {
    for paused in take_waiting(lua, |_, _| true) {
        resume(lua, paused, Err(mlua::Error::runtime(why.to_owned())));
    }
}

/// Calls the hub hasn't answered in [`CALL_TIMEOUT`] are errors.
pub(crate) fn time_out(lua: &Lua) {
    let now = Instant::now();
    for paused in take_waiting(lua, |_, paused| now - paused.since >= CALL_TIMEOUT) {
        resume(
            lua,
            paused,
            Err(mlua::Error::runtime(format!(
                "the hub didn't answer in {} seconds",
                CALL_TIMEOUT.as_secs()
            ))),
        );
    }
}

/// Forgets the calls `script` waits on (it stopped).
pub(crate) fn forget_script(lua: &Lua, script: InstanceId) {
    if let Some(mut waiting) = lua.app_data_mut::<Waiting>() {
        waiting
            .calls
            .retain(|_, paused| paused.script != Some(script));
    }
}

/// Whether any script waits on the hub's memory store (tests).
pub(crate) fn busy(lua: &Lua) -> bool {
    lua.app_data_ref::<Waiting>()
        .is_some_and(|waiting| !waiting.calls.is_empty())
}

/// The next call's ID (unique in this runtime).
pub(crate) fn next_id(lua: &Lua) -> u64 {
    if lua.app_data_ref::<Waiting>().is_none() {
        lua.set_app_data(Waiting::default());
    }
    let mut waiting = lua.app_data_mut::<Waiting>().expect("set just above");
    waiting.next += 1;
    waiting.next
}
