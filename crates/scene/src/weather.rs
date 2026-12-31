//! The world's weather (graphics Phase 27 + Section 4 Weather Systems):
//! Lighting's first `Weather`.
//!
//! One state holds it all: what falls (rain or snow, and how hard), how wet
//! surfaces are, how much snow lies on them and how thick it is, sky-visibility
//! occlusion against roofs/solid geometry, manual interior/exterior paint
//! overrides, and dynamic snow footprints/trails.
//!
//! [`settled`] is the target surface state as the world says it should be,
//! which a draw list built from the world alone shows. A host's [`WeatherState`]
//! (inside its `Particles`) eases toward it over the Weather's `TransitionTime`,
//! occludes falling drops against solid roofs and interior volumes, presses
//! what touches the snow into it ([`prints`]: footprints, ruts and the
//! hollows things lie in), and produces the [`WeatherField`] uploaded to the
//! GPU for exterior surface masking and those prints.
//!
//! A `WeatherVolume` (an invisible part in the Workspace) sets the weather
//! in its box by hand, in place of that shelter: [`weather_volumes`] reads
//! them, the draw list carries their boxes ([`weather_boxes`]) for the
//! shaders, and a host's [`WeatherState`] keeps rain and snow out of the
//! ones whose `Precipitation` is off and lets them into the others.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_core::weather::{WeatherTarget, WeatherVolumeBox};
use axcenity_core::{ClassName, Instance, Value, Vector3, World};
use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::{
    Camera, DEFAULT_SNOW_SHARES, DEFAULT_SNOW_THICKNESS, DrawItem, DrawList, FlipbookFrame, Sprite,
    TextureSource, WEATHER_FIELD_SIZE, Weather, WeatherBox, WeatherField, WeatherPrints,
};

use crate::orientation::rotation_from_orientation;
use crate::particles::{
    FLAKE_GRID, Random, SPLASH_GRID, Surfaces, global_wind, rain_splash, rain_streak, snow_flakes,
};

mod far;
mod icicles;
mod leaves;
mod meltwater;
mod prints;
#[cfg(test)]
mod prints_tests;
mod shelter;
mod trodden;

// What drifts in under a roof's edge (Paul's Overgrown Street audit).
mod roof_drift;
pub(crate) mod rooms;

/// The most raindrops and snowflakes falling at once, at Intensity 1.
const MOST_DROPS: usize = 7000;
const MOST_FLAKES: usize = 8000;
/// The box around the camera they fall in, in units. A drop leaving one
/// side comes back in the other, so the camera never runs out of them.
const BOX: Vec3 = Vec3::new(64.0, 48.0, 64.0);
/// How fast rain and snow fall in still air, in units a second.
const RAIN_SPEED: f32 = 60.0;
const SNOW_SPEED: f32 = 5.0;
/// How far snowflakes sway from side to side as they fall, in units a
/// second.
const SNOW_SWAY: f32 = 1.5;
/// A drop this near the camera (in units) isn't drawn, and it fades in out
/// to the second distance: one a hand's width from the lens would cross
/// the whole picture as a bar (rain) or a disc (snow). Rain's streak is
/// thin enough since 2026-12-25 to come nearer: out to 10 units (until
/// round 3) it hid the very streaks wide enough to be seen.
const RAIN_NEAR: (f32, f32) = (1.5, 5.0);
const SNOW_NEAR: (f32, f32) = (2.5, 9.0);
/// The most a thing counts as standing over the ground for the snow that
/// drifts against it (units), and how many cells round a cell are searched
/// for the ground it stands on ([`bank_heights`]).
const BANK_MOST: f32 = 3.0;
const BANK_REACH: i32 = 3;
/// How deep a hollow in the ground can be (units) for the water gathering
/// in it ([`hollow_depths`]), how many cells round a cell the ground it lies
/// in is averaged over, and how far a cell may stand over the lowest
/// within two cells and still be ground (higher, it's something standing
/// on it, whose top isn't counted).
const HOLLOW_MOST: f32 = 1.0;
const HOLLOW_REACH: i32 = 5;
const HOLLOW_GROUND_STEP: f32 = 0.75;
/// Spindrift: lying snow the wind picks up and runs along the ground. The
/// most streaks of it at once; the wind (level, units a second) from which
/// it starts and by which there's all of it; how high over the snow the
/// highest run, in units; and how long a streak is, at least and at most.
/// Paul's Overgrown Street feedback (2026-12-07): streaks up to 2.8 units
/// long and half a unit up read as lines drawn across the yard in a gale.
const MOST_SPINDRIFT: usize = 2600;
const SPINDRIFT_WIND: (f32, f32) = (2.0, 13.0);
const SPINDRIFT_HEIGHT: f32 = 0.3;
const SPINDRIFT_LENGTH: (f32, f32) = (0.5, 1.4);
/// A snowflake's picture is this many units across (the clump in it about
/// a third of that), times 0.6 to 1.8: most are small, a few are clumps.
const FLAKE_SIZE: f32 = 0.2;
/// Nearer the camera than this many units a flake is out of focus: up to
/// this many times as wide right at the lens, and as much fainter as it
/// is wider, so the nearest drift past as soft blurs and not as discs.
const FLAKE_BLUR: (f32, f32) = (14.0, 2.6);

/// How far the scene's light shows on rain and snow (`Sprite::light_influence`):
/// they dim with the day and under cloud, and keep a quarter of their own
/// color, so falling snow still shows against a night sky.
const WEATHER_LIGHT: f32 = 0.75;
/// Rain is lit by the scene's light alone, as clear water is, and no
/// brighter than the light round it: with a quarter of its own white kept
/// (`WEATHER_LIGHT`, until 2026-12-25) the drops among the dark trees of
/// Paul's rainy forest read as thick white sticks over everything. How
/// solid one of its streaks is at most, and how much darker a drop is
/// under a whole canopy, lit by the light that gets through the crowns.
const RAIN_LIGHT: f32 = 1.0;
const RAIN_OPACITY: f32 = 0.3;
const RAIN_UNDER_CROWNS: f32 = 0.45;
/// A streak far off is thinner than a pixel, and only that share of the
/// pixel shows it: from the first distance (units) it's drawn more solid,
/// as a pixel-wide line as faint as it would show, up to the second times
/// as solid. Without it (until 2026-12-25 round 3) rain on Paul's PC at
/// 1080p was drawn but showed under one 8-bit level anywhere.
const RAIN_INK: (f32, f32) = (4.0, 6.0);
/// How solid a drip from a crown is at most (0.75 until 2026-12-25, with
/// the rain's old light: white beads under every tree).
const DRIP_OPACITY: f32 = 0.45;

/// Side length of the sky-visibility / surface-mask / footprint grid around the
/// camera, in cells.
const FIELD_SIZE: usize = WEATHER_FIELD_SIZE as usize;
/// World units per weather field cell.
const FIELD_CELL_SIZE: f32 = 1.0;
/// A field cell's channel 2 carries the prints' depth (0 to 1) and over it
/// the share of the sky's light that reaches the floor under the cell's
/// roof, in these steps (0 to `roof_drift::SKY_LEVELS`; lighting.wgsl's
/// `weather_cell_sky` and `weather_cell_pressed`).
pub(crate) const SKY_STEP: f32 = 2.0;

/// The prints' depth in a field cell's channel 2, the sky's share over it
/// left out ([`SKY_STEP`]).
pub(crate) fn pressed_of(channel: f32) -> f32 {
    channel - SKY_STEP * (channel / SKY_STEP).floor()
}

/// Sentinel `roof_y` meaning open sky (no solid blocker above).
const OPEN_SKY_Y: f32 = -1.0e9;
/// Maximum top-down sky-visibility rays cast per frame.
const ROOF_RAYS_PER_FRAME: usize = 512;

/// With nothing falling, lying or blowing, the roofs are kept only for the
/// sky's light (Lighting's `SkyOcclusion`), so their work is spread over
/// this many updates: the near grid's rays go out on two of them, half on
/// each (all of them every update while it's mostly unknown), its look
/// under the roofs on a third and the far field's on the other four, one
/// block each (a couple, every update while it's filling), with
/// [`ROOFS_ONLY_REFRESHED`] cells cast again in turn; the field is packed
/// again only after the near grid's turns, without what only snow and rain
/// read (banks, hollows, crowns). No update does more than one of them, so
/// none is much slower than the rest (a walk in a forest of 2,000 parts had
/// 5-9 ms updates when four far blocks went out together). Each `surfaces` call walks every part near its
/// rays (`physics::surface_hits`, about 10 µs a ray among 2,000 parts on
/// top of 0.4 ms a call): all of the weather's work every update cost
/// about 3 ms there in clear weather (the far field's 512 rays alone 5 ms
/// when it fills). The far field is kept so a room doesn't brighten as the
/// camera leaves the near field's 64 units. Roofs hardly move.
const ROOFS_ONLY_EVERY: usize = 8;

/// Known cells the near grid casts again an update to keep up with roofs
/// and doors that move: [`ROOFS_ONLY_REFRESHED`] when it's kept only for
/// the sky's light.
const ROOFS_REFRESHED: usize = 128;
const ROOFS_ONLY_REFRESHED: usize = 32;
/// The near grid's rays on each of its two turns in [`ROOFS_ONLY_EVERY`],
/// once it's filled.
const ROOFS_ONLY_RAYS: usize = ROOF_RAYS_PER_FRAME / 2;

/// Unknown far blocks past which, with only the roofs kept, half a block
/// is cast every update rather than every other one: a walk brings in a
/// strip along one side (24 blocks) or two (47) each 16 units.
const FAR_BEHIND: usize = 24;

/// Unknown far blocks past which, with only the roofs kept, a whole block
/// is cast every update (60 a second, all 576 in about 10 s): at the start,
/// after a jump, or when a run brings them in faster than half a block an
/// update (30 a second, where walking at 16 units a second brings in 24
/// straight ahead, 34 at a slant). Until 2026-12-31 two blocks were cast
/// and the field packed every update while more than 48 were unknown:
/// 1 to 4 ms an update for the first 5 seconds in a forest.
const FAR_FAR_BEHIND: usize = 96;
/// How high above the camera sky-visibility rays start, in units.
const SKY_RAY_HEIGHT: f32 = 128.0;
/// How far below the camera sky-visibility rays reach, in units.
const SKY_RAY_DEPTH: f32 = 64.0;
/// How many raindrops a second splash on what's under them at Intensity 1,
/// within [`SPLASH_REACH`] units in front of the camera, and the most that
/// land in one update (each is a ray against the world's solid surfaces).
/// 900 a second, each a crown as bright as the next, carpeted the ground
/// in like sparks (Paul's showcase review, 2026-12-20): most drops are
/// small and their splash is barely seen.
const SPLASHES_A_SECOND: f32 = 600.0;
const SPLASHES_AN_UPDATE: usize = 64;
const SPLASH_REACH: f32 = 34.0;
/// How long a splash lasts, in seconds, and how wide its crown of spray
/// gets, in units, for a middling drop. Drops come in sizes from
/// [`SPLASH_SIZES`]`.0` to `.1` times that, the small far more often
/// (`splash_scale`); a bigger one's splash lasts a little longer.
const SPLASH_LIFE: f32 = 0.16;
const SPLASH_SIZE: f32 = 0.24;
const SPLASH_SIZES: (f32, f32) = (0.45, 1.6);
/// How solid a splash's spray is at most, for the biggest drop. The
/// smallest show a third of it.
const SPLASH_OPACITY: f32 = 0.36;
/// How far a splash is turned about the line of sight at most, in degrees,
/// either way, so no two stand alike.
const SPLASH_TILT: f32 = 14.0;
/// Rain throws up no crown off ground steeper than this (the height of its
/// normal): it runs off in a film.
const SPLASH_LEVEL: f32 = 0.55;
/// A drop that lands in water splashes at its surface this much smaller,
/// and as a low spatter ([`SplashKind::Spatter`]) more often than not.
const SPLASH_ON_WATER: f32 = 0.6;
/// Rain runs off the edges of roofs and ledges: where the ground under the
/// sky drops by more than this many units from one field cell to the next,
/// drips fall from the higher one's edge.
const DRIP_LEDGE: f32 = 1.5;
/// How many drips a second fall from each unit of such an edge at Intensity
/// 1, the most that start in one update, and the most falling at once.
const DRIPS_A_SECOND: f32 = 7.0;
/// How many drips a second fall from the leaves over each unit of ground
/// under a whole canopy at Intensity 1: big drops gathered on the leaves,
/// falling from inside the crown.
const CANOPY_DRIPS_A_SECOND: f32 = 1.2;
const DRIPS_AN_UPDATE: usize = 48;
const MOST_DRIPS: usize = 900;
/// How fast a drip gains speed, in units a second each second (gravity on
/// a 0.35 m unit), and how long its streak is at most, in units.
const DRIP_GRAVITY: f32 = 28.0;
const DRIP_LENGTH: f32 = 0.7;
/// The most things in the snow whose sky-visibility rays are cast again
/// past them in one update (a query each).
const PASSERS_AN_UPDATE: usize = 4;
/// How far over the ground (units) what's above it starts to shelter it, and
/// from where it shelters it wholly: lighting.wgsl's `SHELTER_LOW`.
const SHELTER_LOW: (f32, f32) = (2.5, 4.5);
/// A plant's crown is no roof: rain and snow fall partly through it. A
/// sky-visibility ray that lands on leaves (`SurfaceHit::plant`) is cast
/// on through them, past at most this many crowns, to what's under them.
const CANOPY_LAYERS: usize = 3;
/// How much of what falls one crown catches: the cell's canopy is
/// `1 - (1 - this)^crowns`, from 0 (open) to 1 (under crown after crown).
const CANOPY_CATCH: f32 = 0.7;
/// The most of the falling drops a whole canopy keeps off what's under it
/// (the rest fall through between its leaves).
const CANOPY_DROPS: f32 = 0.6;
/// How the canopy is carried in the field's channel 1 in Auto cells (ones
/// not painted Interior or Exterior, which are -1 and +1): from 0 to this,
/// below the 0.5 the shaders read as painted. Matches lighting.wgsl's
/// `CANOPY_CODE`.
const CANOPY_CODE: f32 = 0.45;
/// How many cells (units) each way a crown's canopy is softened over in the
/// field, so the ground under a tree shades off into the open round it
/// rather than stopping at the crown's 1-unit cells.
const CANOPY_SPREAD: i32 = 2;
/// How high a plant's trunk stands over the ground for the snow drifting
/// against it ([`bank_heights`]), in units.
const TRUNK_STANDS: f32 = 3.0;

/// Manual interior/exterior surface override painted on a 1-unit world XZ cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceMaskKind {
    /// Forces the cell to stay dry and snow-free and blocks precipitation.
    Interior,
    /// Forces the cell to be exposed to rain/snow even under geometry.
    Exterior,
}

impl SurfaceMaskKind {
    fn as_shader_value(self) -> f32 {
        match self {
            Self::Interior => -1.0,
            Self::Exterior => 1.0,
        }
    }
}

/// Parses a `Weather.SurfaceMask` property string (`"x,z:I;x,z:E"`) into a
/// sorted map of integer XZ cells to manual overrides.
pub fn parse_surface_mask(raw: &str) -> BTreeMap<(i32, i32), SurfaceMaskKind> {
    let mut map = BTreeMap::new();
    for entry in raw.split(';') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let Some((coords, kind)) = entry.split_once(':') else {
            continue;
        };
        let Some((xs, zs)) = coords.split_once(',') else {
            continue;
        };
        let (Ok(x), Ok(z)) = (xs.trim().parse::<i32>(), zs.trim().parse::<i32>()) else {
            continue;
        };
        let kind = match kind.trim() {
            "I" | "i" | "interior" => SurfaceMaskKind::Interior,
            "E" | "e" | "exterior" => SurfaceMaskKind::Exterior,
            _ => continue,
        };
        map.insert((x, z), kind);
    }
    map
}

/// Serializes a manual interior/exterior cell map back into `Weather.SurfaceMask`.
pub fn format_surface_mask(mask: &BTreeMap<(i32, i32), SurfaceMaskKind>) -> String {
    let mut out = String::new();
    for (&(x, z), &kind) in mask {
        if !out.is_empty() {
            out.push(';');
        }
        let code = match kind {
            SurfaceMaskKind::Interior => 'I',
            SurfaceMaskKind::Exterior => 'E',
        };
        out.push_str(&format!("{x},{z}:{code}"));
    }
    out
}

/// Paints (or erases when `kind` is `None`) all integer XZ cells within
/// `radius` units of `(world_x, world_z)`. Returns `true` if the mask changed.
pub fn paint_surface_mask(
    mask: &mut BTreeMap<(i32, i32), SurfaceMaskKind>,
    world_x: f32,
    world_z: f32,
    radius: f32,
    kind: Option<SurfaceMaskKind>,
) -> bool {
    let radius = radius.max(0.5);
    let r2 = radius * radius;
    let min_x = (world_x - radius).floor() as i32;
    let max_x = (world_x + radius).floor() as i32;
    let min_z = (world_z - radius).floor() as i32;
    let max_z = (world_z + radius).floor() as i32;
    let mut changed = false;
    for cz in min_z..=max_z {
        for cx in min_x..=max_x {
            let dx = (cx as f32 + 0.5) - world_x;
            let dz = (cz as f32 + 0.5) - world_z;
            if dx * dx + dz * dz > r2 {
                continue;
            }
            match kind {
                Some(k) => {
                    if mask.insert((cx, cz), k) != Some(k) {
                        changed = true;
                    }
                }
                None => {
                    if mask.remove(&(cx, cz)).is_some() {
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}

/// What the world's Weather asks for, each from 0 to 1 (except thickness and
/// fade/transition times).
#[derive(Clone, Debug, PartialEq)]
struct Target {
    /// How hard rain and snow fall (only one of them is above 0).
    rain: f32,
    snow: f32,
    /// How wet surfaces are, and how much snow covers them: at least as
    /// much as what's falling.
    wetness: f32,
    cover: f32,
    /// Snow layer thickness in units (0..2).
    snow_thickness: f32,
    /// Its share in the open and under a whole canopy.
    snow_shares: [f32; 2],
    /// How often lightning flashes (0 to 1).
    lightning: f32,
    /// How long the icicles along the eaves are (0 to 1), and how far it's
    /// thawing (0 to 1, by a Climate's temperature): they drip then.
    icicles: f32,
    thaw: f32,
    /// Seconds a change takes to ease in.
    transition: f32,
    /// Whether sky-visibility occlusion is active.
    occlusion: bool,
    /// Whether dynamic snow footprints are active.
    footprints: bool,
    /// Seconds footprints take to fade back out.
    footprint_fade: f32,
    /// Raw `SurfaceMask` string for change detection.
    surface_mask: String,
}

impl Default for Target {
    fn default() -> Self {
        Self {
            rain: 0.0,
            snow: 0.0,
            wetness: 0.0,
            cover: 0.0,
            snow_thickness: DEFAULT_SNOW_THICKNESS,
            snow_shares: DEFAULT_SNOW_SHARES,
            lightning: 0.0,
            icicles: 0.0,
            thaw: 0.0,
            transition: 0.0,
            occlusion: true,
            footprints: true,
            footprint_fade: 30.0,
            surface_mask: String::new(),
        }
    }
}

impl Target {
    fn of(world: &World) -> Self {
        let lighting = world.get(world.lighting());
        let mut target = lighting
            .and_then(|lighting| weather_in(world, lighting))
            .map_or_else(Self::default, Self::read);
        target.thaw = thaw_of(world);
        target
    }

    fn read(weather: &Instance) -> Self {
        // What falls and lies is core's to read (`core::weather`), the same
        // for scripts' `GetWeatherAt`.
        let shared = WeatherTarget::read(weather);
        let occlusion = weather
            .property("OcclusionEnabled")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let footprints = weather
            .property("FootprintsEnabled")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let footprint_fade = match weather.property("FootprintFadeTime") {
            Some(Value::Number(value)) if value.is_finite() => value.max(0.5) as f32,
            _ => 30.0,
        };
        let surface_mask = match weather.property("SurfaceMask") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        Self {
            rain: shared.rain,
            snow: shared.snowfall,
            wetness: shared.wetness,
            cover: shared.cover,
            snow_thickness: shared.snow_thickness,
            snow_shares: shared.snow_shares,
            lightning: shared.lightning,
            icicles: match weather.property("Icicles") {
                Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, 1.0) as f32,
                _ => 0.0,
            },
            thaw: 0.0,
            transition: shared.transition,
            occlusion,
            footprints,
            footprint_fade,
            surface_mask,
        }
    }

    fn look(&self) -> Weather {
        Weather {
            wetness: self.wetness,
            snow: self.cover,
            snow_thickness: if self.cover > 0.0 {
                self.snow_thickness
            } else {
                0.0
            },
            snow_shares: self.snow_shares,
            rain: self.rain,
            snowfall: self.snow,
            lightning: self.lightning,
        }
    }
}

/// Lighting's first Weather, if it has one.
fn weather_in<'a>(world: &'a World, lighting: &Instance) -> Option<&'a Instance> {
    lighting
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .find(|child| child.class() == ClassName::Weather)
}

/// How wet and snowy the world's surfaces are once its Weather has eased
/// in. Without a Weather, dry and bare.
pub(crate) fn settled(world: &World) -> Weather {
    Target::of(world).look()
}

/// How far it's thawing, 0 to 1, by the temperature of Lighting's first
/// Climate (none: 0): icicles drip from 0.5 degrees, fully by 4.
fn thaw_of(world: &World) -> f32 {
    let Some(climate) = world
        .get(world.lighting())
        .and_then(|lighting| {
            lighting
                .children()
                .iter()
                .filter_map(|&id| world.get(id))
                .find(|child| child.class() == ClassName::Climate)
        })
        .filter(|climate| climate.property("Enabled").and_then(Value::as_bool) != Some(false))
    else {
        return 0.0;
    };
    match climate.property("Temperature") {
        Some(Value::Number(degrees)) if degrees.is_finite() => {
            ((*degrees as f32 - 0.5) / 3.5).clamp(0.0, 1.0)
        }
        _ => 0.0,
    }
}

/// The weather now, partway to what the world asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Eased {
    rain: f32,
    snow: f32,
    wetness: f32,
    cover: f32,
    snow_thickness: f32,
    snow_shares: [f32; 2],
    lightning: f32,
    icicles: f32,
}

impl Eased {
    fn settled(target: &Target) -> Self {
        Self {
            rain: target.rain,
            snow: target.snow,
            wetness: target.wetness,
            cover: target.cover,
            snow_thickness: target.snow_thickness,
            snow_shares: target.snow_shares,
            lightning: target.lightning,
            icicles: target.icicles,
        }
    }
}

/// One raindrop or snowflake.
#[derive(Clone, Copy, Debug)]
struct Drop {
    /// Where it is inside [`BOX`], repeated across the world.
    position: Vec3,
    /// How much faster or slower than the rest it falls.
    speed: f32,
    /// Where in its sway a snowflake is.
    phase: f32,
}

/// A raindrop's splash: a crown of spray thrown up from where it landed.
#[derive(Clone, Copy, Debug)]
struct Splash {
    /// Where the drop landed.
    position: Vec3,
    /// Seconds since it landed, and how long it lasts.
    age: f32,
    life: f32,
    /// How wide its crown gets, in units.
    size: f32,
    /// How big the drop was against a middling one ([`SPLASH_SIZES`]).
    scale: f32,
    /// Which of the four splashes in [`rain_splash`]'s picture it shows.
    picture: u32,
    /// How far it's turned about the line of sight, in degrees.
    tilt: f32,
}

/// The four splashes [`rain_splash`]'s picture holds, as its frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum SplashKind {
    /// A wide crown of short jets.
    Crown = 0,
    /// A narrow crown with a column standing in its middle.
    Column = 1,
    /// A few beads thrown low, no crown: a small drop, or one into water.
    Spatter = 2,
    /// A small crown leaning one way.
    Leaning = 3,
}

impl Splash {
    /// A drop's splash at `position`, as big as `scale` says (from
    /// `splash_scale`), its kind and turn from `random`.
    fn new(position: Vec3, scale: f32, on_water: bool, random: &mut Random) -> Self {
        let kind = if on_water || scale < 0.6 {
            if random.next() < 0.7 {
                SplashKind::Spatter
            } else {
                SplashKind::Leaning
            }
        } else {
            match (random.next() * 3.0) as u32 {
                0 => SplashKind::Crown,
                1 => SplashKind::Column,
                _ => SplashKind::Leaning,
            }
        };
        let scale = if on_water {
            scale * SPLASH_ON_WATER
        } else {
            scale
        };
        Splash {
            position,
            age: 0.0,
            life: SPLASH_LIFE * (0.75 + 0.35 * scale) * (0.85 + 0.3 * random.next()),
            size: SPLASH_SIZE * scale * (0.85 + 0.3 * random.next()),
            scale,
            picture: kind as u32,
            tilt: (random.next() * 2.0 - 1.0) * SPLASH_TILT,
        }
    }
}

/// How big a drop is against a middling one: from [`SPLASH_SIZES`]`.0` to
/// `.1`, most of them small, as raindrops are.
fn splash_scale(random: &mut Random) -> f32 {
    let (least, most) = SPLASH_SIZES;
    least + (most - least) * random.next().powf(2.2)
}

/// A grain of powder snow thrown up by a foot ([`prints::Kick`]): flying
/// up and ahead, held back by the air, falling, and thinning out.
#[derive(Clone, Copy, Debug)]
struct Puff {
    position: Vec3,
    velocity: Vec3,
    /// Seconds since it was thrown, how long it lasts, and how wide it
    /// starts, in units.
    age: f32,
    life: f32,
    size: f32,
    /// Which of the flakes' pictures it shows.
    picture: u32,
}

/// Kicked-up powder (Paul's Overgrown Street audit, 2026-12-06): how many
/// grains a step throws, and more as deep as it goes; the most in the air
/// at once; how fast they fly ahead and up (units a second, least and
/// most); how hard they fall and how quickly the air holds them back (a
/// second); how long they last (seconds); and how wide they are, a share
/// of the snow's thickness (at least the second, at most the third, in
/// units). They spread to this many times as wide as they thin out.
const PUFF_GRAINS: (f32, f32) = (5.0, 9.0);
const MOST_PUFFS: usize = 600;
const PUFF_AHEAD: (f32, f32) = (0.8, 2.6);
const PUFF_UP: (f32, f32) = (1.6, 3.6);
const PUFF_FALL: f32 = 9.0;
const PUFF_DRAG: f32 = 3.0;
const PUFF_LIFE: (f32, f32) = (0.45, 0.9);
const PUFF_SIZE: (f32, f32, f32) = (0.18, 0.1, 0.35);
const PUFF_SPREAD: f32 = 1.8;

/// A drip of rainwater falling from the edge of a roof or ledge.
#[derive(Clone, Copy, Debug)]
struct Drip {
    position: Vec3,
    /// How fast it falls now, in units a second.
    speed: f32,
    /// The height of what it lands on.
    floor: f32,
}

/// One interior `GraphicsVolume` box (a `GraphicsVolume` with a `FogEffect`
/// whose `Interior` is true), cached for precipitation occlusion.
#[derive(Clone, Copy, Debug)]
struct InteriorBox {
    center: Vec3,
    inv_rotation: Quat,
    half_extent: Vec3,
}

impl InteriorBox {
    fn contains(&self, point: Vec3) -> bool {
        let local = self.inv_rotation * (point - self.center);
        local.x.abs() <= self.half_extent.x
            && local.y.abs() <= self.half_extent.y
            && local.z.abs() <= self.half_extent.z
    }
}

/// One enabled `WeatherVolume`: the box the shaders take, and whether rain
/// and snow fall inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WeatherVolume {
    pub weather_box: WeatherBox,
    /// The volume's `Precipitation`: false keeps drops out even under open
    /// sky, true lets them fall even under a roof.
    pub precipitation: bool,
    /// The volume as core reads it, which measures points against it the
    /// same way for scripts (`core::weather::weather_at`).
    shape: WeatherVolumeBox,
}

impl WeatherVolume {
    /// Whether `point` is in the box (at its faces).
    fn contains(&self, point: Vec3) -> bool {
        self.shape.contains(Vector3::new(point.x, point.y, point.z))
    }

    /// How far inside the box `point` is: whole inside, fading to none
    /// across its faces over its `BlendDistance`, half outside them and
    /// half inside (lighting.wgsl's `weather_box_inside`).
    fn inside(&self, point: Vec3) -> f32 {
        self.shape.inside(Vector3::new(point.x, point.y, point.z))
    }
}

/// The world's enabled WeatherVolumes in the Workspace (not the ones kept
/// inside a UnionOperation), in the order they apply: lowest `Priority`
/// first, equal ones in Explorer order, so of two that overlap the later
/// one wins (`core::weather::weather_volumes`).
pub(crate) fn weather_volumes(world: &World) -> Vec<WeatherVolume> {
    axcenity_core::weather::weather_volumes(world)
        .into_iter()
        .map(|shape| {
            let v = |v: Vector3| Vec3::new(v.x, v.y, v.z);
            let rotation = rotation_from_orientation(shape.orientation);
            WeatherVolume {
                weather_box: WeatherBox {
                    to_box: Mat4::from_rotation_translation(rotation, v(shape.center)).inverse(),
                    half_size: v(shape.half_size),
                    blend: shape.blend,
                    wetness: shape.wetness,
                    snow: shape.snow,
                },
                precipitation: shape.precipitation,
                shape,
            }
        })
        .collect()
}

/// [`weather_volumes`]' boxes, for the draw list.
pub(crate) fn weather_boxes(world: &World) -> Vec<WeatherBox> {
    weather_volumes(world)
        .into_iter()
        .map(|volume| volume.weather_box)
        .collect()
}

/// The share of the world's snow that lies on the ground at `ground`, under
/// a thing whose top is at `top`: what a WeatherVolume there sets (the last
/// one the point is in, at its faces: its `BlendDistance` isn't counted),
/// else none in a cell painted Interior or in an Interior GraphicsVolume,
/// else none under a roof. The roof is the sky-visibility grid's height in
/// the point's cell, which may be the thing's own top: only what stands
/// over the thing shelters the ground under it, and only from
/// [`SHELTER_LOW`] over the ground, as in lighting.wgsl's
/// `weather_cell_exposure` (which blends between cells; this reads one),
/// less the snow that drifts in under it (`shelter`).
fn snow_share(
    volumes: &[WeatherVolume],
    manual_mask: &BTreeMap<(i32, i32), SurfaceMaskKind>,
    interiors: &[InteriorBox],
    grid: Option<&SkyGrid>,
    ground: Vec3,
    top: f32,
) -> f32 {
    if let Some(volume) = volumes.iter().rev().find(|volume| volume.contains(ground)) {
        return volume.weather_box.snow;
    }
    match manual_mask.get(&(ground.x.floor() as i32, ground.z.floor() as i32)) {
        Some(SurfaceMaskKind::Interior) => return 0.0,
        Some(SurfaceMaskKind::Exterior) => return 1.0,
        None => {}
    }
    if interiors.iter().any(|interior| interior.contains(ground)) {
        return 0.0;
    }
    match grid.and_then(|grid| grid.roof_at(ground.x, ground.z)) {
        Some(roof) if roof > OPEN_SKY_Y * 0.5 && roof > top + 0.3 => {
            let t = ((roof - ground.y - SHELTER_LOW.0) / (SHELTER_LOW.1 - SHELTER_LOW.0))
                .clamp(0.0, 1.0);
            let drift = grid.map_or(0.0, |grid| grid.drift_at(ground.x, ground.z));
            (1.0 - t * t * (3.0 - 2.0 * t)).max(drift)
        }
        _ => 1.0,
    }
}

/// Cached 64×64 world-space sky-visibility ceiling height grid around the camera.
#[derive(Debug)]
struct SkyGrid {
    origin: [i32; 2],
    /// `FIELD_SIZE * FIELD_SIZE` highest solid surface Y seen from above, or
    /// [`OPEN_SKY_Y`] if open sky.
    roof_y: Vec<f32>,
    /// How much of what falls the plants' crowns over each cell catch, 0
    /// to 1 (see [`CANOPY_CATCH`]); `roof_y` is what's under them.
    canopy: Vec<f32>,
    /// The top of the highest crown over each cell ([`OPEN_SKY_Y`] with
    /// none): drops below it are thinned out.
    canopy_y: Vec<f32>,
    /// Whether a plant's trunk stands in each cell (the foot of the first
    /// crown over it, physics' `RayHit::plant`, is in the cell): snow
    /// drifts against it ([`TRUNK_STANDS`]).
    trunk: Vec<bool>,
    /// True if cell has been raycast at least once at its current world XZ.
    sampled: Vec<bool>,
    /// The part each cell's top is, when the host says: a cell whose part
    /// is gone is cast again at once ([`refresh`](Self::refresh)).
    roof_part: Vec<Option<axcenity_core::InstanceId>>,
    /// What's under each cell's top: solid, or how much snow drifts in
    /// under it ([`shelter`]).
    roof_drift: roof_drift::RoofDrift,
    /// The rooms round the camera, from the overhangs, for the light that
    /// comes in and bounces round them ([`rooms`]).
    rooms: rooms::Rooms,
    /// The way toward the sun, for where it comes into the rooms.
    sun: Vec3,
    /// Rolling refresh index so moving roofs/doors eventually update.
    cursor: usize,
    /// Last camera Y used for ray height bounds.
    camera_y: f32,
}

impl SkyGrid {
    fn new(origin: [i32; 2], camera_y: f32) -> Self {
        let count = FIELD_SIZE * FIELD_SIZE;
        Self {
            origin,
            roof_y: vec![OPEN_SKY_Y; count],
            canopy: vec![0.0; count],
            canopy_y: vec![OPEN_SKY_Y; count],
            trunk: vec![false; count],
            sampled: vec![false; count],
            roof_part: vec![None; count],
            roof_drift: roof_drift::RoofDrift::new(count),
            rooms: rooms::Rooms::new(count),
            sun: Vec3::Y,
            cursor: 0,
            camera_y,
        }
    }

    /// Shifts the grid to `new_origin`, preserving any cells that still overlap.
    fn recenter(&mut self, new_origin: [i32; 2], camera_y: f32) {
        self.camera_y = camera_y;
        if new_origin == self.origin {
            return;
        }
        let count = FIELD_SIZE * FIELD_SIZE;
        let mut next_roof = vec![OPEN_SKY_Y; count];
        let mut next_canopy = vec![0.0; count];
        let mut next_canopy_y = vec![OPEN_SKY_Y; count];
        let mut next_trunk = vec![false; count];
        let mut next_sampled = vec![false; count];
        let mut next_part = vec![None; count];
        let dx = new_origin[0] - self.origin[0];
        let dz = new_origin[1] - self.origin[1];
        for z in 0..FIELD_SIZE {
            let old_z = z as i32 + dz;
            if old_z < 0 || old_z >= FIELD_SIZE as i32 {
                continue;
            }
            for x in 0..FIELD_SIZE {
                let old_x = x as i32 + dx;
                if old_x < 0 || old_x >= FIELD_SIZE as i32 {
                    continue;
                }
                let old_idx = (old_z as usize) * FIELD_SIZE + (old_x as usize);
                let new_idx = z * FIELD_SIZE + x;
                next_roof[new_idx] = self.roof_y[old_idx];
                next_canopy[new_idx] = self.canopy[old_idx];
                next_canopy_y[new_idx] = self.canopy_y[old_idx];
                next_trunk[new_idx] = self.trunk[old_idx];
                next_sampled[new_idx] = self.sampled[old_idx];
                next_part[new_idx] = self.roof_part[old_idx];
            }
        }
        self.roof_drift.shift(dx, dz, FIELD_SIZE);
        self.rooms.shift(dx, dz, FIELD_SIZE);
        self.origin = new_origin;
        self.roof_y = next_roof;
        self.canopy = next_canopy;
        self.canopy_y = next_canopy_y;
        self.trunk = next_trunk;
        self.sampled = next_sampled;
        self.roof_part = next_part;
    }

    /// Casts again, ahead of the rest, the cells that edits since the last
    /// update may have changed: those `boxes` (world X and Z, least and
    /// most) cover, a cell round them, and when `removed`, every cell whose
    /// top was a part that's no longer in the Workspace, and a cell round
    /// each. Their old tops stay until they're cast, and what's under
    /// them is looked at again then. Until 2026-12-25 an edit waited for
    /// the rolling refresh, a few cells at a time: a deleted house left
    /// its shadow on the ground for several seconds (Paul).
    fn refresh(&mut self, world: &World, edits: &Edits) -> bool {
        let Edits {
            boxes,
            parts,
            removed,
        } = edits;
        let side = FIELD_SIZE as i32;
        let mut marked = false;
        let mut mark = |sampled: &mut Vec<bool>, x: i32, z: i32| {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let (gx, gz) = (x + dx, z + dz);
                    if gx >= 0 && gz >= 0 && gx < side && gz < side {
                        sampled[(gz * side + gx) as usize] = false;
                        marked = true;
                    }
                }
            }
        };
        for &[x0, z0, x1, z1] in boxes {
            let from = (
                x0.floor() as i32 - self.origin[0],
                z0.floor() as i32 - self.origin[1],
            );
            let to = (
                x1.floor() as i32 - self.origin[0],
                z1.floor() as i32 - self.origin[1],
            );
            if to.0 < -1 || to.1 < -1 || from.0 > side || from.1 > side {
                continue;
            }
            for z in from.1.max(-1)..=to.1.min(side) {
                for x in from.0.max(-1)..=to.0.min(side) {
                    mark(&mut self.sampled, x, z);
                }
            }
        }
        if *removed || !parts.is_empty() {
            let workspace = world.workspace();
            for index in 0..self.roof_part.len() {
                // Where a part that changed or left stood before.
                let gone = self.roof_part[index].is_some_and(|part| {
                    parts.contains(&part) || (*removed && !world.is_descendant_of(part, workspace))
                });
                if gone {
                    self.roof_part[index] = None;
                    mark(&mut self.sampled, index as i32 % side, index as i32 / side);
                }
            }
        }
        marked
    }

    /// Casts up to [`ROOF_RAYS_PER_FRAME`] top-down rays via `surfaces`,
    /// prioritizing unsampled cells first and then rolling through existing
    /// cells so dynamic roofs/doors stay fresh. A ray that lands on one of
    /// `passers` (a character, or a part lying in the snow) is cast again
    /// past it: what moves over the ground is no roof to it.
    fn update(
        &mut self,
        surfaces: &mut Surfaces,
        passers: &[prints::Passer],
        wind: Vec3,
        see_through: SeeThrough,
    ) {
        self.cast(surfaces, passers, ROOFS_REFRESHED, ROOF_RAYS_PER_FRAME);
        self.look_under(surfaces, wind, see_through);
    }

    /// How many cells haven't been cast yet at their place.
    fn unknown(&self) -> usize {
        self.sampled.iter().filter(|&&done| !done).count()
    }

    /// The rays of [`update`](Self::update), without looking under the
    /// roofs: up to `most` of them, casting up to `refreshed` known cells
    /// again.
    fn cast(
        &mut self,
        surfaces: &mut Surfaces,
        passers: &[prints::Passer],
        refreshed: usize,
        most: usize,
    ) {
        let count = FIELD_SIZE * FIELD_SIZE;
        let mut indices = Vec::with_capacity(most);
        for (idx, &done) in self.sampled.iter().enumerate() {
            if !done {
                indices.push(idx);
                if indices.len() >= most {
                    break;
                }
            }
        }
        if indices.len() < most {
            let extra = (most - indices.len()).min(refreshed);
            for _ in 0..extra {
                let idx = self.cursor % count;
                self.cursor = (self.cursor + 1) % count;
                if self.sampled[idx] {
                    indices.push(idx);
                }
            }
        }
        let top_y = self.camera_y + SKY_RAY_HEIGHT;
        let bottom_y = self.camera_y - SKY_RAY_DEPTH;
        if indices.is_empty() {
            return;
        }
        let places: Vec<(f32, f32)> = indices
            .iter()
            .map(|&idx| {
                let gx = (idx % FIELD_SIZE) as i32;
                let gz = (idx / FIELD_SIZE) as i32;
                (
                    (self.origin[0] + gx) as f32 + 0.5,
                    (self.origin[1] + gz) as f32 + 0.5,
                )
            })
            .collect();
        let columns = cast_columns(
            surfaces,
            &places,
            FIELD_CELL_SIZE,
            (top_y, bottom_y),
            passers,
        );
        for (&idx, column) in indices.iter().zip(columns) {
            if !self.sampled[idx] || (self.roof_y[idx] - column.roof).abs() > 0.05 {
                self.roof_drift.changed(idx, FIELD_SIZE);
            }
            self.roof_y[idx] = column.roof;
            self.canopy[idx] = column.canopy;
            self.canopy_y[idx] = column.canopy_y;
            self.trunk[idx] = column.trunk;
            self.roof_part[idx] = column.part;
            self.sampled[idx] = true;
        }
    }

    /// Once every cell's top is known, looks under some of them for what
    /// shelters the ground and how much snow drifts in ([`shelter`]).
    fn look_under(&mut self, surfaces: &mut Surfaces, wind: Vec3, see_through: SeeThrough) {
        let bottom_y = self.camera_y - SKY_RAY_DEPTH;
        if self.sampled.iter().all(|&done| done) {
            self.roof_drift.update(
                surfaces,
                &self.roof_y,
                FIELD_SIZE,
                self.origin,
                (self.camera_y, bottom_y),
                wind,
                see_through,
            );
            self.rooms.update(
                surfaces,
                &self.roof_drift,
                &self.roof_y,
                FIELD_SIZE,
                self.origin,
                self.sun,
                see_through,
            );
        }
    }

    /// How much of the snow drifts in under the top of the cell at world
    /// `(x, z)` (0 outside the grid).
    fn drift_at(&self, x: f32, z: f32) -> f32 {
        self.cell_at(x, z)
            .map_or(0.0, |cell| self.roof_drift.drift(cell))
    }

    /// The cell at world `(x, z)`, if inside the grid.
    fn cell_at(&self, x: f32, z: f32) -> Option<usize> {
        let gx = (x.floor() as i32) - self.origin[0];
        let gz = (z.floor() as i32) - self.origin[1];
        if gx < 0 || gz < 0 || gx >= FIELD_SIZE as i32 || gz >= FIELD_SIZE as i32 {
            return None;
        }
        Some((gz as usize) * FIELD_SIZE + (gx as usize))
    }

    /// Looks up the cached roof height at world `(x, z)`, if inside the grid.
    fn roof_at(&self, x: f32, z: f32) -> Option<f32> {
        self.cell_at(x, z).map(|cell| self.roof_y[cell])
    }

    /// The ground (or roof) at world `(x, z)`: the highest solid surface
    /// seen from above, under any crowns. `None` outside the grid or where
    /// nothing has been found yet.
    fn ground_at(&self, x: f32, z: f32) -> Option<f32> {
        self.roof_at(x, z).filter(|&y| y > OPEN_SKY_Y * 0.5)
    }

    /// The crowns over world `(x, z)`, if any: how much they catch, the
    /// top of the highest, and the ground under them.
    fn crown_at(&self, x: f32, z: f32) -> Option<(f32, f32, f32)> {
        let cell = self.cell_at(x, z)?;
        let (canopy, top, ground) = (self.canopy[cell], self.canopy_y[cell], self.roof_y[cell]);
        (canopy > 0.0 && top > OPEN_SKY_Y * 0.5 && ground > OPEN_SKY_Y * 0.5 && top > ground)
            .then_some((canopy, top, ground))
    }

    /// How much of what falls at world `position` the crowns over it catch:
    /// none above the highest crown or outside the grid.
    fn canopy_at(&self, position: Vec3) -> f32 {
        self.cell_at(position.x, position.z)
            .filter(|&cell| position.y < self.canopy_y[cell])
            .map_or(0.0, |cell| self.canopy[cell])
    }
}

/// What a top-down sky ray found over one column of the world.
#[derive(Clone, Copy, Debug)]
struct Column {
    /// The highest solid surface's Y under the plants' crowns, or
    /// [`OPEN_SKY_Y`] if open sky.
    roof: f32,
    /// How much of what falls the crowns over it catch ([`CANOPY_CATCH`]).
    canopy: f32,
    /// The top of the highest crown over it ([`OPEN_SKY_Y`] with none).
    canopy_y: f32,
    /// Whether the first crown's trunk stands in its cell (`cell` units
    /// square).
    trunk: bool,
    /// The part its top is, when the host says.
    part: Option<axcenity_core::InstanceId>,
}

/// Casts a top-down ray at each of `places` (world X and Z) from `heights`
/// (top and bottom Y) via `surfaces`, on through up to [`CANOPY_LAYERS`]
/// plants' crowns: what's under them is the roof. A ray that lands on one
/// of `passers` (a character, or a part lying in the snow) is cast again
/// past it: what moves over the ground is no roof to it. Shared by the
/// field round the camera and the far field.
fn cast_columns(
    surfaces: &mut Surfaces,
    places: &[(f32, f32)],
    cell: f32,
    heights: (f32, f32),
    passers: &[prints::Passer],
) -> Vec<Column> {
    let (top_y, bottom_y) = heights;
    let paths: Vec<(Vector3, Vector3)> = places
        .iter()
        .map(|&(wx, wz)| (Vector3::new(wx, top_y, wz), Vector3::new(wx, bottom_y, wz)))
        .collect();
    let mut hits = surfaces(None, &paths);
    // Through the plants' crowns: each ray that lands on leaves is cast
    // on from just inside them (a ray starting inside a collider passes
    // out of it), all such rays in one query, past up to
    // `CANOPY_LAYERS` crowns. What's under them is the roof.
    let mut paths = paths;
    let mut crowns = vec![0u8; paths.len()];
    let mut crown_top = vec![OPEN_SKY_Y; paths.len()];
    let mut trunk = vec![false; paths.len()];
    for _ in 0..CANOPY_LAYERS {
        let through: Vec<usize> = hits
            .iter()
            .enumerate()
            .filter(|(_, hit)| hit.as_ref().is_some_and(|hit| hit.plant.is_some()))
            .map(|(ray, _)| ray)
            .collect();
        if through.is_empty() {
            break;
        }
        let on: Vec<(Vector3, Vector3)> = through
            .iter()
            .map(|&ray| {
                let hit = hits[ray].expect("a ray through leaves hit them");
                if crowns[ray] == 0 {
                    crown_top[ray] = hit.position.y;
                    // The first crown's trunk stands in this ray's cell.
                    let (x, z) = (paths[ray].0.x, paths[ray].0.z);
                    trunk[ray] = hit.plant.is_some_and(|foot| {
                        (foot.x / cell).floor() == (x / cell).floor()
                            && (foot.z / cell).floor() == (z / cell).floor()
                    });
                }
                crowns[ray] += 1;
                let from = Vector3::new(paths[ray].0.x, hit.position.y - 0.05, paths[ray].0.z);
                paths[ray].0 = from;
                (from, paths[ray].1)
            })
            .collect();
        for (ray, hit) in through.into_iter().zip(surfaces(None, &on)) {
            hits[ray] = hit;
        }
    }
    // Still on leaves after the most crowns: taken as under them all.
    for (ray, hit) in hits.iter_mut().enumerate() {
        if hit.as_ref().is_some_and(|hit| hit.plant.is_some()) {
            crowns[ray] += 1;
            *hit = None;
        }
    }
    if !passers.is_empty() {
        // Each passer's rays in one query, for the first few of them.
        let mut again: Vec<(usize, Vec<usize>)> = Vec::new();
        for (ray, hit) in hits.iter().enumerate() {
            let Some(hit) = hit else {
                continue;
            };
            let (x, z) = (paths[ray].0.x, paths[ray].0.z);
            let Some(passer) = passers
                .iter()
                .position(|passer| passer.stops(x, z, hit.position.y))
            else {
                continue;
            };
            match again.iter_mut().find(|(known, _)| *known == passer) {
                Some((_, rays)) => rays.push(ray),
                None => again.push((passer, vec![ray])),
            }
        }
        for (passer, rays) in again.into_iter().take(PASSERS_AN_UPDATE) {
            let past: Vec<(Vector3, Vector3)> = rays.iter().map(|&ray| paths[ray]).collect();
            let found = surfaces(Some(passers[passer].skip), &past);
            for (ray, hit) in rays.into_iter().zip(found) {
                hits[ray] = hit;
            }
        }
    }
    hits.into_iter()
        .enumerate()
        .map(|(ray, hit)| Column {
            roof: hit.map_or(OPEN_SKY_Y, |hit| hit.position.y),
            canopy: 1.0 - (1.0 - CANOPY_CATCH).powi(i32::from(crowns[ray])),
            canopy_y: crown_top[ray],
            trunk: trunk[ray],
            part: hit.and_then(|hit| hit.part),
        })
        .collect()
}

/// A host's weather: eased toward the world's, with its rain, snow,
/// sky-visibility occlusion grid, manual surface masks, and snow footprints.
#[derive(Debug, Default)]
pub(crate) struct WeatherState {
    /// `None` until the first update, which takes the world's weather as it
    /// is, so a world that starts in snow is already white.
    now: Option<Eased>,
    drops: Vec<Drop>,
    flakes: Vec<Drop>,
    /// Seconds snowflakes have swayed for.
    clock: f32,
    /// The wind the drops were last moved by, which slants the rain.
    wind: Vec3,
    /// Splashes of raindrops that have just landed.
    splashes: Vec<Splash>,
    /// A fraction of a splash carried over from the last update.
    splash_debt: f32,
    /// The world's identity, revision version and Workspace structure
    /// version at the last update, for the edits since ([`edits_since`]).
    edits_seen: Option<(u64, u64, u64)>,
    /// The world's water, so a drop that lands in it splashes on its
    /// surface and not on the bed under it.
    water: axcenity_core::water::WaterCache,
    /// Rainwater dripping from the edges of roofs and ledges.
    drips: Vec<Drip>,
    drip_debt: f32,
    /// Powder thrown up where feet step into or plough through the snow.
    puffs: Vec<Puff>,
    /// Last camera position observed by [`add_weather`](crate::Particles::add_weather).
    last_camera: Cell<Option<Vec3>>,
    /// The way that camera looked, level (zero if straight up or down).
    last_heading: Cell<Vec3>,
    /// Cached sky-visibility grid around the camera.
    sky_grid: Option<SkyGrid>,
    /// The coarser one past it ([`far`]), so drifts and shelter show at
    /// any distance.
    far_grid: Option<far::FarGrid>,
    /// Whether the cells painted by hand changed since the far field last
    /// took them.
    mask_changed: bool,
    /// Whether precipitation & surface occlusion is enabled.
    occlusion_enabled: bool,
    /// Cached manual interior/exterior overrides parsed from `Weather.SurfaceMask`.
    manual_mask_raw: String,
    manual_mask: BTreeMap<(i32, i32), SurfaceMaskKind>,
    /// Cached `Interior` `GraphicsVolume` boxes for precipitation occlusion.
    interiors: Vec<InteriorBox>,
    /// The world's WeatherVolumes, in the order they apply, for
    /// precipitation occlusion.
    volumes: Vec<WeatherVolume>,
    /// What's pressed into the snow round the camera.
    prints: prints::Prints,
    /// Cached GPU weather field built during `update`.
    field: Option<Arc<WeatherField>>,
    /// Tests that count their own rays turn off the roofs kept in clear,
    /// still weather for the sky's light and ray traced GI.
    #[cfg(test)]
    pub(crate) no_roofs_in_clear: bool,
    /// The terrain chunks split small over trodden snow.
    trodden: std::cell::RefCell<trodden::Trodden>,
    /// Leaves falling from the crowns round the camera and lying under
    /// them (a Season's `FallingLeaves`).
    leaves: leaves::FallingLeaves,
    /// Where the wind is kept off round the camera, behind what stands
    /// upwind ([`shelter`]): it slows the drops, flakes and leaves there,
    /// and the plants sway less (`WeatherField::shelter`).
    shelter: Option<shelter::ShelterGrid>,
    /// The eaves round the camera, which icicles hang from
    /// ([`icicles`]), and how far it's thawing (they drip then).
    eaves: icicles::Eaves,
    thaw: f32,
    icicle_drip_debt: f32,
    /// Updates since the roofs alone began to be kept ([`ROOFS_ONLY_EVERY`]).
    roofs_only_turn: usize,
    /// How wet the drip lines under the eaves are, 0 to 1 ([`meltwater`]).
    melt_wet: f32,
}

impl WeatherState {
    #[cfg(test)]
    fn no_roofs_in_clear(&self) -> bool {
        self.no_roofs_in_clear
    }
    #[cfg(not(test))]
    fn no_roofs_in_clear(&self) -> bool {
        false
    }

    /// Starts again from the world's weather as it is, such as when Play
    /// starts or stops.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Records the camera for the next sky-visibility update, and so that
    /// raindrops splash where it looks.
    pub(crate) fn note_camera(&self, camera: Camera) {
        if camera.position.is_finite() {
            self.last_camera.set(Some(camera.position));
            let ahead = camera.look_at - camera.position;
            self.last_heading
                .set(Vec3::new(ahead.x, 0.0, ahead.z).normalize_or_zero());
        }
    }

    /// Fills the sky grid and the far one round `camera` at once, where
    /// they'd otherwise take a share an update (the far one, with only the
    /// roofs kept, a block every other update), and
    /// packs the field from them: for a movie, whose first frame from a
    /// camera must show the sky's light under the roofs as the later ones
    /// do. Nothing moves on: the weather is held where it is.
    pub(crate) fn settle(
        &mut self,
        world: &World,
        camera: Camera,
        random: &mut Random,
        surfaces: &mut Surfaces,
    ) {
        self.note_camera(camera);
        let Some(position) = self.last_camera.get() else {
            return;
        };
        // Moves the grids to the camera, keeping the cells they still cover.
        self.update(world, 0.0, random, surfaces);
        let passers = self.prints.passers();
        let surfaces = &mut past_movers(world, surfaces);
        let mut cast = false;
        if let Some(grid) = self.sky_grid.as_mut() {
            while grid.unknown() > 0 {
                grid.cast(surfaces, &passers, 0, ROOF_RAYS_PER_FRAME);
                cast = true;
            }
            if cast {
                grid.look_under(surfaces, self.wind, &|id| lets_light_through(world, id));
            }
        }
        if let Some(far) = self.far_grid.as_mut() {
            let unknown = far.unknown_blocks();
            if unknown > 0 {
                far.update_blocks(surfaces, position, &passers, unknown);
                cast = true;
            }
        }
        if cast {
            // The next update is the turn the field is packed again on.
            self.roofs_only_turn = ROOFS_ONLY_EVERY - 1;
            self.update(world, 0.0, random, surfaces);
        }
    }

    /// Eases on by `seconds` toward the world's weather, moves the rain and
    /// snow, updates sky-visibility occlusion via `surfaces`, and presses
    /// what touches the snow into it.
    pub(crate) fn update(
        &mut self,
        world: &World,
        seconds: f32,
        random: &mut Random,
        surfaces: &mut Surfaces,
    ) {
        let mut parts = axcenity_core::slow_steps::Parts::new("weather");
        let target = Target::of(world);
        let now = match self.now {
            None => Eased::settled(&target),
            Some(now) => {
                // The share of a whole change made in `seconds`.
                let step = if target.transition > 0.0 {
                    seconds / target.transition
                } else {
                    1.0
                };
                let toward = |from: f32, to: f32| from + (to - from).clamp(-step, step);
                Eased {
                    rain: toward(now.rain, target.rain),
                    snow: toward(now.snow, target.snow),
                    wetness: toward(now.wetness, target.wetness),
                    cover: toward(now.cover, target.cover),
                    snow_thickness: toward(now.snow_thickness, target.snow_thickness),
                    snow_shares: [
                        toward(now.snow_shares[0], target.snow_shares[0]),
                        toward(now.snow_shares[1], target.snow_shares[1]),
                    ],
                    lightning: toward(now.lightning, target.lightning),
                    icicles: toward(now.icicles, target.icicles),
                }
            }
        };
        self.now = Some(now);
        // Still on its way to what the world asks for.
        let easing_in = now != Eased::settled(&target);
        self.occlusion_enabled = target.occlusion;

        if self.manual_mask_raw != target.surface_mask {
            self.manual_mask = parse_surface_mask(&target.surface_mask);
            self.manual_mask_raw = target.surface_mask;
            self.mask_changed = true;
        }

        let wind = global_wind(world);
        self.wind = wind;
        let camera = self.last_camera.get().unwrap_or(Vec3::ZERO);
        // The wind each drop feels where it is: less behind what shelters
        // it (last frame's shelter: it's worked out after the sky grid).
        let shelter = self.shelter.as_ref();
        let wind_at = |position: Vec3| shelter.map_or(wind, |s| s.wind_at(wind, position));
        if now.rain > 0.0 {
            fill(&mut self.drops, MOST_DROPS, random);
            for drop in &mut self.drops {
                let blown = wind_at(around(drop.position, camera));
                let velocity = blown - Vec3::Y * RAIN_SPEED * drop.speed;
                drop.position = (drop.position + velocity * seconds).rem_euclid(BOX);
            }
        }
        // The flakes move while snow falls, and while the wind runs lying
        // snow along the ground on their places (spindrift, `sprites`).
        let spindrift =
            lying_open(&now) > 0.0 && Vec3::new(wind.x, 0.0, wind.z).length() > SPINDRIFT_WIND.0;
        if now.snow > 0.0 || spindrift {
            fill(&mut self.flakes, MOST_FLAKES, random);
            self.clock += seconds;
            for flake in &mut self.flakes {
                let blown = wind_at(around(flake.position, camera));
                let velocity = flake_velocity(flake, self.clock, blown);
                flake.position = (flake.position + velocity * seconds).rem_euclid(BOX);
            }
        }

        // Leaves fall and lie on what the sky grid finds, and the litter
        // keeps out from under roofs by the field.
        let fall = leaves::LeafFall::of(world);
        // A Weathering's moss, grime and rust go by what the rain reaches
        // (aging.wgsl), so the field is kept in dry weather too.
        let aged = world.all_of(ClassName::Weathering).next().is_some();
        let weathering = now.rain > 0.0
            || now.icicles > 0.0
            || now.snow > 0.0
            || now.wetness > 0.0
            || now.cover > 0.0
            || fall.wanted()
            || aged
            || self.melt_wet > 0.0
            || !self.leaves.is_empty();
        // The wind alone needs the sky grid too, for the shelter plants
        // sway by.
        let windy =
            self.occlusion_enabled && Vec3::new(wind.x, 0.0, wind.z).length() >= shelter::CALM;
        // And the sky's light under roofs, in any weather: kept with
        // `SkyOcclusion` off too, since ray traced GI asks the roofs where
        // its probes can't say what lights a surface (lighting.wgsl's
        // `sky_open`; until 2026-12-24 a small open room's shade went
        // black again with it off).
        let roofed = self.occlusion_enabled && !self.no_roofs_in_clear();
        if !weathering && !windy && !roofed {
            self.leaves.clear();
            self.prints.clear();
            self.interiors.clear();
            self.volumes.clear();
            self.shelter = None;
            self.field = None;
            self.eaves.clear();
            return;
        }

        // Collect Interior GraphicsVolume boxes for precipitation occlusion.
        self.interiors = collect_interior_boxes(world);
        // And the WeatherVolumes, which say where drops fall before
        // anything else does.
        self.volumes = weather_volumes(world);
        self.update_splashes(world, seconds, now.rain, random, surfaces);
        parts.lap("drops, flakes, volumes and splashes");

        // Update sky-visibility grid around the camera when occlusion is enabled.
        let origin = [
            (camera.x.floor() as i32) - (FIELD_SIZE as i32 / 2),
            (camera.z.floor() as i32) - (FIELD_SIZE as i32 / 2),
        ];
        // Only the roofs for the sky's light: their work spread out.
        let roofs_only = !weathering && !windy;
        let turn = if roofs_only {
            self.roofs_only_turn = self.roofs_only_turn.wrapping_add(1);
            Some(self.roofs_only_turn % ROOFS_ONLY_EVERY)
        } else {
            self.roofs_only_turn = 0;
            None
        };
        let mut found = turn.is_none() || self.field.is_none();
        if self.occlusion_enabled {
            let grid = self
                .sky_grid
                .get_or_insert_with(|| SkyGrid::new(origin, camera.y));
            grid.recenter(origin, camera.y);
            grid.sun = world
                .get(world.lighting())
                .map(|lighting| {
                    let [x, y, z] = axcenity_core::sun::lighting_sun(lighting);
                    Vec3::new(x as f32, y as f32, z as f32)
                })
                .unwrap_or(Vec3::Y);
            let passers = self.prints.passers();
            let see_through = &|id| lets_light_through(world, id);
            let surfaces = &mut past_movers(world, surfaces);
            // What edits changed is cast again first.
            let edits = edits_since(world, &mut self.edits_seen);
            if !edits.is_empty() && grid.refresh(world, &edits) {
                found = true;
            }
            // A grid that's mostly unknown (the first updates, or after a
            // jump) is filled at the whole rate.
            let filling = grid.unknown() > ROOF_RAYS_PER_FRAME;
            match turn {
                None => grid.update(surfaces, &passers, wind, see_through),
                Some(_) if filling => grid.cast(
                    surfaces,
                    &passers,
                    ROOFS_ONLY_REFRESHED,
                    ROOF_RAYS_PER_FRAME,
                ),
                Some(0 | 4) => grid.cast(
                    surfaces,
                    &passers,
                    ROOFS_ONLY_REFRESHED / 2,
                    ROOFS_ONLY_RAYS,
                ),
                Some(2) => grid.look_under(surfaces, wind, see_through),
                Some(_) => {}
            }
            found |= filling || matches!(turn, Some(0 | 2 | 4));
            parts.lap(match turn {
                None => "sky grid",
                Some(_) if filling => "sky grid, roofs only, filling",
                Some(_) => "sky grid, roofs only",
            });
            // What stands upwind of each cell, from its ground. The sky's
            // light under roofs alone doesn't need it.
            if weathering || windy {
                let shelter = self
                    .shelter
                    .get_or_insert_with(|| shelter::ShelterGrid::new(origin));
                shelter.recenter(origin);
                let roofs = &grid.roof_y;
                shelter.update(surfaces, wind, &|cell| {
                    Some(roofs[cell]).filter(|&y| y > OPEN_SKY_Y * 0.5)
                });
            } else {
                self.shelter = None;
            }
            parts.lap("shelter");
            if !edits.is_empty()
                && let Some(far) = &mut self.far_grid
            {
                far.refresh(world, &edits);
            }
            if weathering || roofs_only {
                let far_origin = far::far_origin(camera);
                let far = self
                    .far_grid
                    .get_or_insert_with(|| far::FarGrid::new(far_origin));
                far.recenter(far_origin);
                if let Some(grid) = &self.sky_grid {
                    let drift = &grid.roof_drift;
                    far.learn_sky(grid.origin, FIELD_SIZE, || drift.sky_codes(), &|cell| {
                        drift.known(cell)
                    });
                }
                match turn {
                    None => far.update(surfaces, camera, &passers, easing_in),
                    // A block every update while many are unknown (at the
                    // start, after a jump, while running), else half a
                    // block every update while a walk brings them in, or
                    // on every other update, between the near grid's
                    // turns, while some wait (an edit's, the strip a move
                    // brought in); all packed with the next of the near
                    // grid's turns. With none waiting, half a block one
                    // update in 8 is looked at again in turn, for what
                    // changed without an edit: edits cast what they touch
                    // again.
                    Some(_) if far.unknown_blocks() > FAR_FAR_BEHIND => {
                        far.update_blocks(surfaces, camera, &passers, 1);
                    }
                    Some(_) if far.unknown_blocks() > FAR_BEHIND => {
                        far.update_half_block(surfaces, camera, &passers);
                    }
                    Some(step) if step % 2 == 1 && (step == 1 || far.waiting()) => {
                        far.update_half_block(surfaces, camera, &passers);
                    }
                    Some(_) => {}
                }
            }
            parts.lap("far grid");
        } else {
            self.far_grid = None;
            self.shelter = None;
        }

        // Icicles hang from the eaves the sky grid shows, measured
        // exactly with a few rays each.
        self.thaw = target.thaw;
        // Snow on the roofs and icicles on their edges melt in a thaw and
        // drip in a line under each edge ([`meltwater`]).
        let dripping = self.thaw * now.icicles.max(now.cover);
        self.melt_wet = meltwater::wet_after(self.melt_wet, dripping, seconds);
        match self.sky_grid.as_ref() {
            Some(grid) if self.occlusion_enabled && (now.icicles > 0.0 || self.melt_wet > 0.0) => {
                self.eaves.update(grid, surfaces, camera);
            }
            _ => self.eaves.clear(),
        }
        self.update_drips(seconds, now.rain, random);
        self.drip_from_icicles(seconds, now.icicles, random);
        let grid = self.sky_grid.as_ref().filter(|_| self.occlusion_enabled);
        self.leaves.update(
            seconds,
            &fall,
            (wind, self.shelter.as_ref()),
            camera,
            grid,
            random,
        );
        parts.lap("icicles, drips and leaves");

        // What touches the snow presses it, and old prints fill in.
        if target.footprints && now.cover > 0.05 {
            let (volumes, manual_mask, interiors) =
                (&self.volumes, &self.manual_mask, &self.interiors);
            let grid = self.sky_grid.as_ref().filter(|_| self.occlusion_enabled);
            let snow = prints::Snow {
                cover: now.cover,
                thickness: now.snow_thickness,
                falling: now.snow,
                fade: target.footprint_fade,
                share: &|ground, top| {
                    snow_share(volumes, manual_mask, interiors, grid, ground, top)
                },
            };
            self.prints.update(world, seconds, camera, &snow, surfaces);
            let kicks = self.prints.take_kicks();
            self.kick_up(&kicks, now.snow_thickness, random);
        } else {
            self.prints.clear();
        }
        self.update_puffs(seconds);
        parts.lap("prints and puffs");

        // Build GPU WeatherField when occlusion, manual masks, or prints are active.
        let prints = self.prints.prints();
        let needs_field =
            self.occlusion_enabled || !self.manual_mask.is_empty() || prints.is_some();
        if needs_field {
            if found || self.mask_changed {
                self.field = Some(Arc::new(self.build_field(origin, prints, turn.is_some())));
            }
        } else {
            self.field = None;
        }
        parts.lap("field");
    }

    /// Whether rain and snow fall at `position` by the WeatherVolumes'
    /// say: the `Precipitation` of the last one (the one that wins) the
    /// point is in, or `None` in none of them.
    fn volume_precipitation(&self, position: Vec3) -> Option<bool> {
        self.volumes
            .iter()
            .rev()
            .find(|volume| volume.contains(position))
            .map(|volume| volume.precipitation)
    }

    /// Ages the splashes and lands `rain`'s new drops on what `surfaces`
    /// finds under them, in front of the camera and nearer it more often.
    /// Drops that would land inside an Interior volume or a cell painted
    /// Interior don't, and a WeatherVolume there decides before either:
    /// none land in one whose `Precipitation` is off.
    fn update_splashes(
        &mut self,
        world: &World,
        seconds: f32,
        rain: f32,
        random: &mut Random,
        surfaces: &mut Surfaces,
    ) {
        for splash in &mut self.splashes {
            splash.age += seconds;
        }
        self.splashes.retain(|splash| splash.age < splash.life);
        let Some(camera) = self.last_camera.get().filter(|_| rain > 0.0) else {
            self.splash_debt = 0.0;
            return;
        };
        self.splash_debt += SPLASHES_A_SECOND * rain * seconds;
        let landing = (self.splash_debt as usize).min(SPLASHES_AN_UPDATE);
        self.splash_debt = (self.splash_debt - landing as f32).min(1.0);
        if landing == 0 {
            return;
        }
        let heading = self.last_heading.get();
        let paths: Vec<(Vector3, Vector3)> = (0..landing)
            .map(|_| {
                // Nearer the camera more often, where a splash is seen best,
                // and within the view (anywhere round it when it looks
                // straight up or down).
                let away = 1.5 + (SPLASH_REACH - 1.5) * random.next().powi(2);
                let spread = if heading == Vec3::ZERO {
                    std::f32::consts::PI
                } else {
                    1.05
                };
                let turn = (random.next() * 2.0 - 1.0) * spread;
                let ahead = if heading == Vec3::ZERO {
                    Vec3::X
                } else {
                    heading
                };
                let level = Quat::from_rotation_y(turn) * ahead * away;
                let x = camera.x + level.x;
                let z = camera.z + level.z;
                (
                    Vector3::new(x, camera.y + SKY_RAY_HEIGHT, z),
                    Vector3::new(x, camera.y - SKY_RAY_DEPTH, z),
                )
            })
            .collect();
        // Rain soaks into lying snow, and throws up less of a crown the more
        // of it there is.
        let snowed = self.now.as_ref().map_or(0.0, lying_open);
        self.water.update(world);
        let water = self.water.bodies();
        for hit in surfaces(None, &paths).into_iter().flatten() {
            // Into the leaves of a crown it patters unseen, and off a slope
            // it runs.
            if hit.plant.is_some() || hit.normal.y < SPLASH_LEVEL {
                continue;
            }
            let mut position = Vec3::new(hit.position.x, hit.position.y, hit.position.z);
            // Under water it splashes on the water's surface over it.
            let above = Vector3::new(position.x, position.y + 0.01, position.z);
            let on_water = match water.at(above) {
                Some(found) if found.surface > position.y => {
                    position.y = found.surface;
                    true
                }
                _ => false,
            };
            if !on_water && snowed > 0.0 && random.next() < snowed {
                continue;
            }
            let cell = (position.x.floor() as i32, position.z.floor() as i32);
            let sheltered = match self.volume_precipitation(position) {
                Some(falls) => !falls,
                None => {
                    self.manual_mask.get(&cell) == Some(&SurfaceMaskKind::Interior)
                        || self.interiors.iter().any(|b| b.contains(position))
                }
            };
            if sheltered {
                continue;
            }
            let scale = splash_scale(random);
            self.splashes
                .push(Splash::new(position, scale, on_water, random));
        }
    }

    /// Starts drops falling from the icicles' tips while it thaws, each
    /// icicle [`icicles::DRIPS_A_SECOND`] a second in a full thaw.
    fn drip_from_icicles(&mut self, seconds: f32, icicles: f32, random: &mut Random) {
        if self.thaw <= 0.0 || icicles <= 0.0 {
            self.icicle_drip_debt = 0.0;
            return;
        }
        let tips: Vec<(Vec3, f32)> = self
            .eaves
            .hangs()
            .filter_map(|hang| {
                let icicle = icicles::icicle(hang, icicles)?;
                Some((icicle.tip(), hang.at.y - hang.clear))
            })
            .collect();
        if tips.is_empty() {
            return;
        }
        self.icicle_drip_debt += icicles::DRIPS_A_SECOND * tips.len() as f32 * self.thaw * seconds;
        let starting = (self.icicle_drip_debt as usize)
            .min(DRIPS_AN_UPDATE)
            .min(MOST_DRIPS.saturating_sub(self.drips.len()));
        self.icicle_drip_debt = (self.icicle_drip_debt - starting as f32).min(1.0);
        for _ in 0..starting {
            let pick = ((random.next() * tips.len() as f32) as usize).min(tips.len() - 1);
            let (tip, floor) = tips[pick];
            self.drips.push(Drip {
                position: tip,
                speed: 0.5 * random.next(),
                floor,
            });
        }
    }

    /// The icicles hanging from the eaves round `camera` now.
    pub(crate) fn icicles(&self, camera: Vec3) -> Vec<DrawItem> {
        let icicles = self.now.map_or(0.0, |now| now.icicles);
        self.eaves.draw(icicles, camera)
    }

    /// The meltwater's drip lines under the eaves within reach of
    /// `camera`, as projected decals: wet ground, and slush where snow
    /// lies.
    pub(crate) fn meltwater(&self, camera: Vec3) -> Vec<axcenity_render::Decal> {
        meltwater::decals(&self.eaves.drip_lines(), self.melt_wet, camera)
    }

    /// Moves the drips on by `seconds` (each splashes where it lands) and
    /// starts `rain`'s new ones at the edges the sky-visibility grid shows:
    /// where one cell's top stands [`DRIP_LEDGE`] or more over the next's.
    /// Throws up powder where each of `kicks` went into snow `thickness`
    /// units thick: a few grains, more for a deep step, flying up and the
    /// way the foot went, spread out.
    fn kick_up(&mut self, kicks: &[prints::Kick], thickness: f32, random: &mut Random) {
        for kick in kicks {
            let grains = (PUFF_GRAINS.0 + PUFF_GRAINS.1 * kick.amount.clamp(0.0, 1.0)) as usize;
            let way = Vec3::new(kick.way.x, 0.0, kick.way.y);
            let side = Vec3::new(-kick.way.y, 0.0, kick.way.x);
            let size = (thickness * PUFF_SIZE.0).clamp(PUFF_SIZE.1, PUFF_SIZE.2);
            for _ in 0..grains {
                if self.puffs.len() >= MOST_PUFFS {
                    return;
                }
                let between = |(least, most): (f32, f32), t: f32| least + (most - least) * t;
                let ahead = between(PUFF_AHEAD, random.next());
                let velocity = way * ahead
                    + side * (random.next() * 2.0 - 1.0) * ahead * 0.7
                    + Vec3::Y * between(PUFF_UP, random.next());
                self.puffs.push(Puff {
                    position: kick.at
                        + side * (random.next() - 0.5) * 0.3
                        + way * (random.next() * 0.2),
                    velocity,
                    age: 0.0,
                    life: between(PUFF_LIFE, random.next()),
                    size: size * (0.6 + 0.8 * random.next()),
                    picture: (random.next() * (FLAKE_GRID * FLAKE_GRID) as f32) as u32,
                });
            }
        }
    }

    /// Moves the thrown powder on by `seconds`, and lets the spent go.
    fn update_puffs(&mut self, seconds: f32) {
        let seconds = seconds.clamp(0.0, 0.1);
        let held = (-PUFF_DRAG * seconds).exp();
        for puff in &mut self.puffs {
            puff.age += seconds;
            puff.velocity = puff.velocity * held - Vec3::Y * PUFF_FALL * seconds;
            puff.position += puff.velocity * seconds;
        }
        self.puffs.retain(|puff| puff.age < puff.life);
    }

    fn update_drips(&mut self, seconds: f32, rain: f32, random: &mut Random) {
        let level_wind = Vec3::new(self.wind.x, 0.0, self.wind.z) * 0.12;
        let shelter = self.shelter.as_ref();
        let mut landed = Vec::new();
        for drip in &mut self.drips {
            drip.speed += DRIP_GRAVITY * seconds;
            let blown = shelter.map_or(level_wind, |s| s.wind_at(level_wind, drip.position));
            drip.position += (blown - Vec3::Y * drip.speed) * seconds;
            if drip.position.y <= drip.floor {
                landed.push(Vec3::new(drip.position.x, drip.floor, drip.position.z));
            }
        }
        self.drips.retain(|drip| drip.position.y > drip.floor);
        // A drip is a big drop, gathered on the edge.
        for position in landed {
            let scale = 1.0 + 0.4 * random.next();
            self.splashes
                .push(Splash::new(position, scale, false, random));
        }
        let Some(grid) = self
            .sky_grid
            .as_ref()
            .filter(|_| rain > 0.0 && self.occlusion_enabled)
        else {
            self.drip_debt = 0.0;
            return;
        };
        // Each edge: the higher cell, and which way the drop lies from it.
        let mut edges = Vec::new();
        let size = FIELD_SIZE as i32;
        for z in 0..size {
            for x in 0..size {
                let here = (z * size + x) as usize;
                let top = grid.roof_y[here];
                if !grid.sampled[here] || top <= OPEN_SKY_Y * 0.5 {
                    continue;
                }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx < 0 || nz < 0 || nx >= size || nz >= size {
                        continue;
                    }
                    let next = (nz * size + nx) as usize;
                    let below = grid.roof_y[next];
                    if grid.sampled[next] && below > OPEN_SKY_Y * 0.5 && top - below >= DRIP_LEDGE {
                        edges.push((x, z, dx, dz, top, below));
                    }
                }
            }
        }
        // And under the plants' crowns: the cells with a canopy and ground
        // found under it, by how much of the rain the crowns catch.
        let mut crowns = Vec::new();
        let mut canopy = 0.0;
        for (here, (&cover, (&top, &below))) in grid
            .canopy
            .iter()
            .zip(grid.canopy_y.iter().zip(&grid.roof_y))
            .enumerate()
        {
            if grid.sampled[here] && cover > 0.0 && below > OPEN_SKY_Y * 0.5 && top > below + 1.0 {
                crowns.push((here as i32 % size, here as i32 / size, top, below));
                canopy += cover;
            }
        }
        if edges.is_empty() && crowns.is_empty() {
            self.drip_debt = 0.0;
            return;
        }
        let from_edges = DRIPS_A_SECOND * edges.len() as f32;
        let from_crowns = CANOPY_DRIPS_A_SECOND * canopy;
        self.drip_debt += (from_edges + from_crowns) * rain * seconds;
        let starting = (self.drip_debt as usize)
            .min(DRIPS_AN_UPDATE)
            .min(MOST_DRIPS.saturating_sub(self.drips.len()));
        self.drip_debt = (self.drip_debt - starting as f32).min(1.0);
        for _ in 0..starting {
            let position = if random.next() * (from_edges + from_crowns) < from_edges {
                let pick = ((random.next() * edges.len() as f32) as usize).min(edges.len() - 1);
                let (x, z, dx, dz, top, below) = edges[pick];
                // Somewhere along the side the two cells share.
                let along = random.next() - 0.5;
                let out = 0.5 + 0.12 * (random.next() - 0.5);
                let cell = Vec3::new(
                    (grid.origin[0] + x) as f32 + 0.5,
                    0.0,
                    (grid.origin[1] + z) as f32 + 0.5,
                );
                let offset = Vec3::new(
                    dx as f32 * out + dz as f32 * along,
                    0.0,
                    dz as f32 * out + dx as f32 * along,
                );
                (cell + offset + Vec3::Y * top, below)
            } else {
                // Anywhere in the cell, from inside the crown.
                let pick = ((random.next() * crowns.len() as f32) as usize).min(crowns.len() - 1);
                let (x, z, top, below) = crowns[pick];
                let high = below + (top - below) * (0.35 + 0.4 * random.next());
                (
                    Vec3::new(
                        (grid.origin[0] + x) as f32 + random.next(),
                        high,
                        (grid.origin[1] + z) as f32 + random.next(),
                    ),
                    below,
                )
            };
            let (position, below) = position;
            let sheltered = match self.volume_precipitation(position) {
                Some(falls) => !falls,
                None => self.interiors.iter().any(|b| b.contains(position)),
            };
            if sheltered {
                continue;
            }
            self.drips.push(Drip {
                position,
                speed: 2.0 * random.next(),
                floor: below,
            });
        }
    }

    /// The field for the GPU round `origin`; `roofs_only` packs only the
    /// roofs and what's under them (solid or drifted in), for the sky's
    /// light in clear weather ([`ROOFS_ONLY_EVERY`]).
    fn build_field(
        &mut self,
        origin: [i32; 2],
        prints: Option<WeatherPrints>,
        roofs_only: bool,
    ) -> WeatherField {
        let count = FIELD_SIZE * FIELD_SIZE;
        let mut cells = vec![[OPEN_SKY_Y, 0.0, 0.0, 0.0]; count];

        if self.occlusion_enabled
            && let Some(grid) = &self.sky_grid
            && grid.origin == origin
        {
            cells = if roofs_only {
                roof_cells(&grid.roof_y, &grid.canopy, (FIELD_SIZE, FIELD_SIZE))
            } else {
                field_cells(
                    &grid.roof_y,
                    &grid.canopy,
                    &grid.trunk,
                    (FIELD_SIZE, FIELD_SIZE),
                )
            };
            for (cell, &code) in cells.iter_mut().zip(grid.roof_drift.codes()) {
                cell[3] += roof_drift::DRIFT_STEP * f32::from(code);
            }
        }

        if !self.manual_mask.is_empty() {
            for (&(wx, wz), &kind) in &self.manual_mask {
                let gx = wx - origin[0];
                let gz = wz - origin[1];
                if gx >= 0 && gz >= 0 && gx < FIELD_SIZE as i32 && gz < FIELD_SIZE as i32 {
                    cells[(gz as usize) * FIELD_SIZE + (gx as usize)][1] = kind.as_shader_value();
                }
            }
        }

        // How deep each cell is pressed on average, for the terrain's
        // corners; the prints' shapes are in the fine map.
        if prints.is_some() {
            self.prints.average_into(origin, FIELD_SIZE, &mut cells);
        }
        // How much of the sky's light reaches the floor under each roof
        // rides over the prints' depth in channel 2 ([`SKY_STEP`]s).
        if self.occlusion_enabled
            && let Some(grid) = &self.sky_grid
            && grid.origin == origin
        {
            for (cell, &sky) in cells.iter_mut().zip(&grid.roof_drift.sky_codes()) {
                cell[2] += SKY_STEP * f32::from(sky);
            }
        }

        let far = self
            .far_grid
            .as_mut()
            .filter(|_| self.occlusion_enabled)
            .map(|far| far.field(&self.manual_mask, self.mask_changed, roofs_only));
        self.mask_changed = false;
        let shelter = self
            .shelter
            .as_mut()
            .filter(|shelter| shelter.origin() == origin)
            .and_then(|shelter| shelter.field());
        WeatherField {
            origin: [origin[0] as f32, origin[1] as f32],
            cell_size: FIELD_CELL_SIZE,
            size: FIELD_SIZE as u32,
            cells,
            prints,
            far,
            shelter,
        }
    }

    /// How wet and snowy surfaces are now. `None` before the first update.
    pub(crate) fn look(&self) -> Option<Weather> {
        self.now.map(|now| Weather {
            wetness: now.wetness,
            snow: now.cover,
            snow_thickness: if now.cover > 0.0 {
                now.snow_thickness
            } else {
                0.0
            },
            snow_shares: now.snow_shares,
            rain: now.rain,
            snowfall: now.snow,
            lightning: now.lightning,
        })
    }

    /// What tops each cell of the sky grid round the camera that a ray
    /// down has found: its world cell (X and Z), the top's height and the
    /// part or terrain it is, when the host says. Empty before the grid's
    /// first update. The ground round the camera that bounces the sun's
    /// light up (`ground_bounce`).
    pub(crate) fn ground_cells(&self) -> Vec<crate::ground_bounce::GroundCell> {
        let Some(grid) = self.sky_grid.as_ref() else {
            return Vec::new();
        };
        (0..grid.roof_y.len())
            .filter(|&index| grid.sampled[index] && grid.roof_y[index] > OPEN_SKY_Y)
            .filter_map(|index| {
                Some(crate::ground_bounce::GroundCell {
                    cell: [
                        grid.origin[0] + (index % FIELD_SIZE) as i32,
                        grid.origin[1] + (index / FIELD_SIZE) as i32,
                    ],
                    top: grid.roof_y[index],
                    part: grid.roof_part[index]?,
                })
            })
            .collect()
    }

    /// The rooms round the camera (`rooms`): each sky grid cell, how many
    /// times they've changed, and the grid's cell `(0, 0)` and side. `None`
    /// before the grid's first update.
    pub(crate) fn room_cells(&self) -> Option<rooms::RoomCells> {
        let grid = self.sky_grid.as_ref().filter(|_| self.occlusion_enabled)?;
        let (cells, version) = grid.rooms.cells();
        Some((cells, version, grid.origin, FIELD_SIZE))
    }

    /// The latest GPU weather field, if occlusion, manual masks, or prints
    /// are active.
    pub(crate) fn field(&self) -> Option<Arc<WeatherField>> {
        self.field.clone()
    }

    /// Swaps each terrain chunk in `list` with trodden snow near its camera
    /// for one split small there, so `vs_terrain` presses prints into the
    /// ground's shape ([`trodden`]).
    pub(crate) fn refine_trodden(&self, list: &mut DrawList) {
        let Some(field) = self.field.as_deref() else {
            return;
        };
        if list.weather.snow <= 0.0 {
            return;
        }
        self.trodden.borrow_mut().refine(list, field);
    }

    /// True while rain or snow falls, or the weather is still easing, so
    /// a host keeps drawing frames.
    pub(crate) fn is_active(&self, world: &World) -> bool {
        match self.now {
            None => false,
            Some(now) => {
                now.rain > 0.0
                    || now.snow > 0.0
                    || !self.leaves.is_empty()
                    || self.prints.is_fading()
                    || !self.puffs.is_empty()
                    || now != Eased::settled(&Target::of(world))
            }
        }
    }

    /// The wind at `position`: less, or none, behind what shelters it.
    pub(crate) fn wind_at(&self, position: Vec3) -> Vec3 {
        self.shelter
            .as_ref()
            .map_or(self.wind, |shelter| shelter.wind_at(self.wind, position))
    }

    /// True when a precipitation drop at `position` is occluded by a roof,
    /// painted interior cell, or `Interior` `GraphicsVolume`. A
    /// WeatherVolume the drop is in decides before any of them: occluded
    /// if its `Precipitation` is off, and not if it's on, whatever the
    /// roof says.
    /// Whether no drop falls at `position`: [`Self::falls_through`] lets
    /// fewer than half of them through.
    fn is_drop_occluded(&self, position: Vec3) -> bool {
        self.falls_through(position) < 0.5
    }

    /// How many of the drops falling at `position` get there, from 0 to 1:
    /// none under a roof, in an Interior volume or a cell painted Interior,
    /// some under the plants' crowns ([`CANOPY_DROPS`]), and then each
    /// WeatherVolume there in turn sets its own by how far inside it the
    /// point is (its `BlendDistance`), so the last one wins and the rain
    /// thins out across its faces instead of stopping at a wall.
    fn falls_through(&self, position: Vec3) -> f32 {
        let mut share = if self.is_sheltered(position) {
            0.0
        } else {
            1.0 - CANOPY_DROPS * self.canopy_over(position)
        };
        for volume in &self.volumes {
            let weight = volume.inside(position);
            if weight > 0.0 {
                let falls = if volume.precipitation { 1.0 } else { 0.0 };
                share += (falls - share) * weight;
            }
        }
        share
    }

    /// How much of what falls at `position` the crowns over it catch (0
    /// with occlusion off).
    fn canopy_over(&self, position: Vec3) -> f32 {
        match &self.sky_grid {
            Some(grid) if self.occlusion_enabled => grid.canopy_at(position),
            _ => 0.0,
        }
    }

    /// Whether a roof, an Interior volume or a cell painted Interior keeps
    /// the drops off `position` (WeatherVolumes aside).
    fn is_sheltered(&self, position: Vec3) -> bool {
        if !self.occlusion_enabled && self.manual_mask.is_empty() && self.interiors.is_empty() {
            return false;
        }
        if self.interiors.iter().any(|b| b.contains(position)) {
            return true;
        }
        let cell_key = (position.x.floor() as i32, position.z.floor() as i32);
        if let Some(&kind) = self.manual_mask.get(&cell_key) {
            return kind == SurfaceMaskKind::Interior;
        }
        if self.occlusion_enabled
            && let Some(grid) = &self.sky_grid
            && let Some(roof_y) = grid.roof_at(position.x, position.z)
            && roof_y > OPEN_SKY_Y * 0.5
            && position.y < roof_y
        {
            return true;
        }
        false
    }

    /// The raindrops and snowflakes to draw around `camera`: as many of
    /// them as how hard each falls now, fading out toward the box's sides
    /// and right at the camera, and culled when occluded by roofs or
    /// interior zones. A raindrop's streak lies along the way it falls as
    /// `camera` sees it, so wind slants the rain.
    pub(crate) fn sprites(&self, camera: Camera) -> Vec<Sprite> {
        let Some(now) = self.now else {
            return Vec::new();
        };
        let eye = camera.position;
        // The camera's right and up, as sprites are turned in the view.
        let forward = (camera.look_at - eye).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(forward);
        let mut sprites = Vec::new();
        let rain_color = [0.8, 0.84, 0.9];
        let streak = rain_streak();
        let rain = Look {
            // About as far as a drop falls while a film camera's shutter
            // is open.
            size: 0.95,
            color: rain_color,
            // Rain is seen as a veil of many faint streaks, each a
            // different length and strength (below), not as lines
            // (`RAIN_OPACITY`).
            opacity: RAIN_OPACITY,
            texture: streak.clone(),
            near: RAIN_NEAR,
            streak: true,
        };
        let snow = Look {
            size: FLAKE_SIZE,
            color: [1.0; 3],
            opacity: 0.85,
            texture: snow_flakes(),
            near: SNOW_NEAR,
            streak: false,
        };
        for (drops, amount, look) in [
            (&self.drops, now.rain, rain),
            (&self.flakes, now.snow, snow),
        ] {
            let shown = (amount * drops.len() as f32).round() as usize;
            for drop in &drops[..shown.min(drops.len())] {
                let position = around(drop.position, eye);
                // Each drop its own share of the way through (its phase), so
                // where some fall the same ones do from frame to frame.
                let chance = (drop.phase / std::f32::consts::TAU * 31.0).fract();
                if self.falls_through(position) <= chance {
                    continue;
                }
                let out = ((position - eye) / (BOX * 0.5)).length().min(1.0);
                let distance = (position - eye).length();
                let near = ((distance - look.near.0) / (look.near.1 - look.near.0)).clamp(0.0, 1.0);
                // Each lies along the way it falls as the camera sees it: a
                // streak of rain, and a flake's little blur.
                let blown = self.wind_at(position);
                let velocity = if look.streak {
                    blown - Vec3::Y * RAIN_SPEED * drop.speed
                } else {
                    flake_velocity(drop, self.clock, blown)
                };
                let rotation_degrees = velocity.dot(right).atan2(-velocity.dot(up)).to_degrees();
                // Faster drops leave longer streaks. Flakes differ more in
                // size than in speed: most are small, a few are clumps.
                let turns = drop.phase / std::f32::consts::TAU;
                let (size, faint, frame) = if look.streak {
                    // Longer the faster it falls and the nearer it passes
                    // (its blur crosses more of the picture), and each as
                    // strong as its own size and the light catch it.
                    let pass = 0.7 + 0.6 * (turns * 13.0).fract();
                    (drop.speed * pass, 0.35 + 0.65 * (turns * 7.0).fract(), None)
                } else {
                    // Out of focus near the lens: wider, and fainter by as
                    // much. No two alike: one of the pictures, by its phase.
                    let blur = 1.0
                        + (FLAKE_BLUR.1 - 1.0) * (1.0 - distance / FLAKE_BLUR.0).clamp(0.0, 1.0);
                    let pictures = FLAKE_GRID * FLAKE_GRID;
                    (
                        (0.6 + 1.2 * turns.powi(3)) * blur,
                        (0.55 + 0.45 * (turns * 7.0).fract()) / blur,
                        Some(FlipbookFrame {
                            grid: FLAKE_GRID,
                            frame: ((turns * 53.0).fract() * pictures as f32) as u32 % pictures,
                        }),
                    )
                };
                // A drop is lit by the light round it: all of it the
                // scene's (`RAIN_LIGHT`), and under the crowns only what
                // gets through them (`RAIN_UNDER_CROWNS`).
                let (brightness, influence) = if look.streak {
                    (
                        1.0 - RAIN_UNDER_CROWNS * self.canopy_over(position),
                        RAIN_LIGHT,
                    )
                } else {
                    (1.0, WEATHER_LIGHT)
                };
                let ink = if look.streak {
                    (distance / RAIN_INK.0).clamp(1.0, RAIN_INK.1)
                } else {
                    1.0
                };
                sprites.push(Sprite {
                    position,
                    size: look.size * size,
                    rotation_degrees,
                    color: look.color,
                    opacity: (look.opacity * faint * (1.0 - out * out) * near * near * ink)
                        .min(1.0),
                    brightness,
                    light_emission: 0.0,
                    light_influence: influence,
                    texture: Some(look.texture.clone()),
                    frame,
                });
            }
        }
        // Powder thrown up by feet in the snow, spreading and thinning.
        if !self.puffs.is_empty() {
            let pictures = FLAKE_GRID * FLAKE_GRID;
            let texture = snow_flakes();
            for puff in &self.puffs {
                let age = (puff.age / puff.life).clamp(0.0, 1.0);
                sprites.push(Sprite {
                    position: puff.position,
                    size: puff.size * (1.0 + (PUFF_SPREAD - 1.0) * age),
                    rotation_degrees: 0.0,
                    color: [1.0; 3],
                    opacity: 0.7 * (1.0 - age).powf(1.5),
                    brightness: 1.0,
                    light_emission: 0.0,
                    light_influence: WEATHER_LIGHT,
                    texture: Some(texture.clone()),
                    frame: Some(FlipbookFrame {
                        grid: FLAKE_GRID,
                        frame: puff.picture % pictures,
                    }),
                });
            }
        }
        // Spindrift: where snow lies and the wind blows, streaks of it run
        // along the ground, low and faint, the way the wind goes. They ride
        // on the flakes' own places (from the far end of the list, so they
        // don't depend on how hard it snows) set down on what's under them.
        let level = Vec3::new(self.wind.x, 0.0, self.wind.z);
        let blowing = ((level.length() - SPINDRIFT_WIND.0) / (SPINDRIFT_WIND.1 - SPINDRIFT_WIND.0))
            .clamp(0.0, 1.0);
        let lying = lying_open(&now);
        let drift = lying * blowing * blowing * (3.0 - 2.0 * blowing);
        if let (true, Some(grid)) = (drift > 0.0, &self.sky_grid) {
            let depth = now.snow_thickness * lying;
            let rotation_degrees = level.dot(right).atan2(-level.dot(up)).to_degrees();
            let shown = ((0.25 + 0.75 * drift) * MOST_SPINDRIFT as f32) as usize;
            for flake in self.flakes.iter().rev().take(shown) {
                let over = around(flake.position, eye);
                let Some(ground) = grid.roof_at(over.x, over.z) else {
                    continue;
                };
                if ground <= OPEN_SKY_Y * 0.5 {
                    continue;
                }
                let turns = flake.phase / std::f32::consts::TAU;
                let height = 0.06 + SPINDRIFT_HEIGHT * (turns * 29.0).fract().powi(2);
                let position = Vec3::new(over.x, ground + depth + height, over.z);
                if self.is_drop_occluded(position) {
                    continue;
                }
                // None runs behind a wall, out of the wind.
                let open = 1.0 - self.shelter.as_ref().map_or(0.0, |s| s.at(position));
                if open <= 0.05 {
                    continue;
                }
                let flat = Vec3::new(position.x - eye.x, 0.0, position.z - eye.z);
                let out = (flat / (BOX * 0.5)).length().min(1.0);
                let distance = (position - eye).length();
                let near = ((distance - RAIN_NEAR.0) / (RAIN_NEAR.1 - RAIN_NEAR.0)).clamp(0.0, 1.0);
                sprites.push(Sprite {
                    position,
                    size: SPINDRIFT_LENGTH.0
                        + (SPINDRIFT_LENGTH.1 - SPINDRIFT_LENGTH.0) * (turns * 13.0).fract(),
                    rotation_degrees,
                    color: [1.0; 3],
                    opacity: 0.15
                        * open
                        * drift.sqrt()
                        * (0.35 + 0.65 * (turns * 7.0).fract())
                        * (1.0 - out * out)
                        * near,
                    brightness: 1.0,
                    light_emission: 0.0,
                    light_influence: WEATHER_LIGHT,
                    texture: Some(streak.clone()),
                    frame: None,
                });
            }
        }
        // Drips: short streaks, longer the faster they fall, upright but
        // for the little the wind carries them.
        for drip in &self.drips {
            let length = (0.12 + drip.speed * 0.035).min(DRIP_LENGTH);
            let position = drip.position + Vec3::Y * (length * 0.5);
            let distance = (position - eye).length();
            let near = ((distance - RAIN_NEAR.0) / (RAIN_NEAR.1 - RAIN_NEAR.0)).clamp(0.0, 1.0);
            let far = 1.0 - (distance / (BOX.x * 0.5)).clamp(0.0, 1.0).powi(2);
            sprites.push(Sprite {
                position,
                size: length,
                rotation_degrees: 0.0,
                color: rain_color,
                // Lit like the rain (`RAIN_LIGHT`), under the crowns it
                // drips from.
                opacity: DRIP_OPACITY * near * far,
                brightness: 1.0 - RAIN_UNDER_CROWNS * self.canopy_over(position),
                light_emission: 0.0,
                light_influence: RAIN_LIGHT,
                texture: Some(streak.clone()),
                frame: None,
            });
        }
        // Splashes: a crown of spray standing on where each drop landed,
        // widening and thinning as it's thrown up.
        // Each shows one of the picture's four, turned its own way; a small
        // drop's is fainter as well as smaller.
        let picture = rain_splash();
        for splash in &self.splashes {
            let age = (splash.age / splash.life).clamp(0.0, 1.0);
            let size = splash.size * (0.45 + 0.75 * age);
            let position = splash.position + Vec3::Y * (size * 0.5);
            let distance = (position - eye).length();
            let far = 1.0 - (distance / SPLASH_REACH).clamp(0.0, 1.0).powi(2);
            let near = ((distance - RAIN_NEAR.0) / (RAIN_NEAR.1 - RAIN_NEAR.0)).clamp(0.0, 1.0);
            let heft = (splash.scale / SPLASH_SIZES.1).clamp(0.0, 1.0);
            sprites.push(Sprite {
                position,
                size,
                rotation_degrees: splash.tilt,
                color: rain_color,
                opacity: SPLASH_OPACITY * (0.33 + 0.67 * heft) * (1.0 - age).powf(1.5) * far * near,
                brightness: 1.0 - RAIN_UNDER_CROWNS * self.canopy_over(position),
                light_emission: 0.0,
                light_influence: RAIN_LIGHT,
                texture: Some(picture.clone()),
                frame: Some(FlipbookFrame {
                    grid: SPLASH_GRID,
                    frame: splash.picture,
                }),
            });
        }
        sprites.extend(self.leaves.sprites(eye));
        sprites
    }
}

fn collect_interior_boxes(world: &World) -> Vec<InteriorBox> {
    let mut out = Vec::new();
    for id in world.descendants(world.workspace()) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        if instance.class() != ClassName::GraphicsVolume {
            continue;
        }
        if instance.property("Enabled").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let has_interior_fog = instance.children().iter().any(|&cid| {
            world.get(cid).is_some_and(|child| {
                child.class() == ClassName::FogEffect
                    && child.property("Enabled").and_then(Value::as_bool) != Some(false)
                    && child.property("Interior") == Some(&Value::Bool(true))
            })
        });
        if !has_interior_fog {
            continue;
        }
        let Some(Value::Vector3(pos)) = instance.property("Position") else {
            continue;
        };
        let Some(Value::Vector3(size)) = instance.property("Size") else {
            continue;
        };
        let rot = match instance.property("Orientation") {
            Some(Value::Vector3(o)) => rotation_from_orientation(*o),
            _ => Quat::IDENTITY,
        };
        out.push(InteriorBox {
            center: Vec3::new(pos.x, pos.y, pos.z),
            inv_rotation: rot.inverse(),
            half_extent: Vec3::new(size.x.abs() * 0.5, size.y.abs() * 0.5, size.z.abs() * 0.5),
        });
    }
    out
}

/// How raindrops or snowflakes look.
struct Look {
    size: f32,
    color: [f32; 3],
    opacity: f32,
    texture: Arc<dyn TextureSource>,
    /// Where it starts to show and where it's fully shown, in units from
    /// the camera.
    near: (f32, f32),
    /// Whether its picture is a streak, laid along its fall.
    streak: bool,
}

/// A grid's cells as the shaders read them (`w` × `h` cells, in rows of
/// `w`, from its roof heights, crowns and trunks): the roof's height, the
/// canopy (spread a little), and the snow's bank and the ground's hollows
/// packed together ([`pack_ground`]). The near field and the far one are
/// both made so.
fn field_cells(
    roof_y: &[f32],
    canopy: &[f32],
    trunk: &[bool],
    (w, h): (usize, usize),
) -> Vec<[f32; 4]> {
    let mut cells = vec![[OPEN_SKY_Y, 0.0, 0.0, 0.0]; w * h];
    for ((cell, &roof), canopy) in cells.iter_mut().zip(roof_y).zip(spread(canopy, (w, h))) {
        cell[0] = roof;
        cell[1] = canopy * CANOPY_CODE;
    }
    // A plant's trunk is no roof (the rays pass its crown), but snow
    // drifts against it as against a post.
    let standing: Vec<f32> = roof_y
        .iter()
        .zip(trunk)
        .map(|(&roof, &trunk)| {
            if trunk && roof > OPEN_SKY_Y * 0.5 {
                roof + TRUNK_STANDS
            } else {
                roof
            }
        })
        .collect();
    for ((cell, bank), hollow) in cells
        .iter_mut()
        .zip(bank_heights(&standing, (w, h)))
        .zip(hollow_depths(roof_y, (w, h)))
    {
        cell[3] = pack_ground(bank, hollow);
    }
    cells
}

/// The cells [`field_cells`] packs in clear weather, for the sky's light
/// alone: the roofs, and the crowns (spread as there) for the light the
/// sun's bounce carries in under them (lighting.wgsl's `canopy_bounce`).
/// The snow's banks and hollows are left out.
pub(super) fn roof_cells(roof_y: &[f32], canopy: &[f32], size: (usize, usize)) -> Vec<[f32; 4]> {
    roof_y
        .iter()
        .zip(spread(canopy, size))
        .map(|(&roof, canopy)| [roof, canopy * CANOPY_CODE, 0.0, 0.0])
        .collect()
}

/// How many cells away a cell's roof, crown or trunk can change what
/// [`field_cells`] packs: the hollows' ground within 2 cells, averaged over
/// [`HOLLOW_REACH`] more (the farthest; banks reach [`BANK_REACH`] + 2,
/// crowns [`CANOPY_SPREAD`]), and one to spare.
pub(super) const FIELD_CELLS_REACH: usize = (HOLLOW_REACH as usize) + 3;

/// [`field_cells`] of a square grid `side` a side, worked out again only
/// within `rect` (cells `x0..x1` along and `z0..z1` down, clamped to the
/// grid) and written into `cells`: what's further than
/// [`FIELD_CELLS_REACH`] from it can't change what's in it, so the grid
/// round it is cut that far out, packed, and its middle copied back. The
/// cut's sides that are the grid's own sides are where the grid's are, so
/// the cells come out the same as packing the whole grid.
fn field_cells_within(
    (roof_y, canopy, trunk): (&[f32], &[f32], &[bool]),
    side: usize,
    [x0, z0, x1, z1]: [usize; 4],
    cells: &mut [[f32; 4]],
) {
    let (x1, z1) = (x1.min(side), z1.min(side));
    if x0 >= x1 || z0 >= z1 {
        return;
    }
    let reach = FIELD_CELLS_REACH;
    let (cx0, cz0) = (x0.saturating_sub(reach), z0.saturating_sub(reach));
    let (cx1, cz1) = ((x1 + reach).min(side), (z1 + reach).min(side));
    let (w, h) = (cx1 - cx0, cz1 - cz0);
    let cut = |values: &dyn Fn(usize) -> f32| -> Vec<f32> {
        (0..w * h)
            .map(|i| values((cz0 + i / w) * side + cx0 + i % w))
            .collect()
    };
    let roofs = cut(&|i| roof_y[i]);
    let crowns = cut(&|i| canopy[i]);
    let trunks: Vec<bool> = (0..w * h)
        .map(|i| trunk[(cz0 + i / w) * side + cx0 + i % w])
        .collect();
    let packed = field_cells(&roofs, &crowns, &trunks, (w, h));
    for z in z0..z1 {
        for x in x0..x1 {
            cells[z * side + x] = packed[(z - cz0) * w + (x - cx0)];
        }
    }
}

/// A field's canopy (`FIELD_SIZE` a side) averaged over the cells within
/// [`CANOPY_SPREAD`] of each, one axis then the other, edges held: the
/// shade under a crown softens out past its rim.
fn spread(canopy: &[f32], (w, h): (usize, usize)) -> Vec<f32> {
    let (w, h) = (w as i32, h as i32);
    let blur = |from: &[f32], step: (i32, i32)| -> Vec<f32> {
        let mut out = vec![0.0; from.len()];
        for z in 0..h {
            for x in 0..w {
                let mut sum = 0.0;
                for k in -CANOPY_SPREAD..=CANOPY_SPREAD {
                    let sx = (x + k * step.0).clamp(0, w - 1);
                    let sz = (z + k * step.1).clamp(0, h - 1);
                    sum += from[(sz * w + sx) as usize];
                }
                out[(z * w + x) as usize] = sum / (2 * CANOPY_SPREAD + 1) as f32;
            }
        }
        out
    };
    blur(&blur(canopy, (1, 0)), (0, 1))
}

/// A field cell's channel 3: how high the snow banks there (`bank`, 0 to
/// [`BANK_MOST`], in 64ths of a unit) and how deep a hollow in the ground
/// it lies in (`hollow`, 0 to [`HOLLOW_MOST`], in 63 steps), as one `f32`
/// (`bank + 256 × hollow`, whole numbers well inside an `f32`'s exact
/// range). The prints add the way a boot's tread runs in 16384s over it
/// (`prints::TREAD_STEP`), and the field round the camera what's under
/// the cell's top in `roof_drift::DRIFT_STEP`s. lighting.wgsl's
/// `weather_cell_bank`, `weather_cell_hollow`, `weather_cell_tread` and
/// `weather_cell_shelter` take it apart.
fn pack_ground(bank: f32, hollow: f32) -> f32 {
    let bank = (bank.clamp(0.0, BANK_MOST) * 64.0).round();
    let hollow = (hollow.clamp(0.0, HOLLOW_MOST) / HOLLOW_MOST * 63.0).round();
    bank + 256.0 * hollow
}

/// How deep each cell of a field of roof heights (`FIELD_SIZE` a side,
/// [`OPEN_SKY_Y`] for none) lies under the ground around it, in units and
/// at most [`HOLLOW_MOST`]: the average height of the ground within
/// [`HOLLOW_REACH`] cells less its own, where water gathers in the rain.
/// Only the ground counts, not the tops of what stands on it (a cell more
/// than [`HOLLOW_GROUND_STEP`] over the lowest within two cells), so the
/// ground beside a wall is no hollow.
fn hollow_depths(roof_y: &[f32], (w, h): (usize, usize)) -> Vec<f32> {
    let (w, h) = (w as i32, h as i32);
    let known = |height: f32| height > OPEN_SKY_Y * 0.5;
    let at = |x: i32, z: i32| roof_y[(z.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    // Which cells are the ground, and their heights (weighted by that).
    let mut ground = vec![0.0f32; roof_y.len()];
    let mut heights = vec![0.0f32; roof_y.len()];
    let lowest_near = lowest_known_within(roof_y, (w as usize, h as usize), 2);
    for z in 0..h {
        for x in 0..w {
            let here = at(x, z);
            if !known(here) {
                continue;
            }
            let lowest = lowest_near[(z * w + x) as usize];
            if here - lowest <= HOLLOW_GROUND_STEP {
                let i = (z * w + x) as usize;
                ground[i] = 1.0;
                heights[i] = here;
            }
        }
    }
    // The ground's average round each cell: a box along x, then along z.
    let blur = |values: &[f32], step: (i32, i32)| -> Vec<f32> {
        let mut out = vec![0.0; values.len()];
        for z in 0..h {
            for x in 0..w {
                let mut sum = 0.0;
                for k in -HOLLOW_REACH..=HOLLOW_REACH {
                    let (nx, nz) = (x + k * step.0, z + k * step.1);
                    if nx >= 0 && nz >= 0 && nx < w && nz < h {
                        sum += values[(nz * w + nx) as usize];
                    }
                }
                out[(z * w + x) as usize] = sum;
            }
        }
        out
    };
    let weight = blur(&blur(&ground, (1, 0)), (0, 1));
    let sum = blur(&blur(&heights, (1, 0)), (0, 1));
    (0..roof_y.len())
        .map(|i| {
            if ground[i] <= 0.0 || weight[i] <= 0.0 {
                return 0.0;
            }
            (sum[i] / weight[i] - heights[i]).clamp(0.0, HOLLOW_MOST)
        })
        .collect()
}

/// How far what stands in each cell of a field of roof heights (`FIELD_SIZE`
/// a side, [`OPEN_SKY_Y`] for none) rises over the ground round it, in units
/// and at most [`BANK_MOST`], spread a couple of cells outward: where the
/// ground's snow drifts against it (lighting.wgsl's `SNOW_BANK`). The ground
/// round a cell is the lowest height within [`BANK_REACH`] cells of it, so
/// the middle of a wide roof banks nothing, and its edge does.
fn bank_heights(roof_y: &[f32], (w, h): (usize, usize)) -> Vec<f32> {
    let (w, h) = (w as i32, h as i32);
    let at = |x: i32, z: i32| roof_y[(z.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    let known = |height: f32| height > OPEN_SKY_Y * 0.5;
    let lowest_near = lowest_known_within(roof_y, (w as usize, h as usize), BANK_REACH);
    let mut rise = vec![0.0f32; roof_y.len()];
    for z in 0..h {
        for x in 0..w {
            let here = at(x, z);
            if !known(here) {
                continue;
            }
            let i = (z * w + x) as usize;
            let ground = lowest_near[i];
            // A step under a quarter of a unit is the ground's own slope.
            rise[i] = (here - ground - 0.25).clamp(0.0, BANK_MOST);
        }
    }
    // Spread: each cell takes its neighbours' rise, falling off with the
    // distance, so the drift climbs over a couple of units. Most cells
    // rise nothing, so each one that does hands its rise out (the same as
    // each cell gathering the most of its neighbours').
    let falloff: Vec<(i32, i32, f32)> = (-2..=2i32)
        .flat_map(|dz| (-2..=2i32).map(move |dx| (dx, dz)))
        .map(|(dx, dz)| {
            let away = ((dx * dx + dz * dz) as f32).sqrt();
            (dx, dz, (1.0 - away / 3.0).max(0.0))
        })
        .collect();
    let mut bank = vec![0.0f32; roof_y.len()];
    for z in 0..h {
        for x in 0..w {
            let here = rise[(z * w + x) as usize];
            if here <= 0.0 {
                continue;
            }
            for &(dx, dz, share) in &falloff {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= w || nz >= h {
                    continue;
                }
                let cell = &mut bank[(nz * w + nx) as usize];
                *cell = cell.max(here * share);
            }
        }
    }
    bank
}

/// The lowest known height (not [`OPEN_SKY_Y`]) within `reach` cells of
/// each cell of a grid of heights (`w` × `h`, rows of `w`), along and
/// across, or infinity where none is: the lowest of each row's stretch,
/// then the lowest of those down the column, which is the lowest of the
/// whole square at a few lookups a cell rather than a square's worth.
fn lowest_known_within(heights: &[f32], (w, h): (usize, usize), reach: i32) -> Vec<f32> {
    let reach = reach.max(0) as usize;
    let known = |height: f32| height > OPEN_SKY_Y * 0.5;
    let mut along = vec![f32::INFINITY; heights.len()];
    for z in 0..h {
        let row = &heights[z * w..(z + 1) * w];
        for x in 0..w {
            let (from, to) = (x.saturating_sub(reach), (x + reach).min(w - 1));
            along[z * w + x] = row[from..=to]
                .iter()
                .copied()
                .filter(|&height| known(height))
                .fold(f32::INFINITY, f32::min);
        }
    }
    let mut lowest = vec![f32::INFINITY; heights.len()];
    for z in 0..h {
        let (from, to) = (z.saturating_sub(reach), (z + reach).min(h - 1));
        for x in 0..w {
            lowest[z * w + x] = (from..=to)
                .map(|z| along[z * w + x])
                .fold(f32::INFINITY, f32::min);
        }
    }
    lowest
}

/// How a snowflake moves at `clock` seconds: down, slower the lighter it
/// is, carried by the `wind`, and wandering as the air eddies round it: a
/// slow drift one way and a quicker flutter across it, each flake in its
/// own time, which also checks and quickens its fall.
fn flake_velocity(flake: &Drop, clock: f32, wind: Vec3) -> Vec3 {
    let slow = clock * 0.8 + flake.phase;
    let quick = clock * (1.9 + 0.6 * flake.speed) + flake.phase * 2.7;
    let drift = Vec3::new(slow.sin(), 0.0, slow.cos()) * SNOW_SWAY
        + Vec3::new(quick.cos(), 0.0, -quick.sin()) * (SNOW_SWAY * 0.45);
    let fall = SNOW_SPEED * flake.speed * (1.0 + 0.25 * quick.sin());
    wind - Vec3::Y * fall + drift
}

/// Gives `drops` its `most` drops, spread through the box, the first time
/// they're needed.
fn fill(drops: &mut Vec<Drop>, most: usize, random: &mut Random) {
    while drops.len() < most {
        drops.push(Drop {
            position: Vec3::new(random.next(), random.next(), random.next()) * BOX,
            speed: 0.8 + 0.4 * random.next(),
            phase: random.next() * std::f32::consts::TAU,
        });
    }
}

/// The copy of a drop at `position` (inside [`BOX`]) that's in the box
/// centered on `camera`.
fn around(position: Vec3, camera: Vec3) -> Vec3 {
    let corner = camera - BOX * 0.5;
    corner + (position - corner).rem_euclid(BOX)
}

/// How much snow lies in the open for the wind to blow along it (0 to 1):
/// from a third of cover up, and only as much as lies on the open ground
/// (a Climate's `OpenSnowShare`: snow falling on warm ground that doesn't
/// lie gave spindrift running over green grass).
fn lying_open(now: &Eased) -> f32 {
    let cover = ((now.cover - 0.35) / 0.5).clamp(0.0, 1.0);
    let open = ((now.snow_shares[0] - 0.1) / 0.4).clamp(0.0, 1.0);
    cover * open * open * (3.0 - 2.0 * open)
}

/// What a sky grid asks of a part a ray to the sky met: whether daylight
/// goes on through it ([`lets_light_through`]).
pub(crate) type SeeThrough<'a> = &'a dyn Fn(axcenity_core::InstanceId) -> bool;

/// Whether daylight goes on through part `id`: glass, or anything mostly
/// see-through. Rain and snow stop at it; the sky's light under a roof and
/// the daylight carried in through a window don't (2026-12-25: a room
/// whose window had glass in it took no daylight at all).
fn lets_light_through(world: &World, id: axcenity_core::InstanceId) -> bool {
    world.get(id).is_some_and(|part| {
        matches!(
            part.property("Material"),
            Some(Value::Material(axcenity_core::Material::Glass))
        ) || matches!(part.property("Transparency"), Some(Value::Number(t)) if *t >= LIGHT_THROUGH)
    })
}

/// How see-through a part must be ([`lets_light_through`]) for daylight to
/// go on through it.
const LIGHT_THROUGH: f64 = 0.3;

/// Whether part `id` moves over the ground rather than standing on it: a
/// part that isn't anchored, or anything in a character (a Model with a
/// Humanoid). No roof to the weather's grids: the ground under a walker
/// isn't sheltered, and the grids, cast a few cells at a time, would keep
/// its shape where it stood. Until 2026-12-25 only while snow lay (the
/// prints' passers), and in clear weather a character took the sky's
/// light off the ground under it, a dark patch that trailed after it as
/// it walked (Paul's new project: a ragged second shadow at its feet).
fn moves_over_the_ground(world: &World, id: axcenity_core::InstanceId) -> bool {
    let Some(part) = world.get(id) else {
        return false;
    };
    if matches!(part.property("Anchored"), Some(Value::Bool(false))) {
        return true;
    }
    let mut above = part.parent();
    while let Some(parent) = above {
        let Some(instance) = world.get(parent) else {
            break;
        };
        if instance.class() == ClassName::Model
            && instance.children().iter().any(|&child| {
                world
                    .get(child)
                    .is_some_and(|child| child.class() == ClassName::Humanoid)
            })
        {
            return true;
        }
        above = instance.parent();
    }
    false
}

/// The places edits to the Workspace since `seen` (the world's identity,
/// revision version and Workspace structure version, brought up to date)
/// may have changed the roofs over: each changed part's box (world X and
/// Z, least and most), and whether anything left the Workspace. Parts that
/// move over the ground ([`moves_over_the_ground`]) aren't roofs and are
/// left out. When the world can't say what changed (too much since, or a
/// different world), every place: one box over everything.
fn edits_since(world: &World, seen: &mut Option<(u64, u64, u64)>) -> Edits {
    let workspace = world.workspace();
    let now = (
        world.identity(),
        world.revision_version(),
        world.structure_version_of(workspace),
    );
    let Some(before) = seen.replace(now) else {
        return Edits::default();
    };
    if before == now {
        return Edits::default();
    }
    let everything = Edits {
        boxes: vec![[-1.0e9, -1.0e9, 1.0e9, 1.0e9]],
        parts: Vec::new(),
        removed: true,
    };
    if before.0 != now.0 {
        return everything;
    }
    let mut edits = Edits::default();
    let add = |id: axcenity_core::InstanceId, edits: &mut Edits| {
        let Some(part) = world.get(id) else {
            return;
        };
        if !part.class().is_base_part() || moves_over_the_ground(world, id) {
            return;
        }
        let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) =
            (part.property("Position"), part.property("Size"))
        else {
            return;
        };
        // Its half diagonal, whichever way it's turned.
        let reach = 0.5 * (size.x * size.x + size.y * size.y + size.z * size.z).sqrt();
        edits
            .boxes
            .push([at.x - reach, at.z - reach, at.x + reach, at.z + reach]);
        edits.parts.push(id);
    };
    if before.2 != now.2 {
        let Some(moves) = world.workspace_moves_since(before.2) else {
            return everything;
        };
        for top in moves {
            if !world.is_descendant_of(top, workspace) {
                edits.removed = true;
                continue;
            }
            add(top, &mut edits);
            for inside in world.descendants(top) {
                add(inside, &mut edits);
            }
        }
    }
    if before.1 != now.1 {
        let Some(revised) = world.revised_since(before.1) else {
            return everything;
        };
        for id in revised {
            add(id, &mut edits);
        }
    }
    edits
}

/// What [`edits_since`] found: the places changed parts stand now (world X
/// and Z, least and most), those parts (for where they stood), and whether
/// anything left the Workspace.
#[derive(Debug, Default)]
struct Edits {
    boxes: Vec<[f32; 4]>,
    parts: Vec<axcenity_core::InstanceId>,
    removed: bool,
}

impl Edits {
    fn is_empty(&self) -> bool {
        self.boxes.is_empty() && !self.removed
    }
}

/// How many moving things one ray of the grids passes by
/// ([`past_movers`]).
const MOVERS_PASSED: usize = 3;

/// What a `surfaces` call finds along each of its paths.
type SurfaceHits = Vec<Option<crate::particles::SurfaceHit>>;

/// `surfaces` for the weather's grids: a ray that meets something moving
/// over the ground ([`moves_over_the_ground`]) is cast on from just past
/// it, past up to [`MOVERS_PASSED`] of them.
fn past_movers<'a, 'b>(
    world: &'a World,
    surfaces: &'a mut Surfaces<'b>,
) -> impl FnMut(Option<axcenity_core::InstanceId>, &[(Vector3, Vector3)]) -> SurfaceHits + 'a {
    move |skip, paths| {
        let mut hits = surfaces(skip, paths);
        let mut starts: Vec<Vector3> = paths.iter().map(|&(from, _)| from).collect();
        for _ in 0..MOVERS_PASSED {
            let again: Vec<usize> = (0..paths.len())
                .filter(|&i| {
                    hits[i].as_ref().is_some_and(|hit| {
                        hit.part
                            .is_some_and(|part| moves_over_the_ground(world, part))
                    })
                })
                .collect();
            if again.is_empty() {
                break;
            }
            let more: Vec<(Vector3, Vector3)> = again
                .iter()
                .map(|&i| {
                    let v = |v: Vector3| Vec3::new(v.x, v.y, v.z);
                    let (from, to) = (v(starts[i]), v(paths[i].1));
                    let at = v(hits[i].expect("a hit").position);
                    let along = (to - from).normalize_or_zero();
                    let past = at + along * 0.05;
                    starts[i] = Vector3::new(past.x, past.y, past.z);
                    (starts[i], paths[i].1)
                })
                .collect();
            for (&i, hit) in again.iter().zip(surfaces(skip, &more)) {
                hits[i] = hit;
            }
        }
        hits
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::particles::SurfaceHit;
    use axcenity_core::{EnumItem, InstanceId};

    fn no_surfaces(
        _skip: Option<InstanceId>,
        paths: &[(Vector3, Vector3)],
    ) -> Vec<Option<SurfaceHit>> {
        vec![None; paths.len()]
    }

    /// A camera at `position`, looking north.
    pub(super) fn view(position: Vec3) -> Camera {
        Camera {
            position,
            look_at: position + Vec3::NEG_Z,
            fov_y_degrees: 50.0,
        }
    }

    fn falling(item: &str) -> Value {
        Value::EnumItem(EnumItem {
            enum_name: "Precipitation".to_owned(),
            item: item.to_owned(),
        })
    }

    pub(super) fn world_with_weather() -> (World, InstanceId) {
        let mut world = World::new();
        let weather = world.create(ClassName::Weather).unwrap();
        world.set_parent(weather, Some(world.lighting())).unwrap();
        (world, weather)
    }

    pub(super) fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
        world.set_property(id, name, value).unwrap();
    }

    #[test]
    fn a_new_world_is_dry_and_a_weathers_rain_wets_it() {
        assert!(settled(&World::new()).is_clear());
        let (mut world, weather) = world_with_weather();
        // Rain at 0.5 by default.
        assert_eq!(
            settled(&world),
            Weather {
                wetness: 0.5,
                snow: 0.0,
                snow_thickness: 0.0,
                snow_shares: DEFAULT_SNOW_SHARES,
                rain: 0.5,
                snowfall: 0.0,
                lightning: 0.0,
            }
        );
        set(&mut world, weather, "Wetness", Value::Number(0.8));
        assert_eq!(settled(&world).wetness, 0.8, "wetter than the rain");
        set(&mut world, weather, "Precipitation", falling("Snow"));
        set(&mut world, weather, "Intensity", Value::Number(3.0));
        assert_eq!(
            settled(&world),
            Weather {
                wetness: 0.8,
                snow: 1.0,
                snow_thickness: DEFAULT_SNOW_THICKNESS,
                snow_shares: DEFAULT_SNOW_SHARES,
                rain: 0.0,
                snowfall: 1.0,
                lightning: 0.0,
            },
            "snow covers, held to 1"
        );
        set(&mut world, weather, "Precipitation", falling("None"));
        set(&mut world, weather, "Wetness", Value::Number(0.0));
        set(&mut world, weather, "SnowCover", Value::Number(0.25));
        assert_eq!(settled(&world).snow, 0.25, "old snow lies");
        set(&mut world, weather, "Enabled", Value::Bool(false));
        assert!(settled(&world).is_clear(), "disabling Weather clears it");
        world.destroy(weather).unwrap();
        assert!(settled(&world).is_clear());
    }

    #[test]
    fn rain_wets_surfaces_over_the_transition_and_they_dry_after() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Precipitation", falling("None"));
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        set(&mut world, weather, "TransitionTime", Value::Number(4.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let mut surfaces = no_surfaces;
        state.update(&world, 0.1, &mut random, &mut surfaces);
        assert!(state.look().unwrap().is_clear(), "starts as it is: dry");
        assert!(!state.is_active(&world), "clear and settled: nothing to do");

        set(&mut world, weather, "Precipitation", falling("Rain"));
        let mut wetness = Vec::new();
        for _ in 0..5 {
            state.update(&world, 1.0, &mut random, &mut surfaces);
            wetness.push(state.look().unwrap().wetness);
        }
        assert_eq!(wetness, [0.25, 0.5, 0.75, 1.0, 1.0]);
        assert!(state.is_active(&world), "rain falls");

        set(&mut world, weather, "Precipitation", falling("None"));
        state.update(&world, 2.0, &mut random, &mut surfaces);
        assert_eq!(state.look().unwrap().wetness, 0.5, "drying");
        state.update(&world, 2.0, &mut random, &mut surfaces);
        assert!(state.look().unwrap().is_clear(), "dry again");
        assert!(!state.is_active(&world));
        assert!(state.sprites(view(Vec3::ZERO)).is_empty(), "no rain left");

        // TransitionTime 0 changes at once.
        set(&mut world, weather, "TransitionTime", Value::Number(0.0));
        set(&mut world, weather, "Precipitation", falling("Snow"));
        state.update(&world, 0.01, &mut random, &mut surfaces);
        assert_eq!(state.look().unwrap().snow, 1.0);
    }

    #[test]
    fn rain_and_snow_fall_around_the_camera_blown_by_the_wind() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let mut surfaces = no_surfaces;
        state.update(&world, 0.0, &mut random, &mut surfaces);
        let camera = Vec3::new(1000.0, 50.0, -3000.0);
        let drops = state.sprites(view(camera));
        assert_eq!(drops.len(), MOST_DROPS);
        assert!(
            drops
                .iter()
                .all(|drop| ((drop.position - camera).abs() - BOX * 0.5).max_element() <= 1e-3),
            "every drop in the box around the camera"
        );

        // They fall, and the wind blows them along.
        let workspace = world.workspace();
        set(
            &mut world,
            workspace,
            "GlobalWind",
            Value::Vector3(Vector3::new(10.0, 0.0, 0.0)),
        );
        let before = state.drops.clone();
        state.update(&world, 0.1, &mut random, &mut surfaces);
        let moved = state.drops[0].position - before[0].position;
        let fall = RAIN_SPEED * before[0].speed * 0.1;
        assert!((moved.x - 1.0).abs() < 1e-3, "{moved}");
        assert!(
            (moved.y + fall).abs() < 1e-3 || (moved.y + fall - BOX.y).abs() < 1e-3,
            "{moved}"
        );

        // A streak lies along its drop's fall: seen looking north, an east
        // wind carries the drop right as it falls, so its foot leans right.
        let leaning = state.sprites(view(camera));
        let lean = 10.0_f32.atan2(RAIN_SPEED * before[0].speed).to_degrees();
        assert!(
            (leaning[0].rotation_degrees - lean).abs() < 1e-3,
            "{} for {lean}",
            leaning[0].rotation_degrees
        );
        // Seen along the wind, it falls straight down the picture.
        let downwind = Camera {
            look_at: camera + Vec3::X,
            ..view(camera)
        };
        assert!(state.sprites(downwind)[0].rotation_degrees.abs() < 1e-3);
        // None is drawn right at the lens.
        assert!(
            leaning
                .iter()
                .filter(|drop| (drop.position - camera).length() <= RAIN_NEAR.0)
                .all(|drop| drop.opacity == 0.0)
        );
        assert!(leaning.iter().any(|drop| drop.opacity > 0.2));

        // Half as hard, half as many; snow in place of rain once it's eased.
        set(&mut world, weather, "Intensity", Value::Number(0.5));
        set(&mut world, weather, "Precipitation", falling("Snow"));
        set(&mut world, weather, "TransitionTime", Value::Number(0.0));
        state.update(&world, 0.1, &mut random, &mut surfaces);
        assert_eq!(state.sprites(view(camera)).len(), MOST_FLAKES / 2);
    }

    #[test]
    fn raindrops_splash_where_they_land_in_front_of_the_camera() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        // Looking north (-Z) over a floor at y = 2.
        state.note_camera(view(camera));
        let mut floor = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 2.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        state.update(&world, 0.0, &mut random, &mut floor);
        assert!(state.splashes.is_empty(), "no time, no drops landed");
        state.update(&world, 0.03, &mut random, &mut floor);
        let landed = state.splashes.len();
        assert!(
            (1..=SPLASHES_AN_UPDATE).contains(&landed),
            "{landed} splashes"
        );
        assert!(
            state.splashes.iter().all(|splash| {
                let level = splash.position - camera;
                splash.position.y == 2.0
                    && level.z < 0.0
                    && Vec3::new(level.x, 0.0, level.z).length() <= SPLASH_REACH + 1e-3
            }),
            "each stands on the floor, ahead of the camera, within reach"
        );
        // Each is drawn after the drops, as a sprite standing on where it
        // landed (the drops under the floor aren't drawn).
        let sprites = state.sprites(view(camera));
        assert!(sprites.len() > landed, "{} sprites", sprites.len());
        assert!(
            sprites[sprites.len() - landed..]
                .iter()
                .all(|splash| splash.position.y > 2.0 && splash.position.y < 2.0 + SPLASH_SIZE)
        );
        // They're over in a moment, and none land once the rain stops.
        set(&mut world, weather, "Precipitation", falling("None"));
        set(&mut world, weather, "Wetness", Value::Number(1.0));
        set(&mut world, weather, "TransitionTime", Value::Number(0.0));
        state.update(&world, SPLASH_LIFE * 1.5, &mut random, &mut floor);
        assert!(state.splashes.is_empty(), "the splashes are over");
        state.update(&world, 0.03, &mut random, &mut floor);
        assert!(state.splashes.is_empty(), "no rain, no splashes");
    }

    /// Lands a second of Intensity 1 rain on what `surfaces` finds, from a
    /// camera at (0, 5, 0) looking north, and gives the splashes.
    fn splashes_on(world: &World, surfaces: &mut Surfaces) -> Vec<Splash> {
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(0.0, 5.0, 0.0)));
        state.update(world, 0.0, &mut random, surfaces);
        let mut all = Vec::new();
        for _ in 0..30 {
            state.update(world, 1.0 / 30.0, &mut random, surfaces);
            all.extend(state.splashes.iter().filter(|splash| splash.age == 0.0));
        }
        all
    }

    /// A floor at y = 2 under every path, facing `normal`, a plant's crown
    /// if `plant`.
    type Paths<'a> = &'a [(Vector3, Vector3)];
    fn floor_of(
        normal: Vector3,
        plant: bool,
    ) -> impl FnMut(Option<InstanceId>, Paths) -> Vec<Option<SurfaceHit>> {
        move |_skip, paths| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 2.0, from.z),
                        normal,
                        plant: plant.then(|| Vector3::new(from.x, 0.0, from.z)),
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        }
    }

    #[test]
    fn raindrops_splash_in_many_sizes_shapes_and_turns() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let splashes = splashes_on(&world, &mut floor_of(Vector3::new(0.0, 1.0, 0.0), false));
        assert!(splashes.len() > 200, "{} splashes", splashes.len());
        // All four of the picture's splashes show, none most of the time.
        for kind in 0..SPLASH_GRID * SPLASH_GRID {
            let share = splashes.iter().filter(|s| s.picture == kind).count() as f32
                / splashes.len() as f32;
            assert!((0.08..0.6).contains(&share), "splash {kind}: {share}");
        }
        // The drops are mostly small: a few big ones stand out.
        let small =
            splashes.iter().filter(|s| s.scale < 1.0).count() as f32 / splashes.len() as f32;
        assert!(small > 0.6, "{small} of them small");
        assert!(splashes.iter().any(|s| s.scale > 1.3), "some big drops");
        // Turned this way and that.
        assert!(splashes.iter().any(|s| s.tilt < -SPLASH_TILT * 0.5));
        assert!(splashes.iter().any(|s| s.tilt > SPLASH_TILT * 0.5));
        assert!(splashes.iter().all(|s| s.tilt.abs() <= SPLASH_TILT));
        // Each sprite shows its own frame of the picture, turned its way.
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        state.note_camera(view(camera));
        let mut floor = floor_of(Vector3::new(0.0, 1.0, 0.0), false);
        state.update(&world, 0.0, &mut random, &mut floor);
        state.update(&world, 0.05, &mut random, &mut floor);
        let landed = state.splashes.len();
        let sprites = state.sprites(view(camera));
        for (sprite, splash) in sprites[sprites.len() - landed..]
            .iter()
            .zip(&state.splashes)
        {
            assert_eq!(
                sprite.frame,
                Some(FlipbookFrame {
                    grid: SPLASH_GRID,
                    frame: splash.picture
                })
            );
            assert_eq!(sprite.rotation_degrees, splash.tilt);
            assert!(sprite.opacity <= SPLASH_OPACITY);
        }
    }

    #[test]
    fn rain_throws_up_no_crown_from_leaves_slopes_or_lying_snow() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let up = Vector3::new(0.0, 1.0, 0.0);
        assert!(!splashes_on(&world, &mut floor_of(up, false)).is_empty());
        assert!(
            splashes_on(&world, &mut floor_of(up, true)).is_empty(),
            "into a crown's leaves it patters unseen"
        );
        let steep = Vector3::new(0.8, 0.45, 0.0);
        assert!(
            splashes_on(&world, &mut floor_of(steep, false)).is_empty(),
            "off a steep roof it runs"
        );
        // Lying snow, open to the sky, soaks it up.
        set(&mut world, weather, "SnowCover", Value::Number(1.0));
        assert!(splashes_on(&world, &mut floor_of(up, false)).is_empty());
    }

    #[test]
    fn rain_into_a_pond_splashes_on_its_surface_small_and_low() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let water = world.create(ClassName::WaterVolume).unwrap();
        world.set_parent(water, Some(world.workspace())).unwrap();
        // Its surface at y = 3, a unit over the floor.
        set(
            &mut world,
            water,
            "Size",
            Value::Vector3(Vector3::new(200.0, 4.0, 200.0)),
        );
        set(
            &mut world,
            water,
            "Position",
            Value::Vector3(Vector3::new(0.0, 1.0, 0.0)),
        );
        let splashes = splashes_on(&world, &mut floor_of(Vector3::new(0.0, 1.0, 0.0), false));
        assert!(!splashes.is_empty());
        assert!(
            splashes.iter().all(|s| (s.position.y - 3.0).abs() < 0.05),
            "on the water, not the bed under it"
        );
        let low = splashes
            .iter()
            .filter(|s| s.picture == SplashKind::Spatter as u32)
            .count() as f32
            / splashes.len() as f32;
        assert!(low > 0.5, "{low} of them a low spatter");
        assert!(
            splashes
                .iter()
                .all(|s| s.scale <= SPLASH_SIZES.1 * SPLASH_ON_WATER)
        );
    }

    #[test]
    fn rain_drips_from_the_edge_of_a_roof_and_splashes_below_it() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        state.note_camera(view(camera));
        // A roof at y = 12 over everything west of x = 0, ground at y = 0 east of it.
        let mut eave = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(
                            from.x,
                            if from.x < 0.0 { 12.0 } else { 0.0 },
                            from.z,
                        ),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        // The grid is read first (512 cells an update), then drips start.
        for _ in 0..10 {
            state.update(&world, 0.016, &mut random, &mut eave);
        }
        assert!(!state.drips.is_empty(), "drips fall from the roof's edge");
        assert!(state.drips.len() <= MOST_DRIPS);
        assert!(
            state.drips.iter().all(|drip| {
                drip.position.x.abs() < 0.75 && drip.position.y <= 12.0 && drip.floor == 0.0
            }),
            "each started at the edge, under the roof's height, bound for the ground"
        );
        // They gain speed as they fall, land within a couple of seconds and splash there.
        let fastest = |state: &WeatherState| {
            state
                .drips
                .iter()
                .map(|drip| drip.speed)
                .fold(0.0, f32::max)
        };
        let before = fastest(&state);
        state.update(&world, 0.1, &mut random, &mut eave);
        assert!(fastest(&state) > before + 1.0);
        state.splashes.clear();
        for _ in 0..20 {
            state.update(&world, 0.05, &mut random, &mut eave);
        }
        assert!(
            state
                .splashes
                .iter()
                .any(|splash| splash.position.y == 0.0 && splash.position.x.abs() < 1.0),
            "a drip splashed on the ground under the edge"
        );
        // No rain, no new drips; the last of them land.
        set(&mut world, weather, "Precipitation", falling("None"));
        set(&mut world, weather, "Wetness", Value::Number(1.0));
        set(&mut world, weather, "TransitionTime", Value::Number(0.0));
        for _ in 0..40 {
            state.update(&world, 0.05, &mut random, &mut eave);
        }
        assert!(state.drips.is_empty(), "the drips stopped with the rain");
    }

    #[test]
    fn roof_occludes_rain_drops_below_it_and_populates_weather_field() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        state.note_camera(view(camera));

        // A solid roof at y = 12 covering everything.
        let mut roof_surfaces = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 12.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        // 8 updates populate all 64x64 cells (512 rays per frame).
        for _ in 0..8 {
            state.update(&world, 0.016, &mut random, &mut roof_surfaces);
        }
        let drops = state.sprites(view(camera));
        assert!(
            drops.len() < MOST_DROPS,
            "drops below the roof are occluded"
        );
        assert!(
            drops.iter().all(|drop| drop.position.y >= 12.0),
            "no raindrop passes underneath the y=12 roof"
        );
        let field = state.field().expect("weather field populated");
        assert!(field.is_valid());
        assert!(
            field.cells.iter().all(|c| (c[0] - 12.0).abs() < 1e-3),
            "every cell records roof_y = 12.0"
        );
    }

    /// A field cell's bank and hollow (channel 3, `pack_ground`).
    fn bank(cell: [f32; 4]) -> f32 {
        (cell[3] % 256.0) / 64.0
    }
    fn hollow(cell: [f32; 4]) -> f32 {
        ((cell[3] / 256.0).floor() % 64.0) / 63.0 * HOLLOW_MOST
    }

    /// The far field packs again only what changed (the showcase's session
    /// D shoot, 2026-12-20: packing it whole on every change spiked a fly
    /// through Midnight Avenue every second or so), and comes out the same
    /// as packing it whole, while it fills, moves and is looked at again.
    #[test]
    fn the_far_field_packs_only_what_changed_and_the_same_as_packing_it_whole() {
        let mut solids = vec![(
            Vec3::new(-2000.0, -1.0, -2000.0),
            Vec3::new(2000.0, 0.0, 2000.0),
        )];
        // Houses, walls and a hill's steps scattered about.
        for i in 0..60 {
            let x = ((i * 37) % 23) as f32 * 31.0 - 300.0;
            let z = ((i * 53) % 19) as f32 * 29.0 - 250.0;
            let w = 4.0 + (i % 5) as f32 * 3.0;
            let h = 1.0 + (i % 7) as f32 * 2.5;
            solids.push((Vec3::new(x, 0.0, z), Vec3::new(x + w, h, z + w * 0.7)));
        }
        let mut surfaces =
            |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
        let mut camera = Vec3::new(0.0, 4.0, 0.0);
        let mut far = far::FarGrid::new(far::far_origin(camera));
        let mut packs = 0;
        for frame in 0..260 {
            // Flying along at 20 units a second, then turning back.
            let way = if frame < 150 {
                Vec3::X
            } else {
                Vec3::new(-0.6, 0.0, -0.8)
            };
            camera += way * 20.0 / 60.0;
            far.recenter(far::far_origin(camera));
            far.update(&mut surfaces, camera, &[], false);
            let field = far.field(&BTreeMap::new(), false, false);
            if frame % 10 == 0 || frame > 250 {
                packs += 1;
                assert_eq!(
                    *field.cells,
                    far.packed_whole(),
                    "frame {frame}: the cells packed bit by bit differ from packing them whole"
                );
            }
        }
        assert!(far.is_filled());
        assert!(packs > 20);
    }

    /// Packed for the sky's light alone, the far field holds just the
    /// roofs; when weather starts it's packed whole again, the same as if
    /// it had never been packed roofs only.
    #[test]
    fn the_far_field_packed_for_the_roofs_alone_is_packed_whole_when_weather_starts() {
        let solids = vec![
            (
                Vec3::new(-2000.0, -1.0, -2000.0),
                Vec3::new(2000.0, 0.0, 2000.0),
            ),
            (Vec3::new(40.0, 0.0, 40.0), Vec3::new(52.0, 6.0, 50.0)),
        ];
        let mut surfaces =
            |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
        let camera = Vec3::new(0.0, 4.0, 0.0);
        let mut far = far::FarGrid::new(far::far_origin(camera));
        while !far.is_filled() {
            far.update(&mut surfaces, camera, &[], false);
        }
        let roofs = far.field(&BTreeMap::new(), false, true);
        // The roofs, and the sky's share under them (channel 2).
        assert!(
            roofs
                .cells
                .iter()
                .all(|cell| cell[1] == 0.0 && cell[3] == 0.0)
        );
        assert!(
            roofs.cells.iter().any(|cell| cell[0] > 5.0),
            "the house's roof"
        );
        let weather = far.field(&BTreeMap::new(), false, false);
        assert!(weather.version > roofs.version);
        assert_eq!(*weather.cells, far.packed_whole());
    }

    /// A storm easing in from clear (the showcase's B1 shot, 2026-12-20:
    /// a hitch about 1.2 s long as it began) fills the far field a couple
    /// of blocks an update, where weather that's there from the start
    /// fills it 8 at a time.
    #[test]
    fn a_storm_easing_in_fills_the_far_field_a_little_an_update() {
        let mut ground = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 0.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        let mut random = Random::default();
        let known_after = |state: &mut WeatherState,
                           world: &World,
                           random: &mut Random,
                           ground: &mut Surfaces| {
            for _ in 0..20 {
                state.update(world, 0.016, random, ground);
            }
            state.far_grid.as_ref().map_or(0, |far| far.known_blocks())
        };
        // Clear, then a storm that takes 10 seconds to come in. The sky's
        // light under roofs would build the far field in clear weather too.
        let mut world = World::new();
        let mut state = WeatherState {
            no_roofs_in_clear: true,
            ..Default::default()
        };
        state.note_camera(view(Vec3::new(0.0, 5.0, 0.0)));
        state.update(&world, 0.016, &mut random, &mut ground);
        assert!(state.far_grid.is_none(), "no far field in clear weather");
        let weather = world.create(ClassName::Weather).unwrap();
        world.set_parent(weather, Some(world.lighting())).unwrap();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        set(&mut world, weather, "TransitionTime", Value::Number(10.0));
        let easing = known_after(&mut state, &world, &mut random, &mut ground);
        assert_eq!(easing, 20 * far::BLOCKS_CATCHING_UP, "while it eases in");
        // The same weather there from the start.
        let mut state = WeatherState {
            no_roofs_in_clear: true,
            ..Default::default()
        };
        state.note_camera(view(Vec3::new(0.0, 5.0, 0.0)));
        let settled = known_after(&mut state, &world, &mut random, &mut ground);
        assert_eq!(settled, 20 * 8, "settled from the start");
    }

    /// Once the far field is known it's looked at again a block in
    /// [`far::REFRESH_EVERY`] updates (it was every update, the editor's
    /// biggest cost at rest in a big forest with leaves falling), and what
    /// an edit touches is cast again within an update or two: a house
    /// built 100 units off, and the same house taken away.
    #[test]
    fn a_far_edit_is_cast_again_at_once_and_the_rest_looked_at_slowly() {
        let ground = (
            Vec3::new(-2000.0, -1.0, -2000.0),
            Vec3::new(2000.0, 0.0, 2000.0),
        );
        let house = (Vec3::new(100.0, 0.0, 100.0), Vec3::new(110.0, 6.0, 108.0));
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        let solids = std::cell::RefCell::new(vec![ground]);
        let casts = std::cell::Cell::new(0);
        let mut surfaces = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            casts.set(casts.get() + 1);
            let mut hits = box_hits(&solids.borrow(), paths);
            for hit in hits.iter_mut().flatten() {
                if hit.position.y > 1.0 {
                    hit.part = Some(part);
                }
            }
            hits
        };
        let camera = Vec3::new(0.0, 4.0, 0.0);
        let mut far = far::FarGrid::new(far::far_origin(camera));
        while !far.is_filled() {
            far.update(&mut surfaces, camera, &[], false);
        }
        let updates = 10 * far::REFRESH_EVERY as usize;
        casts.set(0);
        for _ in 0..updates {
            far.update(&mut surfaces, camera, &[], false);
        }
        assert_eq!(casts.get(), 10, "a block in {}", far::REFRESH_EVERY);

        // Built: unseen until an edit says where.
        solids.borrow_mut().push(house);
        let middle = (105.0, 104.0);
        far.update(&mut surfaces, camera, &[], false);
        assert!(far.roof_at(middle) < 1.0);
        let built = Edits {
            boxes: vec![[100.0, 100.0, 110.0, 108.0]],
            parts: vec![part],
            removed: false,
        };
        far.refresh(&world, &built);
        for _ in 0..2 {
            far.update(&mut surfaces, camera, &[], false);
        }
        assert!((far.roof_at(middle) - 6.0).abs() < 0.01, "the house's roof");

        // Taken away: where it stood is cast again, from its roof's part.
        solids.borrow_mut().pop();
        world.set_parent(part, None).unwrap();
        let taken = Edits {
            boxes: Vec::new(),
            parts: Vec::new(),
            removed: true,
        };
        far.refresh(&world, &taken);
        for _ in 0..2 {
            far.update(&mut surfaces, camera, &[], false);
        }
        assert!(far.roof_at(middle).abs() < 0.01, "the ground again");
    }

    /// Paul (2026-12-06): drifts heaped up only once the player came near.
    /// A wall 90 units off, far outside the field round the camera, has its
    /// drift in the far field from the first few updates, nearest blocks
    /// first, and keeps it while the camera walks.
    #[test]
    fn a_far_wall_has_its_drift_before_the_camera_comes_near() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Precipitation", falling("Snow"));
        set(&mut world, weather, "SnowCover", Value::Number(1.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        state.note_camera(view(camera));
        // Ground at 0; a wall 3 units tall along x from 88 to 92.
        let casts = std::cell::Cell::new(0usize);
        let mut wall = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            casts.set(casts.get() + paths.len());
            paths
                .iter()
                .map(|(from, _)| {
                    let top = if (88.0..92.0).contains(&from.x) {
                        3.0
                    } else {
                        0.0
                    };
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, top, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        let far_bank = |field: &WeatherField, x: f32, z: f32| {
            let far = field.far.as_ref().expect("a far field");
            assert!(far.is_valid());
            let gx = ((x - far.origin[0]) / far.cell_size).floor() as usize;
            let gz = ((z - far.origin[1]) / far.cell_size).floor() as usize;
            bank(far.cells[gz * far.size as usize + gx])
        };
        // The near field's 64 cells fill in 8 updates; the far field's
        // blocks round the camera in the same few, out to the wall soon
        // after (its 576 blocks, 8 an update, nearest first).
        let mut updates = 0;
        loop {
            state.update(&world, 0.016, &mut random, &mut wall);
            updates += 1;
            let field = state.field().expect("a field");
            if far_bank(&field, 86.0, 0.0) > 0.5 {
                break;
            }
            assert!(updates < 72, "the wall's drift is known within 72 updates");
        }
        let field = state.field().unwrap();
        assert!(
            far_bank(&field, 86.0, 0.0) > 1.0,
            "drift at the wall's foot"
        );
        assert!(far_bank(&field, 70.0, 0.0) < 0.01, "none in the open");
        // Far past the near field's 32 units.
        assert!(field.origin[0] + field.size as f32 * field.cell_size < 40.0);
        let version = field.far.as_ref().unwrap().version;
        // Once every block is known, a block an update is looked at again,
        // and the cells packed again only when something changed.
        while !state.far_grid.as_ref().unwrap().is_filled() {
            state.update(&world, 0.016, &mut random, &mut wall);
        }
        let filled = state.field().unwrap().far.as_ref().unwrap().version;
        casts.set(0);
        for _ in 0..10 {
            state.update(&world, 0.016, &mut random, &mut wall);
        }
        let cast = casts.get();
        assert!(
            cast <= 10 * (128 + 64),
            "refreshing costs one block an update: {cast}"
        );
        assert_eq!(
            state.field().unwrap().far.as_ref().unwrap().version,
            filled,
            "nothing changed, nothing packed again"
        );
        assert!(filled >= version);
        // Walking 40 units toward it keeps what's known: the drift is still
        // there in the first update after the field moves.
        state.note_camera(view(Vec3::new(40.0, 5.0, 0.0)));
        state.update(&world, 0.016, &mut random, &mut wall);
        let field = state.field().unwrap();
        assert!(far_bank(&field, 86.0, 0.0) > 1.0, "kept as the field moves");
    }

    #[test]
    fn the_field_knows_the_hollows_in_the_ground_and_not_the_foot_of_a_wall() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(0.0, 5.0, 0.0)));
        // Level ground at y = 0 with a bowl 0.6 units deep round (-10, 0),
        // and a wall 5 units high at x = 12 to 14.
        let mut ground = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    let bowl = (4.0 - (from.x + 10.0).hypot(from.z)).max(0.0) / 4.0;
                    let wall = (12.0..14.0).contains(&from.x);
                    Some(SurfaceHit {
                        position: Vector3::new(
                            from.x,
                            if wall { 5.0 } else { -0.6 * bowl },
                            from.z,
                        ),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        for _ in 0..8 {
            state.update(&world, 0.016, &mut random, &mut ground);
        }
        let field = state.field().expect("weather field populated");
        let cell = |x: f32, z: f32| {
            let gx = (x - field.origin[0]).floor() as usize;
            let gz = (z - field.origin[1]).floor() as usize;
            field.cells[gz * field.size as usize + gx]
        };
        assert!(hollow(cell(-9.5, 0.5)) > 0.25, "{:?}", cell(-9.5, 0.5));
        assert!(hollow(cell(-13.5, 0.5)) < hollow(cell(-10.5, 0.5)));
        assert_eq!(hollow(cell(0.5, 20.5)), 0.0, "level ground");
        assert_eq!(hollow(cell(11.5, 0.5)), 0.0, "the foot of the wall");
        assert_eq!(hollow(cell(12.5, 0.5)), 0.0, "the wall's top");
        // The bank is kept beside it.
        assert!(bank(cell(11.5, 0.5)) > 1.0);
    }

    #[test]
    fn rain_falls_through_a_trees_crown_thinned_and_drips_from_it() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let mut state = WeatherState::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        state.note_camera(view(camera));
        // West of x = 0 a crown of leaves from y = 14 down (a ray starting
        // inside it passes out), the ground at y = 0 everywhere; between
        // x = -10 and -20 two crowns, one over the other.
        let mut crowns = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    let leaves_at = [14.0, 8.0]
                        .into_iter()
                        .filter(|&top| from.x < 0.0 && (top == 14.0 || from.x < -10.0))
                        .find(|&top| from.y > top);
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, leaves_at.unwrap_or(0.0), from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        // Each crown's trunk: the higher's at x = -5.3, the
                        // lower's at -15.3.
                        plant: leaves_at.map(|top| {
                            let x = if top == 14.0 { -5.3 } else { -15.3 };
                            Vector3::new(x, 0.0, 0.4)
                        }),
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        for _ in 0..8 {
            state.update(&world, 0.016, &mut random, &mut crowns);
        }
        // The ground under the crowns is the roof, and the crowns are in
        // the field's channel 1, one crown less than two.
        let field = state.field().expect("weather field populated");
        let cell = |x: f32| {
            let gx = (x - field.origin[0]).floor() as usize;
            let gz = (0.5 - field.origin[1]).floor() as usize;
            field.cells[gz * field.size as usize + gx]
        };
        let (open, one, two) = (cell(10.5), cell(-5.5), cell(-15.5));
        assert_eq!((open[0], open[1]), (0.0, 0.0), "the open ground");
        assert_eq!(one[0], 0.0, "the ground under the crown is no roof over it");
        assert!(
            (one[1] - CANOPY_CATCH * CANOPY_CODE).abs() < 1e-4,
            "{one:?}"
        );
        assert!(two[1] > one[1] && two[1] < CANOPY_CODE, "{two:?}");
        // Snow drifts against the trunks (the bank, channel 3), and nowhere
        // in the open.
        // (the higher crown's: the first over every cell west of x = 0).
        assert!(
            bank(one) > 2.0 && bank(cell(-4.5)) > 0.5 && bank(cell(-7.5)) > 0.2,
            "{one:?}"
        );
        assert_eq!((bank(open), bank(two)), (0.0, 0.0));
        // The shade softens out over the crown's rim, both ways.
        let (rim_in, rim_out) = (cell(-0.5)[1], cell(0.5)[1]);
        assert!(
            rim_in > rim_out && rim_out > 0.0 && rim_in < one[1],
            "{rim_in} {rim_out}"
        );

        // Fewer drops fall under the crowns than in the open, but some do.
        let drops = state.sprites(view(camera));
        let count = |inside: &dyn Fn(Vec3) -> bool| {
            drops.iter().filter(|drop| inside(drop.position)).count() as f32
        };
        let low = |p: Vec3| p.y < 8.0 && p.z.abs() < 30.0;
        let under = count(&|p| low(p) && (-10.0..-1.0).contains(&p.x));
        let beside = count(&|p| low(p) && (1.0..10.0).contains(&p.x));
        assert!(beside > 50.0, "{beside}");
        assert!(
            under > 0.15 * beside,
            "rain falls under the crown: {under} of {beside}"
        );
        assert!(under < 0.75 * beside, "but less of it: {under} of {beside}");
        // Each drop is lit by the scene alone, faint, and darker under the
        // crowns than beside them: in Paul's rainy forest (2026-12-25) a
        // quarter of their own white drew them as white sticks among the
        // dark trees.
        let brightness = |inside: &dyn Fn(Vec3) -> bool| {
            let lit: Vec<f32> = drops
                .iter()
                .filter(|drop| inside(drop.position))
                .map(|drop| drop.brightness)
                .collect();
            lit.iter().sum::<f32>() / lit.len() as f32
        };
        let shaded = brightness(&|p| low(p) && (-10.0..-1.0).contains(&p.x));
        assert_eq!(brightness(&|p| low(p) && (1.0..10.0).contains(&p.x)), 1.0);
        assert!(shaded < 0.85, "darker under the crown: {shaded}");
        assert!(
            drops.iter().all(|drop| drop.light_influence == RAIN_LIGHT),
            "rain's own light"
        );
        // Faint near the camera; only far off, thinner than a pixel, drawn
        // more solid (`RAIN_INK`).
        assert!(
            drops
                .iter()
                .filter(|drop| (drop.position - camera).length() < RAIN_INK.0)
                .all(|drop| drop.opacity <= DRIP_OPACITY),
            "faint near the camera"
        );

        // And drips fall from the crowns, landing on the ground.
        for _ in 0..30 {
            state.update(&world, 0.05, &mut random, &mut crowns);
        }
        assert!(
            state
                .drips
                .iter()
                .any(|drip| drip.position.x < 0.0 && drip.floor == 0.0)
        );
        assert!(state.drips.iter().all(|drip| drip.position.y < 14.0));
    }

    #[test]
    fn lightning_is_read_from_the_weather_and_stops_with_it() {
        let (mut world, weather) = world_with_weather();
        assert_eq!(settled(&world).lightning, 0.0, "none by default");
        set(&mut world, weather, "Lightning", Value::Number(0.4));
        assert_eq!(settled(&world).lightning, 0.4);
        set(&mut world, weather, "Lightning", Value::Number(7.0));
        assert_eq!(settled(&world).lightning, 1.0, "held to 1");
        set(&mut world, weather, "Enabled", Value::Bool(false));
        assert_eq!(settled(&world).lightning, 0.0);
    }

    #[test]
    fn clear_still_weather_keeps_the_roof_field_for_the_skys_light_unless_turned_off() {
        let mut ground = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 0.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect::<Vec<_>>()
        };
        let mut world = World::new();
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(0.0, 2.0, 0.0)));
        state.update(&world, 0.016, &mut random, &mut ground);
        assert!(state.field().is_some(), "roofs are found in clear weather");
        assert!(state.far_grid.is_some(), "and far off");
        assert!(state.shelter.is_none(), "but no wind shelter in still air");

        // Kept with Lighting's `SkyOcclusion` off too: ray traced GI asks
        // the roofs what's open.
        world
            .set_property(world.lighting(), "SkyOcclusion", Value::Bool(false))
            .unwrap();
        state.update(&world, 0.016, &mut random, &mut ground);
        assert!(state.field().is_some(), "kept with sky occlusion off");
    }

    /// A movie's cut, or each of a dissolve's two cameras, gets the roofs
    /// round it at once, where an update fills only a share of them.
    #[test]
    fn settling_fills_the_roofs_round_a_camera_at_once_wherever_it_cuts_to() {
        let mut roof = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 12.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect::<Vec<_>>()
        };
        // Clear, still weather: only the sky's light under roofs keeps it.
        let world = World::new();
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(0.0, 5.0, 0.0)));
        state.update(&world, 0.016, &mut random, &mut roof);
        let grid = state.sky_grid.as_ref().expect("the sky grid is kept");
        assert!(grid.unknown() > 0, "an update fills only a share of it");

        for camera in [Vec3::new(0.0, 5.0, 0.0), Vec3::new(400.0, 5.0, -300.0)] {
            state.settle(&world, view(camera), &mut random, &mut roof);
            let grid = state.sky_grid.as_ref().unwrap();
            assert_eq!(grid.unknown(), 0, "every near cell is known at {camera}");
            let far = state.far_grid.as_ref().unwrap();
            assert_eq!(far.unknown_blocks(), 0, "and every far block");
            let field = state.field().expect("the field is packed");
            assert!(
                field.cells.iter().all(|cell| (cell[0] - 12.0).abs() < 1e-3),
                "the field holds the roof everywhere round {camera}"
            );
        }
    }

    #[test]
    fn the_wind_alone_finds_what_shelters_the_ground_behind_a_wall() {
        // No weather at all, only the wind (toward +x) and a wall at x = 0
        // three units high on ground at 0.
        let mut world = World::new();
        let mut surfaces = |skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            let walls = shelter::wall(skip, paths);
            paths
                .iter()
                .zip(walls)
                .map(|(&(from, to), wall)| {
                    let down = from.x == to.x && from.z == to.z && to.y < from.y;
                    if down {
                        Some(SurfaceHit {
                            position: Vector3::new(from.x, 0.0, from.z),
                            normal: Vector3::new(0.0, 1.0, 0.0),
                            plant: None,
                            crown: false,
                            part: None,
                        })
                    } else {
                        wall
                    }
                })
                .collect::<Vec<_>>()
        };
        // The sky's light under roofs needs the field too; this test is
        // about the wind alone.
        let mut random = Random::default();
        let mut state = WeatherState {
            no_roofs_in_clear: true,
            ..Default::default()
        };
        state.note_camera(view(Vec3::new(0.0, 2.0, 0.0)));
        state.update(&world, 0.016, &mut random, &mut surfaces);
        assert!(state.field().is_none(), "nothing to do in still air");

        world
            .set_property(
                world.workspace(),
                "GlobalWind",
                Value::Vector3(Vector3::new(20.0, 0.0, 0.0)),
            )
            .unwrap();
        for _ in 0..40 {
            state.update(&world, 0.016, &mut random, &mut surfaces);
        }
        let field = state.field().expect("a field for the plants to sway by");
        let shelter = field.shelter.as_ref().expect("with the shelter in it");
        assert_eq!(shelter.cells.len() * 2, field.cells.len());
        let behind = Vec3::new(1.5, 0.5, 0.5);
        let open = Vec3::new(-6.5, 0.5, 0.5);
        assert!(field.wind_open(behind) < 0.2, "{}", field.wind_open(behind));
        assert_eq!(field.wind_open(open), 1.0);
        assert!(state.wind_at(behind).x < 4.0);
        assert_eq!(state.wind_at(open).x, 20.0);
        assert!(state.look().is_some_and(|look| look.is_clear()));
    }

    #[test]
    fn wind_runs_spindrift_along_lying_snow() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Precipitation", falling("None"));
        set(&mut world, weather, "SnowCover", Value::Number(1.0));
        set(&mut world, weather, "TransitionTime", Value::Number(0.0));
        let camera = Vec3::new(0.0, 5.0, 0.0);
        // Level ground at y = 2 everywhere.
        let mut ground = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 2.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        let mut streaks = |world: &World| {
            let mut random = Random::default();
            let mut state = WeatherState::default();
            state.note_camera(view(camera));
            for _ in 0..8 {
                state.update(world, 0.016, &mut random, &mut ground);
            }
            state.sprites(view(camera))
        };
        assert!(streaks(&world).is_empty(), "none in still air");

        let wind = |x: f32| Value::Vector3(Vector3::new(x, 0.0, 0.0));
        world
            .set_property(world.workspace(), "GlobalWind", wind(20.0))
            .unwrap();
        let blown = streaks(&world);
        assert!(blown.len() > MOST_SPINDRIFT / 2, "{} streaks", blown.len());
        let depth = DEFAULT_SNOW_THICKNESS;
        assert!(
            blown.iter().all(|streak| {
                let over = streak.position.y - 2.0 - depth;
                (0.0..=SPINDRIFT_HEIGHT + 0.1).contains(&over)
            }),
            "they run just over the snow"
        );

        // Paul's Overgrown Street feedback (2026-12-07): falling on warm
        // ground that doesn't hold it (a Climate's open share), none lies
        // and none blows: it ran over green grass.
        set(&mut world, weather, "OpenSnowShare", Value::Number(0.0));
        assert!(streaks(&world).is_empty(), "none on bare ground");
        set(&mut world, weather, "OpenSnowShare", Value::Number(1.0));

        // No snow lying, none to blow.
        set(&mut world, weather, "SnowCover", Value::Number(0.0));
        assert!(streaks(&world).is_empty());
    }

    /// A WeatherVolume in the Workspace, `size` units around `at`.
    fn weather_volume(world: &mut World, at: [f32; 3], size: [f32; 3]) -> InstanceId {
        let volume = world.create(ClassName::WeatherVolume).unwrap();
        world.set_parent(volume, Some(world.workspace())).unwrap();
        let vector = |[x, y, z]: [f32; 3]| Value::Vector3(Vector3::new(x, y, z));
        set(world, volume, "Position", vector(at));
        set(world, volume, "Size", vector(size));
        volume
    }

    #[test]
    fn weather_volumes_are_read_with_their_values_in_the_order_they_apply() {
        let mut world = World::new();
        assert!(weather_volumes(&world).is_empty());

        // As made, a shelter: dry, bare, and no drops.
        let shelter = weather_volume(&mut world, [10.0, 6.0, -4.0], [20.0, 12.0, 8.0]);
        let [found] = weather_volumes(&world)[..] else {
            panic!("one volume");
        };
        assert!(!found.precipitation);
        let made = found.weather_box;
        assert_eq!((made.wetness, made.snow, made.blend), (0.0, 0.0, 1.0));
        assert_eq!(made.half_size, Vec3::new(10.0, 6.0, 4.0));
        // Its middle is the box's origin, and a corner is half its size out.
        let middle = made.to_box.transform_point3(Vec3::new(10.0, 6.0, -4.0));
        assert!(middle.length() < 1e-4, "{middle}");
        let corner = made.to_box.transform_point3(Vec3::new(20.0, 12.0, 0.0));
        assert!((corner - made.half_size).length() < 1e-4, "{corner}");
        assert!(found.contains(Vec3::new(19.0, 11.0, -1.0)));
        assert!(!found.contains(Vec3::new(21.0, 6.0, -4.0)));

        // Its own values, each share held to 0 to 2.
        set(&mut world, shelter, "Precipitation", Value::Bool(true));
        set(&mut world, shelter, "Snow", Value::Number(1.5));
        set(&mut world, shelter, "Wetness", Value::Number(7.0));
        set(&mut world, shelter, "BlendDistance", Value::Number(3.0));
        let found = weather_volumes(&world)[0];
        assert!(found.precipitation);
        let read = found.weather_box;
        assert_eq!((read.wetness, read.snow, read.blend), (2.0, 1.5, 3.0));
        set(&mut world, shelter, "Snow", Value::Number(-1.0));
        set(&mut world, shelter, "Wetness", Value::Number(f64::NAN));
        set(&mut world, shelter, "BlendDistance", Value::Number(-2.0));
        let read = weather_volumes(&world)[0].weather_box;
        assert_eq!((read.wetness, read.snow, read.blend), (0.0, 0.0, 0.0));

        // Turned a quarter round, its long side lies along z.
        set(
            &mut world,
            shelter,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        );
        let turned = weather_volumes(&world)[0];
        assert!(turned.contains(Vec3::new(10.0, 6.0, 5.0)));
        assert!(!turned.contains(Vec3::new(19.0, 6.0, -4.0)));
        // Core measures points (for scripts too) as the shaders' box does,
        // however it's turned.
        set(
            &mut world,
            shelter,
            "Orientation",
            Value::Vector3(Vector3::new(20.0, -35.0, 70.0)),
        );
        let turned = weather_volumes(&world)[0];
        for point in [
            Vec3::new(10.0, 6.0, 5.0),
            Vec3::new(-3.0, 1.0, 8.0),
            Vec3::new(14.0, 9.5, -2.0),
        ] {
            let mat4 = turned.weather_box.to_box.transform_point3(point);
            let core = turned.shape.local(Vector3::new(point.x, point.y, point.z));
            assert!(
                (mat4 - Vec3::new(core.x, core.y, core.z)).length() < 1e-3,
                "{mat4} vs {core:?}"
            );
        }
        assert_eq!(
            DEFAULT_SNOW_THICKNESS,
            axcenity_core::weather::DEFAULT_SNOW_THICKNESS
        );

        // Sorted by Priority, Explorer order between equal ones; the
        // disabled one is left out, and so is one outside the Workspace.
        let snow = |world: &mut World, share: f64, priority: f64| {
            let volume = weather_volume(world, [0.0; 3], [4.0; 3]);
            set(world, volume, "Snow", Value::Number(share));
            set(world, volume, "Priority", Value::Number(priority));
            volume
        };
        set(&mut world, shelter, "Snow", Value::Number(0.1));
        set(&mut world, shelter, "Priority", Value::Number(1.0));
        snow(&mut world, 0.2, 5.0);
        snow(&mut world, 0.3, 0.0);
        let off = snow(&mut world, 0.4, 9.0);
        snow(&mut world, 0.5, 1.0);
        snow(&mut world, 0.6, -2.0);
        let stored = snow(&mut world, 0.7, 3.0);
        set(&mut world, off, "Enabled", Value::Bool(false));
        world
            .set_parent(stored, Some(world.replicated_storage()))
            .unwrap();
        let order: Vec<f32> = weather_volumes(&world)
            .iter()
            .map(|volume| volume.weather_box.snow)
            .collect();
        assert_eq!(order, [0.6, 0.3, 0.1, 0.5, 0.2]);

        // The draw list carries the same boxes in the same order.
        let list = crate::build_draw_list(
            &world,
            &axcenity_assets::Assets::default(),
            view(Vec3::new(0.0, 5.0, 0.0)),
        );
        let drawn: Vec<f32> = list.weather_boxes.iter().map(|b| b.snow).collect();
        assert_eq!(drawn, order);
    }

    #[test]
    fn a_weather_volume_says_where_rain_falls_whatever_the_roof_says() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        let rain_in = |world: &World, surfaces: &mut Surfaces, random: &mut Random| {
            let mut state = WeatherState::default();
            state.note_camera(view(camera));
            // 8 updates sample every cell of the sky-visibility grid.
            for _ in 0..8 {
                state.update(world, 0.016, random, surfaces);
            }
            state
        };
        // West of x = 0 a volume that keeps the rain out, 20 units high
        // from the ground. The rain thins out across its faces, over its
        // BlendDistance (1 unit), half outside them and half inside.
        let dry = weather_volume(&mut world, [-20.0, 10.0, 0.0], [40.0, 20.0, 80.0]);
        let in_the_dry = |p: Vec3| p.x < -0.5 && (0.5..19.5).contains(&p.y);

        // Under open sky: no drop in the volume, and rain all round it.
        let state = rain_in(&world, &mut no_surfaces, &mut random);
        let drops = state.sprites(view(camera));
        assert!(!drops.is_empty());
        assert!(
            drops.iter().all(|drop| !in_the_dry(drop.position)),
            "no rain falls in a volume whose Precipitation is off"
        );
        assert!(drops.iter().any(|drop| drop.position.x > 0.0));
        assert!(state.is_drop_occluded(Vec3::new(-5.0, 3.0, 0.0)));
        assert!(!state.is_drop_occluded(Vec3::new(5.0, 3.0, 0.0)));

        // Disabled, it changes nothing.
        set(&mut world, dry, "Enabled", Value::Bool(false));
        let state = rain_in(&world, &mut no_surfaces, &mut random);
        assert!(!state.is_drop_occluded(Vec3::new(-5.0, 3.0, 0.0)));
        assert!(
            state
                .sprites(view(camera))
                .iter()
                .any(|drop| in_the_dry(drop.position))
        );

        // A roof at y = 12 over everything keeps the rain out from under
        // it, but for a volume there whose Precipitation is on: an
        // open-sided shed the wind blows into, east of x = 4.
        let mut roof = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 12.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        let shed = weather_volume(&mut world, [14.0, 5.0, 0.0], [20.0, 10.0, 80.0]);
        set(&mut world, shed, "Precipitation", Value::Bool(true));
        // (Its faces, blended over a unit, half outside them, count.)
        let in_the_shed = |p: Vec3| p.x > 3.5 && p.x < 24.5 && (-0.5..10.5).contains(&p.y);
        let state = rain_in(&world, &mut roof, &mut random);
        assert!(state.is_drop_occluded(Vec3::new(0.0, 3.0, 0.0)));
        assert!(!state.is_drop_occluded(Vec3::new(10.0, 3.0, 0.0)));
        let drops = state.sprites(view(camera));
        assert!(
            drops.iter().any(|drop| in_the_shed(drop.position)),
            "rain falls in the shed, under the roof"
        );
        assert!(
            drops
                .iter()
                .all(|drop| drop.position.y >= 12.0 || in_the_shed(drop.position)),
            "and nowhere else under it"
        );

        // Where the two overlap the higher Priority decides, and equal
        // ones in Explorer order: the later.
        set(&mut world, dry, "Enabled", Value::Bool(true));
        set(
            &mut world,
            dry,
            "Position",
            Value::Vector3(Vector3::new(14.0, 10.0, 0.0)),
        );
        let state = rain_in(&world, &mut roof, &mut random);
        assert!(
            !state.is_drop_occluded(Vec3::new(10.0, 3.0, 0.0)),
            "the shed is the later of two equal ones"
        );
        set(&mut world, dry, "Priority", Value::Number(1.0));
        let state = rain_in(&world, &mut roof, &mut random);
        assert!(state.is_drop_occluded(Vec3::new(10.0, 3.0, 0.0)));
    }

    #[test]
    fn raindrops_dont_splash_in_a_weather_volume_that_keeps_them_out() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let mut random = Random::default();
        let camera = Vec3::new(0.0, 5.0, 0.0);
        // Ground at y = 0 everywhere.
        let mut ground = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|(from, _)| {
                    Some(SurfaceHit {
                        position: Vector3::new(from.x, 0.0, from.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    })
                })
                .collect()
        };
        let mut splashes = |world: &World| {
            let mut state = WeatherState::default();
            state.note_camera(view(camera));
            for _ in 0..20 {
                state.update(world, 0.016, &mut random, &mut ground);
            }
            state.splashes.len()
        };
        assert!(splashes(&world) > 0, "rain splashes on open ground");
        // A dry volume over all the ground the camera sees.
        let dry = weather_volume(&mut world, [0.0, 0.0, 0.0], [200.0, 10.0, 200.0]);
        assert_eq!(splashes(&world), 0, "none land in the volume");
        set(&mut world, dry, "Precipitation", Value::Bool(true));
        assert!(splashes(&world) > 0, "they land where its rain falls");
    }

    /// Solid boxes (low and high corners) as the weather's `Surfaces`: the
    /// first face each path meets, passing out of a box it starts in, as
    /// physics' `surface_hits` does.
    pub(super) fn box_hits(
        solids: &[(Vec3, Vec3)],
        paths: &[(Vector3, Vector3)],
    ) -> Vec<Option<SurfaceHit>> {
        paths
            .iter()
            .map(|&(from, to)| {
                let (from, to) = (
                    Vec3::new(from.x, from.y, from.z),
                    Vec3::new(to.x, to.y, to.z),
                );
                let way = to - from;
                let mut best: Option<f32> = None;
                for &(low, high) in solids {
                    let inside = from.cmpgt(low).all() && from.cmplt(high).all();
                    if inside {
                        continue;
                    }
                    let (mut enter, mut leave) = (0.0f32, 1.0f32);
                    for axis in 0..3 {
                        if way[axis].abs() < 1e-9 {
                            if from[axis] < low[axis] || from[axis] > high[axis] {
                                enter = 2.0;
                            }
                            continue;
                        }
                        let a = (low[axis] - from[axis]) / way[axis];
                        let b = (high[axis] - from[axis]) / way[axis];
                        enter = enter.max(a.min(b));
                        leave = leave.min(a.max(b));
                    }
                    if enter <= leave && enter <= 1.0 && best.is_none_or(|best| enter < best) {
                        best = Some(enter);
                    }
                }
                best.map(|t| {
                    let at = from + way * t;
                    SurfaceHit {
                        position: Vector3::new(at.x, at.y, at.z),
                        normal: Vector3::new(0.0, 1.0, 0.0),
                        plant: None,
                        crown: false,
                        part: None,
                    }
                })
            })
            .collect()
    }

    /// Paul's Overgrown Street audit (2026-12-06): a porch's snow stopped
    /// dead along its roof's edge, in steps, and the ground at a wall's
    /// foot was bare. Snow slants in under a roof, thinning in from its
    /// edge; a wall's cells are solid (the shaders leave them out of the
    /// blend, so the ground beside it keeps its snow); and none drifts into
    /// a closed room.
    /// The sky's light under a roof (Paul's ablation audit and headset
    /// check, 2026-12-24): under a low slab open on every side most of the
    /// sky still reaches the floor, about as much as an even sky gives (the
    /// slab covers 54% of it from the middle of its floor), more toward
    /// its edges; inside a closed room none does, by its walls either.
    #[test]
    fn the_skys_light_reaches_under_an_open_slab_and_not_into_a_closed_room() {
        let world = World::new();
        let solids = [
            (
                Vec3::new(-200.0, -1.0, -200.0),
                Vec3::new(200.0, 0.0, 200.0),
            ),
            // The character sample's LowCeiling: 6 by 8, 3.5 units up.
            (Vec3::new(27.0, 3.5, -14.0), Vec3::new(33.0, 6.5, -6.0)),
            // A closed room: four walls and a roof.
            (Vec3::new(49.0, 0.0, 9.0), Vec3::new(50.0, 6.0, 21.0)),
            (Vec3::new(60.0, 0.0, 9.0), Vec3::new(61.0, 6.0, 21.0)),
            (Vec3::new(49.0, 0.0, 9.0), Vec3::new(61.0, 6.0, 10.0)),
            (Vec3::new(49.0, 0.0, 20.0), Vec3::new(61.0, 6.0, 21.0)),
            (Vec3::new(49.0, 6.0, 9.0), Vec3::new(61.0, 6.5, 21.0)),
        ];
        let mut surfaces =
            |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(40.0, 2.0, 0.0)));
        for _ in 0..400 {
            state.update(&world, 0.016, &mut random, &mut surfaces);
        }
        let field = state.field().expect("weather field populated");
        let sky = |x: f32, z: f32| {
            let gx = (x - field.origin[0]).floor() as usize;
            let gz = (z - field.origin[1]).floor() as usize;
            (((field.cells[gz * field.size as usize + gx][2] / SKY_STEP).floor()
                % f32::from(roof_drift::SKY_CODES))
                / roof_drift::SKY_LEVELS)
                .powi(2)
        };
        let middle = sky(30.5, -10.5);
        let edge = sky(27.5, -10.5);
        eprintln!("under the slab: {middle} in the middle, {edge} at its edge");
        assert!((0.33..0.6).contains(&middle), "{middle}");
        assert!(edge > middle, "{edge} against {middle}");
        for (x, z) in [
            (50.5, 15.5),
            (59.5, 15.5),
            (55.5, 10.5),
            (55.5, 19.5),
            (52.5, 12.5),
        ] {
            assert_eq!(sky(x, z), 0.0, "in the closed room at ({x}, {z})");
        }
    }

    /// A sealed concrete tunnel, as the trains thread's test scene: 228
    /// long down X, 28 wide, its floor 1.7 thick, its roof 17 over it, its
    /// walls and ends 1.7 thick, on open ground. With `open_west` its west
    /// end is left out. Solids for [`box_hits`].
    fn tunnel(open_west: bool) -> Vec<(Vec3, Vec3)> {
        let mut solids = vec![
            (
                Vec3::new(-400.0, -2.0, -400.0),
                Vec3::new(400.0, 0.0, 400.0),
            ),
            // Floor and roof.
            (Vec3::new(-114.3, 0.0, -14.3), Vec3::new(114.3, 1.7, 14.3)),
            (
                Vec3::new(-114.3, 18.86, -14.3),
                Vec3::new(114.3, 20.57, 14.3),
            ),
            // Side walls.
            (
                Vec3::new(-114.3, 1.7, -14.3),
                Vec3::new(114.3, 18.86, -12.6),
            ),
            (Vec3::new(-114.3, 1.7, 12.6), Vec3::new(114.3, 18.86, 14.3)),
            // The east end.
            (Vec3::new(112.6, 1.7, -12.6), Vec3::new(114.3, 18.86, 12.6)),
        ];
        if !open_west {
            solids.push((
                Vec3::new(-114.3, 1.7, -12.6),
                Vec3::new(-112.6, 18.86, 12.6),
            ));
        }
        solids
    }

    /// The field round `eye` once filled, over `solids`.
    fn filled_over(solids: &[(Vec3, Vec3)], eye: Vec3) -> std::sync::Arc<WeatherField> {
        let world = World::new();
        let mut surfaces =
            |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(solids, paths);
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(eye));
        for _ in 0..1200 {
            state.update(&world, 0.016, &mut random, &mut surfaces);
        }
        state.field().expect("weather field populated")
    }

    /// A sealed tunnel lets no sky in anywhere: not on its floor, nor
    /// toward any side. Until 2026-12-28 a ray toward the sky that ended in
    /// the air under the roof, 64 units on, counted as having reached it:
    /// along a tunnel taller and longer than that, the walls took about 2%
    /// of the noon sky from each side and the floor up to 2%, which auto
    /// exposure lifted into a blue-black where no lamp reached (the trains
    /// thread's Closed Tunnel).
    #[test]
    fn a_sealed_tunnel_lets_no_sky_in() {
        let field = filled_over(&tunnel(false), Vec3::new(-97.0, 5.0, 0.0));
        let mut leaks = Vec::new();
        for z in (-12..12).step_by(3) {
            for x in (-112..-66).step_by(3) {
                let (up, sides) = sky_and_sides(&field, x as f32 + 0.5, z as f32 + 0.5);
                if up > 0.0 || sides.iter().any(|&side| side > 0.0) {
                    leaks.push(((x, z), up, sides));
                }
            }
        }
        assert!(
            leaks.is_empty(),
            "{} cells take the sky: {:?}",
            leaks.len(),
            &leaks[..leaks.len().min(6)]
        );
    }

    /// The same tunnel open at its west end: the sky comes in there and
    /// fades on in, the floor's and the westward side's share never rising
    /// the further in, and some of it still reaching 40 units in. Measured
    /// 2026-12-28 every 3 units from the mouth: the floor 0.36, 0.28, 0.28,
    /// 0.22, 0.07, 0.04 ... 0.018 (0.36 ... 0.04 before the rays went on
    /// over the roof), the west side 1.0 for 12 units, then 0.33, then 0.18
    /// (the same before; its 7 levels step).
    #[test]
    fn a_tunnel_open_at_one_end_takes_the_sky_in_from_it_evenly() {
        let field = filled_over(&tunnel(true), Vec3::new(-97.0, 5.0, 0.0));
        let along: Vec<(f32, f32)> = (-112..=-70)
            .step_by(3)
            .map(|x| {
                let (up, sides) = sky_and_sides(&field, x as f32 + 0.5, 0.5);
                (up, sides[1])
            })
            .collect();
        eprintln!("floor and westward side going in: {along:?}");
        let (mouth, inside) = (along[0], along[along.len() - 1]);
        assert!(mouth.0 > 0.3 && mouth.1 > 0.9, "at the mouth: {mouth:?}");
        assert!(inside.0 > 0.0 && inside.1 > 0.1, "40 units in: {inside:?}");
        for pair in along.windows(2) {
            let ((up, side), (next_up, next_side)) = (pair[0], pair[1]);
            assert!(
                next_up <= up && next_side <= side,
                "brighter going in: {pair:?}"
            );
        }
    }

    /// A station's box under the ground (a vault 120 long, 20 wide, 10
    /// high, its roof 4 under the surface): no sky in it.
    #[test]
    fn a_station_under_the_ground_takes_no_sky() {
        let solids = [
            // The ground over it and the rock under it.
            (
                Vec3::new(-400.0, -4.0, -400.0),
                Vec3::new(400.0, 0.0, 400.0),
            ),
            (
                Vec3::new(-400.0, -30.0, -400.0),
                Vec3::new(400.0, -14.0, 400.0),
            ),
            // The rock round it.
            (
                Vec3::new(-400.0, -14.0, -400.0),
                Vec3::new(-60.0, -4.0, 400.0),
            ),
            (
                Vec3::new(60.0, -14.0, -400.0),
                Vec3::new(400.0, -4.0, 400.0),
            ),
            (
                Vec3::new(-60.0, -14.0, -400.0),
                Vec3::new(60.0, -4.0, -10.0),
            ),
            (Vec3::new(-60.0, -14.0, 10.0), Vec3::new(60.0, -4.0, 400.0)),
        ];
        let field = filled_over(&solids, Vec3::new(-40.0, -10.0, 0.0));
        for x in (-59..-10).step_by(4) {
            for z in (-9..9).step_by(3) {
                let (up, sides) = sky_and_sides(&field, x as f32 + 0.5, z as f32 + 0.5);
                assert!(
                    up == 0.0 && sides.iter().all(|&side| side == 0.0),
                    "the station at ({x}, {z}): floor {up}, sides {sides:?}"
                );
            }
        }
    }

    /// A closed room whose walls and roof are thinner than a cell (0.15,
    /// off the cells' lines, as a floor plan's): none of the sky in it.
    #[test]
    fn a_room_walled_thinner_than_a_cell_takes_no_sky() {
        let solids = [
            (
                Vec3::new(-200.0, -1.0, -200.0),
                Vec3::new(200.0, 0.0, 200.0),
            ),
            (Vec3::new(49.3, 0.0, 9.3), Vec3::new(49.45, 4.0, 20.7)),
            (Vec3::new(60.55, 0.0, 9.3), Vec3::new(60.7, 4.0, 20.7)),
            (Vec3::new(49.3, 0.0, 9.3), Vec3::new(60.7, 4.0, 9.45)),
            (Vec3::new(49.3, 0.0, 20.55), Vec3::new(60.7, 4.0, 20.7)),
            (Vec3::new(49.3, 4.0, 9.3), Vec3::new(60.7, 4.15, 20.7)),
        ];
        let field = filled_over(&solids, Vec3::new(55.0, 2.0, 15.0));
        for x in 50..60 {
            for z in 10..20 {
                let (up, sides) = sky_and_sides(&field, x as f32 + 0.5, z as f32 + 0.5);
                assert!(
                    up == 0.0 && sides.iter().all(|&side| side == 0.0),
                    "in the room at ({x}, {z}): floor {up}, sides {sides:?}"
                );
            }
        }
    }

    /// A cell's packed sky code: the floor's share, and each side's
    /// ([`roof_drift::SIDES`] order).
    fn sky_and_sides(field: &WeatherField, x: f32, z: f32) -> (f32, [f32; 4]) {
        let gx = (x - field.origin[0]).floor() as usize;
        let gz = (z - field.origin[1]).floor() as usize;
        let code = (field.cells[gz * field.size as usize + gx][2] / SKY_STEP).floor() as u32;
        let up = ((code % 16) as f32 / roof_drift::SKY_LEVELS).powi(2);
        let sides = code / 16;
        (
            up,
            [0, 1, 2, 3].map(|side| roof_drift::side_share(((sides >> (3 * side)) & 7) as u8)),
        )
    }

    /// A house whose roof is built in layers (a covering on its deck, as
    /// floor plan roofs are) is looked under all the same: under its eaves
    /// the ground takes part of the sky, and the side facing out most of
    /// what's in front of it, and inside it's closed. Until 2026-12-25 the
    /// look down stopped on the deck, every roof cell read as solid, and
    /// the walls under the eaves and the rooms took none of the sky (Paul's
    /// new house, black in Play).
    #[test]
    fn a_layered_roof_is_looked_under_and_its_eaves_let_the_sky_in() {
        let world = World::new();
        let solids = [
            (
                Vec3::new(-200.0, -1.0, -200.0),
                Vec3::new(200.0, 0.0, 200.0),
            ),
            // Walls 1 thick on whole lines round x 40 to 50, z 10 to 18.
            (Vec3::new(39.5, 0.0, 9.5), Vec3::new(50.5, 8.0, 10.5)),
            (Vec3::new(39.5, 0.0, 17.5), Vec3::new(50.5, 8.0, 18.5)),
            (Vec3::new(39.5, 0.0, 9.5), Vec3::new(40.5, 8.0, 18.5)),
            (Vec3::new(49.5, 0.0, 9.5), Vec3::new(50.5, 8.0, 18.5)),
            // The deck, out 1.5 past the walls, and its covering on it.
            (Vec3::new(38.0, 8.0, 8.0), Vec3::new(52.0, 8.2, 20.0)),
            (Vec3::new(38.0, 8.2, 8.0), Vec3::new(52.0, 8.35, 20.0)),
        ];
        let mut surfaces =
            |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(45.0, 2.0, 14.0)));
        for _ in 0..1200 {
            state.update(&world, 0.016, &mut random, &mut surfaces);
        }
        let field = state.field().expect("weather field populated");
        // Under the eave north of the front wall (z 8 to 9.5), and inside.
        let (eave, sides) = sky_and_sides(&field, 45.5, 8.5);
        let (inside, _) = sky_and_sides(&field, 45.5, 14.5);
        eprintln!("under the eave: floor {eave}, sides {sides:?}; inside {inside}");
        assert!(eave > 0.2, "under the eave: {eave}");
        // North (-z) is out, away from the wall: most of that side's sky.
        assert!(
            sides[3] > 0.6,
            "facing out from under the eave: {:?}",
            sides
        );
        assert!(sides[3] > eave, "{sides:?} against {eave}");
        assert_eq!(inside, 0.0, "inside the closed house");
    }

    /// A part that isn't anchored, or a character, is no roof to the
    /// weather's grids, in clear weather too (2026-12-25: a character took
    /// the sky's light off the ground under it, a dark patch that trailed
    /// after it, a ragged second shadow at its feet).
    #[test]
    fn a_loose_part_or_a_character_is_no_roof() {
        let mut world = World::new();
        let workspace = world.workspace();
        let loose = world.create(ClassName::Part).unwrap();
        world.set_parent(loose, Some(workspace)).unwrap();
        world
            .set_property(loose, "Anchored", Value::Bool(false))
            .unwrap();
        let character = world.create(ClassName::Model).unwrap();
        world.set_parent(character, Some(workspace)).unwrap();
        let humanoid = world.create(ClassName::Humanoid).unwrap();
        world.set_parent(humanoid, Some(character)).unwrap();
        let body = world.create(ClassName::Part).unwrap();
        world.set_parent(body, Some(character)).unwrap();
        world
            .set_property(body, "Anchored", Value::Bool(true))
            .unwrap();
        let fixed = world.create(ClassName::Part).unwrap();
        world.set_parent(fixed, Some(workspace)).unwrap();
        world
            .set_property(fixed, "Anchored", Value::Bool(true))
            .unwrap();
        let ground = (
            Vec3::new(-200.0, -1.0, -200.0),
            Vec3::new(200.0, 0.0, 200.0),
        );
        // A loose block, a character and an anchored block, each 1.8 tall.
        let things = [
            (loose, Vec3::new(10.0, 0.0, 10.0)),
            (body, Vec3::new(14.0, 0.0, 10.0)),
            (fixed, Vec3::new(18.0, 0.0, 10.0)),
        ];
        let mut surfaces = |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
            paths
                .iter()
                .map(|path| {
                    let mut best: Option<SurfaceHit> = None;
                    let mut far = |hit: Option<SurfaceHit>| {
                        if let Some(hit) = hit {
                            let d = |h: &SurfaceHit| {
                                (h.position.y - path.0.y).abs()
                                    + (h.position.x - path.0.x).abs()
                                    + (h.position.z - path.0.z).abs()
                            };
                            if best.as_ref().is_none_or(|b| d(&hit) < d(b)) {
                                best = Some(hit);
                            }
                        }
                    };
                    far(box_hits(&[ground], std::slice::from_ref(path))[0]);
                    for &(id, at) in &things {
                        let solid = (at, at + Vec3::new(1.0, 1.8, 1.0));
                        far(
                            box_hits(&[solid], std::slice::from_ref(path))[0].map(|hit| {
                                SurfaceHit {
                                    part: Some(id),
                                    ..hit
                                }
                            }),
                        );
                    }
                    best
                })
                .collect()
        };
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(14.0, 2.0, 10.0)));
        for _ in 0..200 {
            state.update(&world, 0.016, &mut random, &mut surfaces);
        }
        let field = state.field().expect("weather field populated");
        let roof = |x: f32, z: f32| {
            let gx = (x - field.origin[0]).floor() as usize;
            let gz = (z - field.origin[1]).floor() as usize;
            field.cells[gz * field.size as usize + gx][0]
        };
        assert!(
            roof(10.5, 10.5).abs() < 0.01,
            "over the loose block: {}",
            roof(10.5, 10.5)
        );
        assert!(
            roof(14.5, 10.5).abs() < 0.01,
            "over the character: {}",
            roof(14.5, 10.5)
        );
        assert!(
            (roof(18.5, 10.5) - 1.8).abs() < 0.01,
            "over the anchored block"
        );
    }

    /// An edit is followed at once: a roof removed from the Workspace, or
    /// a part moved, is cast again within a couple of updates rather than
    /// when the rolling refresh comes round (Paul, 2026-12-25: a deleted
    /// house's shadow stayed on the ground for several seconds).
    #[test]
    fn a_deleted_or_moved_roof_is_followed_at_once() {
        let mut world = World::new();
        let workspace = world.workspace();
        let roof = world.create(ClassName::Part).unwrap();
        world.set_parent(roof, Some(workspace)).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("Position", Value::Vector3(Vector3::new(20.0, 4.0, 10.0))),
            ("Size", Value::Vector3(Vector3::new(6.0, 0.5, 6.0))),
        ] {
            world.set_property(roof, name, value).unwrap();
        }
        let ground = (
            Vec3::new(-200.0, -1.0, -200.0),
            Vec3::new(200.0, 0.0, 200.0),
        );
        let surfaces_of = |world: &World| {
            let slab = world.get(roof).and_then(|part| {
                world
                    .is_descendant_of(roof, world.workspace())
                    .then_some(())?;
                let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) =
                    (part.property("Position"), part.property("Size"))
                else {
                    return None;
                };
                let (at, half) = (
                    Vec3::new(at.x, at.y, at.z),
                    Vec3::new(size.x, size.y, size.z) * 0.5,
                );
                Some((at - half, at + half))
            });
            move |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| {
                let mut solids = vec![ground];
                solids.extend(slab);
                box_hits(&solids, paths)
                    .into_iter()
                    .map(|hit| {
                        hit.map(|hit| SurfaceHit {
                            part: (hit.position.y > 1.0).then_some(roof),
                            ..hit
                        })
                    })
                    .collect::<Vec<_>>()
            }
        };
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(20.0, 2.0, 10.0)));
        for _ in 0..300 {
            state.update(&world, 0.016, &mut random, &mut surfaces_of(&world));
        }
        let top = |state: &WeatherState, x: f32, z: f32| {
            let field = state.field().expect("weather field populated");
            let gx = (x - field.origin[0]).floor() as usize;
            let gz = (z - field.origin[1]).floor() as usize;
            field.cells[gz * field.size as usize + gx][0]
        };
        assert!((top(&state, 20.5, 10.5) - 4.25).abs() < 0.01);
        // Moved 10 east: the old place is open within a couple of updates
        // (it waited up to 128 before), and the new one roofed.
        world
            .set_property(
                roof,
                "Position",
                Value::Vector3(Vector3::new(30.0, 4.0, 10.0)),
            )
            .unwrap();
        for _ in 0..ROOFS_ONLY_EVERY + 1 {
            state.update(&world, 0.016, &mut random, &mut surfaces_of(&world));
        }
        assert!(
            top(&state, 20.5, 10.5).abs() < 0.01,
            "where it stood: {}",
            top(&state, 20.5, 10.5)
        );
        assert!(
            (top(&state, 30.5, 10.5) - 4.25).abs() < 0.01,
            "where it went"
        );
        // Deleted.
        world.destroy(roof).unwrap();
        for _ in 0..ROOFS_ONLY_EVERY + 1 {
            state.update(&world, 0.016, &mut random, &mut surfaces_of(&world));
        }
        assert!(
            top(&state, 30.5, 10.5).abs() < 0.01,
            "where it was: {}",
            top(&state, 30.5, 10.5)
        );
    }

    /// A room with an opening in one wall takes some of the sky's light
    /// all round it, carried in through the opening (`fill_in`), and the
    /// same room closed takes none.
    #[test]
    fn daylight_through_an_opening_is_carried_round_the_room() {
        let world = World::new();
        let solids = [
            (
                Vec3::new(-200.0, -1.0, -200.0),
                Vec3::new(200.0, 0.0, 200.0),
            ),
            // A room 10 by 10 inside, 6 tall, with a hole 3 wide from 1 to
            // 4 up in its west wall.
            (Vec3::new(49.0, 0.0, 9.0), Vec3::new(50.0, 1.0, 21.0)),
            (Vec3::new(49.0, 4.0, 9.0), Vec3::new(50.0, 6.0, 21.0)),
            (Vec3::new(49.0, 1.0, 9.0), Vec3::new(50.0, 4.0, 13.5)),
            (Vec3::new(49.0, 1.0, 16.5), Vec3::new(50.0, 4.0, 21.0)),
            (Vec3::new(60.0, 0.0, 9.0), Vec3::new(61.0, 6.0, 21.0)),
            (Vec3::new(49.0, 0.0, 9.0), Vec3::new(61.0, 6.0, 10.0)),
            (Vec3::new(49.0, 0.0, 20.0), Vec3::new(61.0, 6.0, 21.0)),
            (Vec3::new(49.0, 6.0, 9.0), Vec3::new(61.0, 6.5, 21.0)),
        ];
        let mut surfaces =
            |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(55.0, 2.0, 15.0)));
        for _ in 0..400 {
            state.update(&world, 0.016, &mut random, &mut surfaces);
        }
        let field = state.field().expect("weather field populated");
        let sky = |x: f32, z: f32| {
            let gx = (x - field.origin[0]).floor() as usize;
            let gz = (z - field.origin[1]).floor() as usize;
            (((field.cells[gz * field.size as usize + gx][2] / SKY_STEP).floor()
                % f32::from(roof_drift::SKY_CODES))
                / roof_drift::SKY_LEVELS)
                .powi(2)
        };
        let near = sky(51.5, 15.5);
        let far = sky(58.5, 15.5);
        let corner = sky(58.5, 10.5);
        eprintln!(
            "in the room: {near} by the opening, {far} across from it, {corner} in a far corner"
        );
        // About a real room's daylight factor by a window, 5 to 10% (0.071
        // measured, 2026-12-25, with the hole's own cell its sill's room).
        assert!(near > 0.05, "by the opening: {near}");
        // Some of it, on the floor straight across: the hole is 3 by 3, 8.5
        // units off, which gives the floor about 0.9% of the sky (0.0091
        // measured 2026-12-30, kept as 0.0044, the code's first step; the
        // room bounce adds what the walls give on). 0.018 until then, when
        // one of only 8 ways round happened to run straight through the
        // hole, and the cells beside it took next to none (the pale band
        // between two windows in the architecture thread's house).
        assert!(far > 0.004, "across the room: {far}");
        assert!(near > far, "{near} against {far}");
    }

    #[test]
    fn snow_drifts_in_under_a_roofs_edge_and_not_into_a_room() {
        let (mut world, weather) = world_with_weather();
        set(&mut world, weather, "Intensity", Value::Number(1.0));
        let solids = [
            // The ground.
            (
                Vec3::new(-200.0, -1.0, -200.0),
                Vec3::new(200.0, 0.0, 200.0),
            ),
            // A carport: a roof 8 units up on no walls.
            (Vec3::new(10.0, 8.0, 10.0), Vec3::new(30.0, 8.5, 30.0)),
            // A garden wall, a unit thick and 5 high.
            (Vec3::new(40.0, 0.0, 10.0), Vec3::new(41.0, 5.0, 30.0)),
            // A closed room: four walls and a roof.
            (Vec3::new(49.0, 0.0, 9.0), Vec3::new(50.0, 6.0, 21.0)),
            (Vec3::new(60.0, 0.0, 9.0), Vec3::new(61.0, 6.0, 21.0)),
            (Vec3::new(49.0, 0.0, 9.0), Vec3::new(61.0, 6.0, 10.0)),
            (Vec3::new(49.0, 0.0, 20.0), Vec3::new(61.0, 6.0, 21.0)),
            (Vec3::new(49.0, 6.0, 9.0), Vec3::new(61.0, 6.5, 21.0)),
        ];
        let mut surfaces =
            |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
        let mut random = Random::default();
        let mut state = WeatherState::default();
        state.note_camera(view(Vec3::new(32.0, 2.0, 20.0)));
        for _ in 0..200 {
            state.update(&world, 0.016, &mut random, &mut surfaces);
        }
        let field = state.field().expect("weather field populated");
        let code = |x: f32, z: f32| {
            let gx = (x - field.origin[0]).floor() as usize;
            let gz = (z - field.origin[1]).floor() as usize;
            (field.cells[gz * field.size as usize + gx][3] / roof_drift::DRIFT_STEP).floor() as u8
        };
        let drift = |x: f32, z: f32| roof_drift::drift_of(code(x, z));

        // In from the carport's edge, the snow thins.
        let inward: Vec<f32> = (10..18).map(|x| drift(x as f32 + 0.5, 20.5)).collect();
        eprintln!("under the carport, in from its edge: {inward:?}");
        assert!(inward[0] > 0.2, "{inward:?}");
        assert!(
            inward.windows(2).all(|pair| pair[1] <= pair[0] + 1e-6),
            "{inward:?}"
        );
        assert!(inward[1] < inward[0] && inward[5] < 0.2, "{inward:?}");
        // The ground in the open isn't under anything.
        assert_eq!(code(8.5, 20.5), 0);

        // The wall's cells are solid; the ground beside it isn't.
        assert_eq!(code(40.5, 20.5), roof_drift::SOLID);
        assert_eq!(code(39.5, 20.5), 0);
        assert_eq!(code(41.5, 20.5), 0);

        // In the room, no snow, by its walls either.
        for (x, z) in [
            (50.5, 15.5),
            (59.5, 15.5),
            (55.5, 10.5),
            (55.5, 19.5),
            (52.5, 12.5),
        ] {
            assert_eq!(drift(x, z), 0.0, "({x}, {z}): code {}", code(x, z));
        }
        // Its walls are solid.
        assert_eq!(code(49.5, 15.5), roof_drift::SOLID);

        // Footprints follow: the ground at the carport's edge holds snow.
        let grid = state.sky_grid.as_ref().unwrap();
        let share = snow_share(
            &[],
            &BTreeMap::new(),
            &[],
            Some(grid),
            Vec3::new(10.5, 0.0, 20.5),
            0.0,
        );
        assert!((share - inward[0]).abs() < 1e-6, "{share}");
    }

    /// A porch under a high, shallow awning (the Desert Homestead's front
    /// door, the showcase's round 5 shoot: 2.5 units deep, 6.4 over the
    /// porch floor) facing the wind takes much less snow than the yard, its
    /// door step least; before 2026-12-20 about 0.7 by the door and 0.9 at
    /// the awning's edge, so it looked as snowed on as the open ground.
    #[test]
    fn a_porch_facing_the_wind_takes_less_snow_than_the_yard_and_least_by_the_door() {
        let solids = [
            // The ground, the house front, the porch floor and the awning.
            (
                Vec3::new(-200.0, -1.0, -200.0),
                Vec3::new(200.0, 0.0, 200.0),
            ),
            (Vec3::new(-15.0, 0.0, 0.0), Vec3::new(15.0, 10.0, 11.5)),
            (Vec3::new(-15.0, 0.0, 11.5), Vec3::new(15.0, 1.1, 14.0)),
            (Vec3::new(-3.0, 7.5, 11.5), Vec3::new(3.0, 7.9, 14.0)),
        ];
        let porch = |wind: Vec3| -> [f32; 2] {
            let (mut world, weather) = world_with_weather();
            set(&mut world, weather, "Intensity", Value::Number(1.0));
            world
                .set_property(
                    world.workspace(),
                    "GlobalWind",
                    Value::Vector3(Vector3::new(wind.x, wind.y, wind.z)),
                )
                .unwrap();
            let mut surfaces =
                |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
            let mut random = Random::default();
            let mut state = WeatherState::default();
            state.note_camera(view(Vec3::new(0.0, 2.0, 20.0)));
            for _ in 0..300 {
                state.update(&world, 0.016, &mut random, &mut surfaces);
            }
            let field = state.field().expect("weather field populated");
            let drift = |x: f32, z: f32| {
                let gx = (x - field.origin[0]).floor() as usize;
                let gz = (z - field.origin[1]).floor() as usize;
                roof_drift::drift_of(
                    (field.cells[gz * field.size as usize + gx][3] / roof_drift::DRIFT_STEP).floor()
                        as u8,
                )
            };
            // By the door, and at the awning's edge.
            [drift(0.5, 12.5), drift(0.5, 13.5)]
        };
        // A wind blowing at the house, and a storm's.
        for wind in [Vec3::new(0.0, 0.0, -9.0), Vec3::new(0.0, 0.0, -25.0)] {
            let [door, edge] = porch(wind);
            eprintln!("wind {wind:?}: by the door {door}, at the edge {edge}");
            assert!(door <= 0.55, "by the door: {door}");
            assert!(
                edge > door && edge < 0.7,
                "at the edge: {edge}, door {door}"
            );
        }
        let [door, edge] = porch(Vec3::ZERO);
        eprintln!("still air: by the door {door}, at the edge {edge}");
        assert!(door > 0.0 && door < 0.3, "{door}");
        assert!(edge > door, "{edge}");
    }

    /// The wind blows snow in under a roof (Paul's showcase review,
    /// 2026-12-14): deep under the side of a carport that faces the wind,
    /// and hardly at all under the side in its lee. In still air both sides
    /// take the same.
    #[test]
    fn the_wind_blows_snow_in_under_the_side_of_a_roof_that_faces_it() {
        let solids = [
            (
                Vec3::new(-200.0, -1.0, -200.0),
                Vec3::new(200.0, 0.0, 200.0),
            ),
            // A carport: a roof 8 units up on no walls.
            (Vec3::new(10.0, 8.0, 10.0), Vec3::new(30.0, 8.5, 30.0)),
        ];
        let drifts = |wind: Vec3| -> (Vec<f32>, Vec<f32>) {
            let (mut world, weather) = world_with_weather();
            set(&mut world, weather, "Intensity", Value::Number(1.0));
            world
                .set_property(
                    world.workspace(),
                    "GlobalWind",
                    Value::Vector3(Vector3::new(wind.x, wind.y, wind.z)),
                )
                .unwrap();
            let mut surfaces =
                |_skip: Option<InstanceId>, paths: &[(Vector3, Vector3)]| box_hits(&solids, paths);
            let mut random = Random::default();
            let mut state = WeatherState::default();
            state.note_camera(view(Vec3::new(20.0, 2.0, 20.0)));
            for _ in 0..200 {
                state.update(&world, 0.016, &mut random, &mut surfaces);
            }
            let field = state.field().expect("weather field populated");
            let drift = |x: f32, z: f32| {
                let gx = (x - field.origin[0]).floor() as usize;
                let gz = (z - field.origin[1]).floor() as usize;
                roof_drift::drift_of(
                    (field.cells[gz * field.size as usize + gx][3] / roof_drift::DRIFT_STEP).floor()
                        as u8,
                )
            };
            (
                (10..20).map(|x| drift(x as f32 + 0.5, 20.5)).collect(),
                (20..30)
                    .rev()
                    .map(|x| drift(x as f32 + 0.5, 20.5))
                    .collect(),
            )
        };
        let (west, east) = drifts(Vec3::ZERO);
        eprintln!("still air: in from the west {west:?}, in from the east {east:?}");
        for (w, e) in west.iter().zip(&east) {
            assert!((w - e).abs() < 0.08, "{west:?} against {east:?}");
        }
        // Blowing toward +X: the snow comes from the west.
        let (windward, lee) = drifts(Vec3::new(9.0, 0.0, 0.0));
        eprintln!("wind from the west: in from the west {windward:?}, in from the east {lee:?}");
        // Under the roof the wind is calmer and a fifth is kept off
        // (`roof_drift::UNDER_ROOF_CALM`, `UNDER_ROOF_KEEPS`, 2026-12-20):
        // before, 0.6 and 0.2 more.
        assert!(windward[0] > 0.45, "{windward:?}");
        assert!(
            windward[4] > west[4] + 0.1,
            "it blows in deeper: {windward:?} against {west:?}"
        );
        assert!(windward[9] > 0.0, "and reaches far in: {windward:?}");
        assert!(lee[0] < 0.15, "the lee stays nearly bare: {lee:?}");
    }

    #[test]
    fn surface_mask_parses_formats_and_paints_cleanly() {
        let mut mask = BTreeMap::new();
        assert!(paint_surface_mask(
            &mut mask,
            0.5,
            0.5,
            1.2,
            Some(SurfaceMaskKind::Interior)
        ));
        assert_eq!(mask.get(&(0, 0)), Some(&SurfaceMaskKind::Interior));
        let encoded = format_surface_mask(&mask);
        let decoded = parse_surface_mask(&encoded);
        assert_eq!(decoded, mask);

        assert!(paint_surface_mask(&mut mask, 0.5, 0.5, 2.0, None));
        assert!(mask.is_empty());
    }
}
