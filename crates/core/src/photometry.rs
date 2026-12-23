//! Light in real-world units (engineering toolkit M7): what the renderer's
//! relative light is in lux, and lamps set in lumens.
//!
//! The renderer's light has no unit: the sun is 3 overhead, and a lamp's
//! light at `d` units is `Brightness × 20 / (d² + 1)`. One number ties it
//! to the real world, [`LUX_PER_LIGHT_UNIT`]: the default sun of 3 is
//! 100,000 lux, about what a high sun gives on a clear day. The
//! Illuminance view reads lux through it.
//!
//! Lighting's `LightUnits` picks how lights are set. `Artistic` (the
//! default, and every world saved before there was a choice) keeps each
//! lamp's `Brightness`, which is far brighter than a real lamp next to the
//! sun, so the Illuminance view's lux are only true for daylight. In
//! `Physical`, the sun is `SunIlluminance` lux and each lamp `Lumens`
//! ([`brightness_for_lumens`]), so both read true, and a lamp is as dim
//! next to the sun as a real one: a room lit by lamps alone needs the
//! camera's exposure (or auto exposure) as a real camera would.

use crate::units::METRES_PER_UNIT;
use crate::{ClassName, Instance, Value, World};

/// Lux per unit of the renderer's light.
pub const LUX_PER_LIGHT_UNIT: f64 = 100_000.0 / 3.0;

/// The sun's strength overhead in the renderer's light (`Sun::intensity`).
pub const SUN_LIGHT: f64 = 3.0;

/// What a lamp's `Brightness` of 1 is, in the renderer's light at 1 unit
/// (by its `d² + 1`), as `renderer/types.rs`' `LIGHT_SCALE` has it.
pub const LIGHT_PER_BRIGHTNESS: f64 = 20.0;

/// A lamp's default `Lumens`: about a 60 watt bulb's.
pub const DEFAULT_LUMENS: f64 = 800.0;

/// Lighting's default `SunIlluminance`: the sun at its default strength.
pub const DEFAULT_SUN_LUX: f64 = SUN_LIGHT * LUX_PER_LIGHT_UNIT;

/// How Lighting's lights are set (`Lighting.LightUnits`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightUnits {
    /// Lamps by `Brightness`, the sun at its own strength.
    #[default]
    Artistic,
    /// Lamps by `Lumens`, the sun by `SunIlluminance` lux.
    Physical,
}

impl LightUnits {
    pub const NAMES: [&'static str; 2] = ["Artistic", "Physical"];

    /// The units an `Enum.LightUnits` item names, or `None`.
    pub fn from_name(name: &str) -> Option<LightUnits> {
        match name {
            "Artistic" => Some(LightUnits::Artistic),
            "Physical" => Some(LightUnits::Physical),
            _ => None,
        }
    }

    /// The world's, from its Lighting.
    pub fn of(world: &World) -> LightUnits {
        world
            .get(world.lighting())
            .map(LightUnits::of_lighting)
            .unwrap_or_default()
    }

    /// A Lighting's `LightUnits`.
    pub fn of_lighting(lighting: &Instance) -> LightUnits {
        match lighting.property("LightUnits") {
            Some(Value::EnumItem(item)) => LightUnits::from_name(&item.item).unwrap_or_default(),
            _ => LightUnits::default(),
        }
    }
}

/// Lux on a surface from the renderer's `light`.
pub fn lux(light: f64) -> f64 {
    light * LUX_PER_LIGHT_UNIT
}

/// Foot-candles (lumens a square foot) from lux.
pub fn foot_candles(lux: f64) -> f64 {
    lux * 0.3048 * 0.3048
}

/// The share of a lamp's luminous flux its strength straight ahead stands
/// for: a point (or spot) light shines the same all round (4π), a rect
/// light only out of its front, weaker at a slant (π).
fn spread(class: ClassName) -> f64 {
    match class {
        ClassName::RectLight => std::f64::consts::PI,
        _ => 4.0 * std::f64::consts::PI,
    }
}

/// The `Brightness` a lamp of `class` needs to give off `lumens`. A spot
/// light counts as the point light it's cut from, as most engines do, so
/// narrowing its cone doesn't brighten it.
pub fn brightness_for_lumens(class: ClassName, lumens: f64) -> f64 {
    // Its candela (lux at 1 m) is `Brightness × LIGHT_PER_BRIGHTNESS ×
    // LUX_PER_LIGHT_UNIT` lux at 1 unit, times a unit's metres squared.
    let candela_per_brightness =
        LIGHT_PER_BRIGHTNESS * LUX_PER_LIGHT_UNIT * METRES_PER_UNIT * METRES_PER_UNIT;
    lumens.max(0.0) / (spread(class) * candela_per_brightness)
}

/// The lumens a lamp of `class` at `brightness` gives off: the inverse of
/// [`brightness_for_lumens`].
pub fn lumens_for_brightness(class: ClassName, brightness: f64) -> f64 {
    brightness / brightness_for_lumens(class, 1.0)
}

/// The brightness a lamp shines with: its `Brightness`, or in `Physical`
/// light units what its `Lumens` give.
pub fn lamp_brightness(units: LightUnits, lamp: &Instance) -> Option<f64> {
    let number = |name| lamp.property(name).and_then(Value::as_number);
    match units {
        LightUnits::Artistic => number("Brightness"),
        LightUnits::Physical => number("Lumens")
            .or(Some(DEFAULT_LUMENS))
            .map(|lumens| brightness_for_lumens(lamp.class(), lumens)),
    }
}

/// The sun's strength overhead, in the renderer's light: its own, or in
/// `Physical` light units (`lighting`'s own) what its `SunIlluminance`
/// gives.
pub fn sun_light(lighting: &Instance) -> f64 {
    match LightUnits::of_lighting(lighting) {
        LightUnits::Artistic => SUN_LIGHT,
        LightUnits::Physical => lighting
            .property("SunIlluminance")
            .and_then(Value::as_number)
            .filter(|lux| lux.is_finite())
            .map_or(SUN_LIGHT, |lux| lux.max(0.0) / LUX_PER_LIGHT_UNIT),
    }
}

#[cfg(test)]
#[path = "photometry_tests.rs"]
mod tests;
