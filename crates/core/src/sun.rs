//! Where Lighting's `ClockTime` and `GeographicLatitude` put the sun, and
//! the time and latitude that put it in a given direction. The renderer's
//! sun (`scene::sun_direction`) is [`sun_direction`].
//!
//! The sun follows an equinox day: it rises due east (+X) at 6, is highest
//! at 12, toward the south (+Z) north of the equator, and sets due west at
//! 18. Lighting's `SunMode` Geographic places it by date, time and
//! place instead ([`solar_position`], NOAA's solar calculator).

/// The direction toward the sun (x, y, z, unit length) at `clock_time`
/// hours (wrapped into a day) and `latitude` degrees north of the equator.
pub fn sun_direction(clock_time: f64, latitude: f64) -> [f64; 3] {
    sun_direction_on(clock_time, latitude, 0.0)
}

/// [`sun_direction`] on a day whose sun stands `declination` degrees north
/// of the equator (Lighting's `SunDeclination`: 0 at the equinoxes, about
/// +23.4 in June): north of the equator a northern sun rises earlier,
/// climbs higher and sets later. The sun turns round the sky's pole, which
/// stands `latitude` degrees up toward the north (−Z), so with 0 this is
/// the equinox day exactly.
pub fn sun_direction_on(clock_time: f64, latitude: f64, declination: f64) -> [f64; 3] {
    let hour_angle = ((clock_time.rem_euclid(24.0) - 12.0) * 15.0).to_radians();
    let latitude = latitude.clamp(-90.0, 90.0).to_radians();
    let declination = declination.clamp(-90.0, 90.0).to_radians();
    let (along, toward_pole) = (declination.cos(), declination.sin());
    [
        -hour_angle.sin() * along,
        latitude.cos() * hour_angle.cos() * along + latitude.sin() * toward_pole,
        latitude.sin() * hour_angle.cos() * along - latitude.cos() * toward_pole,
    ]
}

/// How many hours after noon the sun sets (and before noon it rises) on a
/// day of `declination` at `latitude`, for the sun's middle at the
/// horizon: 6 at the equinoxes, 12 all day long (the midnight sun) and 0
/// all night long (the polar night).
pub fn half_day_hours(latitude: f64, declination: f64) -> f64 {
    let latitude = latitude.clamp(-90.0, 90.0).to_radians();
    let declination = declination.clamp(-90.0, 90.0).to_radians();
    let cos_hour = -(latitude.tan() * declination.tan());
    if cos_hour.is_nan() {
        // At a pole on an equinox the sun runs round the horizon.
        return 6.0;
    }
    cos_hour.clamp(-1.0, 1.0).acos().to_degrees() / 15.0
}

/// The `ClockTime` and `GeographicLatitude` whose sun is toward
/// `direction` (any length), or `None` for a direction at or below the
/// horizon, which no daytime sun has. The inverse of [`sun_direction`]:
/// the hour angle is how far east or west it stands, the latitude how far
/// the noon arc leans from straight up toward +Z.
pub fn time_of_day_for(direction: [f64; 3]) -> Option<(f64, f64)> {
    let [x, y, z] = direction;
    let length = (x * x + y * y + z * z).sqrt();
    if !length.is_finite() || length == 0.0 || y / length < 1e-3 {
        return None;
    }
    let along_arc = (y * y + z * z).sqrt();
    let hour_angle = (-x).atan2(along_arc).to_degrees();
    let latitude = z.atan2(y).to_degrees();
    Some((12.0 + hour_angle / 15.0, latitude))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new world's Lighting with `changes` set.
    fn lighting_with(changes: &[(&str, crate::Value)]) -> crate::World {
        let mut world = crate::World::new();
        let lighting = world.lighting();
        for (name, value) in changes {
            world.set_property(lighting, name, value.clone()).unwrap();
        }
        world
    }

    #[test]
    fn the_evening_clock_is_when_the_worlds_own_sun_is_that_low() {
        use crate::Value;
        let evening = |world: &crate::World, elevation| {
            evening_clock(world.get(world.lighting()).unwrap(), elevation)
        };
        // A new world's default day: an equinox at about 14° north, the sun
        // setting at 18:00 and 4° up at about 17:43.
        let world = lighting_with(&[]);
        let sunset = evening(&world, 0.0).unwrap();
        assert!((sunset - 18.0).abs() < 1e-3, "{sunset}");
        let low = evening(&world, 4.0).unwrap();
        let want = 12.0
            + ((4.0f64.to_radians().sin()) / crate::DEFAULT_LATITUDE.to_radians().cos())
                .acos()
                .to_degrees()
                / 15.0;
        assert!((low - want).abs() < 1e-3, "{low} {want}");
        // Further north in June the sun sets later and slower.
        let june = lighting_with(&[
            ("GeographicLatitude", Value::Number(52.0)),
            ("SunDeclination", Value::Number(23.4)),
        ]);
        let late = evening(&june, 4.0).unwrap();
        assert!(late > 19.5 && late < 20.5, "{late}");
        let at = june.get(june.lighting()).unwrap();
        let height = lighting_sun_at(at, late)[1].asin().to_degrees();
        assert!((height - 4.0).abs() < 1e-3, "{height}");
        // Where the sun never comes down that low, none.
        let midnight_sun = lighting_with(&[
            ("GeographicLatitude", Value::Number(80.0)),
            ("SunDeclination", Value::Number(23.4)),
        ]);
        assert_eq!(evening(&midnight_sun, 0.0), None);
    }

    #[test]
    fn the_time_of_day_for_a_suns_direction_puts_the_sun_back_there() {
        for (time, latitude) in [(10.52, -36.77), (6.5, 0.0), (12.0, 50.0), (17.2, 14.0)] {
            let (found_time, found_latitude) =
                time_of_day_for(sun_direction(time, latitude)).expect("a sun above the horizon");
            assert!((found_time - time).abs() < 1e-9, "{time} {found_time}");
            assert!(
                (found_latitude - latitude).abs() < 1e-9,
                "{latitude} {found_latitude}"
            );
        }
        assert_eq!(time_of_day_for([0.0, -1.0, 0.0]), None);
        assert_eq!(time_of_day_for([0.0; 3]), None);
    }
}

/// How Lighting places the sun (`Lighting.SunMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SunMode {
    /// The equinox day above ([`sun_direction`]): only `ClockTime` and
    /// `GeographicLatitude` count. Worlds saved before there was a choice
    /// keep it.
    #[default]
    Simple,
    /// The real sun for a date, time and place ([`solar_position`]), turned
    /// so the world's north is `NorthOffset` from −Z.
    Geographic,
}

impl SunMode {
    /// The mode an `Enum.SunMode` item names, or `None`.
    pub fn from_name(name: &str) -> Option<SunMode> {
        match name {
            "Simple" => Some(SunMode::Simple),
            "Geographic" => Some(SunMode::Geographic),
            _ => None,
        }
    }
}

/// A day of the calendar (the Gregorian one), as Lighting's `Date` holds
/// it: `"2026-06-21"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDate {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
    /// 1 to the month's length.
    pub day: u32,
}

/// The date `Lighting.Date` starts at: the March equinox, when the
/// geographic sun is nearest the simple one.
pub const DEFAULT_DATE: &str = "2026-03-20";

impl CalendarDate {
    /// Reads `YYYY-MM-DD` (spaces round it are ignored), or `None` for
    /// anything else, or a day the month doesn't have.
    pub fn parse(text: &str) -> Option<CalendarDate> {
        let mut parts = text.trim().splitn(3, '-');
        let year: i32 = parts.next()?.trim().parse().ok()?;
        let month: u32 = parts.next()?.trim().parse().ok()?;
        let day: u32 = parts.next()?.trim().parse().ok()?;
        let date = CalendarDate { year, month, day };
        ((1..=12).contains(&month) && (1..=date.days_in_month()).contains(&day)).then_some(date)
    }

    fn is_leap_year(self) -> bool {
        (self.year % 4 == 0 && self.year % 100 != 0) || self.year % 400 == 0
    }

    /// How many days the date's month has.
    pub fn days_in_month(self) -> u32 {
        match self.month {
            2 if self.is_leap_year() => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// The day of the year, 1 to 366.
    pub fn day_of_year(self) -> u32 {
        (1..self.month)
            .map(|month| CalendarDate { month, ..self }.days_in_month())
            .sum::<u32>()
            + self.day
    }

    /// The date `day` (1 to 365 or 366) days into `year`; past the year's
    /// end, its last day.
    pub fn from_day_of_year(year: i32, day: u32) -> CalendarDate {
        let mut date = CalendarDate {
            year,
            month: 1,
            day: 1,
        };
        let mut left = day.max(1);
        while date.month < 12 && left > date.days_in_month() {
            left -= date.days_in_month();
            date.month += 1;
        }
        date.day = left.min(date.days_in_month());
        date
    }

    /// The Julian day at 0:00 UTC of this date (Meeus, Astronomical
    /// Algorithms, chapter 7).
    fn julian_day(self) -> f64 {
        let (mut year, mut month) = (f64::from(self.year), f64::from(self.month));
        if month <= 2.0 {
            year -= 1.0;
            month += 12.0;
        }
        let century = (year / 100.0).floor();
        let leap = 2.0 - century + (century / 4.0).floor();
        (365.25 * (year + 4716.0)).floor()
            + (30.6001 * (month + 1.0)).floor()
            + f64::from(self.day)
            + leap
            - 1524.5
    }
}

impl std::fmt::Display for CalendarDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Where in the world, and which way is north: Lighting's
/// `GeographicLatitude`, `GeographicLongitude`, `TimeZone` and
/// `NorthOffset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Degrees north of the equator (south is negative).
    pub latitude: f64,
    /// Degrees east of Greenwich (west is negative).
    pub longitude: f64,
    /// Hours the clock is ahead of UTC (New York in winter is −5).
    pub time_zone: f64,
    /// Degrees north is turned from the world's −Z, clockwise seen from
    /// above (toward +X).
    pub north_offset: f64,
}

/// Where the sun is in the sky ([`solar_position`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolarPosition {
    /// Degrees clockwise from north, seen from above: 90 is east.
    pub azimuth: f64,
    /// Degrees above the horizon as it's seen, with the air's refraction.
    pub elevation: f64,
    /// Degrees above the horizon without refraction.
    pub true_elevation: f64,
    /// The sun's declination, in degrees.
    pub declination: f64,
    /// How far ahead of mean solar time the sun is, in minutes.
    pub equation_of_time: f64,
}

/// The sun's position at `clock_time` hours on the local clock of `place`
/// on `date`, by NOAA's solar calculator (after Meeus): within about 0.01°
/// of the NREL SPA for dates near today and places below the polar circles.
pub fn solar_position(date: CalendarDate, clock_time: f64, place: Place) -> SolarPosition {
    let utc_hours = clock_time - place.time_zone;
    let julian_day = date.julian_day() + utc_hours / 24.0;
    let century = (julian_day - 2_451_545.0) / 36_525.0;
    let mean_longitude =
        (280.466_46 + century * (36_000.769_83 + century * 0.000_303_2)).rem_euclid(360.0);
    let mean_anomaly = 357.529_11 + century * (35_999.050_29 - 0.000_153_7 * century);
    let eccentricity = 0.016_708_634 - century * (0.000_042_037 + 0.000_000_126_7 * century);
    let anomaly = mean_anomaly.to_radians();
    let centre = anomaly.sin() * (1.914_602 - century * (0.004_817 + 0.000_014 * century))
        + (2.0 * anomaly).sin() * (0.019_993 - 0.000_101 * century)
        + (3.0 * anomaly).sin() * 0.000_289;
    let node = (125.04 - 1934.136 * century).to_radians();
    let apparent_longitude =
        (mean_longitude + centre - 0.005_69 - 0.004_78 * node.sin()).to_radians();
    let mean_obliquity = 23.0
        + (26.0
            + (21.448 - century * (46.815 + century * (0.000_59 - century * 0.001_813))) / 60.0)
            / 60.0;
    let obliquity = (mean_obliquity + 0.002_56 * node.cos()).to_radians();
    let declination = (obliquity.sin() * apparent_longitude.sin()).asin();

    let y = (obliquity / 2.0).tan().powi(2);
    let longitude = mean_longitude.to_radians();
    let equation_of_time = 4.0
        * (y * (2.0 * longitude).sin() - 2.0 * eccentricity * anomaly.sin()
            + 4.0 * eccentricity * y * anomaly.sin() * (2.0 * longitude).cos()
            - 0.5 * y * y * (4.0 * longitude).sin()
            - 1.25 * eccentricity * eccentricity * (2.0 * anomaly).sin())
        .to_degrees();

    // Minutes into the day by the sun, then how far it is from noon.
    let solar_minutes =
        (utc_hours * 60.0 + equation_of_time + 4.0 * place.longitude).rem_euclid(1440.0);
    let hour_angle = (solar_minutes / 4.0 - 180.0).to_radians();
    let latitude = place.latitude.clamp(-90.0, 90.0).to_radians();
    let cos_zenith = (latitude.sin() * declination.sin()
        + latitude.cos() * declination.cos() * hour_angle.cos())
    .clamp(-1.0, 1.0);
    let zenith = cos_zenith.acos();
    let true_elevation = 90.0 - zenith.to_degrees();

    // From north, clockwise. At a pole or with the sun overhead it's any
    // way, so south (or north) does.
    let across = latitude.cos() * zenith.sin();
    let azimuth = if across.abs() < 1e-12 {
        if latitude > 0.0 { 180.0 } else { 0.0 }
    } else {
        let from_south = ((latitude.sin() * cos_zenith - declination.sin()) / across)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        if hour_angle > 0.0 {
            (from_south + 180.0).rem_euclid(360.0)
        } else {
            (540.0 - from_south).rem_euclid(360.0)
        }
    };

    SolarPosition {
        azimuth,
        elevation: true_elevation + refraction(true_elevation),
        true_elevation,
        declination: declination.to_degrees(),
        equation_of_time,
    }
}

/// How much the air lifts the sun at `elevation` degrees, in degrees
/// (NOAA's approximation, for average air).
fn refraction(elevation: f64) -> f64 {
    let seconds = if elevation > 85.0 {
        0.0
    } else if elevation > 5.0 {
        let tan = elevation.to_radians().tan();
        58.1 / tan - 0.07 / tan.powi(3) + 0.000_086 / tan.powi(5)
    } else if elevation > -0.575 {
        1735.0
            + elevation * (-518.2 + elevation * (103.5 + elevation * (-12.79 + elevation * 0.711)))
    } else {
        -20.772 / elevation.to_radians().tan()
    };
    seconds / 3600.0
}

/// The direction toward the sun (x, y, z, unit length) in a world where
/// north is `north_offset` degrees clockwise from −Z and east is to its
/// right: +X with no offset, as [`sun_direction`]'s.
pub fn direction_of(position: SolarPosition, north_offset: f64) -> [f64; 3] {
    let heading = (position.azimuth + north_offset).to_radians();
    let elevation = position.elevation.to_radians();
    [
        heading.sin() * elevation.cos(),
        elevation.sin(),
        -heading.cos() * elevation.cos(),
    ]
}

/// The direction toward the sun for Lighting's settings: [`sun_direction_on`]
/// `declination` in [`SunMode::Simple`], else the real sun on `date` (the default date
/// if it doesn't read) at `place`.
pub fn lighting_sun_direction(
    mode: SunMode,
    clock_time: f64,
    date: &str,
    place: Place,
    declination: f64,
) -> [f64; 3] {
    match mode {
        SunMode::Simple => sun_direction_on(clock_time, place.latitude, declination),
        SunMode::Geographic => {
            let date = CalendarDate::parse(date)
                .or_else(|| CalendarDate::parse(DEFAULT_DATE))
                .expect("the default date reads");
            direction_of(
                solar_position(date, clock_time.rem_euclid(24.0), place),
                place.north_offset,
            )
        }
    }
}

/// Points along the sun's path on `date` at `place`, one every `step`
/// hours from midnight, for drawing it: each the direction toward the sun
/// and its clock time. Points below the horizon are left out.
pub fn sun_path(date: CalendarDate, place: Place, step: f64) -> Vec<([f64; 3], f64)> {
    let step = if step.is_finite() && step > 0.0 {
        step
    } else {
        0.25
    };
    let count = (24.0 / step).ceil() as usize;
    (0..=count)
        .map(|i| (i as f64 * step).min(24.0))
        .filter_map(|time| {
            let position = solar_position(date, time, place);
            (position.elevation > 0.0).then(|| (direction_of(position, place.north_offset), time))
        })
        .collect()
}

/// The direction toward the sun that `lighting` (a Lighting) sets, from
/// its `SunMode`, `ClockTime`, `SunDeclination` (Simple), `Date`
/// (Geographic) and place; a setting missing or not
/// a finite number takes its default.
pub fn lighting_sun(lighting: &crate::Instance) -> [f64; 3] {
    let clock = match lighting.property("ClockTime") {
        Some(crate::Value::Number(value)) if value.is_finite() => *value,
        _ => crate::DEFAULT_CLOCK_TIME,
    };
    lighting_sun_at(lighting, clock)
}

/// The clock time on `lighting`'s own day and at its own place when its
/// sun, on its way down after its highest, stands `elevation` degrees over
/// the horizon (its middle, without the air's bending): the evening's
/// light at a height the same whatever the latitude, the date or the
/// `SunMode`. `None` where it never comes down that low (a midnight sun)
/// or never climbs that high (a polar night). For the Evening preset: on
/// a new world's default day the sun sets at 18:00, and the fixed 19:12 it
/// set until 2026-12-30 put it 17° under the horizon, in near night.
pub fn evening_clock(lighting: &crate::Instance, elevation: f64) -> Option<f64> {
    let height = |clock: f64| {
        lighting_sun_at(lighting, clock)[1]
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees()
    };
    // The day's highest sun, to a quarter of an hour, then the first time
    // after it that the sun is down to `elevation`.
    let steps = 96;
    let step = 24.0 / f64::from(steps);
    let highest = (0..steps)
        .map(|i| f64::from(i) * step)
        .max_by(|a, b| height(*a).total_cmp(&height(*b)))?;
    if height(highest) < elevation {
        return None;
    }
    let mut above = highest;
    let mut below = None;
    for i in 1..=steps {
        let clock = highest + f64::from(i) * step;
        if height(clock) < elevation {
            below = Some(clock);
            break;
        }
        above = clock;
    }
    let mut below = below?;
    for _ in 0..40 {
        let middle = 0.5 * (above + below);
        if height(middle) >= elevation {
            above = middle;
        } else {
            below = middle;
        }
    }
    Some((0.5 * (above + below)).rem_euclid(24.0))
}

/// [`lighting_sun`] at `clock_time` in place of its `ClockTime`.
pub fn lighting_sun_at(lighting: &crate::Instance, clock_time: f64) -> [f64; 3] {
    use crate::Value;
    let number = |name, default: f64| match lighting.property(name) {
        Some(Value::Number(value)) if value.is_finite() => *value,
        _ => default,
    };
    let mode = match lighting.property("SunMode") {
        Some(Value::EnumItem(item)) => SunMode::from_name(&item.item).unwrap_or_default(),
        _ => SunMode::Simple,
    };
    let date = match lighting.property("Date") {
        Some(Value::String(date)) => date.as_str(),
        _ => DEFAULT_DATE,
    };
    lighting_sun_direction(
        mode,
        clock_time,
        date,
        lighting_place(lighting),
        number("SunDeclination", 0.0),
    )
}

/// Lighting's place: its latitude, longitude, time zone and north.
pub fn lighting_place(lighting: &crate::Instance) -> Place {
    let number = |name, default: f64| match lighting.property(name) {
        Some(crate::Value::Number(value)) if value.is_finite() => *value,
        _ => default,
    };
    Place {
        latitude: number("GeographicLatitude", crate::DEFAULT_LATITUDE),
        longitude: number("GeographicLongitude", 0.0),
        time_zone: number("TimeZone", 0.0),
        north_offset: number("NorthOffset", 0.0),
    }
}

#[cfg(test)]
mod geographic_tests {
    use super::*;

    /// Reference positions from NREL's Solar Position Algorithm (pvlib
    /// 0.16.2 `spa_python`): local date and time, time zone, latitude,
    /// longitude, then azimuth, elevation without refraction and the
    /// equation of time in minutes.
    /// A date, then seven numbers: see [`REFERENCE`].
    type Reference = (&'static str, [f64; 7]);

    const REFERENCE: [Reference; 7] = [
        (
            "2026-06-21",
            [12.0, -7.0, 40.0, -105.0, 178.487, 73.432, -1.878],
        ),
        ("2026-12-21", [9.5, 0.0, 51.48, 0.0, 146.074, 8.343, 1.990]),
        (
            "2026-03-20",
            [15.75, 10.0, -33.87, 151.21, 290.769, 28.081, -7.510],
        ),
        (
            "2026-09-10",
            [6.25, 9.0, 35.68, 139.69, 91.209, 10.361, 2.805],
        ),
        (
            "2026-02-11",
            [12.0, 0.0, 0.0, 0.0, 166.004, 75.637, -14.172],
        ),
        (
            "2024-02-29",
            [17.0, -5.0, 40.71, -74.01, 253.032, 7.787, -12.310],
        ),
        (
            "2026-07-04",
            [19.5, -4.0, 64.84, -147.72, 211.663, 45.218, -4.527],
        ),
    ];

    #[test]
    fn the_sun_is_where_the_reference_algorithm_puts_it() {
        for (
            date,
            [
                time,
                time_zone,
                latitude,
                longitude,
                azimuth,
                elevation,
                minutes,
            ],
        ) in REFERENCE
        {
            let place = Place {
                latitude,
                longitude,
                time_zone,
                north_offset: 0.0,
            };
            let found = solar_position(CalendarDate::parse(date).unwrap(), time, place);
            assert!(
                (found.azimuth - azimuth).abs() < 0.1,
                "{date} {time}: azimuth {} not {azimuth}",
                found.azimuth
            );
            assert!(
                (found.true_elevation - elevation).abs() < 0.1,
                "{date} {time}: elevation {} not {elevation}",
                found.true_elevation
            );
            assert!(
                (found.equation_of_time - minutes).abs() < 0.2,
                "{date}: equation of time {} not {minutes}",
                found.equation_of_time
            );
            // The air lifts it a little, most near the horizon.
            assert!(found.elevation > found.true_elevation);
        }
    }

    #[test]
    fn dates_read_and_count_days() {
        let date = CalendarDate::parse(" 2024-02-29 ").unwrap();
        assert_eq!(date.to_string(), "2024-02-29");
        assert_eq!(date.day_of_year(), 60);
        assert_eq!(CalendarDate::parse("2026-02-29"), None, "not a leap year");
        assert_eq!(CalendarDate::parse("2026-13-01"), None);
        assert_eq!(CalendarDate::parse("June 21"), None);
        assert_eq!(
            CalendarDate::from_day_of_year(2026, 172).to_string(),
            "2026-06-21"
        );
        assert_eq!(
            CalendarDate::from_day_of_year(2026, 400).to_string(),
            "2026-12-31"
        );
        assert_eq!(
            CalendarDate::parse("2000-01-01").unwrap().julian_day(),
            2_451_544.5
        );
    }

    #[test]
    fn north_turns_the_sun_round_the_world_and_simple_mode_is_as_before() {
        let place = Place {
            latitude: 40.0,
            longitude: 0.0,
            time_zone: 0.0,
            north_offset: 0.0,
        };
        // At noon on the equinox, the real sun is south (+Z) as the simple
        // one, give or take the equation of time (about 7½ minutes, 2°).
        let noon = lighting_sun_direction(SunMode::Geographic, 12.0, DEFAULT_DATE, place, 0.0);
        let simple = sun_direction(12.0, 40.0);
        let gap: f64 = (0..3)
            .map(|i| (noon[i] - simple[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(gap < 0.05, "{noon:?} {simple:?}");
        // North turned a quarter toward +X: the noon sun is toward −X.
        let turned = lighting_sun_direction(
            SunMode::Geographic,
            12.0,
            DEFAULT_DATE,
            Place {
                north_offset: 90.0,
                ..place
            },
            0.0,
        );
        assert!(turned[0] < -0.6 && turned[2].abs() < 0.05, "{turned:?}");
        // A date that doesn't read is the default one.
        assert_eq!(
            lighting_sun_direction(SunMode::Geographic, 12.0, "soon", place, 0.0),
            noon
        );
        assert_eq!(
            lighting_sun_direction(SunMode::Simple, 9.0, "2026-06-21", place, 0.0),
            sun_direction(9.0, 40.0)
        );
    }

    #[test]
    fn a_northern_sun_rises_earlier_climbs_higher_and_sets_later() {
        // With no declination it's the equinox day, to the last bit.
        for (time, latitude) in [(6.0, 40.0), (9.5, -20.0), (12.0, 0.0), (17.25, 61.0)] {
            assert_eq!(
                sun_direction_on(time, latitude, 0.0),
                sun_direction(time, latitude)
            );
        }
        let june = |time| sun_direction_on(time, 45.0, 23.44);
        let december = |time| sun_direction_on(time, 45.0, -23.44);
        // Unit length all day.
        for time in [0.0, 4.0, 12.0, 19.5] {
            let [x, y, z] = june(time);
            assert!(((x * x + y * y + z * z).sqrt() - 1.0).abs() < 1e-12);
        }
        // Noon: 90 − 45 + 23.44 high in June, 90 − 45 − 23.44 in December.
        assert!((june(12.0)[1].asin().to_degrees() - 68.44).abs() < 1e-9);
        assert!((december(12.0)[1].asin().to_degrees() - 21.56).abs() < 1e-9);
        // Up at 6 in June (in the north-east), still down at 6 in December.
        let rise = june(6.0);
        assert!(rise[1] > 0.0 && rise[0] > 0.0 && rise[2] < 0.0, "{rise:?}");
        assert!(december(6.0)[1] < 0.0);
        // About 15½ hours of daylight in June, 8¾ in December, at 45°.
        let june_day = 2.0 * half_day_hours(45.0, 23.44);
        let december_day = 2.0 * half_day_hours(45.0, -23.44);
        assert!((june_day - 15.4).abs() < 0.1, "{june_day}");
        assert!((december_day - 8.6).abs() < 0.1, "{december_day}");
        assert_eq!(half_day_hours(45.0, 0.0), 6.0);
        // The sun is at the horizon at sunset.
        let set = sun_direction_on(12.0 + june_day / 2.0, 45.0, 23.44);
        assert!(set[1].abs() < 1e-9, "{set:?}");
        // Beyond the polar circle: the midnight sun and the polar night.
        assert_eq!(half_day_hours(75.0, 23.44), 12.0);
        assert_eq!(half_day_hours(75.0, -23.44), 0.0);
        assert_eq!(half_day_hours(-75.0, -23.44), 12.0);
        assert_eq!(half_day_hours(90.0, 0.0), 6.0);
    }

    #[test]
    fn the_sun_path_runs_east_to_west_above_the_horizon() {
        let place = Place {
            latitude: 51.48,
            longitude: 0.0,
            time_zone: 1.0,
            north_offset: 0.0,
        };
        let summer = sun_path(CalendarDate::parse("2026-06-21").unwrap(), place, 0.5);
        let winter = sun_path(CalendarDate::parse("2026-12-21").unwrap(), place, 0.5);
        assert!(summer.len() > 2 * winter.len() - 4, "longer days in summer");
        assert!(summer.iter().all(|(direction, _)| direction[1] > 0.0));
        let (first, last) = (summer[0].0, summer[summer.len() - 1].0);
        // London's June sun rises in the north-east and sets in the north-west.
        assert!(first[0] > 0.0 && first[2] < 0.0, "{first:?}");
        assert!(last[0] < 0.0 && last[2] < 0.0, "{last:?}");
    }
}
