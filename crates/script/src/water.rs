//! Water for scripts (advanced physics AP1a): `workspace:GetWaterAt(position)`
//! answers whether a point is under water, and which, from `core::water`,
//! the same query physics and the editor read, so a script and the
//! simulation agree on where the water is. `water:ApplyWaterPreset(name)`
//! gives a Terrain's or WaterVolume's water one of `core::water::presets`'
//! looks, as the editor's Water section does.

use axcenity_core::ClassName;
use axcenity_core::water::presets::{WATER_PRESETS, water_preset};
use axcenity_core::water::water_at;
use mlua::{FromLua, Function, IntoLua, Lua};

use crate::instance::{LuaInstance, destroyed, world, world_mut};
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
    let apply = lua.create_function(|lua, (this, name): (LuaInstance, mlua::Value)| {
        let name = match &name {
            mlua::Value::String(name) => name.to_string_lossy(),
            other => {
                return Err(mlua::Error::runtime(format!(
                    "ApplyWaterPreset takes a preset's name, such as \"Calm Lake\", not a {}",
                    type_name(lua, other)
                )));
            }
        };
        let preset = water_preset(&name).ok_or_else(|| {
            let names: Vec<String> = WATER_PRESETS
                .iter()
                .map(|preset| format!("\"{}\"", preset.name))
                .collect();
            mlua::Error::runtime(format!(
                "ApplyWaterPreset: there's no water preset called \"{name}\"; the presets are {}",
                names.join(", ")
            ))
        })?;
        let mut world = world_mut(lua)?;
        if world.get(this.0).is_none() {
            return Err(destroyed());
        }
        preset
            .apply(&mut world, this.0)
            .map_err(|error| mlua::Error::runtime(format!("ApplyWaterPreset: {error}")))
    })?;
    let names = lua.create_function(|lua, _: LuaInstance| {
        lua.create_sequence_from(WATER_PRESETS.iter().map(|preset| preset.name))
    })?;
    Ok(vec![
        (ClassName::Workspace, "GetWaterAt", at),
        (ClassName::WaterVolume, "ApplyWaterPreset", apply.clone()),
        (ClassName::WaterVolume, "GetWaterPresetNames", names.clone()),
        (ClassName::Terrain, "ApplyWaterPreset", apply),
        (ClassName::Terrain, "GetWaterPresetNames", names),
    ])
}
