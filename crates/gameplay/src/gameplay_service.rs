//! `game:GetService("GameplayService")` (feature expansion AE-01.1): the
//! gameplay framework's shared calls. So far `Check(condition, subject,
//! other?)`, which tests a [`Condition`] (a JSON string or a Lua table)
//! and returns `true`, or `false` and why not. Both sides have it; a
//! ClientScript reads what its device has replicated.

use std::collections::HashMap;

use axcenity_script::lent_world;
use axcenity_script::system::type_name;
use axcenity_script::{GameSystem, LuaInstance};
use mlua::{FromLua, IntoLua, Lua, MetaMethod, MultiValue, UserData, UserDataMethods, Value};
use serde_json::Value as Json;

use crate::condition::Condition;

/// The GameplayService system. Both sides have one.
#[derive(Clone, Copy, Default)]
pub struct GameplayService;

/// The service, as scripts see it.
#[derive(Clone, Copy)]
struct LuaGameplayService;

/// Conditions given as text, parsed once per side (or why they can't be).
#[derive(Default)]
struct Parsed(HashMap<String, Result<Condition, String>>);

/// The most a condition table may nest, so a table that holds itself
/// can't loop.
const MAX_DEPTH: usize = 32;

impl UserData for LuaGameplayService {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method(
            "Check",
            |lua, _, (condition, subject, other): (Value, Value, Option<Value>)| {
                let condition = condition_arg(lua, condition)?;
                let subject = instance_arg(lua, subject, "a subject")?;
                let other = match other {
                    None | Some(Value::Nil) => None,
                    Some(value) => Some(instance_arg(lua, value, "the other")?),
                };
                let world = lent_world(lua)?;
                let mut out = MultiValue::new();
                match condition.check(&world, subject, other) {
                    Ok(()) => out.push_back(Value::Boolean(true)),
                    Err(why) => {
                        out.push_back(Value::Boolean(false));
                        out.push_back(why.into_lua(lua)?);
                    }
                }
                Ok(out)
            },
        );
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("GameplayService"));
    }
}

fn instance_arg(lua: &Lua, value: Value, what: &str) -> mlua::Result<axcenity_core::InstanceId> {
    match LuaInstance::from_lua(value.clone(), lua) {
        Ok(LuaInstance(id)) => Ok(id),
        Err(_) => Err(mlua::Error::runtime(format!(
            "GameplayService:Check needs {what} Instance, not a {}",
            type_name(lua, &value)
        ))),
    }
}

/// The condition a script gave: JSON text (parsed once and kept) or a
/// table.
fn condition_arg(lua: &Lua, value: Value) -> mlua::Result<Condition> {
    let bad = |why: String| mlua::Error::runtime(format!("GameplayService:Check: {why}"));
    match value {
        Value::String(text) => {
            let text = text.to_string_lossy();
            if lua.app_data_ref::<Parsed>().is_none() {
                lua.set_app_data(Parsed::default());
            }
            let mut parsed = lua.app_data_mut::<Parsed>().expect("set just above");
            parsed
                .0
                .entry(text.clone())
                .or_insert_with(|| Condition::parse(&text))
                .clone()
                .map_err(bad)
        }
        Value::Table(_) => {
            let json = to_json(lua, &value, 0).map_err(bad)?;
            Condition::from_json(&json).map_err(bad)
        }
        other => Err(bad(format!(
            "the condition is JSON text or a table, not a {}",
            type_name(lua, &other)
        ))),
    }
}

/// A Lua value as JSON: a table with keys 1..n is a list, any other an
/// object with string keys.
fn to_json(lua: &Lua, value: &Value, depth: usize) -> Result<Json, String> {
    if depth > MAX_DEPTH {
        return Err(format!("the condition nests more than {MAX_DEPTH} deep"));
    }
    Ok(match value {
        Value::Nil => Json::Null,
        Value::Boolean(b) => Json::Bool(*b),
        Value::Integer(n) => Json::from(*n),
        Value::Number(n) => serde_json::Number::from_f64(*n)
            .map(Json::Number)
            .ok_or("a number in the condition isn't finite")?,
        Value::String(s) => Json::String(s.to_string_lossy()),
        Value::Table(table) => {
            let length = table.raw_len();
            let pairs = table
                .clone()
                .pairs::<Value, Value>()
                .collect::<mlua::Result<Vec<_>>>()
                .map_err(|err| err.to_string())?;
            if length > 0 && pairs.len() == length {
                let mut items = Vec::with_capacity(length);
                for i in 1..=length {
                    let item: Value = table.raw_get(i).map_err(|err| err.to_string())?;
                    items.push(to_json(lua, &item, depth + 1)?);
                }
                Json::Array(items)
            } else {
                let mut object = serde_json::Map::new();
                for (key, item) in pairs {
                    let Value::String(key) = key else {
                        return Err(format!(
                            "a condition table's keys are names, not a {}",
                            type_name(lua, &key)
                        ));
                    };
                    object.insert(key.to_string_lossy(), to_json(lua, &item, depth + 1)?);
                }
                Json::Object(object)
            }
        }
        other => {
            return Err(format!(
                "a condition holds names, numbers, booleans and tables, not a {}",
                type_name(lua, other)
            ));
        }
    })
}

impl GameSystem for GameplayService {
    fn services(&self) -> &'static [&'static str] {
        &["GameplayService"]
    }

    fn service(&self, lua: &Lua, _name: &str) -> mlua::Result<Value> {
        LuaGameplayService.into_lua(lua)
    }
}
