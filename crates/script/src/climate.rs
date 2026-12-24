//! The Climate for scripts (`docs/rendering/climate.md`): `climate:ApplyBiome`
//! and `Climate.GetBiomeNames` pick its preset seasons, and
//! `GetTemperatureAt`, `GetSeasonAt`, `GetForecast` and `GetGroundAt` answer from the same
//! seeded model the frame's `climate` step runs (`core::climate`), so a
//! forecast is what will come. The clock: `GetDate`, `GetSunTimes`,
//! `SetTime`, and `GetTimeSignal` / `AtTime` for a time each day (its
//! events are `climate_events`).

use axcenity_core::climate::{
    ClimateConfig, HOURS, SEASON_NAMES, apply_biome, biome_names, ground_at, sun_day_at,
};
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use mlua::{FromLua, Function, Lua};

use crate::events::{Event, LuaSignal, Owner};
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

/// An hour of the day for `method`: a number, wrapped into 0 to 24.
fn hour_of(lua: &Lua, value: mlua::Value, method: &str) -> mlua::Result<f64> {
    match optional_number(lua, value, method, "hour")? {
        Some(hour) => Ok(hour.rem_euclid(HOURS)),
        None => Err(mlua::Error::runtime(format!(
            "{method} needs an hour of the day from 0 to 24, such as 18.5 for half past six in the evening"
        ))),
    }
}

/// The minute of the day at `hour`, 0 to 1439: an hour a hair short of
/// a whole minute by rounding (SetTime's `Day`) is that minute.
fn minute_of(hour: f64) -> i64 {
    ((hour * 60.0 + 1e-6).floor() as i64).rem_euclid(24 * 60)
}

/// `"Spring 3, Year 1, 06:00"`.
pub(crate) fn date_text(season: usize, day_of_season: i64, year: i64, hour: f64) -> String {
    let minutes = minute_of(hour);
    format!(
        "{} {day_of_season}, Year {year}, {:02}:{:02}",
        SEASON_NAMES[season],
        minutes / 60 % 24,
        minutes % 60
    )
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
    let date = lua.create_function(|lua, (this, day): (LuaInstance, mlua::Value)| {
        let day = optional_number(lua, day, "GetDate", "day")?;
        let (config, now) = {
            let world = world(lua)?;
            config_of(&world, this.0)?
        };
        let day = day.unwrap_or(now);
        let date = config.calendar(day);
        let hour = day.rem_euclid(1.0) * HOURS;
        let row = lua.create_table()?;
        row.raw_set("Year", date.year)?;
        row.raw_set("Season", value_to_lua(lua, &season_item(date.season))?)?;
        row.raw_set("DayOfSeason", date.day_of_season)?;
        row.raw_set("DayOfYear", date.day_of_year)?;
        let minutes = minute_of(hour);
        row.raw_set("Hour", minutes / 60)?;
        row.raw_set("Minute", minutes % 60)?;
        row.raw_set("ClockTime", hour)?;
        row.raw_set(
            "Text",
            date_text(date.season, date.day_of_season, date.year, hour),
        )?;
        Ok(row)
    })?;
    let sun_times = lua.create_function(|lua, (this, day): (LuaInstance, mlua::Value)| {
        let day = optional_number(lua, day, "GetSunTimes", "day")?;
        let world = world(lua)?;
        let (config, now) = config_of(&world, this.0)?;
        let sun = sun_day_at(&world, &config, day.unwrap_or(now));
        Ok((sun.sunrise(), sun.sunset(), sun.daylight_hours()))
    })?;
    let set_time = lua.create_function(|lua, (this, hour): (LuaInstance, mlua::Value)| {
        let hour = hour_of(lua, hour, "SetTime")?;
        let mut world = world_mut(lua)?;
        let (_, now) = config_of(&world, this.0)?;
        world
            .set_property(this.0, "Day", Value::Number(now.floor() + hour / HOURS))
            .map_err(|error| mlua::Error::runtime(error.to_string()))
    })?;
    let time_signal = lua.create_function(|lua, (this, hour): (LuaInstance, mlua::Value)| {
        let hour = hour_of(lua, hour, "GetTimeSignal")?;
        if world(lua)?.get(this.0).is_none() {
            return Err(destroyed());
        }
        Ok(time_signal_of(this, hour))
    })?;
    let at_time = lua.create_function(
        |lua, (this, hour, handler): (LuaInstance, mlua::Value, mlua::Value)| {
            let hour = hour_of(lua, hour, "AtTime")?;
            let mlua::Value::Function(handler) = handler else {
                return Err(mlua::Error::runtime(format!(
                    "AtTime needs a function to call each day at that time, not a {}",
                    type_name(lua, &handler)
                )));
            };
            if world(lua)?.get(this.0).is_none() {
                return Err(destroyed());
            }
            crate::events::connect(
                lua,
                &time_signal_of(this, hour),
                "AtTime",
                mlua::Value::Function(handler),
                false,
            )
        },
    )?;
    Ok(vec![
        (ClassName::Climate, "GetDate", date),
        (ClassName::Climate, "GetSunTimes", sun_times),
        (ClassName::Climate, "SetTime", set_time),
        (ClassName::Climate, "GetTimeSignal", time_signal),
        (ClassName::Climate, "AtTime", at_time),
        (ClassName::Climate, "ApplyBiome", apply),
        (ClassName::Climate, "GetGroundAt", ground),
        (ClassName::Climate, "GetBiomeNames", names),
        (ClassName::Climate, "GetTemperatureAt", temperature),
        (ClassName::Climate, "GetSeasonAt", season),
        (ClassName::Climate, "GetForecast", forecast),
    ])
}

/// The Climate's signal for `hour` each day, to the minute.
fn time_signal_of(climate: LuaInstance, hour: f64) -> LuaSignal {
    let minute = ((hour * 60.0).round() as u32) % (24 * 60);
    LuaSignal {
        owner: Owner::Instance(climate.0),
        event: Event::ClockTime(minute),
    }
}
