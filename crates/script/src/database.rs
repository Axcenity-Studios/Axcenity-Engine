//! `game:GetService("DatabaseService")`: a game's lasting data, shared by
//! every server of the game (Roblox parity RP-02, ADR-0061). Server only.
//!
//! `DatabaseService:GetStore(name)` is a store of keys and values (tables,
//! text, numbers and booleans, as JSON), each key versioned:
//! `Get`, `Set`, `Update` (read, change, write, and again if another server
//! wrote in between, so no update is lost), `Increment`, `Remove`,
//! `GetVersions`, and `Lock`/`Unlock` (a lease on a key: a player's
//! session). `DatabaseService:GetRanking(name)` keeps a number for each key
//! and reads them back in order (`GetTop`).
//!
//! Every call pauses the script until the database answers (as
//! `InvokeServer` does): `axcenity_store::Worker` does the work on its own
//! thread and [`poll`] resumes the scripts in the frame after. The
//! database is `store.sqlite3` in the game's save folder, or the file the
//! host names (`axcenity-server --store`), which servers of one game share.

use std::collections::BTreeMap;
use std::path::PathBuf;

use axcenity_core::InstanceId;
use axcenity_store::{Expect, Lease, Op, Record, Reply, StoreError, Worker};
use mlua::{
    Function, IntoLua, Lua, MetaMethod, MultiValue, Table, Thread, UserData, UserDataMethods, Value,
};

use crate::http::{from_json, to_json};
use crate::scheduler;
use crate::sides;

/// How many times `Update` and `Increment` read and write again when
/// another server wrote in between.
pub const UPDATE_TRIES: u32 = 10;

/// The most `GetVersions` and `GetTop` give back in one call.
pub const MAX_LISTED: usize = 100;

/// How long a lease lasts when `Lock` isn't told, in seconds.
pub const DEFAULT_LEASE_SECONDS: f64 = 60.0;

/// The server side's database: where it is, its worker once used, and the
/// scripts waiting on it.
pub(crate) struct Database {
    path: Option<PathBuf>,
    worker: Option<Worker>,
    /// This server, as a lease's holder.
    owner: String,
    waiting: BTreeMap<u64, Waiting>,
}

impl Default for Database {
    fn default() -> Self {
        Database {
            path: None,
            worker: None,
            owner: format!(
                "server-{}-{}",
                axcenity_platform::process_id(),
                axcenity_store::now()
            ),
            waiting: BTreeMap::new(),
        }
    }
}

/// A script paused in a call, and what its answer becomes.
struct Waiting {
    thread: Thread,
    script: Option<InstanceId>,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Get,
    Set,
    PutIf,
    Increment,
    Remove,
    Versions,
    Lock,
    Unlock,
    SetScore,
    Score,
    RemoveScore,
    Top,
}

impl Database {
    /// Uses the file at `path` from the next call on (a worker already
    /// open finishes what it has first).
    pub(crate) fn set_path(&mut self, path: Option<PathBuf>) {
        if self.path != path {
            self.path = path;
            self.worker = None;
        }
    }

    fn worker(&mut self, lua: &Lua) -> &mut Worker {
        let path = self.path.clone().or_else(|| {
            let saves = crate::save::saves(lua).ok()?;
            let saves = saves.borrow();
            Some(saves.folder()?.join(STORE_FILE))
        });
        self.worker.get_or_insert_with(|| match path {
            Some(path) => Worker::open(path),
            // No save folder (some tests): a database for this run only.
            None => Worker::in_memory(),
        })
    }
}

/// The database's file in a game's save folder.
pub const STORE_FILE: &str = "store.sqlite3";

/// DatabaseService, as scripts see it.
#[derive(Clone, Copy)]
pub struct LuaDatabaseService;

/// A store from `GetStore`.
#[derive(Clone)]
pub struct LuaStore {
    name: String,
}

/// A ranking from `GetRanking`.
#[derive(Clone)]
pub struct LuaRanking {
    name: String,
}

fn checked(what: &str, name: &str) -> mlua::Result<String> {
    axcenity_store::check_name(what, name).map_err(|err| mlua::Error::runtime(err.to_string()))?;
    Ok(name.to_owned())
}

impl UserData for LuaDatabaseService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("GetStore", |lua, _, name: String| {
            sides::check(lua, "DatabaseService")?;
            Ok(LuaStore {
                name: checked("store name", &name)?,
            })
        });
        methods.add_method("GetRanking", |lua, _, name: String| {
            sides::check(lua, "DatabaseService")?;
            Ok(LuaRanking {
                name: checked("ranking name", &name)?,
            })
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("DatabaseService"));
    }
}

/// The Lua that pauses a script in each call and turns its answer into
/// values or an error at the script's line; `Update` and `Increment`
/// loop over `get` and `put_if` here, since they call back into Lua.
const CALLS: &str = r#"
local running, yield, error, ask, tries, type, tostring, wait, pcall, random = ...

-- One Update of a key at a time on this server, so its scripts take turns
-- instead of failing each other; other servers are what `put_if` is for.
local updating = {}

-- Seconds a conflicted Update waits at most before its first retry; later
-- retries wait up to this times the try.
local BACKOFF = 0.05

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

local store = {}

function store.Get(name, key)
    return call("Get", "get", name, key)
end

function store.Set(name, key, value)
    return call("Set", "set", name, key, value)
end

function store.Remove(name, key)
    return call("Remove", "remove", name, key)
end

function store.GetVersions(name, key, count)
    return call("GetVersions", "versions", name, key, count)
end

function store.Lock(name, key, seconds)
    return call("Lock", "lock", name, key, seconds)
end

function store.Unlock(name, key)
    return call("Unlock", "unlock", name, key)
end

function store.Update(name, key, change)
    if type(change) ~= "function" then
        error("Update: give a function that takes the value and returns the new one", 2)
    end
    local turn = tostring(name) .. "\0" .. tostring(key)
    while updating[turn] do
        wait()
    end
    updating[turn] = true
    local function attempt()
        for attempt = 1, tries do
            local value, info = call("Update", "get", name, key)
            local new = change(value, info)
            if new == nil then
                return true, nil
            end
            local done, version = call("Update", "put_if", name, key, new, info and info.Version or 0)
            if done then
                return true, new, version
            end
            -- Another server wrote first. Wait a random, growing moment so
            -- two servers updating one key in step stop colliding, and one
            -- that keeps writing can't starve the other.
            wait(random() * BACKOFF * attempt)
        end
        return false
    end
    local ok, finished, new, version = pcall(attempt)
    updating[turn] = nil
    if not ok then
        error(finished, 0)
    end
    if finished then
        return new, version
    end
    error("Update: `" .. key .. "` kept changing on other servers; it was tried "
        .. tries .. " times", 2)
end

function store.Increment(name, key, by)
    by = by or 1
    if type(by) ~= "number" then
        error("Increment: the amount must be a number", 2)
    end
    return call("Increment", "increment", name, key, by)
end

local ranking = {}

function ranking.Set(name, key, score)
    return call("Set", "score_set", name, key, score)
end

function ranking.Get(name, key)
    return call("Get", "score_get", name, key)
end

function ranking.Remove(name, key)
    return call("Remove", "score_remove", name, key)
end

function ranking.GetTop(name, count, skip, ascending)
    return call("GetTop", "top", name, count, skip, ascending)
end

return store, ranking
"#;

/// `task.wait` and `pcall`, as scripts have them (the engine's, which
/// may pause).
pub(crate) fn task_functions(lua: &Lua) -> mlua::Result<(Function, Function)> {
    let shared = lua
        .app_data_ref::<crate::sandbox::Shared>()
        .ok_or_else(|| mlua::Error::runtime("the script functions aren't ready"))?;
    Ok((shared.wait().clone(), shared.pcall().clone()))
}

/// The Lua functions behind each method, made once per Lua.
struct Calls {
    store: Table,
    ranking: Table,
}

fn calls(lua: &Lua) -> mlua::Result<(Table, Table)> {
    if let Some(calls) = lua.app_data_ref::<Calls>() {
        return Ok((calls.store.clone(), calls.ranking.clone()));
    }
    let coroutine: Table = lua.globals().raw_get("coroutine")?;
    let math: Table = lua.globals().raw_get("math")?;
    let ask = lua.create_function(|lua, args: MultiValue| ask(lua, args))?;
    let (wait, pcall) = task_functions(lua)?;
    let (store, ranking): (Table, Table) = lua.load(CALLS).set_name("=[engine]").call((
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
        store: store.clone(),
        ranking: ranking.clone(),
    });
    Ok((store, ranking))
}

/// `store.Get` and the rest: the Lua function from [`CALLS`] by name, so
/// a call can pause the script (a Rust method can't yield).
fn member(lua: &Lua, ranking: bool, kind: &str, member: &str) -> mlua::Result<Function> {
    sides::check(lua, "DatabaseService")?;
    let (store, rankings) = calls(lua)?;
    let table = if ranking { rankings } else { store };
    match table.raw_get::<Value>(member)? {
        Value::Function(function) => Ok(function),
        _ => Err(mlua::Error::runtime(format!(
            "{member} is not a valid member of a {kind}"
        ))),
    }
}

impl UserData for LuaStore {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, _, name: String| {
            member(lua, false, "Store", &name)
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Store {}", this.name))
        });
    }
}

impl UserData for LuaRanking {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, _, name: String| {
            member(lua, true, "Ranking", &name)
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Ranking {}", this.name))
        });
    }
}

/// The store's or ranking's name from the `self` a method was called on.
fn owner_name(lua: &Lua, value: Option<&Value>) -> mlua::Result<String> {
    if let Some(Value::UserData(data)) = value {
        if let Ok(store) = data.borrow::<LuaStore>() {
            return Ok(store.name.clone());
        }
        if let Ok(ranking) = data.borrow::<LuaRanking>() {
            return Ok(ranking.name.clone());
        }
    }
    let _ = lua;
    Err(mlua::Error::runtime(
        "call it with a colon: store:Get(key), ranking:GetTop(10)",
    ))
}

fn text(lua: &Lua, value: Option<&Value>, what: &str) -> mlua::Result<String> {
    match value {
        Some(Value::String(text)) => Ok(text.to_str()?.to_owned()),
        Some(Value::Integer(n)) => Ok(n.to_string()),
        Some(Value::Number(n)) if n.fract() == 0.0 => Ok((*n as i64).to_string()),
        Some(other) => Err(mlua::Error::runtime(format!(
            "the {what} must be text (or a whole number, such as a UserId), not a {}",
            crate::types::type_name(lua, other)
        ))),
        None => Err(mlua::Error::runtime(format!("give the {what}"))),
    }
}

fn json_text(lua: &Lua, value: &Value) -> mlua::Result<String> {
    if value.is_nil() {
        return Err(mlua::Error::runtime(
            "Set nil? Use Remove to take a key's value away".to_owned(),
        ));
    }
    let json = to_json(lua, value, &mut Default::default())
        .map_err(|why| mlua::Error::runtime(format!("the value {why}")))?;
    Ok(json.to_string())
}

/// Called from [`CALLS`] with the running thread on the stack: sends the
/// operation to the worker and remembers who waits for it.
fn ask(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let thread = lua.current_thread();
    let args: Vec<Value> = args.into_iter().collect();
    let kind_name = text(lua, args.first(), "operation")?;
    let name = owner_name(lua, args.get(1))?;
    let key = if kind_name == "top" {
        String::new()
    } else {
        text(lua, args.get(2), "key")?
    };
    let mut database = lua
        .app_data_mut::<Database>()
        .ok_or_else(|| mlua::Error::runtime("DatabaseService is only on the server"))?;
    let owner = database.owner.clone();
    let number = |index: usize| match args.get(index) {
        Some(Value::Integer(n)) => Some(*n as f64),
        Some(Value::Number(n)) => Some(*n),
        _ => None,
    };
    let (kind, op) = match kind_name.as_str() {
        "get" => (Kind::Get, Op::Get { store: name, key }),
        "set" => {
            let value = json_text(lua, args.get(3).unwrap_or(&Value::Nil))?;
            (
                Kind::Set,
                Op::Put {
                    store: name,
                    key,
                    value,
                    expected: Expect::Any,
                },
            )
        }
        "put_if" => {
            let value = json_text(lua, args.get(3).unwrap_or(&Value::Nil))?;
            let version = number(4).unwrap_or(0.0).max(0.0) as u64;
            (
                Kind::PutIf,
                Op::Put {
                    store: name,
                    key,
                    value,
                    expected: Expect::Version(version),
                },
            )
        }
        "increment" => {
            let by = number(3).unwrap_or(1.0);
            (
                Kind::Increment,
                Op::Increment {
                    store: name,
                    key,
                    by,
                },
            )
        }
        "remove" => (Kind::Remove, Op::Remove { store: name, key }),
        "versions" => {
            let limit = number(3).map_or(axcenity_store::KEEP_VERSIONS, |n| {
                n.clamp(1.0, MAX_LISTED as f64) as usize
            });
            (
                Kind::Versions,
                Op::Versions {
                    store: name,
                    key,
                    limit,
                },
            )
        }
        "lock" => {
            let seconds = number(3).unwrap_or(DEFAULT_LEASE_SECONDS);
            if !(seconds > 0.0 && seconds.is_finite()) {
                return Err(mlua::Error::runtime(
                    "a lease lasts a number of seconds above 0",
                ));
            }
            (
                Kind::Lock,
                Op::Lock {
                    store: name,
                    key,
                    owner,
                    seconds,
                },
            )
        }
        "unlock" => (
            Kind::Unlock,
            Op::Unlock {
                store: name,
                key,
                owner,
            },
        ),
        "score_set" => {
            let score =
                number(3).ok_or_else(|| mlua::Error::runtime("the score must be a number"))?;
            (
                Kind::SetScore,
                Op::SetScore {
                    ranking: name,
                    key,
                    score,
                },
            )
        }
        "score_get" => (Kind::Score, Op::Score { ranking: name, key }),
        "score_remove" => (Kind::RemoveScore, Op::RemoveScore { ranking: name, key }),
        "top" => {
            let count = number(2)
                .ok_or_else(|| mlua::Error::runtime("give how many, such as GetTop(10)"))?;
            let skip = number(3).unwrap_or(0.0).max(0.0) as usize;
            let ascending = matches!(args.get(4), Some(Value::Boolean(true)));
            (
                Kind::Top,
                Op::Top {
                    ranking: name,
                    count: count.clamp(1.0, MAX_LISTED as f64) as usize,
                    skip,
                    descending: !ascending,
                },
            )
        }
        other => {
            return Err(mlua::Error::runtime(format!(
                "no database operation `{other}`"
            )));
        }
    };
    let id = database.worker(lua).submit(op);
    let script = scheduler::running_script(lua);
    database.waiting.insert(
        id,
        Waiting {
            thread,
            script,
            kind,
        },
    );
    Ok(())
}

fn info(lua: &Lua, record: &Record) -> mlua::Result<Table> {
    let info = lua.create_table()?;
    info.raw_set("Version", record.version as f64)?;
    info.raw_set("Updated", record.updated as f64 / 1000.0)?;
    Ok(info)
}

/// The values a call returns for `reply`.
fn values(lua: &Lua, kind: Kind, reply: Reply) -> mlua::Result<Vec<Value>> {
    Ok(match (kind, reply) {
        (Kind::Get, Reply::Record(Some(record))) => {
            vec![
                from_json(lua, &record.value)?,
                Value::Table(info(lua, &record)?),
            ]
        }
        (Kind::Get | Kind::Remove, Reply::Record(None)) => vec![Value::Nil],
        (Kind::Remove, Reply::Record(Some(record))) => vec![from_json(lua, &record.value)?],
        (Kind::Set, Reply::Version(version)) => vec![Value::Number(version as f64)],
        (Kind::PutIf, Reply::Version(version)) => {
            vec![Value::Boolean(true), Value::Number(version as f64)]
        }
        (Kind::Increment, Reply::Number(number, _)) => vec![Value::Number(number)],
        (Kind::Versions, Reply::Records(records)) => {
            let list = lua.create_table()?;
            for (index, record) in records.iter().enumerate() {
                let entry = info(lua, record)?;
                entry.raw_set("Value", from_json(lua, &record.value)?)?;
                list.raw_set(index + 1, entry)?;
            }
            vec![Value::Table(list)]
        }
        (Kind::Lock, Reply::Lease(Lease::Held { .. })) => vec![Value::Boolean(true)],
        (Kind::Lock, Reply::Lease(Lease::Taken { owner, .. })) => {
            vec![Value::Boolean(false), owner.into_lua(lua)?]
        }
        (Kind::Unlock | Kind::SetScore | Kind::RemoveScore, Reply::Done(done)) => {
            vec![Value::Boolean(done)]
        }
        (Kind::Score, Reply::Score(score)) => vec![score.map_or(Value::Nil, Value::Number)],
        (Kind::Top, Reply::Scores(scores)) => {
            let list = lua.create_table()?;
            for (index, (key, score)) in scores.into_iter().enumerate() {
                let entry = lua.create_table()?;
                entry.raw_set("Key", key)?;
                entry.raw_set("Score", score)?;
                list.raw_set(index + 1, entry)?;
            }
            vec![Value::Table(list)]
        }
        _ => {
            return Err(mlua::Error::runtime("the database answered something else"));
        }
    })
}

/// Resumes every script whose call the database has answered (frame
/// order: before the server's scripts step).
pub(crate) fn poll(lua: &Lua) {
    let done = match lua.app_data_ref::<Database>() {
        Some(database) => match &database.worker {
            Some(worker) => worker.poll(),
            None => return,
        },
        None => return,
    };
    for (id, result) in done {
        let waiting = lua
            .app_data_mut::<Database>()
            .and_then(|mut database| database.waiting.remove(&id));
        let Some(Waiting {
            thread,
            script,
            kind,
        }) = waiting
        else {
            continue;
        };
        let mut answer = vec![Value::Boolean(true)];
        let outcome = match (kind, result) {
            // `Update` and `Increment` try again on a conflict.
            (Kind::PutIf, Err(StoreError::Conflict { current })) => {
                Ok(vec![Value::Boolean(false), Value::Number(current as f64)])
            }
            (kind, Ok(reply)) => values(lua, kind, reply),
            (_, Err(err)) => Err(mlua::Error::runtime(err.to_string())),
        };
        match outcome {
            Ok(values) => answer.extend(values),
            Err(err) => {
                answer = vec![
                    Value::Boolean(false),
                    crate::errors::error_message(&err)
                        .into_lua(lua)
                        .unwrap_or(Value::Nil),
                ];
            }
        }
        scheduler::resume_as(lua, &thread, MultiValue::from_vec(answer), script);
    }
}

/// Forgets the calls `script` waits on (it stopped), so their answers
/// resume nothing. What they wrote is written.
pub(crate) fn forget_script(lua: &Lua, script: InstanceId) {
    if let Some(mut database) = lua.app_data_mut::<Database>() {
        database
            .waiting
            .retain(|_, waiting| waiting.script != Some(script));
    }
}

/// Whether any script waits on the database (tests wait for it).
pub(crate) fn busy(lua: &Lua) -> bool {
    lua.app_data_ref::<Database>()
        .is_some_and(|database| !database.waiting.is_empty())
}
