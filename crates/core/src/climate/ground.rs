//! The ground's memory of the weather (climate stage 2): how deep snow
//! lies in the open and under the trees' crowns, and how wet the ground
//! is. Unlike the temperature and the storms, which are worked out for any
//! moment on its own, these build up: snow lies from storm to storm until
//! it melts, and meltwater and rain keep the ground wet until it dries. So
//! they're stepped through the days in fixed steps ([`STEP_DAYS`]) from a
//! fixed starting point ([`replay_start`]), the same steps on every host
//! however its frames fall, and a jump in time works the steps out again
//! from there.

use std::collections::HashMap;

use super::ClimateConfig;
use super::leaves::Leaves;
use super::model::{self, HOURS, Phase, Storm, salt};

/// One step of the ground's memory: a quarter of a game hour.
pub const STEP_DAYS: f64 = 1.0 / 96.0;
const STEP_HOURS: f64 = STEP_DAYS * HOURS;

/// The deepest snow the Weather draws (its `SnowThickness`), in studs.
pub const MOST_SNOW_DEPTH: f64 = 2.0;

/// The share of falling snow and rain the crowns keep off the ground under
/// a whole canopy (lighting.wgsl's `CANOPY_KEEPS.y` for snow).
pub const CANOPY_CATCH: f64 = 0.65;

/// How much of sleet's snow settles, against snow's.
const SLEET_SETTLES: f64 = 0.15;

/// The share of the snow's depth lost to settling each hour (fresh snow
/// packs down under its own weight).
const SETTLING: f64 = 0.003;

/// How much wetter a stud of melted snow makes the ground (meltwater), and
/// an hour of rain and of sleet at full intensity.
const MELT_WETS: f64 = 30.0;
const RAIN_WETS: f64 = 1.5;
const SLEET_WETS: f64 = 1.0;

/// Rain on snow melts it as though it were this many degrees warmer at
/// full intensity.
const RAIN_MELT_DEGREES: f64 = 2.0;

/// How much slower wet ground dries while it's freezing.
const FROZEN_DRYING: f64 = 0.15;

/// Icicles (0 none to 1 long) grow along the eaves where roof snow melts
/// and the water freezes as it drips: at most this much an hour, in full
/// sun with frost, while at least [`ICICLE_SNOW`] studs of snow lie in the
/// open. Out of the sun a house's own warmth still melts a little of the
/// roof's snow ([`ICICLE_HOUSE_WARMTH`] of the sun's).
const ICICLE_GROWTH: f64 = 0.03;
const ICICLE_SNOW: f64 = 0.05;
const ICICLE_HOUSE_WARMTH: f64 = 0.25;
/// The water freezes as it drips below this many degrees, all of it by
/// [`ICICLE_FROST`]; and colder than [`ICICLE_TOO_COLD`] the roof's snow no
/// longer melts at all (whole from 8 degrees warmer).
const ICICLE_FREEZES: f64 = 1.0;
const ICICLE_FROST: f64 = -3.0;
const ICICLE_TOO_COLD: f64 = -12.0;
/// How much of the icicles melts an hour for each degree above
/// [`ICICLE_THAWS`], twice that in full sun.
const ICICLE_MELT: f64 = 0.02;
const ICICLE_THAWS: f64 = 0.5;

/// How the ground keeps the weather: the Climate's snow and drying
/// properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundConfig {
    /// The deepest snow gets, in studs (0 to [`MOST_SNOW_DEPTH`]).
    pub max_snow_depth: f64,
    /// Studs of snow an hour of snowfall at full intensity lays down in
    /// the open.
    pub snowfall_rate: f64,
    /// How much one storm's snowfall and one winter's differ from the
    /// next, 0 (all alike) to 1.
    pub storm_variance: f64,
    /// Studs of snow each degree above freezing melts an hour in the open
    /// out of the sun.
    pub melt_rate: f64,
    /// How much faster the sun melts open snow at noon under a clear sky
    /// (1: twice as fast).
    pub sun_melt: f64,
    /// How fast snow under the crowns melts against the open's, out of the
    /// sun (0 to 1): the shade keeps it longer.
    pub canopy_melt: f64,
    /// The share of the ground's wetness that dries an hour at 9 degrees
    /// under cloud.
    pub drying_rate: f64,
}

impl Default for GroundConfig {
    fn default() -> Self {
        GroundConfig {
            max_snow_depth: 1.5,
            snowfall_rate: 0.1,
            storm_variance: 0.5,
            melt_rate: 0.004,
            sun_melt: 1.5,
            canopy_melt: 0.4,
            drying_rate: 0.08,
        }
    }
}

/// What lies on the ground: snow depth in studs in the open and under a
/// whole canopy, how wet the ground is, 0 to 1, and where the leaves are
/// in their year (on the trees and fallen as litter).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    pub open: f64,
    pub canopy: f64,
    pub wetness: f64,
    pub leaves: Leaves,
    /// How long the icicles along the eaves are, 0 (none) to 1.
    pub icicles: f64,
}

impl Ground {
    /// `self` taken `t` of the way to `other`.
    pub fn mix(&self, other: &Ground, t: f64) -> Ground {
        let lerp = |a: f64, b: f64| a + (b - a) * t;
        Ground {
            open: lerp(self.open, other.open),
            canopy: lerp(self.canopy, other.canopy),
            wetness: lerp(self.wetness, other.wetness),
            leaves: self.leaves.mix(&other.leaves, t),
            icicles: lerp(self.icicles, other.icicles),
        }
    }

    /// The deeper of the open's and the canopy's snow.
    pub fn deepest(&self) -> f64 {
        self.open.max(self.canopy)
    }
}

/// How much sun reaches the ground at `day` (its fraction the time of day)
/// through `cloudiness`, 0 to 1: rising from 06:00 to noon and setting at
/// 18:00, a fifth of it through a full overcast.
pub fn sunshine(day: f64, cloudiness: f64) -> f64 {
    let hour = day.rem_euclid(1.0) * HOURS;
    let up = if (6.0..18.0).contains(&hour) {
        (std::f64::consts::PI * (hour - 6.0) / 12.0).sin()
    } else {
        0.0
    };
    up * (1.0 - 0.8 * cloudiness.clamp(0.0, 1.0))
}

/// Each day's storm, worked out once ([`ClimateConfig::storm_of_day`]
/// works out three weeks of the schedule for it).
#[derive(Clone, Debug, Default)]
pub struct StormCache {
    days: HashMap<i64, Option<Storm>>,
}

impl StormCache {
    /// The storm that starts on whole day `day` under `config`. The cache
    /// is for one config: [`Self::clear`] it when that changes.
    pub fn get(&mut self, config: &ClimateConfig, day: i64) -> Option<Storm> {
        *self
            .days
            .entry(day)
            .or_insert_with(|| config.storm_of_day(day))
    }

    pub fn clear(&mut self) {
        self.days.clear();
    }

    fn trim(&mut self, before: i64) {
        if self.days.len() > 256 {
            self.days.retain(|&day, _| day >= before);
        }
    }
}

/// How much one storm's snowfall and the winter's differ from the usual,
/// as a factor (1 usual).
fn snowfall_factor(config: &ClimateConfig, storm: &Storm, day: f64) -> f64 {
    let variance = config.ground.storm_variance.clamp(0.0, 1.0);
    if variance <= 0.0 {
        return 1.0;
    }
    let key = (storm.start * HOURS * 4.0).round() as i64;
    let this_storm = model::random(config.seed, key, salt::SNOW_STORM) * 2.0 - 1.0;
    let year = (day / config.year_length()).floor() as i64;
    let this_year = model::random(config.seed, year, salt::SNOW_YEAR) * 2.0 - 1.0;
    ((1.0 + variance * 0.6 * this_storm) * (1.0 + variance * 0.5 * this_year)).max(0.0)
}

impl Ground {
    /// The ground after the step from `day` to `day + STEP_DAYS`, with
    /// each day's storm from `storms`.
    pub fn stepped(&self, config: &ClimateConfig, day: f64, storms: &mut StormCache) -> Ground {
        let ground = &config.ground;
        let middle = day + STEP_DAYS * 0.5;
        let state = config.state_in(middle, &mut |day| storms.get(config, day));
        let intensity = state.intensity;
        let warmth = state.temperature.max(0.0);
        let sun = sunshine(middle, state.cloudiness);
        let most = ground.max_snow_depth.clamp(0.0, MOST_SNOW_DEPTH);

        // What falls.
        let (settles, wets) = match state.phase {
            Some(Phase::Snow) => (1.0, 0.0),
            Some(Phase::Sleet) => (SLEET_SETTLES, SLEET_WETS),
            Some(Phase::Rain) => (0.0, RAIN_WETS),
            None => (0.0, 0.0),
        };
        let factor = state
            .storm
            .as_ref()
            .map_or(1.0, |storm| snowfall_factor(config, storm, middle));
        let fall = settles * ground.snowfall_rate.max(0.0) * intensity * factor * STEP_HOURS;
        let rain = if wets > 0.0 { intensity } else { 0.0 };

        // What melts: degrees above freezing, more in the sun out in the
        // open, less in the crowns' shade, and rain on snow.
        let melt_rate = ground.melt_rate.max(0.0) * STEP_HOURS;
        let rain_heat = RAIN_MELT_DEGREES * rain;
        let open_melt = melt_rate * (warmth * (1.0 + ground.sun_melt.max(0.0) * sun) + rain_heat);
        let canopy_melt = melt_rate
            * ground.canopy_melt.clamp(0.0, 1.0)
            * (warmth + rain_heat * (1.0 - CANOPY_CATCH));

        let settle = 1.0 - SETTLING * STEP_HOURS;
        let lie = |depth: f64, falls: f64, melts: f64| -> (f64, f64) {
            let melted = melts.min(depth + falls);
            (((depth + falls - melted) * settle).clamp(0.0, most), melted)
        };
        let (open, melted) = lie(self.open, fall, open_melt);
        let (canopy, _) = lie(self.canopy, fall * (1.0 - CANOPY_CATCH), canopy_melt);

        // Wetness: rain and meltwater wet the ground; it dries when nothing
        // falls, faster warm and in the sun, hardly at all frozen.
        let mut wetness = self.wetness + wets * intensity * STEP_HOURS + MELT_WETS * melted;
        if wets == 0.0 {
            let frozen = if state.temperature <= 0.0 {
                FROZEN_DRYING
            } else {
                1.0
            };
            let dries = ground.drying_rate.max(0.0)
                * STEP_HOURS
                * (0.25 + warmth / 12.0)
                * (1.0 + 2.0 * sun)
                * frozen;
            wetness -= dries;
        }
        let wetness = wetness.clamp(0.0, 1.0);
        Ground {
            open,
            canopy,
            wetness,
            leaves: self.leaves.stepped(config, &state, wetness, STEP_DAYS),
            icicles: icicles_after(self.icicles, self.open, state.temperature, sun),
        }
    }
}

/// How long the icicles are after a step at `temperature` with `sun`
/// (0 to 1), from `icicles` with `snow` studs lying in the open: they grow
/// where the roof's snow melts in the sun (or from the house's warmth) and
/// the water freezes as it drips, slower the longer they are, and melt
/// once it's above freezing, faster in the sun.
pub fn icicles_after(icicles: f64, snow: f64, temperature: f64, sun: f64) -> f64 {
    let melts_roof = model::smoothstep(ICICLE_TOO_COLD, ICICLE_TOO_COLD + 8.0, temperature)
        * (ICICLE_HOUSE_WARMTH + (1.0 - ICICLE_HOUSE_WARMTH) * sun);
    let freezes = 1.0 - model::smoothstep(ICICLE_FROST, ICICLE_FREEZES, temperature);
    let grows = if snow >= ICICLE_SNOW {
        ICICLE_GROWTH * melts_roof * freezes * (1.0 - icicles).max(0.0).sqrt()
    } else {
        0.0
    };
    let melts = ICICLE_MELT * (temperature - ICICLE_THAWS).max(0.0) * (1.0 + sun);
    (icicles + (grows - melts) * STEP_HOURS).clamp(0.0, 1.0)
}

/// The step the ground's memory is worked out from, bare and dry, to reach
/// step `step`: two years before (at most 400 days), so the first spring
/// has last winter's snow. Once a summer has melted the snow and dried the
/// ground, the memory is the same whenever it started, so a jump and a
/// steady run agree.
pub fn replay_start(config: &ClimateConfig, step: i64) -> i64 {
    let window = (config.year_length() * 2.0).clamp(1.0, 400.0);
    step - (window / STEP_DAYS).ceil() as i64
}

/// Works the ground out step by step and remembers where it got to, so a
/// running climate takes one step at a time and only a jump (or a change
/// of config) works it out again.
#[derive(Clone, Debug, Default)]
pub struct GroundRun {
    config: Option<ClimateConfig>,
    /// The step `now` is the ground at the start of, and the ground then
    /// and a step later.
    step: i64,
    now: Ground,
    next: Option<Ground>,
    storms: StormCache,
}

impl GroundRun {
    /// The ground at `day` under `config`, between the steps either side.
    pub fn at(&mut self, config: &ClimateConfig, day: f64) -> Ground {
        if !day.is_finite() {
            return self.now;
        }
        let target = (day / STEP_DAYS).floor() as i64;
        let start = replay_start(config, target);
        let same = self.config.as_ref() == Some(config);
        if !same {
            self.storms.clear();
            self.config = Some(config.clone());
        }
        if !same || target < self.step || self.step < start {
            self.step = start;
            self.now = Ground::default();
            self.next = None;
        }
        while self.step < target {
            self.now = match self.next.take() {
                Some(next) => next,
                None => self
                    .now
                    .stepped(config, self.step as f64 * STEP_DAYS, &mut self.storms),
            };
            self.step += 1;
        }
        let next = *self.next.get_or_insert_with(|| {
            self.now
                .stepped(config, self.step as f64 * STEP_DAYS, &mut self.storms)
        });
        self.storms.trim(target_day(target) - 30);
        let t = (day / STEP_DAYS - target as f64).clamp(0.0, 1.0);
        self.now.mix(&next, t)
    }

    /// Each day's storm under the config last asked about.
    pub fn storms(&mut self) -> &mut StormCache {
        &mut self.storms
    }
}

fn target_day(step: i64) -> i64 {
    (step as f64 * STEP_DAYS).floor() as i64
}

#[cfg(test)]
#[path = "ground_tests.rs"]
mod tests;
