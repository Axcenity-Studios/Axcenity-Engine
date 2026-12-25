//! What the weather sounds like where the listener is (Paul's Overgrown
//! Street feedback, 2026-12-07: no built-in rain, snow, wind or thunder).
//! Each frame the host asks [`WeatherSounds::step`] how hard it rains and
//! snows at the listener (the Weather as it eases over its
//! `TransitionTime`, with the WeatherVolumes there), how hard the wind
//! blows (`Workspace.GlobalWind`), and which flashes of lightning struck
//! since the last frame, with the delay before their thunder arrives. The
//! audio crate turns these into sound (`audio::GameAudio::set_weather`).
//! `SoundService` says whether and how loud: `WeatherSounds`,
//! `WeatherVolume`, and `RainVolume`, `SnowVolume`, `WindVolume` and
//! `ThunderVolume` for each layer. While it rains, [`RainSurfaces`] finds
//! what the rain round the listener falls on, which the rain sounds like.

use axcenity_assets::Assets;
use axcenity_core::sound::rain::RainMix;
use axcenity_core::weather::{WeatherTarget, lightning_flashes, weather_at};
use axcenity_core::{Value, Vector3, World};

use crate::rain_surfaces::RainSurfaces;

/// Wind speed, in units a second, that sounds as loud as wind gets: a gale
/// (the wind dial's "Gale" is about this).
pub const WIND_FULL: f32 = 30.0;
/// Below this speed the air is still.
pub const WIND_STILL: f32 = 0.5;
/// Metres in a unit and the speed of sound, for thunder's delay.
const METRES: f64 = 0.32;
const SOUND_SPEED: f64 = 343.0;
/// How far a stroke is from the listener, in units: the cloud's height
/// overhead and, across the sky, its glow's offset (lighting.wgsl moves it
/// 1400 units along the flash's way).
const STROKE_HEIGHT: f64 = 600.0;
const STROKE_ACROSS: f64 = 1400.0;

/// One clap of thunder to come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thunder {
    /// Seconds until it's heard: the flash's distance at the speed of sound.
    pub delay: f64,
    /// How loud: the flash's strength (0 to 1) times the volumes.
    pub strength: f32,
    /// 0 far (a long low roll) to 1 overhead (a crack first).
    pub near: f32,
    /// Which way the stroke is, level and a unit long.
    pub way: [f32; 2],
}

/// The weather heard at the listener, each layer how hard it is (0 to 1)
/// times SoundService's volumes, so past 1 is only louder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeatherHeard {
    pub rain: f32,
    pub snow: f32,
    pub wind: f32,
    /// Thunder from the flashes since the last step.
    pub thunder: Vec<Thunder>,
    /// What the rain round the listener falls on (all hard ground while it
    /// doesn't rain).
    pub surfaces: RainMix,
}

impl WeatherHeard {
    /// Whether there's anything to hear.
    pub fn is_silent(&self) -> bool {
        self.rain <= 0.0 && self.snow <= 0.0 && self.wind <= 0.0 && self.thunder.is_empty()
    }
}

/// The weather's sound as it eases, and where the game clock was.
#[derive(Debug, Default)]
pub struct WeatherSounds {
    weather: Option<WeatherTarget>,
    clock: Option<f64>,
    surfaces: RainSurfaces,
}

impl WeatherSounds {
    /// What the weather sounds like at `listener` now, with the thunder of
    /// the flashes since the last step and what the rain falls on.
    pub fn step(&mut self, world: &World, assets: &Assets, listener: Vector3) -> WeatherHeard {
        let clock = world.game_clock();
        let since = self.clock.map_or(0.0, |last| (clock - last).max(0.0));
        let last = self.clock.replace(clock);
        self.ease(world, since as f32);
        let service = world.get(world.sound_service());
        let flag = |name: &str| {
            service
                .and_then(|service| service.property(name))
                .and_then(Value::as_bool)
                .unwrap_or(true)
        };
        let volume = |name: &str| {
            service
                .and_then(|service| service.property(name))
                .and_then(Value::as_number)
                .filter(|volume| volume.is_finite())
                .map_or(1.0, |volume| volume.clamp(0.0, 4.0) as f32)
        };
        if !flag("WeatherSounds") {
            return WeatherHeard::default();
        }
        let all = volume("WeatherVolume");
        let eased = self.weather.unwrap_or_default();
        let here = weather_at(world, &eased, listener);
        let speed = global_wind(world);
        let wind = ((speed - WIND_STILL) / (WIND_FULL - WIND_STILL)).clamp(0.0, 1.0);
        let thunder_volume = all * volume("ThunderVolume");
        let thunder = match last {
            Some(last) if thunder_volume > 0.0 => {
                lightning_flashes(WeatherTarget::of(world).lightning, last, clock)
                    .into_iter()
                    .map(|flash| {
                        let across = (f64::from(flash.way[0]).powi(2)
                            + f64::from(flash.way[1]).powi(2))
                        .sqrt();
                        let units = STROKE_HEIGHT.hypot(STROKE_ACROSS * across);
                        let near = 1.0
                            - ((units - STROKE_HEIGHT) / (STROKE_ACROSS * 2f64.sqrt()))
                                .clamp(0.0, 1.0);
                        Thunder {
                            delay: units * METRES / SOUND_SPEED - (clock - flash.at),
                            strength: flash.strength * thunder_volume,
                            near: near as f32,
                            way: level_way(flash.way),
                        }
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        let rain = here.rain * all * volume("RainVolume");
        // The rays only while there's rain to hear (the weather's own,
        // not a WeatherVolume's rain somewhere else).
        let surfaces = if rain > 0.0 {
            self.surfaces.step(world, assets, listener)
        } else {
            RainMix::default()
        };
        WeatherHeard {
            rain,
            snow: here.snowfall * all * volume("SnowVolume"),
            wind: wind * all * volume("WindVolume"),
            thunder,
            surfaces,
        }
    }

    /// Eases the rain and snow toward the world's over its Weather's
    /// `TransitionTime`, as the drawing does.
    fn ease(&mut self, world: &World, seconds: f32) {
        let target = WeatherTarget::of(world);
        let eased = match self.weather {
            None => target,
            Some(now) => {
                let step = if target.transition > 0.0 {
                    seconds / target.transition
                } else {
                    1.0
                };
                let toward = |from: f32, to: f32| from + (to - from).clamp(-step, step);
                WeatherTarget {
                    rain: toward(now.rain, target.rain),
                    snowfall: toward(now.snowfall, target.snowfall),
                    ..target
                }
            }
        };
        self.weather = Some(eased);
    }
}

/// Whether `world`'s weather has anything to hear (SoundService
/// `WeatherSounds` on, and rain, snow, lightning or wind), so the host
/// looks for the way outdoors (`Acoustics`) only then.
pub fn weather_heard(world: &World) -> bool {
    let on = world
        .get(world.sound_service())
        .and_then(|service| service.property("WeatherSounds"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let target = WeatherTarget::of(world);
    on && (target.rain > 0.0
        || target.snowfall > 0.0
        || target.lightning > 0.0
        || global_wind(world) > WIND_STILL)
}

fn level_way(way: [f32; 2]) -> [f32; 2] {
    let length = way[0].hypot(way[1]);
    if length > 1e-3 {
        [way[0] / length, way[1] / length]
    } else {
        [0.0, 1.0]
    }
}

/// `Workspace.GlobalWind`'s speed, in units a second.
fn global_wind(world: &World) -> f32 {
    world
        .get(world.workspace())
        .and_then(|workspace| workspace.property("GlobalWind"))
        .and_then(Value::as_vector3)
        .map(|wind| (wind.x * wind.x + wind.y * wind.y + wind.z * wind.z).sqrt())
        .filter(|speed| speed.is_finite())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, EnumItem};

    fn weather(world: &mut World, falling: &str, intensity: f64, lightning: f64) {
        let id = world.create(ClassName::Weather).unwrap();
        world.set_parent(id, Some(world.lighting())).unwrap();
        for (name, value) in [
            (
                "Precipitation",
                Value::EnumItem(EnumItem {
                    enum_name: "Precipitation".to_owned(),
                    item: falling.to_owned(),
                }),
            ),
            ("Intensity", Value::Number(intensity)),
            ("Lightning", Value::Number(lightning)),
        ] {
            world.set_property(id, name, value).unwrap();
        }
    }

    fn at_origin(sounds: &mut WeatherSounds, world: &World) -> WeatherHeard {
        sounds.step(world, &Assets::default(), Vector3::new(0.0, 0.0, 0.0))
    }

    /// Paul's Overgrown Street feedback (2026-12-07): rain, snow and wind
    /// had no sound of their own. Each is heard as hard as it falls or
    /// blows, scaled by SoundService's volumes, and off with WeatherSounds.
    #[test]
    fn rain_snow_and_wind_are_heard_as_hard_as_they_come() {
        let mut world = World::new();
        let mut sounds = WeatherSounds::default();
        assert!(at_origin(&mut sounds, &world).is_silent(), "no weather");

        weather(&mut world, "Rain", 0.8, 0.0);
        let workspace = world.workspace();
        world
            .set_property(
                workspace,
                "GlobalWind",
                Value::Vector3(Vector3::new(15.25, 0.0, 0.0)),
            )
            .unwrap();
        // A new game starts at the Weather's; later changes ease in over
        // its TransitionTime.
        let mut sounds = WeatherSounds::default();
        let heard = at_origin(&mut sounds, &world);
        assert!((heard.rain - 0.8).abs() < 1e-6, "{heard:?}");
        assert_eq!(heard.snow, 0.0);
        assert!((heard.wind - 0.5).abs() < 1e-6, "{heard:?}");

        let service = world.sound_service();
        world
            .set_property(service, "RainVolume", Value::Number(0.5))
            .unwrap();
        world
            .set_property(service, "WeatherVolume", Value::Number(0.5))
            .unwrap();
        let heard = at_origin(&mut sounds, &world);
        assert!((heard.rain - 0.2).abs() < 1e-6, "{heard:?}");
        assert!((heard.wind - 0.25).abs() < 1e-6, "{heard:?}");

        world
            .set_property(service, "WeatherSounds", Value::Bool(false))
            .unwrap();
        assert!(at_origin(&mut sounds, &world).is_silent());

        let mut world = World::new();
        weather(&mut world, "Snow", 0.6, 0.0);
        let heard = at_origin(&mut WeatherSounds::default(), &world);
        assert!(
            (heard.snow - 0.6).abs() < 1e-6 && heard.rain == 0.0,
            "{heard:?}"
        );
    }

    /// Every flash the sky draws has its thunder, a second or so later as
    /// sound crosses the distance, nearer strokes sooner.
    #[test]
    fn each_flash_brings_thunder_after_its_distance() {
        let mut world = World::new();
        weather(&mut world, "Rain", 1.0, 0.5);
        let mut sounds = WeatherSounds::default();
        let mut claps = Vec::new();
        for frame in 0..=6000 {
            world.set_game_clock(f64::from(frame) / 60.0);
            claps.extend(at_origin(&mut sounds, &world).thunder);
        }
        let flashes = lightning_flashes(0.5, 0.0, 100.0);
        assert_eq!(claps.len(), flashes.len(), "one clap a flash");
        assert!(claps.len() > 10, "{}", claps.len());
        for clap in &claps {
            assert!((0.4..2.5).contains(&clap.delay), "{clap:?}");
            assert!((0.0..=1.0).contains(&clap.near));
        }
        let nearest = claps
            .iter()
            .max_by(|a, b| a.near.total_cmp(&b.near))
            .unwrap();
        let farthest = claps
            .iter()
            .min_by(|a, b| a.near.total_cmp(&b.near))
            .unwrap();
        assert!(nearest.delay < farthest.delay);
    }
}
