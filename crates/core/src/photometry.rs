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

/// The color temperature that leaves a lamp's `Color` as it is: a lamp's
/// default `Temperature`, so worlds saved before lamps had one look the same.
pub const NEUTRAL_KELVIN: f64 = 6500.0;

/// The warmest and coolest color temperatures a lamp takes, in kelvin:
/// about a match flame to a clear blue sky. Others are held to these.
pub const KELVIN_RANGE: [f64; 2] = [1000.0, 20000.0];

/// The linear RGB a black body at `kelvin` glows, at a luminance of 1
/// (from Kim et al.'s cubic fit of the Planckian locus in CIE xy, then XYZ
/// to linear sRGB), before it's made relative to [`NEUTRAL_KELVIN`].
fn black_body(kelvin: f64) -> [f64; 3] {
    let t = kelvin.clamp(1667.0, 25000.0);
    let (t2, t3) = (t * t, t * t * t);
    let x = if t <= 4000.0 {
        -0.266_123_9e9 / t3 - 0.234_358_9e6 / t2 + 0.877_695_6e3 / t + 0.179_910
    } else {
        -3.025_846_9e9 / t3 + 2.107_037_9e6 / t2 + 0.222_634_7e3 / t + 0.240_390
    };
    let (x2, x3) = (x * x, x * x * x);
    let y = if t <= 2222.0 {
        -1.106_381_4 * x3 - 1.348_110_20 * x2 + 2.185_558_32 * x - 0.202_196_83
    } else if t <= 4000.0 {
        -0.954_947_6 * x3 - 1.374_185_93 * x2 + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x3 - 5.873_386_70 * x2 + 3.751_129_97 * x - 0.370_014_83
    };
    let (big_x, big_y, big_z) = (x / y, 1.0, (1.0 - x - y) / y);
    [
        3.2406 * big_x - 1.5372 * big_y - 0.4986 * big_z,
        -0.9689 * big_x + 1.8758 * big_y + 0.0415 * big_z,
        0.0557 * big_x - 0.2040 * big_y + 1.0570 * big_z,
    ]
}

/// What a lamp's color temperature multiplies its `Color` by, in linear
/// RGB: exactly white at [`NEUTRAL_KELVIN`], orange toward 1000 K and blue
/// toward 20000 K, each at the same luminance, so turning the temperature
/// changes a lamp's tint and not how bright it is. Below 1667 K (where the
/// fit ends) the red of 1667 K deepens toward 1000 K. A temperature that
/// isn't a number is neutral.
pub fn temperature_tint(kelvin: f64) -> [f64; 3] {
    if !kelvin.is_finite() {
        return [1.0; 3];
    }
    let kelvin = kelvin.clamp(KELVIN_RANGE[0], KELVIN_RANGE[1]);
    let neutral = black_body(NEUTRAL_KELVIN);
    let raw = black_body(kelvin);
    let mut tint: [f64; 3] = std::array::from_fn(|i| (raw[i] / neutral[i]).max(0.0));
    if kelvin < 1667.0 {
        // Past the fit: fade green and blue out toward 1000 K.
        let fade = ((kelvin - 1000.0) / 667.0).clamp(0.0, 1.0);
        tint[1] *= 0.5 + 0.5 * fade;
        tint[2] *= fade;
    }
    let luminance = 0.2126 * tint[0] + 0.7152 * tint[1] + 0.0722 * tint[2];
    if luminance > 0.0 {
        tint.map(|channel| channel / luminance)
    } else {
        [1.0; 3]
    }
}

/// The color a lamp gives off: its `Color` tinted by its `Temperature`
/// ([`temperature_tint`]; none for a lamp saved before it had one). The
/// tint is light, so it multiplies the color's linear light: `Color` is
/// sRGB, as the renderer reads a lamp's color (multiplying the sRGB
/// numbers would square the tint once the renderer linearises them, and a
/// 3200 K bulb would glow deep orange instead of a soft warm white). What
/// comes back is sRGB again; a channel the tint takes past 1 stays past 1,
/// on the same curve, so the renderer gets the tinted light exactly.
pub fn lamp_color(lamp: &Instance) -> Option<crate::Color3> {
    let color = lamp.property("Color").and_then(Value::as_color3)?;
    let tint = lamp
        .property("Temperature")
        .and_then(Value::as_number)
        .map_or([1.0; 3], temperature_tint);
    if tint == [1.0; 3] {
        return Some(color);
    }
    let tinted = |srgb: f32, tint: f64| encode(decode(srgb) * tint as f32);
    Some(crate::Color3::new(
        tinted(color.r, tint[0]),
        tinted(color.g, tint[1]),
        tinted(color.b, tint[2]),
    ))
}

/// An sRGB channel's linear light (the sRGB curve, as the renderer's).
fn decode(srgb: f32) -> f32 {
    if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

/// [`decode`]'s inverse, past 1 too.
fn encode(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
#[path = "photometry_tests.rs"]
mod tests;
