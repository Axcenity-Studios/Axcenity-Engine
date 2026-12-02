//! Water for scripts (advanced physics AP1a): `workspace:GetWaterAt(position)`
//! answers whether a point is under water, and which, from `core::water`,
//! the same query physics and the editor read, so a script and the
//! simulation agree on where the water is.

use axcenity_core::ClassName;
use axcenity_core::water::water_at;
use mlua::{FromLua, Function, IntoLua, Lua};

use crate::instance::{LuaInstance, world};
use crate::types::{LuaVector3, type_name};

pub(crate) fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let at = lua.create_function(|lua, (_this, position): (LuaInstance, mlua::Value)| {
        let point = LuaVector3::from_lua(position.clone(), lua)
            .map_err(|_| {
                mlua::Error::runtime(format!(
                    "GetWaterAt needs a Vector3, not a {}",
                    type_name(lua, &position)
                ))
            })?
            .0;
        let found = {
            let world = world(lua)?;
            water_at(&world, point)
        };
        let Some(found) = found else {
            return Ok(mlua::Value::Nil);
        };
        let table = lua.create_table()?;
        table.raw_set("Instance", LuaInstance(found.source))?;
        table.raw_set("Surface", f64::from(found.surface))?;
        table.raw_set("Depth", f64::from(found.depth))?;
        table.raw_set("Density", f64::from(found.physics.density))?;
        table.raw_set("Current", LuaVector3(found.physics.current))?;
        table.raw_set("Buoyancy", found.physics.buoyancy)?;
        table.raw_set("Swimmable", found.physics.swimmable)?;
        table.into_lua(lua)
    })?;
    Ok(vec![(ClassName::Workspace, "GetWaterAt", at)])
}
