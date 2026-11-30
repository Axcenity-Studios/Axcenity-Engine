//! Weather for scripts (scripting coverage SC4): `weather:ApplyPreset(name,
//! seconds?)` sets a Weather to one of the Weather inspector's one-click
//! presets, `Weather:GetPresetNames()` lists them, and
//! `weather:GetWeatherAt(position)` answers how wet and snowy it is at a
//! point. All three are `core::weather`'s, which the inspector and
//! `scene` read too, so a script and the editor agree on what each preset
//! sets and on how WeatherVolumes blend in.

use axcenity_core::weather::{WEATHER_PRESETS, WeatherTarget, weather_at, weather_preset};
use axcenity_core::{ClassName, Vector3};
use mlua::{FromLua, Function, Lua};

use crate::instance::{LuaInstance, destroyed, world, world_mut};
use crate::types::{LuaVector3, type_name};

/// The presets' names, for an error.
fn preset_list() -> String {
    WEATHER_PRESETS
        .iter()
        .map(|preset| format!("\"{}\"", preset.name))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let apply = lua.create_function(
        |lua, (this, name, seconds): (LuaInstance, mlua::Value, mlua::Value)| {
            let name = match &name {
                mlua::Value::String(name) => name.to_string_lossy(),
                other => {
                    return Err(mlua::Error::runtime(format!(
                        "ApplyPreset takes a preset's name, such as \"Rain\", not a {}",
                        type_name(lua, other)
                    )));
                }
            };
            let preset = weather_preset(&name).ok_or_else(|| {
                mlua::Error::runtime(format!(
                    "ApplyPreset: there's no weather preset called \"{name}\"; the presets are {}",
                    preset_list()
                ))
            })?;
            let seconds = match seconds {
                mlua::Value::Nil => None,
                mlua::Value::Integer(n) => Some(n as f64),
                mlua::Value::Number(n) => Some(n),
                other => {
                    return Err(mlua::Error::runtime(format!(
                        "ApplyPreset's seconds must be a number, not a {}",
                        type_name(lua, &other)
                    )));
                }
            };
            if let Some(seconds) = seconds
                && (!seconds.is_finite() || seconds < 0.0)
            {
                return Err(mlua::Error::runtime(format!(
                    "ApplyPreset takes a number of seconds 0 or more, not {seconds}"
                )));
            }
            let mut world = world_mut(lua)?;
            if world.get(this.0).is_none() {
                return Err(destroyed());
            }
            preset
                .apply(&mut world, this.0, seconds)
                .map_err(|error| mlua::Error::runtime(format!("ApplyPreset: {error}")))
        },
    )?;
    let names = lua.create_function(|lua, _: LuaInstance| {
        lua.create_sequence_from(WEATHER_PRESETS.iter().map(|preset| preset.name))
    })?;
    let at = lua.create_function(|lua, (this, position): (LuaInstance, mlua::Value)| {
        let point = LuaVector3::from_lua(position.clone(), lua)
            .map_err(|_| {
                mlua::Error::runtime(format!(
                    "GetWeatherAt needs a Vector3, not a {}",
                    type_name(lua, &position)
                ))
            })?
            .0;
        let found = {
            let world = world(lua)?;
            let weather = world.get(this.0).ok_or_else(destroyed)?;
            let target = WeatherTarget::read(weather);
            weather_at(&world, &target, Vector3::new(point.x, point.y, point.z))
        };
        let table = lua.create_table()?;
        table.raw_set("Wetness", f64::from(found.wetness))?;
        table.raw_set("Snow", f64::from(found.snow))?;
        table.raw_set("SnowThickness", f64::from(found.snow_thickness))?;
        table.raw_set("Rain", f64::from(found.rain))?;
        table.raw_set("Snowfall", f64::from(found.snowfall))?;
        table.raw_set("Sheltered", found.sheltered)?;
        Ok(table)
    })?;
    Ok(vec![
        (ClassName::Weather, "ApplyPreset", apply),
        (ClassName::Weather, "GetPresetNames", names),
        (ClassName::Weather, "GetWeatherAt", at),
    ])
}
