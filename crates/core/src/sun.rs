//! Where Lighting's `ClockTime` and `GeographicLatitude` put the sun, and
//! the time and latitude that put it in a given direction. The renderer's
//! sun (`scene::sun_direction`) is [`sun_direction`].
//!
//! The sun follows an equinox day: it rises due east (+X) at 6, is highest
//! at 12, toward the south (+Z) north of the equator, and sets due west at
//! 18.

/// The direction toward the sun (x, y, z, unit length) at `clock_time`
/// hours (wrapped into a day) and `latitude` degrees north of the equator.
pub fn sun_direction(clock_time: f64, latitude: f64) -> [f64; 3] {
    let hour_angle = ((clock_time.rem_euclid(24.0) - 12.0) * 15.0).to_radians();
    let latitude = latitude.clamp(-90.0, 90.0).to_radians();
    [
        -hour_angle.sin(),
        latitude.cos() * hour_angle.cos(),
        latitude.sin() * hour_angle.cos(),
    ]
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
