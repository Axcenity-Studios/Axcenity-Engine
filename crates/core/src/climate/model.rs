//! The climate's maths, with no world in it: the calendar, temperature
//! and the storm schedule, each a pure function of the config, the seed
//! and the time, so any host, a script's forecast and the editor's preview
//! agree on them.

use super::{ClimateConfig, SeasonProfile};

/// Hours in a game day.
pub const HOURS: f64 = 24.0;

/// A seeded random number from 0 to 1 for `(key, salt)`: splitmix64 of
/// the three mixed, the same on every machine.
pub fn random(seed: u64, key: i64, salt: u64) -> f64 {
    let mut z = seed
        ^ (key as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// What each random draw is for, so draws for one key never repeat.
pub(super) mod salt {
    pub const FRONT: u64 = 1;
    pub const FRONT_FINE: u64 = 2;
    pub const STORM_ROLL: u64 = 3;
    pub const STORM_START: u64 = 4;
    pub const STORM_LENGTH: u64 = 5;
    pub const STORM_PEAK: u64 = 6;
    pub const GUSTS: u64 = 7;
    pub const SNOW_STORM: u64 = 8;
    pub const SNOW_YEAR: u64 = 9;
}

/// Ease in and out over 0 to 1.
pub fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth value noise from -1 to 1 over `x` (knots at whole numbers).
fn value_noise(seed: u64, x: f64, salt: u64) -> f64 {
    let knot = x.floor();
    let t = x - knot;
    let t = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let at = |k: f64| random(seed, k as i64, salt) * 2.0 - 1.0;
    at(knot) + (at(knot + 1.0) - at(knot)) * t
}

/// Where in its year a day falls: which season (0 spring to 3 winter),
/// how many days into it, and how far through it (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YearPlace {
    pub season: usize,
    pub into: f64,
    pub progress: f64,
}

impl ClimateConfig {
    /// Game days in a year: the four seasons' lengths.
    pub fn year_length(&self) -> f64 {
        self.seasons.iter().map(|season| season.length).sum()
    }

    /// Where `day` falls in its year (the year wraps; a negative day is
    /// in the year before).
    pub fn place(&self, day: f64) -> YearPlace {
        let mut into = day.rem_euclid(self.year_length());
        for (index, season) in self.seasons.iter().enumerate() {
            if into < season.length || index == 3 {
                let into = into.min(season.length);
                return YearPlace {
                    season: index,
                    into,
                    progress: (into / season.length).clamp(0.0, 1.0),
                };
            }
            into -= season.length;
        }
        unreachable!("the loop returns on the last season")
    }

    /// The season's values at `day`, eased into the season before and the
    /// one after over `TransitionDays` around each boundary (half on each
    /// side), so nothing jumps where one season gives way to the next.
    pub fn profile_at(&self, day: f64) -> SeasonProfile {
        let place = self.place(day);
        let here = self.seasons[place.season];
        let half = (self.transition_days * 0.5)
            .min(here.length * 0.5)
            .max(1e-6);
        let before = self.seasons[(place.season + 3) % 4];
        let after = self.seasons[(place.season + 1) % 4];
        if place.into < half {
            // From half and half at the boundary to all this season.
            let w = 0.5 + 0.5 * smoothstep(0.0, 1.0, place.into / half);
            before.mix(&here, w)
        } else if here.length - place.into < half {
            let w = 0.5 + 0.5 * smoothstep(0.0, 1.0, (here.length - place.into) / half);
            after.mix(&here, w)
        } else {
            here
        }
    }

    /// The day's mean low and high at `day`, with the cold and warm
    /// fronts passing over (seeded noise over `FrontDays`).
    pub fn lows_and_highs(&self, day: f64) -> (f64, f64) {
        let profile = self.profile_at(day);
        let front = self.front(day);
        (
            profile.min_temperature + front,
            profile.max_temperature + front,
        )
    }

    /// How far the fronts move the temperature at `day`, in degrees.
    pub fn front(&self, day: f64) -> f64 {
        if self.front_strength <= 0.0 {
            return 0.0;
        }
        let span = self.front_days.max(0.1);
        let broad = value_noise(self.seed, day / span, salt::FRONT);
        let fine = value_noise(self.seed, day / (span * 0.37), salt::FRONT_FINE);
        self.front_strength * (broad + 0.35 * fine) / 1.35
    }

    /// The air temperature at `day` (its fraction the time of day) at
    /// height 0, in degrees: the day's low at 06:00 and high at 15:00, the
    /// fronts on top, and a storm's cloud closing the gap between them.
    pub fn temperature(&self, day: f64) -> f64 {
        self.temperature_with(day, self.storm_at(day).as_ref())
    }

    /// [`Self::temperature`] with the storm going on at `day` already
    /// found.
    pub fn temperature_with(&self, day: f64, storm: Option<&Storm>) -> f64 {
        let (low, high) = self.lows_and_highs(day);
        let hour = day.rem_euclid(1.0) * HOURS;
        let warmth = diurnal(hour);
        let clear = low + (high - low) * warmth;
        let storm = storm.map_or(0.0, |storm| storm.envelope(day));
        let mean = (low + high) * 0.5;
        clear + (mean - clear) * 0.6 * storm
    }

    /// The temperature at `day` and `height` (studs above 0), colder up
    /// high by `LapseRate` degrees per 100 studs.
    pub fn temperature_at(&self, day: f64, height: f64) -> f64 {
        self.temperature(day) - self.lapse_rate * height / 100.0
    }

    /// What falls at temperature `degrees`: rain, sleet near freezing, or
    /// snow.
    pub fn phase(&self, degrees: f64) -> Phase {
        let band = self.sleet_band.max(0.0);
        if degrees > self.rain_snow_temperature + band {
            Phase::Rain
        } else if degrees >= self.rain_snow_temperature - band && band > 0.0 {
            Phase::Sleet
        } else {
            Phase::Snow
        }
    }

    /// The longest a storm can be in any season, in hours.
    fn longest_storm(&self) -> f64 {
        self.seasons
            .iter()
            .map(|season| season.storm_hours.0.max(season.storm_hours.1))
            .fold(0.0, f64::max)
    }

    /// The storm that rolled for whole day `day`, before the dry spells
    /// are kept: whether one does by the season's daily chance, when in
    /// the day it starts, how long it lasts and how hard it gets at its
    /// peak.
    fn rolled(&self, day: i64) -> Option<Storm> {
        let profile = self.profile_at(day as f64 + 0.5);
        if random(self.seed, day, salt::STORM_ROLL) >= profile.precipitation_chance {
            return None;
        }
        let start = day as f64 + random(self.seed, day, salt::STORM_START);
        let (shortest, longest) = ordered(profile.storm_hours);
        let hours = shortest + (longest - shortest) * random(self.seed, day, salt::STORM_LENGTH);
        let (weakest, strongest) = ordered(profile.intensity);
        let peak = weakest + (strongest - weakest) * random(self.seed, day, salt::STORM_PEAK);
        Some(Storm {
            start,
            end: start + hours.max(0.25) / HOURS,
            peak: peak.clamp(0.0, 1.0),
            dry_after: ordered(profile.dry_spell_hours),
        })
    }

    /// The storm that starts on whole day `day`, if one does (none when
    /// the climate doesn't drive the weather). Each day
    /// rolls its own; one that would start before the last one's dry spell
    /// (`DrySpellMinHours`) ends waits for it, and is dropped if that takes
    /// it past its day. A day with no storm once the last dry spell's
    /// `DrySpellMaxHours` is up gets one then. The schedule is worked out
    /// afresh from [`STORM_LOOKBACK`] days before, so a day's storm is the
    /// same whenever and however it's asked for.
    pub fn storm_of_day(&self, day: i64) -> Option<Storm> {
        if !self.drives_weather {
            // No weather, no storms.
            return None;
        }
        let mut previous: Option<Storm> = None;
        let mut today = None;
        for at in (day - STORM_LOOKBACK)..=day {
            let storm = match (self.rolled(at), previous) {
                (Some(mut storm), Some(before)) => {
                    let ready = before.end + before.dry_after.0 / HOURS;
                    if storm.start < ready {
                        let length = storm.end - storm.start;
                        storm.start = ready;
                        storm.end = ready + length;
                    }
                    (storm.start < (at + 1) as f64).then_some(storm)
                }
                (Some(storm), None) => Some(storm),
                (None, Some(before)) => {
                    // Too long dry: the drought breaks when it's due.
                    let longest_dry = before.dry_after.1;
                    let due = before.end + longest_dry / HOURS;
                    (longest_dry > 0.0 && due < (at + 1) as f64).then(|| {
                        let mut forced = self.forced(at);
                        let length = forced.end - forced.start;
                        forced.start = due.max(at as f64);
                        forced.end = forced.start + length;
                        forced
                    })
                }
                (None, None) => None,
            };
            if storm.is_some() {
                previous = storm;
            }
            today = storm;
        }
        today
    }

    /// The storms that start on days `first` to `last` (inclusive), in
    /// order.
    pub fn storms(&self, first: i64, last: i64) -> Vec<Storm> {
        (first..=last)
            .filter_map(|day| self.storm_of_day(day))
            .collect()
    }

    /// A storm for `day` whatever its chance said (a drought breaking).
    fn forced(&self, day: i64) -> Storm {
        let profile = self.profile_at(day as f64 + 0.5);
        let (shortest, longest) = ordered(profile.storm_hours);
        let hours = shortest + (longest - shortest) * random(self.seed, day, salt::STORM_LENGTH);
        let (weakest, strongest) = ordered(profile.intensity);
        let peak = weakest + (strongest - weakest) * random(self.seed, day, salt::STORM_PEAK);
        let start = day as f64;
        Storm {
            start,
            end: start + hours.max(0.25) / HOURS,
            peak: peak.clamp(0.0, 1.0),
            dry_after: ordered(profile.dry_spell_hours),
        }
    }

    /// The storm going on at `day`, if any.
    pub fn storm_at(&self, day: f64) -> Option<Storm> {
        self.storm_at_in(day, &mut |day| self.storm_of_day(day))
    }

    /// [`Self::storm_at`] with each day's storm from `storms` (such as a
    /// [`super::ground::StormCache`], so a long run doesn't work the same
    /// day's schedule out again and again).
    pub fn storm_at_in(
        &self,
        day: f64,
        storms: &mut dyn FnMut(i64) -> Option<Storm>,
    ) -> Option<Storm> {
        let today = day.floor() as i64;
        // A storm started up to its longest length (and a dry spell's
        // wait) ago may still be going.
        let back = (self.longest_storm() / HOURS).ceil() as i64 + 1;
        (today - back..=today)
            .rev()
            .filter_map(&mut *storms)
            .find(|storm| storm.start <= day && day < storm.end)
    }

    /// How hard rain or snow falls at `day` (0 to 1), and whether a storm
    /// is on, with a little gusting so it isn't flat.
    pub fn intensity(&self, storm: Option<&Storm>, day: f64) -> f64 {
        storm.map_or(0.0, |storm| {
            let gusts = value_noise(self.seed, day * HOURS * 0.5, salt::GUSTS);
            (storm.peak * storm.envelope(day) * (0.88 + 0.12 * gusts)).clamp(0.0, 1.0)
        })
    }
}

/// How many days before the asked ones the storm schedule is worked out
/// from, so a day's storm is the same however it's asked for.
pub const STORM_LOOKBACK: i64 = 21;

/// What falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Rain,
    Sleet,
    Snow,
}

impl Phase {
    /// `Enum.Precipitation`'s item.
    pub fn name(self) -> &'static str {
        match self {
            Phase::Rain => "Rain",
            Phase::Sleet => "Sleet",
            Phase::Snow => "Snow",
        }
    }
}

/// One storm: when it starts and ends (game days) and how hard it gets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storm {
    pub start: f64,
    pub end: f64,
    pub peak: f64,
    /// The dry spell after it (hours, shortest and longest; 0 longest is
    /// none).
    pub dry_after: (f64, f64),
}

impl Storm {
    /// How far into its strength the storm is at `day`: building over its
    /// first fifth, easing off over its last quarter.
    pub fn envelope(&self, day: f64) -> f64 {
        if day < self.start || day >= self.end {
            return 0.0;
        }
        let x = (day - self.start) / (self.end - self.start);
        smoothstep(0.0, 0.2, x) * (1.0 - smoothstep(0.75, 1.0, x))
    }

    /// Its length in hours.
    pub fn hours(&self) -> f64 {
        (self.end - self.start) * HOURS
    }
}

/// How warm the day is at `hour` (0 to 24), from 0 (its low, 06:00) to 1
/// (its high, 15:00): rising over nine hours, falling over fifteen.
pub fn diurnal(hour: f64) -> f64 {
    let hour = hour.rem_euclid(HOURS);
    if (6.0..15.0).contains(&hour) {
        0.5 - 0.5 * (std::f64::consts::PI * (hour - 6.0) / 9.0).cos()
    } else {
        let since = (hour - 15.0).rem_euclid(HOURS);
        0.5 + 0.5 * (std::f64::consts::PI * since / 15.0).cos()
    }
}

/// `(a, b)` low first.
fn ordered((a, b): (f64, f64)) -> (f64, f64) {
    if a <= b {
        (a.max(0.0), b.max(0.0))
    } else {
        (b.max(0.0), a.max(0.0))
    }
}
