//! The weather the world asks for (scripting coverage SC4): Lighting's
//! first `Weather`, the Workspace's `WeatherVolume`s and the one-click
//! presets, shared by `scene` (which draws it and lets rain and snow fall),
//! `script` (`Weather:ApplyPreset`, `Weather:GetWeatherAt`) and the
//! editor's Weather inspector, so all three read it the same way.
//!
//! [`WeatherTarget`] is where the weather is heading; a host eases toward
//! it over the Weather's `TransitionTime` (`scene`'s `WeatherState`).
//! [`weather_at`] is that target at a point with the WeatherVolumes there
//! blended in as the shaders blend them (`weather_boxed` in lighting.wgsl).
//! Roofs, Interior GraphicsVolumes and painted Interior cells shelter
//! places too, but that's found on the GPU from what's drawn
//! (`scene::WeatherField`), so [`weather_at`] doesn't count them: a game
//! that needs a place's shelter known marks it with a WeatherVolume.

use crate::{ClassName, EnumItem, Instance, InstanceId, Value, Vector3, World};

/// Snow's thickness in units when the Weather doesn't say (the Weather's
/// own default). `render::DEFAULT_SNOW_THICKNESS` must match it.
pub const DEFAULT_SNOW_THICKNESS: f32 = 0.35;

/// How much of a Weather's Intensity falls as rain and as snow in sleet.
pub const SLEET_RAIN: f32 = 0.75;
pub const SLEET_SNOW: f32 = 0.45;

/// The share of the snow's thickness lying in the open and under a whole
/// canopy when the Weather doesn't say (`OpenSnowShare`,
/// `CanopySnowShare`): lighting.wgsl's `CANOPY_KEEPS.y` keeps 0.65 off.
pub const DEFAULT_SNOW_SHARES: [f32; 2] = [1.0, 0.35];

/// A plant's crown that a ray landed on (physics' `RayHit::plant`, scene's
/// `SurfaceHit::plant`): rain and snow fall partly through it, so it's no
/// whole roof to what's under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    /// Where it stands: the middle of the bottom of its box, the foot of its
    /// trunk (snow drifts against it).
    pub foot: Vector3,
    /// Whether it keeps its leaves all year (a pine's needles, or leaves the
    /// Season doesn't drop: only a tree with foliage data drops them), so
    /// it catches the snow in winter as in summer. A crown that drops them
    /// catches less as the Season leaves it bare (scene's weather field).
    pub keeps_leaves: bool,
}

/// What a world's Weather asks for, each from 0 to 1 but the thickness
/// (units, 0 to 2) and the transition (seconds). Without a Weather, or
/// with it switched off, it's dry and bare.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherTarget {
    /// How hard rain and snow fall (only one of them is above 0, but in
    /// sleet both are).
    pub rain: f32,
    pub snowfall: f32,
    /// How wet surfaces are, and how much snow covers them: at least as
    /// much as what's falling.
    pub wetness: f32,
    pub cover: f32,
    pub snow_thickness: f32,
    /// The share of `snow_thickness` lying in the open and under a whole
    /// canopy, each 0 to 1 (a Climate sets them from its snow depths).
    pub snow_shares: [f32; 2],
    pub lightning: f32,
    /// Seconds a change takes to ease in.
    pub transition: f32,
}

impl Default for WeatherTarget {
    fn default() -> Self {
        WeatherTarget {
            rain: 0.0,
            snowfall: 0.0,
            wetness: 0.0,
            cover: 0.0,
            snow_thickness: DEFAULT_SNOW_THICKNESS,
            snow_shares: DEFAULT_SNOW_SHARES,
            lightning: 0.0,
            transition: 0.0,
        }
    }
}

impl WeatherTarget {
    /// The world's: its Lighting's first Weather's.
    pub fn of(world: &World) -> Self {
        find_weather(world)
            .and_then(|id| world.get(id))
            .map_or_else(Self::default, Self::read)
    }

    /// What `weather` (a Weather Instance) asks for.
    pub fn read(weather: &Instance) -> Self {
        let share = |name| match weather.property(name) {
            Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, 1.0) as f32,
            _ => 0.0,
        };
        let enabled = weather
            .property("Enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let transition = match weather.property("TransitionTime") {
            Some(Value::Number(value)) if value.is_finite() => value.max(0.0) as f32,
            _ => 0.0,
        };
        let snow_thickness = match weather.property("SnowThickness") {
            Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, 2.0) as f32,
            _ => DEFAULT_SNOW_THICKNESS,
        };
        let share_or = |name, default: f32| match weather.property(name) {
            Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, 1.0) as f32,
            _ => default,
        };
        let snow_shares = [
            share_or("OpenSnowShare", DEFAULT_SNOW_SHARES[0]),
            share_or("CanopySnowShare", DEFAULT_SNOW_SHARES[1]),
        ];
        if !enabled {
            return WeatherTarget {
                snow_thickness,
                snow_shares,
                transition,
                ..WeatherTarget::default()
            };
        }
        let intensity = share("Intensity");
        let falling = match weather.property("Precipitation") {
            Some(Value::EnumItem(item)) => item.item.as_str(),
            _ => "None",
        };
        // Sleet is wet snow and freezing rain together: most of it falls
        // as rain and wets what it lands on, the rest as heavy flakes that
        // barely settle.
        let (rain, snowfall, settles) = match falling {
            "Rain" => (intensity, 0.0, 0.0),
            "Snow" => (0.0, intensity, intensity),
            "Sleet" => (intensity * SLEET_RAIN, intensity * SLEET_SNOW, 0.0),
            _ => (0.0, 0.0, 0.0),
        };
        WeatherTarget {
            rain,
            snowfall,
            wetness: share("Wetness").max(rain),
            cover: share("SnowCover").max(settles),
            snow_thickness,
            snow_shares,
            lightning: share("Lightning"),
            transition,
        }
    }
}

/// Seconds between the moments a flash of lightning may come: one beat
/// each (lighting.wgsl's `LIGHTNING_BEAT`; the sky and the thunder must
/// agree).
pub const LIGHTNING_BEAT: f32 = 2.6;

/// A flash of lightning, as lighting.wgsl's `lightning` draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    /// The game clock's seconds when it strikes.
    pub at: f64,
    /// How bright, 0.55 to 1.
    pub strength: f32,
    /// Where the stroke is across the sky, each -1 to 1 (the shader moves
    /// the cloud's glow 1400 units that way from overhead).
    pub way: [f32; 2],
}

/// lighting.wgsl's (clouds.wgsl's) `cloud_hash2`, in the same f32 steps,
/// so the CPU knows the flashes the GPU draws.
fn cloud_hash2(x: f32, y: f32) -> f32 {
    let fract = |v: f32| v - v.floor();
    let mut p = [fract(x * 0.1031), fract(y * 0.1031), fract(x * 0.1031)];
    let d = p[0] * (p[1] + 33.33) + p[1] * (p[2] + 33.33) + p[2] * (p[0] + 33.33);
    p = [p[0] + d, p[1] + d, p[2] + d];
    fract((p[0] + p[1]) * p[2])
}

/// The flashes of lightning at `rate` (a Weather's `Lightning`, 0 to 1)
/// that strike from `from` up to `to` on the game clock, as lighting.wgsl's
/// `lightning` draws them: each beat of [`LIGHTNING_BEAT`] seconds has one
/// with chance `rate`, somewhere in its first 85%.
pub fn lightning_flashes(rate: f32, from: f64, to: f64) -> Vec<Flash> {
    let mut flashes = Vec::new();
    if !rate.is_finite() || rate <= 0.0 || !from.is_finite() || !to.is_finite() || to <= from {
        return flashes;
    }
    let beat_of = |time: f64| (time / f64::from(LIGHTNING_BEAT)).floor();
    let first = beat_of(from);
    let last = beat_of(to).min(first + 10_000.0);
    let mut beat = first;
    while beat <= last {
        let b = beat as f32;
        if cloud_hash2(b, 71.3) < rate.min(1.0) {
            let at = f64::from((b + 0.85 * cloud_hash2(b, 13.7)) * LIGHTNING_BEAT);
            if at >= from && at < to {
                flashes.push(Flash {
                    at,
                    strength: 0.55 + 0.45 * cloud_hash2(b, 47.9),
                    way: [
                        2.0 * cloud_hash2(b, 5.3) - 1.0,
                        2.0 * cloud_hash2(b, 91.7) - 1.0,
                    ],
                });
            }
        }
        beat += 1.0;
    }
    flashes
}

/// Lighting's first Weather, if it has one.
pub fn find_weather(world: &World) -> Option<InstanceId> {
    let lighting = world.get(world.lighting())?;
    lighting.children().iter().copied().find(|&id| {
        world
            .get(id)
            .is_some_and(|child| child.class() == ClassName::Weather)
    })
}

/// One of the Weather inspector's one-click presets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherPreset {
    pub name: &'static str,
    pub enabled: bool,
    /// `Enum.Precipitation`'s item: None, Rain or Snow.
    pub precipitation: &'static str,
    pub intensity: f64,
    pub wetness: f64,
    pub snow_cover: f64,
    pub snow_thickness: f64,
    pub transition_time: f64,
    /// The Workspace's `GlobalWind`, units a second.
    pub wind: [f32; 3],
}

const SNOW: f64 = DEFAULT_SNOW_THICKNESS as f64;

/// The built-in presets, in the order the inspector shows them.
pub const WEATHER_PRESETS: [WeatherPreset; 8] = [
    WeatherPreset {
        name: "Clear",
        enabled: false,
        precipitation: "None",
        intensity: 0.0,
        wetness: 0.0,
        snow_cover: 0.0,
        snow_thickness: SNOW,
        transition_time: 6.0,
        wind: [0.0, 0.0, 0.0],
    },
    WeatherPreset {
        name: "Drizzle",
        enabled: true,
        precipitation: "Rain",
        intensity: 0.25,
        wetness: 0.35,
        snow_cover: 0.0,
        snow_thickness: SNOW,
        transition_time: 8.0,
        wind: [3.0, 0.0, 1.0],
    },
    WeatherPreset {
        name: "Rain",
        enabled: true,
        precipitation: "Rain",
        intensity: 0.6,
        wetness: 0.7,
        snow_cover: 0.0,
        snow_thickness: SNOW,
        transition_time: 8.0,
        wind: [8.0, 0.0, 3.0],
    },
    WeatherPreset {
        name: "Storm",
        enabled: true,
        precipitation: "Rain",
        intensity: 1.0,
        wetness: 1.0,
        snow_cover: 0.0,
        snow_thickness: SNOW,
        transition_time: 5.0,
        wind: [24.0, 0.0, 10.0],
    },
    WeatherPreset {
        name: "Light Snow",
        enabled: true,
        precipitation: "Snow",
        intensity: 0.3,
        wetness: 0.0,
        snow_cover: 0.45,
        snow_thickness: 0.35,
        transition_time: 10.0,
        wind: [3.0, 0.0, 1.0],
    },
    WeatherPreset {
        name: "Heavy Snow",
        enabled: true,
        precipitation: "Snow",
        intensity: 0.8,
        wetness: 0.0,
        snow_cover: 0.9,
        snow_thickness: 0.75,
        transition_time: 10.0,
        wind: [10.0, 0.0, 4.0],
    },
    WeatherPreset {
        name: "Blizzard",
        enabled: true,
        precipitation: "Snow",
        intensity: 1.0,
        wetness: 0.0,
        snow_cover: 1.0,
        snow_thickness: 1.2,
        transition_time: 6.0,
        wind: [28.0, 0.0, 12.0],
    },
    WeatherPreset {
        name: "Wet After Rain",
        enabled: true,
        precipitation: "None",
        intensity: 0.0,
        wetness: 0.8,
        snow_cover: 0.0,
        snow_thickness: SNOW,
        transition_time: 8.0,
        wind: [2.0, 0.0, 0.0],
    },
];

/// The preset called `name`, ignoring case and spaces ("lightsnow" is
/// Light Snow).
pub fn weather_preset(name: &str) -> Option<&'static WeatherPreset> {
    let squash = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = squash(name);
    WEATHER_PRESETS
        .iter()
        .find(|preset| squash(preset.name) == wanted)
}

impl WeatherPreset {
    /// Sets the Weather `weather` to this preset, easing in over its own
    /// transition or `transition` seconds, and the Workspace's
    /// `GlobalWind` to its wind.
    pub fn apply(
        &self,
        world: &mut World,
        weather: InstanceId,
        transition: Option<f64>,
    ) -> Result<(), crate::PropertyError> {
        let transition = transition.unwrap_or(self.transition_time).max(0.0);
        world.set_property(weather, "Enabled", Value::Bool(self.enabled))?;
        world.set_property(
            weather,
            "Precipitation",
            Value::EnumItem(EnumItem {
                enum_name: "Precipitation".to_owned(),
                item: self.precipitation.to_owned(),
            }),
        )?;
        for (name, value) in [
            ("Intensity", self.intensity),
            ("Wetness", self.wetness),
            ("SnowCover", self.snow_cover),
            ("SnowThickness", self.snow_thickness),
            ("OpenSnowShare", f64::from(DEFAULT_SNOW_SHARES[0])),
            ("CanopySnowShare", f64::from(DEFAULT_SNOW_SHARES[1])),
            ("TransitionTime", transition),
        ] {
            world.set_property(weather, name, Value::Number(value))?;
        }
        let [x, y, z] = self.wind;
        world.set_property(
            world.workspace(),
            "GlobalWind",
            Value::Vector3(Vector3::new(x, y, z)),
        )
    }
}

/// One enabled WeatherVolume: its box and what it sets inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherVolumeBox {
    /// Its middle, and its turn (`Orientation`, degrees, Y then X then Z).
    pub center: Vector3,
    pub orientation: Vector3,
    /// Half its `Size`, in units (whatever its Shape).
    pub half_size: Vector3,
    /// `BlendDistance`: units over which it fades across its faces, half
    /// outside them and half inside. 0 switches at the faces.
    pub blend: f32,
    /// Its shares of the world's wetness and snow, from 0 to 2.
    pub wetness: f32,
    pub snow: f32,
    /// Its `Precipitation`: false keeps rain and snow out even under open
    /// sky, true lets them fall even under a roof.
    pub precipitation: bool,
}

impl WeatherVolumeBox {
    /// `point` in the box's own space: units from its middle, along its
    /// sides.
    pub fn local(&self, point: Vector3) -> Vector3 {
        let (x, y, z) = (
            point.x - self.center.x,
            point.y - self.center.y,
            point.z - self.center.z,
        );
        let [ax, ay, az] = [self.orientation.x, self.orientation.y, self.orientation.z]
            .map(|degrees| degrees.to_radians());
        // The turn is about Y, then X, then Z (`Ry * Rx * Rz`); undo it
        // the other way round.
        let (sin, cos) = (-ay).sin_cos();
        let (x, z) = (cos * x + sin * z, -sin * x + cos * z);
        let (sin, cos) = (-ax).sin_cos();
        let (y, z) = (cos * y - sin * z, sin * y + cos * z);
        let (sin, cos) = (-az).sin_cos();
        let (x, y) = (cos * x - sin * y, sin * x + cos * y);
        Vector3::new(x, y, z)
    }

    /// How far inside the box `point` is from its nearest face, in units
    /// (negative outside).
    fn depth(&self, point: Vector3) -> f32 {
        let local = self.local(point);
        (self.half_size.x - local.x.abs())
            .min(self.half_size.y - local.y.abs())
            .min(self.half_size.z - local.z.abs())
    }

    /// Whether `point` is in the box (at its faces).
    pub fn contains(&self, point: Vector3) -> bool {
        self.depth(point) >= 0.0
    }

    /// How far inside the box `point` is: whole inside, fading to none
    /// across its faces over its `BlendDistance`, half outside them and
    /// half inside (lighting.wgsl's `weather_box_inside`).
    pub fn inside(&self, point: Vector3) -> f32 {
        let inside = self.depth(point);
        if self.blend <= 0.0 {
            return if inside > 0.0 { 1.0 } else { 0.0 };
        }
        (inside / self.blend + 0.5).clamp(0.0, 1.0)
    }
}

/// The world's enabled WeatherVolumes in the Workspace (not the ones kept
/// inside a UnionOperation), in the order they apply: lowest `Priority`
/// first, equal ones in Explorer order, so of two that overlap the later
/// one wins.
pub fn weather_volumes(world: &World) -> Vec<WeatherVolumeBox> {
    let mut found: Vec<(f64, WeatherVolumeBox)> = world
        .all_below(world.workspace(), |class| class == ClassName::WeatherVolume)
        .into_iter()
        .filter(|&id| !crate::csg::out_of_world(world, id))
        .filter_map(|id| world.get(id))
        .filter(|volume| volume.property("Enabled") != Some(&Value::Bool(false)))
        .filter_map(|volume| {
            let number = |name: &str| volume.property(name).and_then(Value::as_number);
            // A share of the world's wetness or snow, from 0 to 2 (a NaN
            // counts as none).
            let share = |name: &str| match number(name) {
                Some(n) if n > 0.0 => n.min(2.0) as f32,
                _ => 0.0,
            };
            let vector = |name: &str| volume.property(name).and_then(Value::as_vector3);
            let (center, size) = (vector("Position")?, vector("Size")?);
            let priority = number("Priority").filter(|n| !n.is_nan()).unwrap_or(0.0);
            let found = WeatherVolumeBox {
                center,
                orientation: vector("Orientation").unwrap_or(Vector3::new(0.0, 0.0, 0.0)),
                half_size: Vector3::new(size.x.abs() * 0.5, size.y.abs() * 0.5, size.z.abs() * 0.5),
                blend: number("BlendDistance").map_or(0.0, |n| n.max(0.0)) as f32,
                wetness: share("Wetness"),
                snow: share("Snow"),
                precipitation: volume.property("Precipitation") == Some(&Value::Bool(true)),
            };
            Some((priority, found))
        })
        .collect();
    // A stable sort, so equal priorities keep Explorer order.
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, volume)| volume).collect()
}

/// The weather at a point: the world's [`WeatherTarget`] with the
/// WeatherVolumes there blended in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherAt {
    /// How wet surfaces are there, from 0 to 1.
    pub wetness: f32,
    /// How much snow covers surfaces facing up there, from 0 to 1, and how
    /// thick it lies, in units.
    pub snow: f32,
    pub snow_thickness: f32,
    /// How hard rain and snow fall there, from 0 to 1: none in a
    /// WeatherVolume whose Precipitation is off.
    pub rain: f32,
    pub snowfall: f32,
    /// Whether a WeatherVolume there keeps rain and snow off.
    pub sheltered: bool,
}

/// The weather `target` asks for at `point`, with the world's
/// WeatherVolumes there (see the module docs: shelter that's found from
/// what's drawn isn't counted).
pub fn weather_at(world: &World, target: &WeatherTarget, point: Vector3) -> WeatherAt {
    weather_under(world, target, point, 0.0)
}

/// [`weather_at`] under `canopy` (0 open sky to 1 a whole canopy of
/// crowns, as the weather field's channel 1 holds it): the snow lies as
/// deep as the Weather's `OpenSnowShare` and `CanopySnowShare` say between
/// them (lighting.wgsl's `weather_open_shares`), so a Climate's deeper open
/// snow and longer-lasting shade snow read the same on the CPU. Rain and
/// wetness aren't changed: what the crowns keep off them is the GPU's.
pub fn weather_under(
    world: &World,
    target: &WeatherTarget,
    point: Vector3,
    canopy: f32,
) -> WeatherAt {
    let volumes = weather_volumes(world);
    // Shares of the world's wetness and snow, starting from open sky; each
    // volume takes their place by how far inside it the point is
    // (lighting.wgsl's `weather_boxed`).
    let (mut wet, mut snow) = (1.0f32, 1.0f32);
    for volume in &volumes {
        let weight = volume.inside(point);
        if weight > 0.0 {
            wet += (volume.wetness - wet) * weight;
            snow += (volume.snow - snow) * weight;
        }
    }
    // What falls there is the last volume the point is in's to say.
    let sheltered = volumes
        .iter()
        .rev()
        .find(|volume| volume.contains(point))
        .is_some_and(|volume| !volume.precipitation);
    let falls = if sheltered { 0.0 } else { 1.0 };
    let canopy = if canopy.is_finite() {
        canopy.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let [open_share, canopy_share] = target.snow_shares;
    snow *= open_share + (canopy_share - open_share) * canopy;
    let cover = (target.cover * snow).min(1.0);
    WeatherAt {
        wetness: (target.wetness * wet).min(1.0),
        snow: cover,
        snow_thickness: if cover > 0.0 {
            target.snow_thickness * snow.max(0.0)
        } else {
            0.0
        },
        rain: target.rain * falls,
        snowfall: target.snowfall * falls,
        sheltered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lightning_flashes_come_at_the_rate_in_their_beats() {
        assert!(lightning_flashes(0.0, 0.0, 1000.0).is_empty());
        let all = lightning_flashes(1.0, 0.0, 260.0);
        // Every beat flashes at rate 1 (the hash is below 1).
        assert!((95..=100).contains(&all.len()), "{}", all.len());
        let some = lightning_flashes(0.3, 0.0, 2600.0);
        let share = some.len() as f32 / 1000.0;
        assert!((0.2..0.4).contains(&share), "{share}");
        for flash in &some {
            let beat = (flash.at / f64::from(LIGHTNING_BEAT)).floor();
            let into = flash.at / f64::from(LIGHTNING_BEAT) - beat;
            assert!(into < 0.86, "in the first 85% of its beat: {into}");
            assert!((0.55..=1.0).contains(&flash.strength));
            assert!(flash.way.iter().all(|w| (-1.0..=1.0).contains(w)));
        }
        // Split in two, the same flashes.
        let mut halves = lightning_flashes(0.3, 0.0, 1300.0);
        halves.extend(lightning_flashes(0.3, 1300.0, 2600.0));
        assert_eq!(halves, some);
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn presets_are_found_by_name_and_set_the_weather_and_wind() {
        assert_eq!(weather_preset("light snow").unwrap().name, "Light Snow");
        assert_eq!(
            weather_preset("WetAfterRain").unwrap().name,
            "Wet After Rain"
        );
        assert!(weather_preset("Hail").is_none());
        let mut world = World::new();
        let weather = world.create(ClassName::Weather).unwrap();
        world.set_parent(weather, Some(world.lighting())).unwrap();
        assert_eq!(find_weather(&world), Some(weather));
        weather_preset("Blizzard")
            .unwrap()
            .apply(&mut world, weather, Some(2.0))
            .unwrap();
        let target = WeatherTarget::of(&world);
        assert_eq!(target.snowfall, 1.0);
        assert_eq!(target.cover, 1.0);
        assert!(close(target.snow_thickness, 1.2));
        assert_eq!(target.transition, 2.0);
        assert_eq!(
            world.get(world.workspace()).unwrap().property("GlobalWind"),
            Some(&Value::Vector3(Vector3::new(28.0, 0.0, 12.0)))
        );
        // Clear switches it off: dry and bare.
        weather_preset("Clear")
            .unwrap()
            .apply(&mut world, weather, None)
            .unwrap();
        let clear = WeatherTarget::of(&world);
        assert_eq!((clear.rain, clear.wetness, clear.cover), (0.0, 0.0, 0.0));
        assert_eq!(clear.transition, 6.0);
    }

    #[test]
    fn a_turned_volume_is_measured_along_its_own_sides() {
        let volume = WeatherVolumeBox {
            center: Vector3::new(10.0, 0.0, 0.0),
            // A quarter turn about Y: its X side lies along the world's Z.
            orientation: Vector3::new(0.0, 90.0, 0.0),
            half_size: Vector3::new(8.0, 2.0, 1.0),
            blend: 0.0,
            wetness: 0.0,
            snow: 0.0,
            precipitation: false,
        };
        let local = volume.local(Vector3::new(10.0, 1.0, 5.0));
        assert!(close(local.x.abs(), 5.0) && close(local.y, 1.0) && close(local.z, 0.0));
        assert!(volume.contains(Vector3::new(10.0, 0.0, 7.0)));
        assert!(!volume.contains(Vector3::new(17.0, 0.0, 0.0)));
    }

    #[test]
    fn the_weather_at_a_point_blends_in_the_volumes_there() {
        let mut world = World::new();
        let weather = world.create(ClassName::Weather).unwrap();
        world.set_parent(weather, Some(world.lighting())).unwrap();
        weather_preset("Rain")
            .unwrap()
            .apply(&mut world, weather, None)
            .unwrap();
        // A dry porch 10 units across, fading over 4 units at its faces.
        let porch = world.create(ClassName::WeatherVolume).unwrap();
        for (name, value) in [
            ("Size", Value::Vector3(Vector3::new(10.0, 10.0, 10.0))),
            ("BlendDistance", Value::Number(4.0)),
            ("Wetness", Value::Number(0.0)),
            ("Snow", Value::Number(0.0)),
            ("Precipitation", Value::Bool(false)),
        ] {
            world.set_property(porch, name, value).unwrap();
        }
        world.set_parent(porch, Some(world.workspace())).unwrap();
        let open = weather_at(
            &world,
            &WeatherTarget::of(&world),
            Vector3::new(50.0, 0.0, 0.0),
        );
        assert!(close(open.wetness, 0.7) && close(open.rain, 0.6) && !open.sheltered);
        let under = weather_at(
            &world,
            &WeatherTarget::of(&world),
            Vector3::new(0.0, 0.0, 0.0),
        );
        assert_eq!(
            (under.wetness, under.rain, under.sheltered),
            (0.0, 0.0, true)
        );
        // At its face, half way through the fade.
        let edge = weather_at(
            &world,
            &WeatherTarget::of(&world),
            Vector3::new(5.0, 0.0, 0.0),
        );
        assert!(close(edge.wetness, 0.35), "{edge:?}");
        // Without a Weather, dry and bare everywhere.
        world.destroy(weather).unwrap();
        assert_eq!(
            weather_at(
                &world,
                &WeatherTarget::of(&world),
                Vector3::new(50.0, 0.0, 0.0)
            )
            .wetness,
            0.0
        );
    }
}
