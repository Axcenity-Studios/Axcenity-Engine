//! Wading through snow (Paul's Overgrown Street audit, 2026-12-06: a
//! character walked through snow up to its thighs as fast as on a road).
//! On the ground, in lying snow, a character goes slower the deeper the
//! snow is against its height: the Weather's `SnowSlowdown` is the share of
//! its speed it loses wading thigh deep (from [`SLOW_FULL`] of its height),
//! none below its ankle ([`SLOW_FROM`]), eased between; the controller's
//! `SnowSpeedScale` says how much of that it feels (0 for a snowmobile or
//! a ghost). Under a roof, where no snow lies, it isn't slowed: a ray up
//! from its head looks for one, as the snow's sky rays do.

use axcenity_assets::Assets;
use axcenity_core::weather::{WeatherTarget, find_weather, weather_at};
use axcenity_core::{InstanceId, Value, Vector3, World};

use crate::{Body, number, solid_hit};

/// From this share of its height the snow starts to slow a character
/// (about the ankle), and from this one it slows it by the whole of
/// `SnowSlowdown` (about the thigh).
const SLOW_FROM: f32 = 0.05;
const SLOW_FULL: f32 = 0.4;
/// How far up a ray looks for a roof over a character, in units.
const ROOF_REACH: f32 = 64.0;

/// The share of its speed the controller `id` (its `body`) keeps in the
/// snow where it stands: 1 out of snow, under a roof or with no Weather.
pub(crate) fn speed_scale(world: &World, assets: &Assets, id: InstanceId, body: &Body) -> f32 {
    let feel = number(world, id, "SnowSpeedScale")
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    if feel <= 0.0 {
        return 1.0;
    }
    let Some(weather) = find_weather(world).and_then(|id| world.get(id)) else {
        return 1.0;
    };
    let slowdown = weather
        .property("SnowSlowdown")
        .and_then(Value::as_number)
        .unwrap_or(0.0)
        .clamp(0.0, 1.0) as f32;
    if slowdown <= 0.0 {
        return 1.0;
    }
    let target = WeatherTarget::read(weather);
    let feet = Vector3::new(body.pivot_x, body.feet_y, body.pivot_z);
    let at = weather_at(world, &target, feet);
    let deep = at.snow_thickness * smooth(0.2, 0.9, at.snow);
    let share = smooth(SLOW_FROM, SLOW_FULL, deep / body.height.max(0.5));
    if share <= 0.0 {
        return 1.0;
    }
    let head = Vector3::new(body.pivot_x, body.feet_y + body.height, body.pivot_z);
    if solid_hit(
        world,
        assets,
        body,
        head,
        Vector3::new(0.0, ROOF_REACH, 0.0),
    )
    .is_some()
    {
        return 1.0;
    }
    1.0 - slowdown * feel * share
}

/// 0 below `from`, 1 from `to`, eased between.
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
