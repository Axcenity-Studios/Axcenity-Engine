//! Quantity takeoff for scripts: a FloorPlan's `GetQuantities(unit)` gives
//! its walls, rooms, openings, stairs and railings with their lengths,
//! areas and volumes (`procedural::quantities`), as the editor's
//! Quantities panel shows and File > Export > Quantities writes them.

use axcenity_core::units::LengthUnit;
use axcenity_core::{ClassName, World};
use axcenity_procedural::quantities::{Quantities, export};
use mlua::{Function, Lua};
use serde_json::Value as Json;

use crate::instance::{LuaInstance, destroyed, world};

/// `value` as a Lua value: objects become tables by key, arrays become
/// sequences.
fn to_lua(lua: &Lua, value: &Json) -> mlua::Result<mlua::Value> {
    Ok(match value {
        Json::Null => mlua::Value::Nil,
        Json::Bool(b) => mlua::Value::Boolean(*b),
        Json::Number(n) => mlua::Value::Number(n.as_f64().unwrap_or(0.0)),
        Json::String(s) => mlua::Value::String(lua.create_string(s)?),
        Json::Array(items) => {
            let table = lua.create_table_with_capacity(items.len(), 0)?;
            for item in items {
                table.raw_push(to_lua(lua, item)?)?;
            }
            mlua::Value::Table(table)
        }
        Json::Object(fields) => {
            let table = lua.create_table_with_capacity(0, fields.len())?;
            for (key, field) in fields {
                table.raw_set(key.as_str(), to_lua(lua, field)?)?;
            }
            mlua::Value::Table(table)
        }
    })
}

/// The takeoff of the FloorPlan `id` alone, in `unit`: the plan's own
/// tables, with the unit, its walls by material, its schedule and its
/// totals by renovation phase.
fn plan_takeoff(world: &World, id: axcenity_core::InstanceId, unit: LengthUnit) -> Json {
    let quantities = Quantities::of_plan(world, id);
    let mut all = export::json_value(&quantities, unit);
    let mut plan = all["plans"]
        .get_mut(0)
        .map(Json::take)
        .unwrap_or_else(|| Json::Object(Default::default()));
    for key in ["unit", "wallTotals", "schedule", "phaseTotals"] {
        plan[key] = all[key].take();
    }
    plan
}

pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let get_quantities =
        lua.create_function(|lua, (this, unit): (LuaInstance, Option<String>)| {
            let unit = match unit.as_deref() {
                None => LengthUnit::Units,
                Some(key) => LengthUnit::from_key(key).ok_or_else(|| {
                    let keys: Vec<&str> = LengthUnit::ALL.iter().map(|u| u.key()).collect();
                    mlua::Error::runtime(format!(
                        "GetQuantities has no unit \"{key}\"; try one of: {}",
                        keys.join(", ")
                    ))
                })?,
            };
            let world = world(lua)?;
            let instance = world.get(this.0).ok_or_else(destroyed)?;
            if instance.class() != ClassName::FloorPlan {
                return Err(mlua::Error::runtime("GetQuantities needs a FloorPlan"));
            }
            to_lua(lua, &plan_takeoff(&world, this.0, unit))
        })?;
    Ok(vec![(
        ClassName::FloorPlan,
        "GetQuantities",
        get_quantities,
    )])
}
