//! The Climate's clock events (`docs/rendering/climate.md#scripts`):
//! `Sunrise`, `Sunset`, `DayStarted`, `SeasonChanged` and `YearStarted`,
//! found each frame from how the Climate's `Day` moved since the last.
//!
//! They're worked out from the Climate's properties (`Day` and the
//! outputs `SunriseTime`, `SunsetTime` and `DaylightHours`), not from the
//! climate step, so a device following a server fires them too, from the
//! values the server sends.

use axcenity_core::climate::{ClimateConfig, SEASON_NAMES, find_climate};
use axcenity_core::{EnumItem, InstanceId, Value, World};

/// The most a step of the clock may move for the times of day it passes
/// to fire: a longer one (a script setting `Day` far ahead, say) is a
/// jump, and only the new day, season or year fires.
const MOST_STEP_DAYS: f64 = 1.0;

/// One event to fire on a Climate, with its arguments.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ClockEvent {
    pub climate: InstanceId,
    pub event: &'static str,
    pub args: Vec<Value>,
}

/// What the Climate's clock did since the last frame: the events it
/// fires, and where it moved from and to (game days), for the
/// `GetTimeSignal` handlers.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ClockStep {
    pub events: Vec<ClockEvent>,
    pub moved: Option<(InstanceId, f64, f64)>,
}

/// Where the Climate's clock was last frame.
#[derive(Debug, Default)]
pub(crate) struct ClockWatch {
    last: Option<(InstanceId, f64)>,
}

/// Whether the clock passed `hour` (0 to 24) going from `from` to `to`
/// (game days, forward, at most a day): at `to` exactly counts, at `from`
/// doesn't, so a time is passed once.
pub(crate) fn passed(from: f64, to: f64, hour: f64) -> bool {
    if !(to > from && to - from <= MOST_STEP_DAYS && hour.is_finite()) {
        return false;
    }
    let at = hour.rem_euclid(24.0) / 24.0;
    (to - at).floor() > (from - at).floor()
}

fn number(world: &World, id: InstanceId, name: &str) -> Option<f64> {
    world
        .get(id)?
        .property(name)
        .and_then(Value::as_number)
        .filter(|value| value.is_finite())
}

impl ClockWatch {
    /// The events the Climate's clock fires since the last call: the new
    /// day (with its year and day of the year), sunrise and sunset, the
    /// new season (with it) and the new year (with it), in that order.
    /// The first call, a new Climate or none fire nothing.
    pub(crate) fn step(&mut self, world: &World) -> ClockStep {
        let Some(climate) = find_climate(world) else {
            self.last = None;
            return ClockStep::default();
        };
        let Some(now) = number(world, climate, "Day") else {
            return ClockStep::default();
        };
        let last = self.last.replace((climate, now));
        let Some(before) = last.and_then(|(id, day)| (id == climate).then_some(day)) else {
            return ClockStep::default();
        };
        if now == before {
            return ClockStep::default();
        }
        let config = ClimateConfig::read(world, climate);
        let (was, is) = (config.calendar(before), config.calendar(now));
        let mut events = Vec::new();
        let mut fire = |event, args| {
            events.push(ClockEvent {
                climate,
                event,
                args,
            })
        };
        if now.floor() != before.floor() {
            fire(
                "DayStarted",
                vec![
                    Value::Number(is.year as f64),
                    Value::Number(is.day_of_year as f64),
                ],
            );
        }
        let daylight = number(world, climate, "DaylightHours").unwrap_or(12.0);
        // No sunrise in a polar night, no sunset under the midnight sun.
        if daylight > 0.0 && daylight < 24.0 {
            for (event, name) in [("Sunrise", "SunriseTime"), ("Sunset", "SunsetTime")] {
                if let Some(hour) = number(world, climate, name)
                    && passed(before, now, hour)
                {
                    fire(event, Vec::new());
                }
            }
        }
        if (was.year, was.season) != (is.year, is.season) {
            fire(
                "SeasonChanged",
                vec![Value::EnumItem(EnumItem {
                    enum_name: "Season".to_owned(),
                    item: SEASON_NAMES[is.season].to_owned(),
                })],
            );
        }
        if was.year != is.year {
            fire("YearStarted", vec![Value::Number(is.year as f64)]);
        }
        ClockStep {
            events,
            moved: Some((climate, before, now)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_passed_once_going_forward_within_a_day() {
        // 06:00 is a quarter of a day.
        assert!(passed(0.2, 0.3, 6.0));
        assert!(passed(0.2, 0.25, 6.0));
        assert!(!passed(0.25, 0.3, 6.0));
        assert!(!passed(0.3, 0.2, 6.0));
        // Past midnight, on the next day.
        assert!(passed(0.9, 1.1, 0.0));
        assert!(passed(3.9, 4.3, 6.0));
        assert!(!passed(3.9, 4.2, 6.0));
        // A jump is no passing.
        assert!(!passed(0.2, 3.0, 6.0));
        assert!(!passed(0.2, 0.3, f64::NAN));
    }
}
