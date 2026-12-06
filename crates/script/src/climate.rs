//! The Climate for scripts (`docs/world/climate.md`): `climate:ApplyBiome`
//! and `Climate.GetBiomeNames` pick its preset seasons, and
//! `GetTemperatureAt`, `GetSeasonAt`, `GetForecast` and `GetGroundAt` answer from the same
//! seeded model the frame's `climate` step runs (`core::climate`), so a
//! forecast is what will come.

use axcenity_core::climate::{ClimateConfig, SEASON_NAMES, apply_biome, biome_names, ground_at};
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use mlua::{FromLua, Function, Lua};

use crate::instance::{LuaInstance, destroyed, world, world_mut};
use crate::types::{LuaVector3, type_name, value_to_lua};

/// A number argument, or `None` for nil.
fn optional_number(
    lua: &Lua,
    value: mlua::Value,
    method: &str,
    what: &str,
) -> mlua::Result<Option<f64>> {
    match value {
        mlua::Value::Nil => Ok(None),
        mlua::Value::Integer(n) => Ok(Some(n as f64)),
        mlua::Value::Number(n) if n.is_finite() => Ok(Some(n)),
        other => Err(mlua::Error::runtime(format!(
            "{method}'s {what} must be a number, not a {}",
            type_name(lua, &other)
        ))),
    }
}

/// The Climate's config and its Day now.
fn config_of(world: &World, id: InstanceId) -> mlua::Result<(ClimateConfig, f64)> {
    let instance = world.get(id).ok_or_else(destroyed)?;
    let mut config = ClimateConfig::read(world, id);
    if config.seed == 0 {
        // Not picked yet (the game hasn't run a frame): the preview's.
        config.seed = 1;
    }
    let day = instance
        .property("Day")
        .and_then(Value::as_number)
        .filter(|day| day.is_finite())
        .unwrap_or(0.0);
    Ok((config, day))
}

fn season_item(index: usize) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "Season".to_owned(),
        item: SEASON_NAMES[index].to_owned(),
    })
}

pub(crate) fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let apply = lua.create_function(|lua, (this, name): (LuaInstance, mlua::Value)| {
        let name = match &name {
            mlua::Value::String(name) => name.to_string_lossy(),
            other => {
                return Err(mlua::Error::runtime(format!(
                    "ApplyBiome takes a biome's name, such as \"Boreal\", not a {}",
                    type_name(lua, other)
                )));
            }
        };
        let mut world = world_mut(lua)?;
        if world.get(this.0).is_none() {
            return Err(destroyed());
        }
        apply_biome(&mut world, this.0, &name)
            .map_err(|error| mlua::Error::runtime(format!("ApplyBiome: {error}")))
    })?;
    let names =
        lua.create_function(|lua, _: mlua::Value| lua.create_sequence_from(biome_names()))?;
    let temperature = lua.create_function(
        |lua, (this, position, day): (LuaInstance, mlua::Value, mlua::Value)| {
            let height = match position {
                mlua::Value::Nil => 0.0,
                other => {
                    LuaVector3::from_lua(other.clone(), lua)
                        .map_err(|_| {
                            mlua::Error::runtime(format!(
                                "GetTemperatureAt needs a Vector3 or nil, not a {}",
                                type_name(lua, &other)
                            ))
                        })?
                        .0
                        .y as f64
                }
            };
            let day = optional_number(lua, day, "GetTemperatureAt", "day")?;
            let world = world(lua)?;
            let (config, now) = config_of(&world, this.0)?;
            Ok(config.temperature_at(day.unwrap_or(now), height))
        },
    )?;
    let season = lua.create_function(|lua, (this, day): (LuaInstance, mlua::Value)| {
        let day = optional_number(lua, day, "GetSeasonAt", "day")?;
        let world = world(lua)?;
        let (config, now) = config_of(&world, this.0)?;
        let place = config.place(day.unwrap_or(now));
        Ok((
            value_to_lua(lua, &season_item(place.season))?,
            place.progress,
        ))
    })?;
    let forecast = lua.create_function(|lua, (this, days): (LuaInstance, mlua::Value)| {
        let days = optional_number(lua, days, "GetForecast", "days")?.unwrap_or(7.0);
        if !(0.0..=366.0).contains(&days) {
            return Err(mlua::Error::runtime(format!(
                "GetForecast takes 0 to 366 days, not {days}"
            )));
        }
        let lines = {
            let world = world(lua)?;
            let (config, now) = config_of(&world, this.0)?;
            config.forecast(now, days as usize)
        };
        let list = lua.create_table()?;
        for (index, line) in lines.iter().enumerate() {
            let row = lua.create_table()?;
            row.raw_set("Day", line.day)?;
            let season = SEASON_NAMES
                .iter()
                .position(|&name| name == line.season)
                .unwrap_or(0);
            row.raw_set("Season", value_to_lua(lua, &season_item(season))?)?;
            row.raw_set("Low", line.low)?;
            row.raw_set("High", line.high)?;
            let phase = line.phase.map_or("None", |phase| phase.name());
            row.raw_set(
                "Precipitation",
                value_to_lua(
                    lua,
                    &Value::EnumItem(EnumItem {
                        enum_name: "Precipitation".to_owned(),
                        item: phase.to_owned(),
                    }),
                )?,
            )?;
            row.raw_set("StormHours", line.storm_hours)?;
            row.raw_set("Intensity", line.peak)?;
            list.raw_set(index + 1, row)?;
        }
        Ok(list)
    })?;
    let ground = lua.create_function(|lua, (this, day): (LuaInstance, mlua::Value)| {
        let day = optional_number(lua, day, "GetGroundAt", "day")?;
        let lying = {
            let world = world(lua)?;
            let (config, now) = config_of(&world, this.0)?;
            ground_at(&config, day.unwrap_or(now))
        };
        let row = lua.create_table()?;
        row.raw_set("SnowDepth", lying.open)?;
        row.raw_set("CanopySnowDepth", lying.canopy)?;
        row.raw_set("Wetness", lying.wetness)?;
        row.raw_set("LeafColor", lying.leaves.turned)?;
        row.raw_set("LeafFall", lying.leaves.fallen)?;
        row.raw_set("LeafLitter", lying.leaves.litter)?;
        Ok(row)
    })?;
    Ok(vec![
        (ClassName::Climate, "ApplyBiome", apply),
        (ClassName::Climate, "GetGroundAt", ground),
        (ClassName::Climate, "GetBiomeNames", names),
        (ClassName::Climate, "GetTemperatureAt", temperature),
        (ClassName::Climate, "GetSeasonAt", season),
        (ClassName::Climate, "GetForecast", forecast),
    ])
}
