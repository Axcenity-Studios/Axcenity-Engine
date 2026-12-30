//! The sun and moon by the time of day (`Lighting.ClockTime` and
//! `GeographicLatitude`), the light they give, the night sky, and the
//! Lighting's `Atmosphere`.
//!
//! The sun follows an equinox day: it rises due east (+X) at 6, is highest
//! at 12, toward the south (+Z) north of the equator, and sets due west at
//! 18; with `SunMode` Geographic it's the real sun for Lighting's date and
//! place (`axcenity_core::sun::solar_position`). The moon is full, opposite the sun, as bright as Lighting's `Moonlight` says. Whichever is above the horizon
//! is the draw list's `Sun`, the one light that casts shadows from far
//! away; both are at the horizon when it changes, where neither gives light.

use axcenity_core::{ClassName, Instance, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Atmosphere, Sky, Sun};

use crate::draw_list::srgb;

/// The sun's color and brightness in the open, and the moon's.
const SUN_COLOR: [f32; 3] = [1.0, 0.97, 0.92];
const SUN_INTENSITY: f32 = 3.0;
const MOON_COLOR: [f32; 3] = [0.75, 0.85, 1.0];
const MOON_INTENSITY: f32 = 0.15;
/// How much of the day's light the sky's colors give at night, without an
/// Atmosphere.
const NIGHT_SKY: f32 = 0.06;
/// Lighting's `Moonlight` Natural: the moon's light, and the night sky's,
/// as a share of Bright's. Bright's moon is a twentieth of the sun (about
/// 4 stops under it), so to automatic exposure a moonlit field (6,400 lux
/// on the illuminance view at 21:00) was brighter than a daylit room
/// (a kitchen floor at 1 pm, 730 lux) and was lifted into a dim day; a
/// real full moon gives about 0.3 lux. 1/24 puts it about 9 stops under
/// the sun, about 270 lux on open ground with the moon high: far brighter
/// than a real moon, so that at the 6-stop exposure limit a path, a tree
/// and a person 10 m off can be made out in a field with no lamps (at
/// 1/128 the field drew near black, its grass at 7 of 255), while the sky
/// is a dark night blue and lamps win.
const NATURAL_MOON: f32 = 1.0 / 24.0;
/// `Moonlight` Moonless: no moon; the night sky keeps this share of
/// Bright's light (starlight and the air's own glow), so a field with no
/// lamps is very dark but not nothing.
const MOONLESS_SKY: f32 = NATURAL_MOON / 8.0;

/// The share of the draw list's flat ambient light (`AMBIENT`, the same
/// day and night) kept at the sun's height: with `Moonlight` Natural or
/// Moonless it dims with the sky's light into the night, to the night
/// sky's share, as it was the brightest light of a Natural night (a
/// twentieth of Bright's moon fills every shadow by day, and with the moon
/// dimmed a field at night was as light to the eye as at dusk). Bright
/// keeps it whole, as worlds saved before had.
pub(crate) fn ambient_share(lighting: &Instance) -> f32 {
    let (_, night_sky) = moonlight(lighting);
    if night_sky >= 1.0 {
        return 1.0;
    }
    let sun_height = axcenity_core::sun::lighting_sun(lighting)[1] as f32;
    night_sky + (1.0 - night_sky) * smoothstep(-0.2, 0.05, sun_height)
}

/// How far under the horizon the sun is (the sine of its depth) when the
/// first stars show (about 6°), and when all of them do (about 17°).
const STARS_FROM: f32 = 0.1;
const STARS_WHOLE: f32 = 0.3;
/// The stars' light under a Natural or Moonless night, as a share of
/// Bright's: automatic exposure lifts such a night about 3 stops more, and
/// at full strength most stars drew as big bright blobs.
const NIGHT_STARS: f32 = 1.0 / 10.0;

/// Automatic exposure's `ExposureDarkKeep` at the sun's height: with
/// `Moonlight` Natural or Moonless it keeps `TWILIGHT_KEEP` more of the
/// rest of a dark scene's darkness as the sun goes down to 6° under the
/// horizon. Without it the exposure followed the fading sunset sky so
/// closely that a field's grass darkened only 0.4 stops in the first 25
/// minutes after sunset and 1.7 in the next 20, and read brighter and
/// cooler at 18:30 than at 18:00; with it each 5 minutes is about as much
/// darker as the last, and the night ends about a quarter of a stop
/// darker. Bright keeps it as set, as worlds saved before had.
pub(crate) fn dark_keep_at(lighting: &Instance, dark_keep: f32) -> f32 {
    let (_, night_sky) = moonlight(lighting);
    if night_sky >= 1.0 {
        return dark_keep;
    }
    let sun_height = axcenity_core::sun::lighting_sun(lighting)[1] as f32;
    dark_keep + (1.0 - dark_keep) * TWILIGHT_KEEP * smoothstep(0.0, 0.1, -sun_height)
}
const TWILIGHT_KEEP: f32 = 0.1;

/// Lighting's `Moonlight`: the share of Bright's moon that lights the
/// world, and of its moonlit night sky.
fn moonlight(lighting: &Instance) -> (f32, f32) {
    match lighting.property("Moonlight") {
        Some(Value::EnumItem(item)) if item.item == "Natural" => (NATURAL_MOON, NATURAL_MOON),
        Some(Value::EnumItem(item)) if item.item == "Moonless" => (0.0, MOONLESS_SKY),
        _ => (1.0, 1.0),
    }
}
/// An Atmosphere's defaults, which leave the air as Earth's.
const EARTH_DENSITY: f64 = 0.395;
const DEFAULT_COLOR: [f32; 3] = [199.0 / 255.0; 3];
const DEFAULT_DECAY: [f32; 3] = [106.0 / 255.0, 112.0 / 255.0, 125.0 / 255.0];

/// The direction toward the sun at `clock_time` hours (wrapped into a day)
/// and `latitude` degrees north of the equator ([`axcenity_core::sun`]).
pub fn sun_direction(clock_time: f64, latitude: f64) -> Vec3 {
    let [x, y, z] = axcenity_core::sun::sun_direction(clock_time, latitude);
    Vec3::new(x as f32, y as f32, z as f32)
}

/// The sun at the default time and place, for a world without a Lighting.
pub(crate) fn default_sun() -> Sun {
    Sun {
        direction: sun_direction(
            axcenity_core::DEFAULT_CLOCK_TIME,
            axcenity_core::DEFAULT_LATITUDE,
        ),
        color: SUN_COLOR,
        intensity: SUN_INTENSITY,
    }
}

/// The Lighting's sun or moon and what they do to `sky`: its atmosphere
/// (from the Lighting's Atmosphere, if it has one) and its night.
pub(crate) fn sun_and_sky(world: &World, lighting: &Instance, sky: &mut Sky) -> Sun {
    sun_and_sky_through(lighting, atmosphere_instance(world, lighting), sky)
}

/// Like [`sun_and_sky`], with the air of `atmosphere` (wherever it is, such
/// as in a GraphicsVolume), or none.
pub(crate) fn sun_and_sky_through(
    lighting: &Instance,
    atmosphere: Option<&Instance>,
    sky: &mut Sky,
) -> Sun {
    // Its SunMode: the equinox day, or the real sun for its date and place.
    let [x, y, z] = axcenity_core::sun::lighting_sun(lighting);
    let sun = Vec3::new(x as f32, y as f32, z as f32);
    let moon = -sun;
    // Its own strength, or SunIlluminance's in physical light units.
    let sun_intensity = axcenity_core::photometry::sun_light(lighting) as f32;
    let (moon_light, night_sky) = moonlight(lighting);
    let sunset_tint = atmosphere.and_then(|atmosphere| {
        atmosphere
            .property("SunsetTint")
            .and_then(Value::as_color3)
            .map(|color| linear([color.r, color.g, color.b]))
    });
    let atmosphere = atmosphere.map(|atmosphere| Atmosphere {
        sun_direction: sun,
        moon_direction: moon,
        sun_intensity,
        moon_brightness: MOON_INTENSITY / SUN_INTENSITY * night_sky,
        ..air_of(atmosphere)
    });
    sky.atmosphere = atmosphere;
    // The sky's colors dim from a little before sunset into the night,
    // when the stars come out.
    let night = NIGHT_SKY * night_sky;
    sky.daylight = night + (1.0 - night) * smoothstep(-0.2, 0.05, sun.y);
    // The stars come out as the sky darkens after sunset: none until the
    // sun is about 6° down (the end of civil twilight), the brightest
    // first, all of them by about 17° (`STARS_FROM`, `STARS_WHOLE`). Under
    // a Natural or Moonless night the picture is brightened further, so
    // they're dimmer by as much (`NIGHT_STARS`), or each would be a bright
    // blob.
    let stars = if night_sky < 1.0 { NIGHT_STARS } else { 1.0 };
    sky.stars = stars * smoothstep(STARS_FROM, STARS_WHOLE, -sun.y);
    let (direction, color, intensity) = if sun.y >= 0.0 {
        (sun, SUN_COLOR, sun_intensity)
    } else {
        (moon, MOON_COLOR, MOON_INTENSITY * moon_light)
    };
    // It fades in as it rises and out as it sets.
    let intensity = intensity * smoothstep(0.0, 0.05, direction.y);
    let Some(atmosphere) = &atmosphere else {
        return Sun {
            direction,
            color,
            intensity,
        };
    };
    // Through the air: redder and dimmer the lower it is, and tinted by the
    // Atmosphere's SunsetTint as it sets (none from 30° up, all of it by
    // 6°: `SUNSET_TINT_FROM`, `SUNSET_TINT_WHOLE`). The color stays within
    // sRGB's range and the intensity takes the rest.
    let mut light = linear(color) * atmosphere.sunlight(direction);
    if sun.y >= 0.0
        && let Some(tint) = sunset_tint
    {
        let setting = 1.0 - smoothstep(SUNSET_TINT_WHOLE, SUNSET_TINT_FROM, direction.y);
        light *= Vec3::ONE.lerp(tint.max(Vec3::ZERO), setting);
    }
    let strongest = light.max_element();
    if strongest <= 0.0 {
        return Sun {
            direction,
            color,
            intensity: 0.0,
        };
    }
    Sun {
        direction,
        color: srgb((light / strongest).to_array()),
        intensity: intensity * strongest,
    }
}

/// How high the sun stands (the sine of its height) where an Atmosphere's
/// SunsetTint starts to tint its light (30°), and where it's whole (6°).
const SUNSET_TINT_FROM: f32 = 0.5;
const SUNSET_TINT_WHOLE: f32 = 0.1;

/// The Lighting's first Atmosphere.
pub(crate) fn atmosphere_instance<'a>(
    world: &'a World,
    lighting: &Instance,
) -> Option<&'a Instance> {
    lighting
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .find(|child| child.class() == ClassName::Atmosphere)
}

/// The air of an Atmosphere, with its sun and moon left at their defaults.
fn air_of(atmosphere: &Instance) -> Atmosphere {
    let number_of = |name, default: f64, most: f64| match atmosphere.property(name) {
        Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, most),
        _ => default,
    };
    // A tint compared with the property's default, in linear light.
    let tint_of = |name, default: [f32; 3]| {
        let color = match atmosphere.property(name).and_then(Value::as_color3) {
            Some(color) => [color.r, color.g, color.b],
            None => default,
        };
        (linear(color) / linear(default)).to_array()
    };
    Atmosphere {
        density: (number_of("Density", EARTH_DENSITY, 1.0) / EARTH_DENSITY) as f32,
        altitude: number_of("Offset", 0.0, 1.0) as f32,
        tint: tint_of("Color", DEFAULT_COLOR),
        decay: tint_of("Decay", DEFAULT_DECAY),
        glare: number_of("Glare", 0.0, 10.0) as f32,
        haze: number_of("Haze", 0.0, 10.0) as f32,
        aerial_perspective: number_of("AerialPerspective", 0.5, 10.0) as f32,
        night_glow: night_glow_of(atmosphere),
        sunset_warmth: number_of("SunsetWarmth", 1.0, 2.0) as f32,
        ..Default::default()
    }
}

/// How bright a `NightGlow` of white is at the horizon, in the sky's
/// linear light: about a moonlit night sky's own, so a dim warm grey
/// (60, 48, 40) lifts the horizon without lighting the sky overhead.
const NIGHT_GLOW_LIGHT: f32 = 0.25;

/// An Atmosphere's `NightGlow` in linear light ([`NIGHT_GLOW_LIGHT`] for
/// white), black when it's missing.
fn night_glow_of(atmosphere: &Instance) -> [f32; 3] {
    match atmosphere.property("NightGlow").and_then(Value::as_color3) {
        Some(color) => (linear([color.r, color.g, color.b]) * NIGHT_GLOW_LIGHT).to_array(),
        None => [0.0; 3],
    }
}

/// An sRGB color in linear light, as the renderer turns it.
fn linear(color: [f32; 3]) -> Vec3 {
    Vec3::from(color.map(|c| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }))
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::Color3;

    fn lighting(world: &World) -> &Instance {
        world.get(world.lighting()).unwrap()
    }

    fn set_clock(world: &mut World, hours: f64) {
        let lighting = world.lighting();
        world
            .set_property(lighting, "ClockTime", Value::Number(hours))
            .unwrap();
    }

    fn add_atmosphere(world: &mut World) -> axcenity_core::InstanceId {
        let atmosphere = world.create(ClassName::Atmosphere).unwrap();
        let lighting = world.lighting();
        world.set_parent(atmosphere, Some(lighting)).unwrap();
        atmosphere
    }

    fn sun_of(world: &World) -> (Sun, Sky) {
        let mut sky = Sky::default();
        let sun = sun_and_sky(world, lighting(world), &mut sky);
        (sun, sky)
    }

    #[test]
    fn the_default_time_and_place_put_the_sun_where_it_always_was() {
        let world = World::new();
        let (sun, sky) = sun_of(&world);
        let before = Vec3::new(0.5, 1.0, 0.25).normalize();
        assert!(
            (sun.direction - before).length() < 1e-6,
            "{}",
            sun.direction
        );
        assert_eq!(sun.color, SUN_COLOR);
        assert_eq!(sun.intensity, SUN_INTENSITY);
        assert_eq!((sky.daylight, sky.stars), (1.0, 0.0));
        assert!(sky.atmosphere.is_none());
    }

    #[test]
    fn the_sun_rises_in_the_east_stands_south_at_noon_and_sets_in_the_west() {
        let rise = sun_direction(6.0, 40.0);
        assert!((rise - Vec3::X).length() < 1e-6, "{rise}");
        let noon = sun_direction(12.0, 40.0);
        assert!(noon.x.abs() < 1e-6 && noon.z > 0.0);
        assert!((noon.y.asin().to_degrees() - 50.0).abs() < 1e-4);
        let set = sun_direction(18.0, 40.0);
        assert!((set - Vec3::NEG_X).length() < 1e-6, "{set}");
        // South of the equator the noon sun is to the north.
        assert!(sun_direction(12.0, -30.0).z < 0.0);
        // Past midnight it goes round again.
        assert!((sun_direction(30.0, 40.0) - rise).length() < 1e-6);
    }

    #[test]
    fn at_night_the_moon_lights_the_world_and_the_stars_come_out() {
        let mut world = World::new();
        set_clock(&mut world, 0.0);
        let (moon, sky) = sun_of(&world);
        assert!(moon.direction.y > 0.5, "the moon is up: {}", moon.direction);
        assert_eq!(moon.color, MOON_COLOR);
        assert!(moon.intensity > 0.0 && moon.intensity < SUN_INTENSITY / 4.0);
        assert_eq!(sky.stars, 1.0);
        assert!((sky.daylight - NIGHT_SKY).abs() < 1e-6);
        // At sunset neither lights the world, so changing from one to the
        // other doesn't jump.
        set_clock(&mut world, 18.0);
        assert!(sun_of(&world).0.intensity < 1e-3);
    }

    /// Lighting's Moonlight: Bright (the class's, as older worlds had) is
    /// the strong moon; Natural (new projects) dims it and its sky about 4.6
    /// stops, so the moon is about 9 stops under the sun; Moonless leaves
    /// no moon and a faint sky (coordinator, 2026-12-30: a moonlit field
    /// read brighter to automatic exposure than a daylit room).
    #[test]
    fn moonlight_sets_how_bright_the_night_is() {
        let night = |moonlight: Option<&str>| {
            let mut world = World::new();
            add_atmosphere(&mut world);
            set_clock(&mut world, 0.0);
            if let Some(moonlight) = moonlight {
                let lighting = world.lighting();
                world
                    .set_property(
                        lighting,
                        "Moonlight",
                        Value::EnumItem(axcenity_core::EnumItem {
                            enum_name: "Moonlight".to_owned(),
                            item: moonlight.to_owned(),
                        }),
                    )
                    .unwrap();
            }
            sun_of(&world)
        };
        let (bright, bright_sky) = night(None);
        let same = |a: &Sun, b: &Sun| {
            a.direction == b.direction && a.color == b.color && a.intensity == b.intensity
        };
        assert!(
            same(&night(Some("Bright")).0, &bright),
            "Bright is the class's"
        );
        let (natural, natural_sky) = night(Some("Natural"));
        let (moonless, moonless_sky) = night(Some("Moonless"));
        assert_eq!(natural.direction, bright.direction);
        let ratio = natural.intensity / bright.intensity;
        assert!((ratio - NATURAL_MOON).abs() < 1e-6, "{ratio}");
        let stops = (SUN_INTENSITY / natural.intensity).log2();
        assert!((8.5..10.5).contains(&stops), "{stops} stops under the sun");
        assert_eq!(moonless.intensity, 0.0);
        let air = |sky: &Sky| sky.atmosphere.unwrap().moon_brightness;
        assert!((air(&natural_sky) / air(&bright_sky) - NATURAL_MOON).abs() < 1e-6);
        assert!(air(&moonless_sky) > 0.0 && air(&moonless_sky) <= air(&natural_sky) / 8.0 + 1e-9);
        // By day it changes nothing.
        let day = |moonlight| {
            let mut world = World::new();
            add_atmosphere(&mut world);
            let lighting = world.lighting();
            world
                .set_property(
                    lighting,
                    "Moonlight",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "Moonlight".to_owned(),
                        item: String::from(moonlight),
                    }),
                )
                .unwrap();
            sun_of(&world).0
        };
        assert!(same(&day("Natural"), &day("Bright")));
        // The flat ambient light dims with it at night, and not by day.
        let share = |moonlight: &str, clock: f64| {
            let mut world = World::new();
            set_clock(&mut world, clock);
            let lighting = world.lighting();
            world
                .set_property(
                    lighting,
                    "Moonlight",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "Moonlight".to_owned(),
                        item: moonlight.to_owned(),
                    }),
                )
                .unwrap();
            ambient_share(world.get(world.lighting()).unwrap())
        };
        assert_eq!(share("Bright", 0.0), 1.0);
        assert_eq!(share("Natural", 12.0), 1.0);
        assert!((share("Natural", 0.0) - NATURAL_MOON).abs() < 1e-6);
        assert!((share("Moonless", 0.0) - MOONLESS_SKY).abs() < 1e-6);
        // And automatic exposure keeps a little more of the night's dark.
        let keep = |moonlight: &str, clock: f64| {
            let mut world = World::new();
            set_clock(&mut world, clock);
            let lighting = world.lighting();
            world
                .set_property(
                    lighting,
                    "Moonlight",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "Moonlight".to_owned(),
                        item: moonlight.to_owned(),
                    }),
                )
                .unwrap();
            dark_keep_at(world.get(world.lighting()).unwrap(), 0.33)
        };
        assert_eq!(keep("Bright", 0.0), 0.33);
        assert_eq!(keep("Natural", 12.0), 0.33);
        assert!((keep("Natural", 0.0) - (0.33 + 0.67 * TWILIGHT_KEEP)).abs() < 1e-6);
    }

    #[test]
    fn through_an_atmosphere_the_sun_reddens_toward_dusk() {
        let mut world = World::new();
        add_atmosphere(&mut world);
        let lighting = world.lighting();
        world
            .set_property(lighting, "GeographicLatitude", Value::Number(40.0))
            .unwrap();
        set_clock(&mut world, 12.0);
        let (noon, sky) = sun_of(&world);
        let air = sky.atmosphere.expect("the Lighting's Atmosphere");
        assert_eq!(air.density, 1.0);
        assert_eq!((air.tint, air.decay), ([1.0; 3], [1.0; 3]));
        set_clock(&mut world, 17.6);
        let (dusk, _) = sun_of(&world);
        let redness = |sun: &Sun| sun.color[0] / sun.color[2].max(1e-3);
        assert!(
            redness(&dusk) > 2.0 * redness(&noon),
            "{dusk:?} vs {noon:?}"
        );
        assert!(dusk.intensity < noon.intensity);
        // Lower, so shadows are longer.
        assert!(dusk.direction.y < noon.direction.y);
    }

    #[test]
    fn the_atmospheres_properties_set_its_air() {
        let mut world = World::new();
        let atmosphere = add_atmosphere(&mut world);
        for (name, value) in [
            ("Density", Value::Number(0.79)),
            ("Offset", Value::Number(0.5)),
            ("Glare", Value::Number(3.0)),
            ("Haze", Value::Number(20.0)),
            ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
        ] {
            world.set_property(atmosphere, name, value).unwrap();
        }
        let air = sun_of(&world).1.atmosphere.unwrap();
        assert!((air.density - 2.0).abs() < 1e-6);
        assert_eq!((air.altitude, air.glare, air.haze), (0.5, 3.0, 10.0));
        assert!(air.tint[0] > 1.5, "white is brighter than the default grey");
    }

    #[test]
    fn sunset_warmth_and_tint_change_a_setting_suns_color_and_not_noons() {
        let mut world = World::new();
        let atmosphere = add_atmosphere(&mut world);
        let lighting = world.lighting();
        world
            .set_property(lighting, "GeographicLatitude", Value::Number(40.0))
            .unwrap();
        let colors = |world: &World| {
            let mut world = world.clone();
            set_clock(&mut world, 12.0);
            let noon = sun_of(&world).0;
            set_clock(&mut world, 17.6);
            let (dusk, sky) = sun_of(&world);
            (noon, dusk, sky)
        };
        let (noon, dusk, _) = colors(&world);
        world
            .set_property(atmosphere, "SunsetWarmth", Value::Number(2.0))
            .unwrap();
        let (_, deeper, sky) = colors(&world);
        assert_eq!(sky.atmosphere.unwrap().sunset_warmth, 2.0);
        let redness = |sun: &Sun| sun.color[0] / sun.color[2].max(1e-3);
        assert!(redness(&deeper) > redness(&dusk), "{deeper:?} vs {dusk:?}");
        // A pink tint at dusk, none at noon.
        world
            .set_property(atmosphere, "SunsetWarmth", Value::Number(1.0))
            .unwrap();
        world
            .set_property(
                atmosphere,
                "SunsetTint",
                Value::Color3(Color3::new(1.0, 0.6, 0.8)),
            )
            .unwrap();
        let (tinted_noon, tinted_dusk, _) = colors(&world);
        assert_eq!(tinted_noon.color, noon.color);
        let blue_over_green = |sun: &Sun| sun.color[2] / sun.color[1].max(1e-3);
        assert!(
            blue_over_green(&tinted_dusk) > blue_over_green(&dusk),
            "{tinted_dusk:?}"
        );
    }
}
