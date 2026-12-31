//! When a line's trains are where: one timetable from the line's route,
//! top speed and wait at stops, on the clock every device shares
//! (`signal_clock`, seconds since 1970), so a line's trains and its
//! stations' arrival boards never disagree, and nothing is sent between
//! devices to keep them together.
//!
//! A train runs the whole route round and round: from each stop to the
//! next it speeds up and slows down at [`EASE`] (as a Train does), and
//! waits `stop_secs` at each stop, its turn back at a turn-back line's
//! ends included. The line's trains are spaced evenly round it, as many
//! as it needs to come about every `every` minutes ([`vehicles_needed`];
//! one on single track), so train `k` is where the first was `k`
//! headways ago.

use super::route::Route;
use super::{LineSettings, vehicles_needed};

/// Metres per second a train gains or loses each second, starting and
/// stopping.
pub const EASE: f64 = 0.9;

/// Where a train is in its round of the route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Which leg of the route it's on.
    pub leg: usize,
    /// Flat units along that leg's line.
    pub along: f64,
    /// The stop of the leg (its place in the leg's stops) it's standing
    /// at, doors open, if it is.
    pub standing: Option<usize>,
}

/// When a train comes to and leaves each stop of each leg, seconds into
/// its round.
#[derive(Clone, Debug, PartialEq)]
struct LegTimes {
    arrive: Vec<f64>,
    leave: Vec<f64>,
    /// When it reaches the leg's end (the next leg's start; on a loop,
    /// the first stop again).
    end: f64,
    /// Each stop's place along the leg, the leg's length, and where its
    /// round starts along it (a loop's first stop; else 0).
    alongs: Vec<f64>,
    length: f64,
    first: f64,
}

/// A line's timetable.
#[derive(Clone, Debug, PartialEq)]
pub struct LineTimetable {
    legs: Vec<LegTimes>,
    /// Seconds once round the route.
    pub period: f64,
    /// How many trains run it, and the seconds between one and the next.
    pub trains: usize,
    pub headway: f64,
    /// Seconds a train waits at each stop.
    pub wait: f64,
    /// Top speed and how fast it eases, units a second (and a second).
    speed: f64,
    rate: f64,
}

impl LineTimetable {
    pub fn new(route: &Route, settings: &LineSettings) -> Option<LineTimetable> {
        if route.legs.is_empty() {
            return None;
        }
        let speed = (settings.speed_kmh / 3.6).max(0.5) / 0.35;
        let rate = EASE / 0.35;
        let wait = settings.stop_secs.max(0.0);
        // Half its trains' length, for where their front stands at a stop.
        let half = settings.cars as f64 * crate::rail::stock::CAR_SPACING / 0.35 / 2.0;
        let mut table = LineTimetable {
            legs: Vec::new(),
            period: 0.0,
            trains: 1,
            headway: 0.0,
            wait,
            speed,
            rate,
        };
        let mut t = 0.0;
        for leg in &route.legs {
            let length = leg.alongs.last().copied().unwrap_or(0.0);
            let alongs: Vec<f64> = leg.stops.iter().map(|s| s.along).collect();
            // A loop's round starts at its first stop; a turn-back leg's
            // at its line's start, which is its first stop.
            let first = if route.looped {
                alongs.first().copied().unwrap_or(0.0)
            } else {
                0.0
            };
            let mut times = LegTimes {
                arrive: Vec::new(),
                leave: Vec::new(),
                end: 0.0,
                alongs: alongs.clone(),
                length,
                first,
            };
            let mut at = first;
            let mut waited = wait;
            for (k, &along) in alongs.iter().enumerate() {
                t += table.run_seconds((along - at).max(0.0));
                times.arrive.push(t);
                // Longer before a level crossing just past the stop, until
                // its gates are down (the times after it later with it).
                let next = alongs.get(k + 1).copied().unwrap_or(length);
                let hold = crate::crossing_gates::hold_before(
                    &leg.level_crossings,
                    (along, next),
                    half,
                    (speed, rate),
                );
                waited = wait.max(hold);
                t += waited;
                times.leave.push(t);
                at = along;
            }
            // On a turn-back leg whose last stop is its end, that stop's
            // wait is the next leg's first (turning back). A bus calls at
            // its last stop, then drives on round to the next leg's first,
            // across the road, and waits at both.
            let last_at_end = alongs.last().is_some_and(|&a| a >= length - 1e-6);
            if !route.looped && last_at_end {
                t -= waited;
                if let Some(last) = times.leave.last_mut() {
                    *last = t;
                }
            }
            // On round to the leg's end, and on a loop past it to the
            // first stop again.
            t += table.run_seconds((length - at).max(0.0) + first);
            times.end = t;
            table.legs.push(times);
        }
        table.period = table.legs.last().map_or(0.0, |l| l.end).max(1.0);
        table.trains = if route.single_track {
            1
        } else {
            vehicles_needed(table.period, settings.every)
        };
        table.headway = table.period / table.trains as f64;
        Some(table)
    }

    /// Seconds to run `distance` units from a stand to a stand.
    fn run_seconds(&self, distance: f64) -> f64 {
        let (v, a) = (self.speed, self.rate);
        if distance <= 0.0 {
            0.0
        } else if distance >= v * v / a {
            distance / v + v / a
        } else {
            2.0 * (distance / a).sqrt()
        }
    }

    /// How far it's gone `t` seconds into a run of `distance` units.
    fn run_distance(&self, distance: f64, t: f64) -> f64 {
        let (v, a) = (self.speed, self.rate);
        let seconds = self.run_seconds(distance);
        let t = t.clamp(0.0, seconds);
        let speeding = (v / a).min(seconds / 2.0);
        let top = a * speeding;
        if t < speeding {
            a * t * t / 2.0
        } else if t > seconds - speeding {
            distance - a * (seconds - t).powi(2) / 2.0
        } else {
            top * speeding / 2.0 + top * (t - speeding)
        }
        .clamp(0.0, distance)
    }

    /// Seconds into its round train `train` is `now` (seconds of the
    /// shared clock).
    pub fn phase(&self, train: usize, now: f64) -> f64 {
        (now - train as f64 * self.headway).rem_euclid(self.period)
    }

    /// Where a train is `phase` seconds into its round.
    pub fn place(&self, phase: f64) -> Place {
        let phase = phase.rem_euclid(self.period);
        let mut start = 0.0;
        for (leg, times) in self.legs.iter().enumerate() {
            let mut from = times.first;
            for k in 0..times.arrive.len() {
                if phase < times.arrive[k] {
                    let along = from + self.run_distance(times.alongs[k] - from, phase - start);
                    return Place {
                        leg,
                        along,
                        standing: None,
                    };
                }
                if phase < times.leave[k] {
                    return Place {
                        leg,
                        along: times.alongs[k],
                        standing: Some(k),
                    };
                }
                start = times.leave[k];
                from = times.alongs[k];
            }
            if phase < times.end || leg + 1 == self.legs.len() {
                let tail = (times.length - from).max(0.0) + times.first;
                let along = from + self.run_distance(tail, phase - start);
                // A loop comes round past its line's end to its start.
                let along = if along > times.length && times.length > 0.0 {
                    along - times.length
                } else {
                    along.min(times.length)
                };
                return Place {
                    leg,
                    along,
                    standing: None,
                };
            }
            start = times.end;
        }
        Place {
            leg: 0,
            along: 0.0,
            standing: None,
        }
    }

    /// When a train comes to and leaves each stop, seconds into its
    /// round: (leg, stop of the leg, arrives, leaves), leg by leg in
    /// order. A turn-back leg's last stop leaves as it arrives: it waits
    /// as the next leg's first.
    pub fn stop_times(&self) -> impl Iterator<Item = (usize, usize, f64, f64)> + '_ {
        self.legs.iter().enumerate().flat_map(|(leg, times)| {
            (0..times.arrive.len()).map(move |k| (leg, k, times.arrive[k], times.leave[k]))
        })
    }

    /// Seconds from `now` until the next of the line's trains comes to
    /// stop `stop` of leg `leg`, and whether one is standing there now
    /// (then 0).
    pub fn next_at(&self, leg: usize, stop: usize, now: f64) -> Option<f64> {
        let times = self.legs.get(leg)?;
        let arrive = *times.arrive.get(stop)?;
        let leave = *times.leave.get(stop)?;
        let since = (now - arrive).rem_euclid(self.headway);
        if since <= leave - arrive {
            Some(0.0)
        } else {
            Some(self.headway - since)
        }
    }

    /// Seconds to move the shared clock by (zero or back, less than one
    /// headway) so that one of the line's trains comes to stop `stop` of
    /// leg `leg` `soon` seconds after `now`.
    pub fn shift_to_arrive(&self, leg: usize, stop: usize, now: f64, soon: f64) -> Option<f64> {
        let arrive = *self.legs.get(leg)?.arrive.get(stop)?;
        Some(-(now + soon - arrive).rem_euclid(self.headway))
    }
}

/// What an arrival board says of a train `seconds` away: "Arriving"
/// within half a minute (or standing at the platform), else whole
/// minutes, rounded up.
pub fn when_words(seconds: f64) -> String {
    if seconds <= 30.0 {
        "Arriving".to_owned()
    } else {
        format!("{} min", (seconds / 60.0).ceil())
    }
}

#[cfg(test)]
#[path = "timetable_tests.rs"]
mod tests;
