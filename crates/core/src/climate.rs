//! The climate (`docs/world/climate.md`): Lighting's first `Climate` runs
//! a calendar through four seasons, a temperature with days, nights and
//! passing fronts, and a seeded storm schedule whose rain, sleet or snow
//! follows the temperature, and drives the world's existing Weather and
//! Season (and, if asked, Lighting's `ClockTime` and the Clouds) from it.
//!
//! The climate is a driver: everything it works out is written into
//! properties that already draw (Weather, Season) or that scripts read
//! (its own read-only outputs), so the renderer, footprints, footsteps and
//! scripts need nothing new to follow it. It runs during Play only: a
//! host's frame calls [`ClimateSim::step`] (`sim`'s `climate` step); the
//! editor shows a chosen day with [`preview`].
//!
//! The maths ([`model`]) is a pure function of the config, the seed and
//! the time, so the same seed gives the same year on every host and in
//! every forecast.

use crate::{ClassName, EnumItem, Instance, InstanceId, Value, Vector3, World};

pub mod biomes;
pub mod clock;
pub mod ground;
pub mod leaves;
pub mod model;

pub use biomes::{BIOME_NAMES, BIOMES, Biome, biome, biome_names};
pub use clock::{ClockConfig, SunDay};
pub use ground::{Ground, GroundConfig, GroundRun};
pub use leaves::{LeafConfig, Leaves};
pub use model::{HOURS, Phase, Storm, YearPlace, diurnal};

/// `Enum.Season`'s items, in the year's order.
pub const SEASON_NAMES: [&str; 4] = ["Spring", "Summer", "Autumn", "Winter"];

/// The biome a Climate uses when it doesn't say.
pub const DEFAULT_BIOME: &str = "TemperateForest";

/// One season's climate: how long it lasts, how cold and warm it gets and
/// how its storms come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeasonProfile {
    /// Game days.
    pub length: f64,
    /// The mean daily low and high, degrees Celsius.
    pub min_temperature: f64,
    pub max_temperature: f64,
    /// The chance a storm starts on a given day, 0 to 1.
    pub precipitation_chance: f64,
    /// How long a storm lasts, shortest and longest, in hours.
    pub storm_hours: (f64, f64),
    /// The dry spell after a storm, shortest and longest, in hours (0
    /// longest: no limit).
    pub dry_spell_hours: (f64, f64),
    /// How hard a storm gets at its peak, weakest and strongest, 0 to 1.
    pub intensity: (f64, f64),
}

impl SeasonProfile {
    /// `self` taken `w` of the way to `other` (w 0 is `self`). The length
    /// is `other`'s: only the weather blends.
    pub fn mix(&self, other: &SeasonProfile, w: f64) -> SeasonProfile {
        let lerp = |a: f64, b: f64| a + (b - a) * w;
        let pair = |a: (f64, f64), b: (f64, f64)| (lerp(a.0, b.0), lerp(a.1, b.1));
        SeasonProfile {
            length: other.length,
            min_temperature: lerp(self.min_temperature, other.min_temperature),
            max_temperature: lerp(self.max_temperature, other.max_temperature),
            precipitation_chance: lerp(self.precipitation_chance, other.precipitation_chance),
            storm_hours: pair(self.storm_hours, other.storm_hours),
            dry_spell_hours: pair(self.dry_spell_hours, other.dry_spell_hours),
            intensity: pair(self.intensity, other.intensity),
        }
    }
}

/// A Climate's settings, read once from it and its ClimateSeasons.
#[derive(Clone, Debug, PartialEq)]
pub struct ClimateConfig {
    pub enabled: bool,
    /// Spring, Summer, Autumn, Winter: the biome's, or a ClimateSeason's
    /// where the Climate has one for that season. Lengths in game days.
    pub seasons: [SeasonProfile; 4],
    /// How real time runs the day and night (`DayLength`, the daytime's
    /// and night's stretch, endless ones) and whether the sun follows the
    /// seasons.
    pub clock: ClockConfig,
    /// Whether `Day` moves on by itself.
    pub clock_running: bool,
    /// The seed every random draw starts from (0: not picked yet).
    pub seed: u64,
    /// The days over which one season eases into the next.
    pub transition_days: f64,
    /// How far fronts move the temperature, degrees, and how long one
    /// lasts, days.
    pub front_strength: f64,
    pub front_days: f64,
    /// Snow below this (degrees), sleet within `sleet_band` of it, rain
    /// above.
    pub rain_snow_temperature: f64,
    pub sleet_band: f64,
    /// Degrees colder per 100 studs up.
    pub lapse_rate: f64,
    /// What else the climate sets.
    pub drives_clock: bool,
    /// Whether its storms happen and it sets the Weather (off: the year,
    /// the clock and the temperature run, and the Weather stays as set).
    pub drives_weather: bool,
    pub drives_clouds: bool,
    pub drives_wind: bool,
    /// How snow lies and melts and the ground dries.
    pub ground: GroundConfig,
    /// Whether it sets the Season's leaves from its leaf year (below), and
    /// how the leaves keep the year.
    pub drives_leaves: bool,
    pub leaves: LeafConfig,
}

impl Default for ClimateConfig {
    fn default() -> Self {
        ClimateConfig {
            enabled: true,
            seasons: BIOMES[0].seasons,
            clock: ClockConfig::default(),
            clock_running: true,
            seed: 1,
            transition_days: 3.0,
            front_strength: 4.0,
            front_days: 3.5,
            rain_snow_temperature: 0.0,
            sleet_band: 1.0,
            lapse_rate: 0.2,
            drives_clock: true,
            drives_weather: true,
            drives_clouds: true,
            drives_wind: false,
            ground: GroundConfig::default(),
            drives_leaves: true,
            leaves: LeafConfig::default(),
        }
    }
}

/// Lighting's first Climate, if it has one.
pub fn find_climate(world: &World) -> Option<InstanceId> {
    first_in_lighting(world, ClassName::Climate)
}

fn first_in_lighting(world: &World, class: ClassName) -> Option<InstanceId> {
    let lighting = world.get(world.lighting())?;
    lighting
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).is_some_and(|child| child.class() == class))
}

fn number(instance: &Instance, name: &str, default: f64) -> f64 {
    match instance.property(name) {
        Some(Value::Number(value)) if value.is_finite() => *value,
        _ => default,
    }
}

fn boolean(instance: &Instance, name: &str, default: bool) -> bool {
    instance
        .property(name)
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

/// How much a Climate's `DaysPerYear` stretches `biome`'s year (1 when
/// it's the biome's own or doesn't read).
fn year_stretch(instance: &Instance, biome: &Biome) -> f64 {
    let biome_year: f64 = biome.seasons.iter().map(|season| season.length).sum();
    let days_per_year = number(instance, "DaysPerYear", biome_year);
    if days_per_year.is_finite() && days_per_year >= 0.2 {
        days_per_year / biome_year
    } else {
        1.0
    }
}

fn enum_item<'a>(instance: &'a Instance, name: &str) -> Option<&'a str> {
    match instance.property(name) {
        Some(Value::EnumItem(item)) => Some(item.item.as_str()),
        _ => None,
    }
}

impl ClimateConfig {
    /// The Climate `climate`'s settings, with its ClimateSeasons over its
    /// biome's.
    pub fn read(world: &World, climate: InstanceId) -> ClimateConfig {
        let Some(instance) = world.get(climate) else {
            return ClimateConfig::default();
        };
        let defaults = ClimateConfig::default();
        let day_length = number(instance, "DayLength", defaults.clock.day_length).max(1.0);
        let biome = enum_item(instance, "Biome")
            .and_then(biome)
            .unwrap_or(&BIOMES[0]);
        let in_minutes = enum_item(instance, "LengthUnit") == Some("RealMinutes");
        // DaysPerYear stretches the biome's year (28 days) to its own;
        // a ClimateSeason's Length counts as it is.
        let stretch = year_stretch(instance, biome);
        let mut seasons = biome.seasons.map(|season| SeasonProfile {
            length: season.length * stretch,
            ..season
        });
        for &child in instance.children() {
            let Some(child) = world.get(child) else {
                continue;
            };
            if child.class() != ClassName::ClimateSeason {
                continue;
            }
            let Some(index) = enum_item(child, "Season")
                .and_then(|name| SEASON_NAMES.iter().position(|&n| n == name))
            else {
                continue;
            };
            let base = seasons[index];
            let length = number(child, "Length", base.length);
            let length = if in_minutes {
                length * 60.0 / day_length
            } else {
                length
            };
            let pair = |low: &str, high: &str, base: (f64, f64)| {
                (number(child, low, base.0), number(child, high, base.1))
            };
            seasons[index] = SeasonProfile {
                length,
                min_temperature: number(child, "MinTemperature", base.min_temperature),
                max_temperature: number(child, "MaxTemperature", base.max_temperature),
                precipitation_chance: number(
                    child,
                    "PrecipitationChance",
                    base.precipitation_chance,
                ),
                storm_hours: pair("StormMinHours", "StormMaxHours", base.storm_hours),
                dry_spell_hours: pair("DrySpellMinHours", "DrySpellMaxHours", base.dry_spell_hours),
                intensity: pair("IntensityMin", "IntensityMax", base.intensity),
            };
        }
        for season in &mut seasons {
            season.length = if season.length.is_finite() {
                season.length.max(0.05)
            } else {
                1.0
            };
            season.precipitation_chance = season.precipitation_chance.clamp(0.0, 1.0);
        }
        let seed = number(instance, "Seed", 0.0);
        let scale = |name: &str| {
            number(instance, name, 1.0).clamp(1.0 / clock::MOST_SCALE, clock::MOST_SCALE)
        };
        ClimateConfig {
            enabled: boolean(instance, "Enabled", true),
            seasons,
            clock: ClockConfig {
                day_length,
                daytime_scale: scale("DaytimeScale"),
                night_scale: scale("NightScale"),
                endless_day: boolean(instance, "EndlessDay", false),
                endless_night: boolean(instance, "EndlessNight", false),
                seasonal_daylight: boolean(instance, "SeasonalDaylight", true),
            },
            clock_running: boolean(instance, "ClockRunning", true),
            seed: if seed.is_finite() && seed >= 1.0 {
                seed as u64
            } else {
                0
            },
            transition_days: number(instance, "TransitionDays", defaults.transition_days).max(0.0),
            front_strength: number(instance, "FrontStrength", defaults.front_strength).max(0.0),
            front_days: number(instance, "FrontDays", defaults.front_days).max(0.1),
            rain_snow_temperature: number(
                instance,
                "RainSnowTemperature",
                defaults.rain_snow_temperature,
            ),
            sleet_band: number(instance, "SleetBand", defaults.sleet_band).max(0.0),
            lapse_rate: number(instance, "LapseRate", defaults.lapse_rate),
            drives_clock: boolean(instance, "DrivesClock", true),
            drives_weather: boolean(instance, "DrivesWeather", true),
            drives_clouds: boolean(instance, "DrivesClouds", true),
            drives_wind: boolean(instance, "DrivesWind", false),
            ground: {
                let base = GroundConfig::default();
                let at_least = |name: &str, default: f64| number(instance, name, default).max(0.0);
                GroundConfig {
                    max_snow_depth: at_least("MaxSnowDepth", base.max_snow_depth)
                        .min(ground::MOST_SNOW_DEPTH),
                    snowfall_rate: at_least("SnowfallRate", base.snowfall_rate),
                    storm_variance: at_least("StormVariance", base.storm_variance).min(1.0),
                    melt_rate: at_least("MeltRate", base.melt_rate),
                    sun_melt: at_least("SunMelt", base.sun_melt),
                    canopy_melt: at_least("CanopyMelt", base.canopy_melt).min(1.0),
                    drying_rate: at_least("DryingRate", base.drying_rate),
                }
            },
            drives_leaves: boolean(instance, "DrivesLeaves", true),
            leaves: {
                let base = LeafConfig::default();
                let at_least = |name: &str, default: f64| number(instance, name, default).max(0.0);
                LeafConfig {
                    turn_temperature: number(
                        instance,
                        "LeafTurnTemperature",
                        base.turn_temperature,
                    ),
                    turn_rate: at_least("LeafTurnRate", base.turn_rate),
                    fall_rate: at_least("LeafFallRate", base.fall_rate),
                    bud_warmth: at_least("BudBurstWarmth", base.bud_warmth),
                    litter_decay: at_least("LitterDecay", base.litter_decay),
                }
            },
        }
    }
}

/// What the climate is at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClimateState {
    /// Game days since the first spring began (the fraction is the time
    /// of day).
    pub day: f64,
    pub place: YearPlace,
    /// Degrees Celsius at height 0.
    pub temperature: f64,
    /// The storm going on, if any, and what falls from it and how hard.
    pub storm: Option<Storm>,
    pub phase: Option<Phase>,
    pub intensity: f64,
    /// How stormy the sky is, from 0 (clear) to 1: building a few hours
    /// before a storm and clearing after it.
    pub cloudiness: f64,
}

impl ClimateConfig {
    /// The climate at `day`.
    pub fn state(&self, day: f64) -> ClimateState {
        self.state_in(day, &mut |day| self.storm_of_day(day))
    }

    /// [`Self::state`] with each day's storm from `storms` (see
    /// [`ClimateConfig::storm_at_in`]).
    pub fn state_in(&self, day: f64, storms: &mut dyn FnMut(i64) -> Option<Storm>) -> ClimateState {
        let storm = self.storm_at_in(day, storms);
        let intensity = self.intensity(storm.as_ref(), day);
        let temperature = self.temperature_with(day, storm.as_ref());
        let phase = (intensity > 0.0).then(|| self.phase(temperature));
        ClimateState {
            day,
            place: self.place(day),
            temperature,
            storm,
            phase,
            intensity,
            cloudiness: self.cloudiness_in(day, storms),
        }
    }

    /// How overcast it is at `day`: full through a storm, building over
    /// the six hours before it and clearing over the six after.
    pub fn cloudiness(&self, day: f64) -> f64 {
        self.cloudiness_in(day, &mut |day| self.storm_of_day(day))
    }

    /// [`Self::cloudiness`] with each day's storm from `storms`.
    pub fn cloudiness_in(&self, day: f64, storms: &mut dyn FnMut(i64) -> Option<Storm>) -> f64 {
        let lead = 6.0 / HOURS;
        let today = day.floor() as i64;
        (today - 2..=today + 1)
            .filter_map(&mut *storms)
            .map(|storm| {
                if day >= storm.start && day < storm.end {
                    1.0
                } else if day < storm.start {
                    model::smoothstep(storm.start - lead, storm.start, day)
                } else {
                    1.0 - model::smoothstep(storm.end, storm.end + lead, day)
                }
            })
            .fold(0.0, f64::max)
    }

    /// One forecast line a day for `days` days from `day`'s start.
    pub fn forecast(&self, day: f64, days: usize) -> Vec<ForecastDay> {
        let first = day.floor() as i64;
        (0..days as i64)
            .map(|offset| {
                let start = (first + offset) as f64;
                // The day's lowest and highest, by the hour.
                let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
                for hour in 0..24 {
                    let t = self.temperature(start + hour as f64 / HOURS);
                    low = low.min(t);
                    high = high.max(t);
                }
                let storms: Vec<Storm> = self
                    .storms(first + offset - 2, first + offset)
                    .into_iter()
                    .filter(|storm| storm.end > start && storm.start < start + 1.0)
                    .collect();
                let hours: f64 = storms
                    .iter()
                    .map(|storm| (storm.end.min(start + 1.0) - storm.start.max(start)) * HOURS)
                    .sum();
                let phase = storms.first().map(|storm| {
                    let middle = (storm.start.max(start) + storm.end.min(start + 1.0)) * 0.5;
                    self.phase(self.temperature(middle))
                });
                ForecastDay {
                    day: start,
                    season: SEASON_NAMES[self.place(start + 0.5).season],
                    low,
                    high,
                    phase,
                    storm_hours: hours,
                    peak: storms.iter().map(|storm| storm.peak).fold(0.0, f64::max),
                }
            })
            .collect()
    }
}

/// One day of a forecast.
#[derive(Clone, Debug, PartialEq)]
pub struct ForecastDay {
    pub day: f64,
    pub season: &'static str,
    pub low: f64,
    pub high: f64,
    /// What falls, if anything does that day.
    pub phase: Option<Phase>,
    pub storm_hours: f64,
    pub peak: f64,
}

/// Changes smaller than these aren't written, so a slow change doesn't
/// rewrite the world every frame (each write is replicated and redraws
/// what reads it).
const DAY_STEP: f64 = 1.0 / 1440.0;
const SHARE_STEP: f64 = 0.01;
const DEGREE_STEP: f64 = 0.05;
const CLOCK_STEP: f64 = 0.004;
const DEPTH_STEP: f64 = 0.005;
const LEAF_STEP: f64 = 0.005;
/// A hundredth of a degree: the sun moves less than that in a game minute
/// of the year.
const DECLINATION_STEP: f64 = 0.01;
/// The snow depth, in studs, at which it covers the ground whole (thinner
/// lies in patches).
const SNOW_COVERS: f64 = 0.12;
/// Seconds the Weather eases each write in over, so the small steps
/// between writes don't show.
const WEATHER_EASE: f64 = 2.0;

/// A host's running climate: where its clock is and what it last wrote.
#[derive(Debug, Default)]
pub struct ClimateSim {
    /// Where its clock is (unrounded), to tell a script's jump from its
    /// own moving on.
    day: Option<f64>,
    /// The seed it picked for a Climate whose `Seed` is 0.
    picked_seed: Option<u64>,
    /// The ground's memory of the weather, stepped along with the clock.
    ground: GroundRun,
}

impl ClimateSim {
    /// Starts again, such as when Play starts or stops.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Moves the world's Climate on by `seconds` and writes what it works
    /// out into its outputs, the Weather and the Season (making them if
    /// Lighting has none), and the clock, clouds and wind it drives.
    /// Without an enabled Climate, nothing happens.
    pub fn step(&mut self, world: &mut World, seconds: f64) {
        let Some(climate) = find_climate(world) else {
            return;
        };
        let mut config = ClimateConfig::read(world, climate);
        if !config.enabled {
            return;
        }
        if config.seed == 0 {
            let seed = *self.picked_seed.get_or_insert_with(fresh_seed);
            config.seed = seed;
            let _ = world.set_property(climate, "Seed", Value::Number(seed as f64));
        }
        let read_day = world
            .get(climate)
            .map_or(0.0, |instance| number(instance, "Day", 0.0));
        // A script (or the inspector) that moved the day jumps there; the
        // climate's own clock otherwise moves on from where it was (the
        // written Day lags it by up to `DAY_STEP`).
        let mut day = match self.day {
            Some(own) if (own - read_day).abs() <= DAY_STEP * 1.5 => own,
            _ => read_day,
        };
        if config.clock_running {
            day = config
                .clock
                .advance(day, seconds, &sun_day_at(world, &config, day));
        }
        let ground = self.ground.at(&config, day);
        let storms = self.ground.storms();
        let state = config.state_in(day, &mut |day| storms.get(&config, day));
        write_state(world, climate, &config, &state, &ground, WEATHER_EASE);
        self.day = Some(day);
    }
}

/// A seed for a Climate whose `Seed` is 0: different each Play.
fn fresh_seed() -> u64 {
    let nanos = axcenity_platform::system_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos() as u64);
    // 1 to 2^31, so it fits a script's number exactly and reads well.
    (model::random(nanos, 0, 11) * 2_147_483_647.0) as u64 + 1
}

/// Writes the climate at the Climate's `Day` into the world at once (no
/// easing): the editor's Preview Day. Does nothing without a Climate.
pub fn preview(world: &mut World) {
    let Some(climate) = find_climate(world) else {
        return;
    };
    let mut config = ClimateConfig::read(world, climate);
    if config.seed == 0 {
        config.seed = 1;
    }
    let day = world
        .get(climate)
        .map_or(0.0, |instance| number(instance, "Day", 0.0));
    let mut run = GroundRun::default();
    let ground = run.at(&config, day);
    let storms = run.storms();
    let state = config.state_in(day, &mut |day| storms.get(&config, day));
    write_state(world, climate, &config, &state, &ground, 0.0);
}

/// Whether `config` sets the sun by the seasons: with SeasonalDaylight,
/// while it drives the clock.
fn seasonal_sun(config: &ClimateConfig) -> bool {
    config.drives_clock && config.clock.seasonal_daylight
}

/// The sun's day at `day` under `config`: the seasons' sun with
/// SeasonalDaylight (while it drives the clock), else Lighting's as it's
/// set. When the sun rises and sets, and so how the clock runs.
pub fn sun_day_at(world: &World, config: &ClimateConfig, day: f64) -> SunDay {
    let Some(lighting) = world.get(world.lighting()) else {
        return SunDay::EQUINOX;
    };
    let season = seasonal_sun(config).then(|| clock::season_sun(lighting, config.place(day)));
    clock::sun_day_with(lighting, season)
}

/// A day's place on the calendar: the year (from 1), the day of the year
/// and of its season (from 1), and the season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDay {
    pub year: i64,
    pub day_of_year: i64,
    pub day_of_season: i64,
    /// 0 spring to 3 winter ([`SEASON_NAMES`]).
    pub season: usize,
}

impl ClimateConfig {
    /// Where `day` falls on the climate's calendar: Day 0 is the first
    /// day of spring in year 1.
    pub fn calendar(&self, day: f64) -> CalendarDay {
        let year = self.year_length().max(1e-6);
        let place = self.place(day);
        CalendarDay {
            year: (day / year).floor() as i64 + 1,
            day_of_year: day.rem_euclid(year).floor() as i64 + 1,
            day_of_season: place.into.floor() as i64 + 1,
            season: place.season,
        }
    }
}

/// What lies on the ground at `day` under `config`: snow in the open and
/// under the crowns and the ground's wetness (worked out step by step from
/// [`ground::replay_start`]; a script's `GetGroundAt`).
pub fn ground_at(config: &ClimateConfig, day: f64) -> Ground {
    GroundRun::default().at(config, day)
}

/// Sets `name` on `id` to `value` unless it's within `step` of it already.
fn write_number(world: &mut World, id: InstanceId, name: &str, value: f64, step: f64) {
    let now = world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_number);
    if now.is_none_or(|now| (now - value).abs() > step || (value == 0.0) != (now == 0.0)) {
        let _ = world.set_property(id, name, Value::Number(value));
    }
}

fn write_value(world: &mut World, id: InstanceId, name: &str, value: Value) {
    let same = world
        .get(id)
        .and_then(|instance| instance.property(name))
        .is_some_and(|now| *now == value);
    if !same {
        let _ = world.set_property(id, name, value);
    }
}

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// Lighting's first `class`, made there if it has none.
fn first_or_new(world: &mut World, class: ClassName) -> Option<InstanceId> {
    if let Some(id) = first_in_lighting(world, class) {
        return Some(id);
    }
    let id = world.create(class).ok()?;
    world.set_parent(id, Some(world.lighting())).ok()?;
    Some(id)
}

/// Writes `state` into the Climate's outputs and everything it drives.
fn write_state(
    world: &mut World,
    climate: InstanceId,
    config: &ClimateConfig,
    state: &ClimateState,
    ground: &Ground,
    ease: f64,
) {
    // The Climate's own outputs.
    write_number(world, climate, "Day", state.day, DAY_STEP);
    write_number(
        world,
        climate,
        "Temperature",
        state.temperature,
        DEGREE_STEP,
    );
    write_value(
        world,
        climate,
        "CurrentSeason",
        enum_value("Season", SEASON_NAMES[state.place.season]),
    );
    write_number(
        world,
        climate,
        "SeasonProgress",
        state.place.progress,
        0.001,
    );
    write_value(
        world,
        climate,
        "Storming",
        Value::Bool(state.intensity > 0.0),
    );

    // The calendar and the sun's day.
    let date = config.calendar(state.day);
    write_number(world, climate, "Year", date.year as f64, 0.5);
    write_number(world, climate, "DayOfYear", date.day_of_year as f64, 0.5);
    write_number(
        world,
        climate,
        "DayOfSeason",
        date.day_of_season as f64,
        0.5,
    );
    if seasonal_sun(config) {
        let lighting = world.lighting();
        let season = world
            .get(lighting)
            .map(|lighting| clock::season_sun(lighting, state.place));
        match season {
            Some(clock::SeasonSun::Declination(declination)) => write_number(
                world,
                lighting,
                "SunDeclination",
                declination,
                DECLINATION_STEP,
            ),
            Some(clock::SeasonSun::Date(day)) => {
                write_value(world, lighting, "Date", Value::String(day.to_string()));
            }
            None => {}
        }
    }
    let sun = sun_day_at(world, config, state.day);
    let hour = state.day.rem_euclid(1.0) * HOURS;
    write_value(
        world,
        climate,
        "IsDaytime",
        Value::Bool(sun.is_daytime(hour)),
    );
    write_number(world, climate, "SunriseTime", sun.sunrise(), CLOCK_STEP);
    write_number(world, climate, "SunsetTime", sun.sunset(), CLOCK_STEP);
    write_number(
        world,
        climate,
        "DaylightHours",
        sun.daylight_hours(),
        CLOCK_STEP,
    );

    write_number(world, climate, "SnowDepth", ground.open, DEPTH_STEP);
    write_number(world, climate, "CanopySnowDepth", ground.canopy, DEPTH_STEP);
    write_number(world, climate, "LeafColor", ground.leaves.turned, LEAF_STEP);
    write_number(world, climate, "LeafFall", ground.leaves.fallen, LEAF_STEP);
    write_number(
        world,
        climate,
        "LeafLitter",
        ground.leaves.litter,
        LEAF_STEP,
    );

    // The Weather: what falls and how hard, and what lies: the snow's
    // depth (its thickness the deeper of the open's and the canopy's, and
    // each as a share of that) and the ground's wetness.
    if let Some(weather) = config
        .drives_weather
        .then(|| first_or_new(world, ClassName::Weather))
        .flatten()
    {
        write_value(world, weather, "Enabled", Value::Bool(true));
        let phase = state.phase.map_or("None", Phase::name);
        write_value(
            world,
            weather,
            "Precipitation",
            enum_value("Precipitation", phase),
        );
        write_number(world, weather, "Intensity", state.intensity, SHARE_STEP);
        write_number(world, weather, "Wetness", ground.wetness, SHARE_STEP);
        let deepest = ground.deepest();
        write_number(
            world,
            weather,
            "SnowCover",
            model::smoothstep(0.0, SNOW_COVERS, deepest),
            SHARE_STEP,
        );
        // 0 would mean the default thickness: a dusting is a hundredth.
        write_number(
            world,
            weather,
            "SnowThickness",
            deepest.max(0.01),
            DEPTH_STEP,
        );
        let (open, canopy) = if deepest > 0.0 {
            (ground.open / deepest, ground.canopy / deepest)
        } else {
            (1.0, 1.0 - ground::CANOPY_CATCH)
        };
        write_number(world, weather, "OpenSnowShare", open, SHARE_STEP);
        write_number(world, weather, "CanopySnowShare", canopy, SHARE_STEP);
        write_number(world, weather, "Icicles", ground.icicles, SHARE_STEP);
        write_number(world, weather, "TransitionTime", ease, 0.0);
    }

    // The Season: the calendar's season and how far through it.
    if let Some(season) = first_or_new(world, ClassName::Season) {
        write_value(
            world,
            season,
            "Season",
            enum_value("Season", SEASON_NAMES[state.place.season]),
        );
        write_number(world, season, "Progress", state.place.progress, 0.001);
        if config.drives_leaves {
            // The leaves' own year in place of the calendar's look; lying
            // snow is already in it (frost and storms strip leaves).
            let leaves = &ground.leaves;
            write_value(world, season, "FollowsCalendar", Value::Bool(false));
            write_value(world, season, "FollowsWeather", Value::Bool(false));
            for (name, value) in [
                ("LeafColor", leaves.turned),
                ("LeafFall", leaves.fallen),
                ("Dryness", leaves.dry),
                ("Freshness", leaves.fresh),
                ("LeafLitter", leaves.litter),
                ("LitterFreshness", leaves.litter_bright),
                ("FallingLeaves", leaves.dropping),
            ] {
                write_number(world, season, name, value, LEAF_STEP);
            }
        }
    }

    if config.drives_clock {
        let lighting = world.lighting();
        let clock = state.day.rem_euclid(1.0) * HOURS;
        write_number(world, lighting, "ClockTime", clock, CLOCK_STEP);
    }

    if config.drives_weather
        && config.drives_clouds
        && let Some(clouds) = first_in_lighting(world, ClassName::Clouds)
    {
        let cloudiness = state.cloudiness;
        write_number(world, clouds, "Cover", 0.3 + 0.68 * cloudiness, SHARE_STEP);
        write_number(
            world,
            clouds,
            "Density",
            0.5 + 0.45 * cloudiness,
            SHARE_STEP,
        );
    }

    if config.drives_wind {
        // A breeze, stronger and gusting in a storm, from a direction that
        // wanders over the days.
        let heading =
            model::random(config.seed, state.day.floor() as i64, 21) * std::f64::consts::TAU;
        let speed = 3.0 + 4.0 * state.cloudiness + 18.0 * state.intensity;
        let wind = Vector3::new(
            (heading.cos() * speed) as f32,
            0.0,
            (heading.sin() * speed) as f32,
        );
        let workspace = world.workspace();
        let now = world
            .get(workspace)
            .and_then(|instance| instance.property("GlobalWind"))
            .and_then(Value::as_vector3);
        let far = now.is_none_or(|now| {
            let (dx, dz) = (now.x - wind.x, now.z - wind.z);
            (dx * dx + dz * dz).sqrt() > 0.25
        });
        if far {
            let _ = world.set_property(workspace, "GlobalWind", Value::Vector3(wind));
        }
    }
}

/// Sets the Climate `climate`'s Biome to `name` and rewrites its
/// ClimateSeasons with the biome's values (in its LengthUnit). Errors
/// name the biomes when there's no such one.
pub fn apply_biome(world: &mut World, climate: InstanceId, name: &str) -> Result<(), String> {
    let found = biome(name).ok_or_else(|| {
        format!(
            "there's no biome called \"{name}\"; the biomes are {}",
            biome_names().join(", ")
        )
    })?;
    world
        .set_property(climate, "Biome", enum_value("ClimateBiome", found.name))
        .map_err(|error| error.to_string())?;
    let Some(instance) = world.get(climate) else {
        return Ok(());
    };
    let in_minutes = enum_item(instance, "LengthUnit") == Some("RealMinutes");
    let day_length = number(instance, "DayLength", 1200.0).max(1.0);
    // In the Climate's DaysPerYear, as its seasons read.
    let stretch = year_stretch(instance, found);
    let children: Vec<InstanceId> = instance.children().to_vec();
    for child in children {
        let Some(index) = world
            .get(child)
            .filter(|child| child.class() == ClassName::ClimateSeason)
            .and_then(|child| enum_item(child, "Season"))
            .and_then(|name| SEASON_NAMES.iter().position(|&n| n == name))
        else {
            continue;
        };
        let season = SeasonProfile {
            length: found.seasons[index].length * stretch,
            ..found.seasons[index]
        };
        write_season(world, child, &season, in_minutes, day_length)?;
    }
    Ok(())
}

/// Adds a ClimateSeason for each season the Climate has none for, filled
/// with its biome's values, so they can be tuned one by one.
pub fn add_season_overrides(world: &mut World, climate: InstanceId) -> Result<(), String> {
    let config = ClimateConfig::read(world, climate);
    let Some(instance) = world.get(climate) else {
        return Ok(());
    };
    let in_minutes = enum_item(instance, "LengthUnit") == Some("RealMinutes");
    let day_length = config.clock.day_length;
    let have: Vec<usize> = instance
        .children()
        .iter()
        .filter_map(|&child| world.get(child))
        .filter(|child| child.class() == ClassName::ClimateSeason)
        .filter_map(|child| enum_item(child, "Season"))
        .filter_map(|name| SEASON_NAMES.iter().position(|&n| n == name))
        .collect();
    for (index, name) in SEASON_NAMES.iter().enumerate() {
        if have.contains(&index) {
            continue;
        }
        let id = world
            .create(ClassName::ClimateSeason)
            .map_err(|error| error.to_string())?;
        world
            .set_name(id, *name)
            .map_err(|error| error.to_string())?;
        world
            .set_property(id, "Season", enum_value("Season", name))
            .map_err(|error| error.to_string())?;
        write_season(world, id, &config.seasons[index], in_minutes, day_length)?;
        world
            .set_parent(id, Some(climate))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn write_season(
    world: &mut World,
    id: InstanceId,
    season: &SeasonProfile,
    in_minutes: bool,
    day_length: f64,
) -> Result<(), String> {
    let length = if in_minutes {
        season.length * day_length / 60.0
    } else {
        season.length
    };
    for (name, value) in [
        ("Length", length),
        ("MinTemperature", season.min_temperature),
        ("MaxTemperature", season.max_temperature),
        ("PrecipitationChance", season.precipitation_chance),
        ("StormMinHours", season.storm_hours.0),
        ("StormMaxHours", season.storm_hours.1),
        ("DrySpellMinHours", season.dry_spell_hours.0),
        ("DrySpellMaxHours", season.dry_spell_hours.1),
        ("IntensityMin", season.intensity.0),
        ("IntensityMax", season.intensity.1),
    ] {
        world
            .set_property(id, name, Value::Number(value))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "climate_tests.rs"]
mod tests;
