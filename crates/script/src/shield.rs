//! `game:GetService("ShieldService")` (Axcenity Shield Phase 8): a game's
//! server Scripts and the host's Shield. Scripts only (a ClientScript
//! gets the side-only error), since a player's device is never trusted.
//!
//! - Exceptions: `AllowMovement(player, limits, seconds)`,
//!   `ExpectTeleport(player, seconds?)` and
//!   `AllowGain(player, currency, amount, seconds?)`.
//! - `ValidateHit(shooter, target, hitPosition, maxRange?)` pauses the
//!   script until the host's network step has judged the hit, then gives
//!   true or false (a refused hit flags the shooter).
//! - Orders: `Warn(player, message)`, `Restrict(player, category, seconds,
//!   reason)`, `Kick(player, reason)` and `Ban(player, reason, days?)`.
//!   The host gives each to Shield, which carries it out through the same
//!   safeguards as its ladder (a ban needs a proved identity, a ban for
//!   good sure evidence from two rules, the cap, a dry run).
//! - `GetRiskScore(player)`, `GetEvidence(player)` and
//!   `IsRestricted(player, category)` read what the host last shared.
//! - `PlayerFlagged(player, reason, rule)` and `ActionTaken(player,
//!   action, reason, decidedBy)` fire from the host.
//!
//! There's nothing here to lower protection (turn Shield off, change
//! evidence, lift a ban or a restriction): those stay with `shield.json`
//! and the host's console.
//!
//! As with `NetworkService`, scripts change nothing themselves: each call
//! queues a [`ShieldRequest`] for the host (`ScriptRuntime::take_shield_requests`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_core::{ClassName, InstanceId, Vector3};
use mlua::{FromLua, Function, IntoLua, Lua, MetaMethod, Table, Thread, UserData, UserDataMethods};

use crate::events::{LuaSignal, Owner};
use crate::instance::{LuaInstance, world};
use crate::scheduler;
use crate::types::{LuaVector3, type_name};

/// The service's name, as `GetService` takes it and its signals' owner.
pub const SHIELD_SERVICE: &str = "ShieldService";

/// The most events `GetEvidence` gives for a player, newest first.
pub const MOST_SCRIPT_EVIDENCE: usize = 20;

/// What a restriction covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShieldCategory {
    Movement,
    Network,
}

impl ShieldCategory {
    fn from_name(name: &str) -> Option<ShieldCategory> {
        match name {
            "Movement" => Some(ShieldCategory::Movement),
            "Network" => Some(ShieldCategory::Network),
            _ => None,
        }
    }
}

/// What a server Script asked of Shield, for the host to do.
#[derive(Clone, Debug, PartialEq)]
pub enum ShieldRequest {
    /// `AllowMovement(player, { Speed, Fly, ThroughWalls }, seconds)`.
    AllowMovement {
        player: InstanceId,
        speed: Option<f64>,
        fly: bool,
        through_walls: bool,
        seconds: f64,
    },
    /// `ExpectTeleport(player, seconds)`.
    ExpectTeleport { player: InstanceId, seconds: f64 },
    /// `AllowGain(player, currency, amount, seconds)`.
    AllowGain {
        player: InstanceId,
        currency: String,
        amount: f64,
        seconds: f64,
    },
    /// `ValidateHit(shooter, target, hit, maxRange)`: the script waits
    /// for `ScriptRuntime::finish_hit_check(call, valid)`.
    ValidateHit {
        call: u64,
        shooter: InstanceId,
        target: InstanceId,
        hit: Vector3,
        max_range: Option<f64>,
    },
    /// `Warn(player, message)`.
    Warn { player: InstanceId, message: String },
    /// `Restrict(player, category, seconds, reason)`.
    Restrict {
        player: InstanceId,
        category: ShieldCategory,
        seconds: f64,
        reason: String,
    },
    /// `Kick(player, reason)`.
    Kick { player: InstanceId, reason: String },
    /// `Ban(player, reason, days)`: `None` for good.
    Ban {
        player: InstanceId,
        reason: String,
        days: Option<f64>,
    },
}

/// One security event about a player, as `GetEvidence` lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShieldEvidence {
    pub rule: String,
    pub category: String,
    pub severity: String,
    pub confidence: String,
    pub reason: String,
    pub outcome: String,
    /// Game seconds.
    pub time: f64,
}

/// What the host shares of a player's standing with Shield.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShieldStanding {
    pub score: f64,
    pub restricted_movement: bool,
    pub restricted_network: bool,
    /// Newest first, at most [`MOST_SCRIPT_EVIDENCE`].
    pub evidence: Vec<ShieldEvidence>,
}

#[derive(Default)]
pub(crate) struct ShieldState {
    requests: Vec<ShieldRequest>,
    /// A Script asked for the service: the host shares standings.
    used: bool,
    standing: HashMap<InstanceId, ShieldStanding>,
}

fn with_state<T>(lua: &Lua, f: impl FnOnce(&mut ShieldState) -> T) -> T {
    if lua.app_data_ref::<ShieldState>().is_none() {
        lua.set_app_data(ShieldState::default());
    }
    let mut state = lua.app_data_mut::<ShieldState>().expect("set just above");
    f(&mut state)
}

/// The service, for `GetService` on the server: noted as used.
pub(crate) fn service(lua: &Lua) -> LuaShieldService {
    with_state(lua, |state| state.used = true);
    LuaShieldService
}

/// The requests waiting on this side, oldest first.
pub(crate) fn take_requests(lua: &Lua) -> Vec<ShieldRequest> {
    lua.app_data_mut::<ShieldState>()
        .map(|mut state| std::mem::take(&mut state.requests))
        .unwrap_or_default()
}

/// Whether a Script on this side asked for the service.
pub(crate) fn used(lua: &Lua) -> bool {
    lua.app_data_ref::<ShieldState>()
        .is_some_and(|state| state.used)
}

/// What the host shares: each player's standing (players left out have
/// none).
pub(crate) fn set_standing(lua: &Lua, standing: Vec<(InstanceId, ShieldStanding)>) {
    with_state(lua, |state| state.standing = standing.into_iter().collect());
}

pub(crate) fn push(lua: &Lua, request: ShieldRequest) {
    with_state(lua, |state| state.requests.push(request));
}

/// Scripts paused in `ValidateHit`, by call number, each with the script
/// it runs as.
#[derive(Default)]
pub(crate) struct HitChecks(HashMap<u64, (Thread, Option<InstanceId>)>);

impl HitChecks {
    pub fn forget_script(&mut self, script: InstanceId) {
        self.0.retain(|_, (_, owner)| *owner != Some(script));
    }
}

/// Call numbers, unique in this process.
static NEXT_HIT_CALL: AtomicU64 = AtomicU64::new(1);

/// Resumes the script waiting on hit check `call`, if it's on this side.
pub(crate) fn finish_hit_check(lua: &Lua, call: u64, valid: bool) {
    let waiting = lua
        .app_data_mut::<HitChecks>()
        .and_then(|mut checks| checks.0.remove(&call));
    if let Some((thread, script)) = waiting {
        scheduler::resume_as(lua, &thread, mlua::Value::Boolean(valid), script);
    }
}

// --- Arguments ---------------------------------------------------------

fn player_arg(lua: &Lua, method: &str, value: &mlua::Value) -> mlua::Result<InstanceId> {
    if let Ok(LuaInstance(id)) = LuaInstance::from_lua(value.clone(), lua)
        && world(lua)?
            .get(id)
            .is_some_and(|i| i.class() == ClassName::Player)
    {
        return Ok(id);
    }
    Err(mlua::Error::runtime(format!(
        "ShieldService:{method} needs a Player first, such as one from Players.PlayerAdded, \
         not a {}",
        type_name(lua, value)
    )))
}

fn number(lua: &Lua, what: &str, value: &mlua::Value) -> mlua::Result<f64> {
    let n = match value {
        mlua::Value::Integer(n) => *n as f64,
        mlua::Value::Number(n) => *n,
        other => {
            return Err(mlua::Error::runtime(format!(
                "{what} is a number, not a {}",
                type_name(lua, other)
            )));
        }
    };
    if n.is_finite() {
        Ok(n)
    } else {
        Err(mlua::Error::runtime(format!("{what} is a number, not {n}")))
    }
}

/// A number of seconds more than 0, or `default` when nil.
fn seconds(
    lua: &Lua,
    method: &str,
    value: &mlua::Value,
    default: Option<f64>,
) -> mlua::Result<f64> {
    if let (mlua::Value::Nil, Some(default)) = (value, default) {
        return Ok(default);
    }
    let what = format!("ShieldService:{method}'s seconds");
    let seconds = number(lua, &what, value)?;
    if seconds > 0.0 {
        Ok(seconds)
    } else {
        Err(mlua::Error::runtime(format!(
            "{what} are more than 0, not {seconds}"
        )))
    }
}

/// Words a player or the evidence will read: 1 to `most` characters.
fn words(lua: &Lua, what: &str, value: &mlua::Value, most: usize) -> mlua::Result<String> {
    let mlua::Value::String(text) = value else {
        return Err(mlua::Error::runtime(format!(
            "{what} is text, not a {}",
            type_name(lua, value)
        )));
    };
    let text = text.to_string_lossy();
    let text = text.trim();
    let length = text.chars().count();
    if length == 0 || length > most || text.chars().any(char::is_control) {
        return Err(mlua::Error::runtime(format!(
            "{what} is 1 to {most} characters on one line"
        )));
    }
    Ok(text.to_owned())
}

/// The most characters in an order's reason (as Shield's bans keep).
const MOST_REASON: usize = 500;
/// The most characters in a warning (as Shield's ladder sends).
const MOST_MESSAGE: usize = 200;

fn reason(lua: &Lua, method: &str, value: &mlua::Value) -> mlua::Result<String> {
    words(
        lua,
        &format!("ShieldService:{method}'s reason"),
        value,
        MOST_REASON,
    )
}

fn category(lua: &Lua, method: &str, value: &mlua::Value) -> mlua::Result<ShieldCategory> {
    let name = match value {
        mlua::Value::String(text) => text.to_string_lossy(),
        other => type_name(lua, other).to_string(),
    };
    ShieldCategory::from_name(&name).ok_or_else(|| {
        mlua::Error::runtime(format!(
            "ShieldService:{method}'s category is \"Movement\" or \"Network\", not {name}"
        ))
    })
}

/// `AllowMovement`'s limits: `{ Speed = 40, Fly = true, ThroughWalls = true }`.
fn limits(lua: &Lua, value: &mlua::Value) -> mlua::Result<(Option<f64>, bool, bool)> {
    let mlua::Value::Table(table) = value else {
        return Err(mlua::Error::runtime(format!(
            "ShieldService:AllowMovement's limits are a table, such as {{ Speed = 40, Fly = true }}, \
             not a {}",
            type_name(lua, value)
        )));
    };
    let (mut speed, mut fly, mut through_walls) = (None, false, false);
    for pair in table.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        let key = match &key {
            mlua::Value::String(text) => text.to_string_lossy(),
            other => type_name(lua, other).to_string(),
        };
        let flag = |value: &mlua::Value| match value {
            mlua::Value::Boolean(on) => Ok(*on),
            other => Err(mlua::Error::runtime(format!(
                "ShieldService:AllowMovement's {key} is true or false, not a {}",
                type_name(lua, other)
            ))),
        };
        match key.as_str() {
            "Speed" => {
                let n = number(lua, "ShieldService:AllowMovement's Speed", &value)?;
                if n <= 0.0 {
                    return Err(mlua::Error::runtime(format!(
                        "ShieldService:AllowMovement's Speed is more than 0 units a second, not {n}"
                    )));
                }
                speed = Some(n);
            }
            "Fly" => fly = flag(&value)?,
            "ThroughWalls" => through_walls = flag(&value)?,
            _ => {
                return Err(mlua::Error::runtime(format!(
                    "ShieldService:AllowMovement's limits take Speed, Fly or ThroughWalls, not {key}"
                )));
            }
        }
    }
    if speed.is_none() && !fly && !through_walls {
        return Err(mlua::Error::runtime(
            "ShieldService:AllowMovement's limits allow something: Speed, Fly or ThroughWalls",
        ));
    }
    Ok((speed, fly, through_walls))
}

// --- ValidateHit ---------------------------------------------------------

/// Pauses the script until the host has judged the hit; `start` notes it.
const VALIDATE_HIT: &str = r#"
local running, yield, error, start = ...
return function(service, shooter, target, hit, max_range)
    local thread, is_main = running()
    if is_main then
        error("ShieldService:ValidateHit can only pause a script", 2)
    end
    start(service, shooter, target, hit, max_range, thread)
    return yield()
end
"#;

const VALIDATE_HIT_KEY: &str = "axcenity.shield.validate_hit";

fn validate_hit_function(lua: &Lua) -> mlua::Result<Function> {
    if let Ok(function) = lua.named_registry_value::<Function>(VALIDATE_HIT_KEY) {
        return Ok(function);
    }
    let coroutine: Table = lua.globals().raw_get("coroutine")?;
    let start = lua.create_function(
        |lua,
         (_service, shooter, target, hit, max_range, thread): (
            mlua::Value,
            mlua::Value,
            mlua::Value,
            mlua::Value,
            mlua::Value,
            Thread,
        )| {
            let shooter = player_arg(lua, "ValidateHit", &shooter)?;
            let target = match LuaInstance::from_lua(target.clone(), lua) {
                Ok(LuaInstance(id)) if world(lua)?.get(id).is_some() => id,
                _ => {
                    return Err(mlua::Error::runtime(format!(
                        "ShieldService:ValidateHit's target is the part that was hit, not a {}",
                        type_name(lua, &target)
                    )));
                }
            };
            let hit = LuaVector3::from_lua(hit.clone(), lua).map_err(|_| {
                mlua::Error::runtime(format!(
                    "ShieldService:ValidateHit's hit position is a Vector3, not a {}",
                    type_name(lua, &hit)
                ))
            })?;
            let max_range = match &max_range {
                mlua::Value::Nil => None,
                value => {
                    let range = number(lua, "ShieldService:ValidateHit's maxRange", value)?;
                    if range <= 0.0 {
                        return Err(mlua::Error::runtime(format!(
                            "ShieldService:ValidateHit's maxRange is more than 0, not {range}"
                        )));
                    }
                    Some(range)
                }
            };
            crate::debugger::waiting(lua, &thread);
            let script = scheduler::running_script(lua);
            let call = NEXT_HIT_CALL.fetch_add(1, Ordering::Relaxed);
            if lua.app_data_ref::<HitChecks>().is_none() {
                lua.set_app_data(HitChecks::default());
            }
            if let Some(mut checks) = lua.app_data_mut::<HitChecks>() {
                checks.0.insert(call, (thread, script));
            }
            push(
                lua,
                ShieldRequest::ValidateHit {
                    call,
                    shooter,
                    target,
                    hit: hit.0,
                    max_range,
                },
            );
            Ok(())
        },
    )?;
    let function: Function = lua.load(VALIDATE_HIT).set_name("=[engine]").call((
        coroutine.raw_get::<Function>("running")?,
        coroutine.raw_get::<Function>("yield")?,
        lua.globals().raw_get::<Function>("error")?,
        start,
    ))?;
    lua.set_named_registry_value(VALIDATE_HIT_KEY, function.clone())?;
    Ok(function)
}

// --- The service -----------------------------------------------------------

fn evidence_table(lua: &Lua, events: &[ShieldEvidence]) -> mlua::Result<Table> {
    let list = lua.create_table()?;
    for event in events {
        let entry = lua.create_table()?;
        entry.raw_set("Rule", event.rule.as_str())?;
        entry.raw_set("Category", event.category.as_str())?;
        entry.raw_set("Severity", event.severity.as_str())?;
        entry.raw_set("Confidence", event.confidence.as_str())?;
        entry.raw_set("Reason", event.reason.as_str())?;
        entry.raw_set("Outcome", event.outcome.as_str())?;
        entry.raw_set("Time", event.time)?;
        list.raw_push(entry)?;
    }
    Ok(list)
}

/// `ShieldService`, as server Scripts see it.
#[derive(Clone, Copy)]
pub struct LuaShieldService;

impl UserData for LuaShieldService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method(
            "AllowMovement",
            |lua, _, (player, allowed, time): (mlua::Value, mlua::Value, mlua::Value)| {
                let player = player_arg(lua, "AllowMovement", &player)?;
                let (speed, fly, through_walls) = limits(lua, &allowed)?;
                let seconds = seconds(lua, "AllowMovement", &time, None)?;
                push(
                    lua,
                    ShieldRequest::AllowMovement {
                        player,
                        speed,
                        fly,
                        through_walls,
                        seconds,
                    },
                );
                Ok(())
            },
        );
        methods.add_method(
            "ExpectTeleport",
            |lua, _, (player, time): (mlua::Value, mlua::Value)| {
                let player = player_arg(lua, "ExpectTeleport", &player)?;
                let seconds = seconds(lua, "ExpectTeleport", &time, Some(5.0))?;
                push(lua, ShieldRequest::ExpectTeleport { player, seconds });
                Ok(())
            },
        );
        methods.add_method(
            "AllowGain",
            |lua,
             _,
             (player, currency, amount, time): (
                mlua::Value,
                mlua::Value,
                mlua::Value,
                mlua::Value,
            )| {
                let player = player_arg(lua, "AllowGain", &player)?;
                let currency = words(lua, "ShieldService:AllowGain's currency", &currency, 64)?;
                let amount = number(lua, "ShieldService:AllowGain's amount", &amount)?;
                if amount <= 0.0 {
                    return Err(mlua::Error::runtime(format!(
                        "ShieldService:AllowGain's amount is more than 0, not {amount}"
                    )));
                }
                let seconds = seconds(lua, "AllowGain", &time, Some(5.0))?;
                push(
                    lua,
                    ShieldRequest::AllowGain {
                        player,
                        currency,
                        amount,
                        seconds,
                    },
                );
                Ok(())
            },
        );
        methods.add_method(
            "Warn",
            |lua, _, (player, message): (mlua::Value, mlua::Value)| {
                let player = player_arg(lua, "Warn", &player)?;
                let message = words(lua, "ShieldService:Warn's message", &message, MOST_MESSAGE)?;
                push(lua, ShieldRequest::Warn { player, message });
                Ok(())
            },
        );
        methods.add_method(
            "Restrict",
            |lua,
             _,
             (player, kind, time, why): (mlua::Value, mlua::Value, mlua::Value, mlua::Value)| {
                let player = player_arg(lua, "Restrict", &player)?;
                let category = category(lua, "Restrict", &kind)?;
                let seconds = seconds(lua, "Restrict", &time, None)?;
                let reason = reason(lua, "Restrict", &why)?;
                push(
                    lua,
                    ShieldRequest::Restrict {
                        player,
                        category,
                        seconds,
                        reason,
                    },
                );
                Ok(())
            },
        );
        methods.add_method(
            "Kick",
            |lua, _, (player, why): (mlua::Value, mlua::Value)| {
                let player = player_arg(lua, "Kick", &player)?;
                let reason = reason(lua, "Kick", &why)?;
                push(lua, ShieldRequest::Kick { player, reason });
                Ok(())
            },
        );
        methods.add_method(
            "Ban",
            |lua, _, (player, why, days): (mlua::Value, mlua::Value, mlua::Value)| {
                let player = player_arg(lua, "Ban", &player)?;
                let reason = reason(lua, "Ban", &why)?;
                let days = match &days {
                    mlua::Value::Nil => None,
                    value => {
                        let days = number(lua, "ShieldService:Ban's days", value)?;
                        if days <= 0.0 {
                            return Err(mlua::Error::runtime(format!(
                                "ShieldService:Ban's days are more than 0, not {days} \
                                 (leave them out for good)"
                            )));
                        }
                        Some(days)
                    }
                };
                push(
                    lua,
                    ShieldRequest::Ban {
                        player,
                        reason,
                        days,
                    },
                );
                Ok(())
            },
        );
        methods.add_method("GetRiskScore", |lua, _, player: mlua::Value| {
            let player = player_arg(lua, "GetRiskScore", &player)?;
            Ok(with_state(lua, |state| {
                state.standing.get(&player).map_or(0.0, |s| s.score)
            }))
        });
        methods.add_method("GetEvidence", |lua, _, player: mlua::Value| {
            let player = player_arg(lua, "GetEvidence", &player)?;
            let events = with_state(lua, |state| {
                state
                    .standing
                    .get(&player)
                    .map(|s| s.evidence.clone())
                    .unwrap_or_default()
            });
            evidence_table(lua, &events)
        });
        methods.add_method(
            "IsRestricted",
            |lua, _, (player, kind): (mlua::Value, mlua::Value)| {
                let player = player_arg(lua, "IsRestricted", &player)?;
                let category = category(lua, "IsRestricted", &kind)?;
                Ok(with_state(lua, |state| {
                    state.standing.get(&player).is_some_and(|s| match category {
                        ShieldCategory::Movement => s.restricted_movement,
                        ShieldCategory::Network => s.restricted_network,
                    })
                }))
            },
        );
        methods.add_meta_method(MetaMethod::Index, |lua, _, key: mlua::Value| {
            let name = match &key {
                mlua::Value::String(text) => text.to_string_lossy(),
                other => type_name(lua, other).to_string(),
            };
            match name.as_str() {
                "PlayerFlagged" => {
                    LuaSignal::named(Owner::Service(SHIELD_SERVICE), "PlayerFlagged").into_lua(lua)
                }
                "ActionTaken" => {
                    LuaSignal::named(Owner::Service(SHIELD_SERVICE), "ActionTaken").into_lua(lua)
                }
                "ValidateHit" => Ok(mlua::Value::Function(validate_hit_function(lua)?)),
                "Name" | "ClassName" => Ok(mlua::Value::String(lua.create_string(SHIELD_SERVICE)?)),
                _ => Err(mlua::Error::runtime(format!(
                    "ShieldService has no {name}; it has AllowMovement, ExpectTeleport, AllowGain, \
                     ValidateHit, Warn, Restrict, Kick, Ban, GetRiskScore, GetEvidence, \
                     IsRestricted, PlayerFlagged and ActionTaken"
                ))),
            }
        });
        methods.add_meta_method(
            MetaMethod::NewIndex,
            |lua, _, (key, _value): (mlua::Value, mlua::Value)| -> mlua::Result<()> {
                let name = match &key {
                    mlua::Value::String(text) => text.to_string_lossy(),
                    other => type_name(lua, other).to_string(),
                };
                Err(mlua::Error::runtime(format!(
                    "ShieldService.{name} can't be set: a Script can't change Shield's settings \
                     (they're the game's shield.json)"
                )))
            },
        );
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok(SHIELD_SERVICE));
    }
}
