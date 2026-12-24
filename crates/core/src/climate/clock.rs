//! The climate's clock: how fast real time runs the game's day and night,
//! when the sun rises and sets, and where the sun stands in each season
//! (`docs/rendering/climate.md#day-and-night`).
//!
//! A full 24-hour day takes `DayLength` real seconds at an even pace, so
//! daytime and night each take their share of it: a summer day with 15
//! hours of sun spends 15/24 of `DayLength` in daylight. `DaytimeScale`
//! and `NightScale` stretch one or the other (2 lasts twice as long), and
//! `EndlessDay` and `EndlessNight` hold the clock at noon or midnight. With
//! `SeasonalDaylight`, the sun follows the calendar as it does on Earth:
//! highest and longest-lasting in midsummer, lowest and shortest in
//! midwinter, from Lighting's latitude.

use super::model::{HOURS, YearPlace};
use crate::sun::{self, CalendarDate, SunMode};
use crate::{Instance, Value};

/// How far the Earth's axis leans, in degrees: the sun's declination at
/// the solstices.
pub const AXIAL_TILT: f64 = 23.44;

/// The longest a stretch may make daytime or night (and the shortest is
/// its inverse), so a frame's arithmetic stays finite.
pub const MOST_SCALE: f64 = 1000.0;

/// How a Climate runs its clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockConfig {
    /// Real seconds a full 24-hour day takes at an even pace.
    pub day_length: f64,
    /// How many times longer daytime and night last than at an even pace.
    pub daytime_scale: f64,
    pub night_scale: f64,
    /// Whether the clock stops at noon (daytime) or midnight (night).
    pub endless_day: bool,
    pub endless_night: bool,
    /// Whether the sun follows the seasons.
    pub seasonal_daylight: bool,
}

impl Default for ClockConfig {
    fn default() -> Self {
        ClockConfig {
            day_length: 1200.0,
            daytime_scale: 1.0,
            night_scale: 1.0,
            endless_day: false,
            endless_night: false,
            seasonal_daylight: true,
        }
    }
}

/// One day's sun on the clock: when it's highest and how long it's up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunDay {
    /// The clock hour the sun is highest (12 for the simple sun).
    pub noon: f64,
    /// Hours from noon to sunset (and from sunrise to noon): 0 to 12.
    pub half_day: f64,
}

impl SunDay {
    /// The equinox day: up from 6 to 18.
    pub const EQUINOX: SunDay = SunDay {
        noon: 12.0,
        half_day: 6.0,
    };

    /// The clock hour the sun rises (it may be before 0 or the day's
    /// noon − 12 when it never sets).
    pub fn sunrise(&self) -> f64 {
        (self.noon - self.half_day).rem_euclid(HOURS)
    }

    /// The clock hour it sets.
    pub fn sunset(&self) -> f64 {
        (self.noon + self.half_day).rem_euclid(HOURS)
    }

    /// Hours of daylight: 24 all day long, 0 all night long.
    pub fn daylight_hours(&self) -> f64 {
        2.0 * self.half_day
    }

    /// Whether the sun is up at `hour`: from sunrise up to (not at)
    /// sunset.
    pub fn is_daytime(&self, hour: f64) -> bool {
        if self.half_day >= HOURS * 0.5 {
            return true;
        }
        let from_noon = (hour - self.noon + HOURS * 0.5).rem_euclid(HOURS) - HOURS * 0.5;
        from_noon >= -self.half_day && from_noon < self.half_day
    }
}

/// The sun's declination in degrees at `place` in the climate's year,
/// for a world at `latitude`: none in mid-spring and mid-autumn, the
/// whole [`AXIAL_TILT`] toward the world's own pole in midsummer and away
/// from it in midwinter (so south of the equator, a Climate's summer is
/// still its long days).
pub fn seasonal_declination(place: YearPlace, latitude: f64) -> f64 {
    let hemisphere = if latitude < 0.0 { -1.0 } else { 1.0 };
    hemisphere * AXIAL_TILT * (std::f64::consts::TAU * (year_turn(place) - 0.125)).sin()
}

/// How far through its year `place` is, 0 to 1, with each season a
/// quarter whatever its length (midsummer is 0.375).
pub fn year_turn(place: YearPlace) -> f64 {
    (place.season as f64 + place.progress.clamp(0.0, 1.0)) / 4.0
}

/// The calendar date the Geographic sun takes for `place` in `year`
/// (Lighting's Date's): midsummer is 21 June north of the equator and
/// 21 December south of it.
pub fn seasonal_date(place: YearPlace, latitude: f64, year: i32) -> CalendarDate {
    const MIDSUMMER: f64 = 172.0;
    const YEAR: f64 = 365.0;
    let hemisphere = if latitude < 0.0 { YEAR * 0.5 } else { 0.0 };
    // Days from 1 January, from 0.
    let day = (MIDSUMMER - 1.0 + hemisphere + (year_turn(place) - 0.375) * YEAR).rem_euclid(YEAR);
    CalendarDate::from_day_of_year(year, day.floor() as u32 + 1)
}

/// What the seasons set on Lighting for its sun: the simple sun's
/// `SunDeclination`, or the geographic sun's `Date`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SeasonSun {
    Declination(f64),
    Date(CalendarDate),
}

fn sun_mode(lighting: &Instance) -> SunMode {
    match lighting.property("SunMode") {
        Some(Value::EnumItem(item)) => SunMode::from_name(&item.item).unwrap_or_default(),
        _ => SunMode::Simple,
    }
}

fn lighting_date(lighting: &Instance) -> CalendarDate {
    match lighting.property("Date") {
        Some(Value::String(date)) => CalendarDate::parse(date),
        _ => None,
    }
    .or_else(|| CalendarDate::parse(sun::DEFAULT_DATE))
    .expect("the default date reads")
}

/// What `place` in the climate's year sets on `lighting` (a Lighting) for
/// its sun mode: a declination ([`seasonal_declination`]) or a date in
/// its Date's year ([`seasonal_date`]).
pub fn season_sun(lighting: &Instance, place: YearPlace) -> SeasonSun {
    let latitude = sun::lighting_place(lighting).latitude;
    match sun_mode(lighting) {
        SunMode::Simple => SeasonSun::Declination(seasonal_declination(place, latitude)),
        SunMode::Geographic => {
            SeasonSun::Date(seasonal_date(place, latitude, lighting_date(lighting).year))
        }
    }
}

/// The sun's day that `lighting` (a Lighting) sets now: from its latitude
/// and `SunDeclination` for the simple sun, or its Date and place for the
/// geographic one.
pub fn lighting_sun_day(lighting: &Instance) -> SunDay {
    sun_day_with(lighting, None)
}

/// [`lighting_sun_day`] with `season`'s declination or date in place of
/// the Lighting's own (`None`: its own).
pub fn sun_day_with(lighting: &Instance, season: Option<SeasonSun>) -> SunDay {
    let place = sun::lighting_place(lighting);
    match (sun_mode(lighting), season) {
        (SunMode::Simple, season) => {
            let declination = match (season, lighting.property("SunDeclination")) {
                (Some(SeasonSun::Declination(declination)), _) => declination,
                (_, Some(Value::Number(value))) if value.is_finite() => *value,
                _ => 0.0,
            };
            SunDay {
                noon: 12.0,
                half_day: sun::half_day_hours(place.latitude, declination),
            }
        }
        (SunMode::Geographic, season) => {
            let date = match season {
                Some(SeasonSun::Date(date)) => date,
                _ => lighting_date(lighting),
            };
            let position = sun::solar_position(date, 12.0, place);
            // Solar noon on the local clock: the time zone's meridian
            // against the place's, and the equation of time.
            let noon =
                12.0 + place.time_zone - place.longitude / 15.0 - position.equation_of_time / 60.0;
            SunDay {
                noon: noon.rem_euclid(HOURS),
                half_day: sun::half_day_hours(place.latitude, position.declination),
            }
        }
    }
}

impl ClockConfig {
    /// Real seconds daytime and night take today, at `sun`'s day: `None`
    /// for one that never ends (or never comes).
    pub fn real_seconds(&self, sun: &SunDay) -> (Option<f64>, Option<f64>) {
        let hour = self.day_length / HOURS;
        let day = sun.daylight_hours();
        let night = HOURS - day;
        let length = |hours: f64, scale: f64, endless: bool| {
            (hours > 0.0 && !endless).then_some(hours * hour * scale)
        };
        (
            length(day, self.daytime_scale, self.endless_day),
            length(night, self.night_scale, self.endless_night),
        )
    }

    /// The game day `seconds` real seconds after `day`, with daytime and
    /// night each at their own pace and an endless one holding the clock
    /// at noon or midnight. Crossing sunrise or sunset within the step
    /// changes pace there.
    pub fn advance(&self, day: f64, seconds: f64, sun: &SunDay) -> f64 {
        if !(seconds.is_finite() && seconds > 0.0 && day.is_finite()) {
            return day;
        }
        // Game hours a real second at an even pace.
        let even = HOURS / self.day_length.max(1e-6);
        let mut day = day;
        let mut left = seconds;
        // Each pass runs to the next change of pace or hold; a step at
        // most crosses a few of them.
        for _ in 0..8 {
            let hour = day.rem_euclid(1.0) * HOURS;
            let daytime = sun.is_daytime(hour);
            let (scale, endless, edge, hold) = if daytime {
                (self.daytime_scale, self.endless_day, sun.sunset(), sun.noon)
            } else {
                (
                    self.night_scale,
                    self.endless_night,
                    sun.sunrise(),
                    sun.noon + HOURS * 0.5,
                )
            };
            let until = |to: f64| {
                let hours = (to - hour).rem_euclid(HOURS);
                // Just past a point by rounding is at it.
                if hours > HOURS - 1e-7 { 0.0 } else { hours }
            };
            let to_hold = endless.then(|| until(hold));
            if to_hold.is_some_and(|hours| hours <= 1e-9) {
                return day;
            }
            // Sunset never comes on a day the sun doesn't set (nor sunrise
            // in a polar night).
            let never = if daytime {
                sun.half_day >= HOURS * 0.5
            } else {
                sun.half_day <= 0.0
            };
            let to_edge = if never { f64::INFINITY } else { until(edge) };
            let rate = even / scale.clamp(1.0 / MOST_SCALE, MOST_SCALE);
            let (target, holds) = match to_hold {
                Some(hold) if hold <= to_edge => (hold, true),
                _ => (to_edge.max(1e-9), false),
            };
            let needs = target / rate;
            if needs >= left {
                return day + left * rate / HOURS;
            }
            day += target / HOURS;
            left -= needs;
            if holds {
                return day;
            }
        }
        day
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock() -> ClockConfig {
        ClockConfig {
            day_length: 24.0 * 60.0,
            ..ClockConfig::default()
        }
    }

    /// Real seconds `config` takes from `from` to `to` hours (game), in
    /// frames of a 60th of a second.
    fn seconds_between(config: &ClockConfig, sun: &SunDay, from: f64, to: f64) -> f64 {
        let mut day = from / HOURS;
        let mut seconds = 0.0;
        while day < to / HOURS {
            day = config.advance(day, 1.0 / 60.0, sun);
            seconds += 1.0 / 60.0;
            assert!(seconds < 1e6, "the clock stopped at {day}");
        }
        seconds
    }

    #[test]
    fn at_an_even_pace_a_day_takes_its_length_and_an_hour_its_share() {
        let config = clock();
        // A minute a game hour.
        let after = config.advance(0.25, 60.0, &SunDay::EQUINOX);
        assert!((after - (0.25 + 1.0 / 24.0)).abs() < 1e-12, "{after}");
        let whole = config.advance(0.25, 24.0 * 60.0, &SunDay::EQUINOX);
        assert!((whole - 1.25).abs() < 1e-9, "{whole}");
        // Nothing for no time, or time going back.
        assert_eq!(config.advance(0.3, 0.0, &SunDay::EQUINOX), 0.3);
        assert_eq!(config.advance(0.3, -5.0, &SunDay::EQUINOX), 0.3);
    }

    #[test]
    fn a_longer_daytime_slows_only_the_hours_the_sun_is_up() {
        let config = ClockConfig {
            daytime_scale: 2.0,
            night_scale: 0.5,
            ..clock()
        };
        let sun = SunDay::EQUINOX;
        // Daytime's 12 hours take 24 minutes, night's 6 minutes.
        assert!((seconds_between(&config, &sun, 6.0, 18.0) - 1440.0).abs() < 0.1);
        assert!((seconds_between(&config, &sun, 18.0, 30.0) - 360.0).abs() < 0.1);
        assert_eq!(config.real_seconds(&sun), (Some(1440.0), Some(360.0)));
        // A single big step across sunset changes pace there: the half
        // hour of daytime left at 17:30 takes a minute, then the next
        // minute runs two hours of night.
        let after = config.advance(17.5 / 24.0, 120.0, &sun);
        let hours = after * 24.0;
        assert!((hours - 20.0).abs() < 1e-9, "{hours}");
    }

    #[test]
    fn an_endless_day_holds_the_clock_at_noon_and_an_endless_night_at_midnight() {
        let sun = SunDay::EQUINOX;
        let day = ClockConfig {
            endless_day: true,
            ..clock()
        };
        // From the night before, it runs on to noon and stays there.
        let mut at = 0.9;
        for _ in 0..200 {
            at = day.advance(at, 60.0, &sun);
        }
        assert!((at - 1.5).abs() < 1e-12, "{at}");
        assert!((day.advance(at, 600.0, &sun) - at).abs() < 1e-12);
        assert_eq!(day.real_seconds(&sun).0, None);
        let night = ClockConfig {
            endless_night: true,
            ..clock()
        };
        let mut at = 0.5;
        for _ in 0..200 {
            at = night.advance(at, 60.0, &sun);
        }
        assert!((at - 1.0).abs() < 1e-12, "{at}");
    }

    #[test]
    fn the_seasons_lengthen_summer_days_and_shorten_winter_ones() {
        let place = |season, progress| YearPlace {
            season,
            into: 0.0,
            progress,
        };
        // None in mid-spring and mid-autumn, the whole tilt in midsummer.
        assert!(seasonal_declination(place(0, 0.5), 45.0).abs() < 1e-9);
        assert!((seasonal_declination(place(1, 0.5), 45.0) - AXIAL_TILT).abs() < 1e-9);
        assert!((seasonal_declination(place(3, 0.5), 45.0) + AXIAL_TILT).abs() < 1e-9);
        assert!(seasonal_declination(place(2, 0.5), 45.0).abs() < 1e-9);
        // South of the equator, summer is still the long days.
        assert!((seasonal_declination(place(1, 0.5), -33.0) + AXIAL_TILT).abs() < 1e-9);
        let summer = sun::half_day_hours(45.0, seasonal_declination(place(1, 0.5), 45.0));
        let south = sun::half_day_hours(-33.0, seasonal_declination(place(1, 0.5), -33.0));
        assert!(summer > 7.5 && south > 6.8, "{summer} {south}");
        // The geographic sun's date follows the same year.
        assert_eq!(
            seasonal_date(place(1, 0.5), 45.0, 2026).to_string(),
            "2026-06-21"
        );
        assert_eq!(
            seasonal_date(place(3, 0.5), 45.0, 2026).to_string(),
            "2026-12-20"
        );
        assert_eq!(
            seasonal_date(place(1, 0.5), -33.0, 2026).to_string(),
            "2026-12-20"
        );
    }

    #[test]
    fn the_midnight_sun_never_sets_and_the_polar_night_never_rises() {
        let config = clock();
        let up = SunDay {
            noon: 12.0,
            half_day: 12.0,
        };
        assert!(up.is_daytime(0.0) && up.is_daytime(23.9));
        assert_eq!(config.real_seconds(&up), (Some(1440.0), None));
        let after = config.advance(0.25, 60.0, &up);
        assert!((after - (0.25 + 1.0 / 24.0)).abs() < 1e-12);
        let down = SunDay {
            noon: 12.0,
            half_day: 0.0,
        };
        assert!(!down.is_daytime(12.0));
        assert_eq!(config.real_seconds(&down), (None, Some(1440.0)));
        // An endless day in a polar night has no noon to reach: it runs on.
        let endless = ClockConfig {
            endless_day: true,
            ..clock()
        };
        let after = endless.advance(0.25, 60.0, &down);
        assert!(after > 0.25);
    }

    #[test]
    fn sunrise_and_sunset_are_where_the_sun_crosses_the_horizon() {
        let sun = SunDay {
            noon: 12.0,
            half_day: sun::half_day_hours(45.0, AXIAL_TILT),
        };
        let rise = sun.sunrise();
        let set = sun.sunset();
        assert!((rise + set - 24.0).abs() < 1e-9);
        assert!(sun::sun_direction_on(rise, 45.0, AXIAL_TILT)[1].abs() < 1e-9);
        assert!(sun.is_daytime(rise + 1e-9) && !sun.is_daytime(set + 1e-9));
        assert!(!sun.is_daytime(rise - 1e-6) && sun.is_daytime(set - 1e-6));
        assert!(sun.is_daytime(12.0) && !sun.is_daytime(0.0));
    }
}
