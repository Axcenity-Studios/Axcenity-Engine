//! A **Train** runs on a railway (a TerrainPath with a Track surface).
//! Its cars (the regional unit of [`super::stock`]) stand on the track
//! nearest its `Position`, the first car's cab toward the railway's last
//! point and the last car's toward its first. In a game it sets off
//! `Direction`, speeds up and slows down at a regional train's rate to
//! no more than its `Speed` (and the railway's `LineSpeed`), stops with
//! its middle at each station's platforms for `StopTime` seconds, and at
//! each end of the line waits as long and turns back, for good.
//!
//! Where it is is worked out afresh each frame from the seconds since it
//! set off (`Departed`, on the clock every device shares, set as the game
//! starts), so every device shows it in the same place and its settings
//! for how it runs never make it again. While editing it stands where it
//! was put.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use glam::{DMat3, DQuat, DVec3, Quat, Vec3};

use super::stock::{self, BODY_LENGTH, BOGIE_CENTRES, CAR_SPACING};
use crate::paths::{PathSettings, Surface, road_line};
use crate::{NEXT_MODEL, Outcome, add_result, orientation_from_rotation, vector3};

/// The properties that only say how it runs, so they're left out of
/// what it's made from.
pub(crate) const RUNNING: [&str; 4] = ["Speed", "StopTime", "StartDelay", "Departed"];

/// How fast it speeds up and slows down, m/s².
const ACCELERATION: f64 = 0.6;
/// How far short of each end of the line its end stops, metres (clear of
/// the buffer stops).
const END_MARGIN: f64 = 6.0;
/// The most cars a train takes.
const MOST_CARS: usize = 8;

fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// The railway it stands on: its line (units), each point's distance
/// along it on the flat, and how far right of it its track is.
#[derive(Clone)]
struct Track {
    line: Vec<DVec3>,
    alongs: Vec<f64>,
    right: f64,
    rail_top: f64,
}

impl Track {
    fn length(&self) -> f64 {
        self.alongs.last().copied().unwrap_or(0.0)
    }

    /// The rails' top over the middle of its track `along` units along,
    /// and the way along there.
    fn at(&self, along: f64) -> (DVec3, DVec3) {
        let along = along.clamp(0.0, self.length());
        let k = self
            .alongs
            .partition_point(|&a| a < along)
            .clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[k - 1], self.line[k]);
        let span = (self.alongs[k] - self.alongs[k - 1]).max(1e-9);
        let t = ((along - self.alongs[k - 1]) / span).clamp(0.0, 1.0);
        let way = (b - a).normalize_or_zero();
        let right = DVec3::new(-way.z, 0.0, way.x).normalize_or_zero();
        (
            a.lerp(b, t) + right * self.right + DVec3::Y * self.rail_top,
            way,
        )
    }

    /// How far along its line the point nearest `p` is, and how far right
    /// of the line `p` is there.
    fn nearest(line: &[DVec3], alongs: &[f64], p: DVec3) -> (f64, f64) {
        let mut best = (f64::MAX, 0.0, 0.0);
        for (k, pair) in line.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let d = DVec3::new(b.x - a.x, 0.0, b.z - a.z);
            let t = (DVec3::new(p.x - a.x, 0.0, p.z - a.z).dot(d) / d.length_squared().max(1e-9))
                .clamp(0.0, 1.0);
            let on = a + (b - a) * t;
            let off = DVec3::new(p.x - on.x, 0.0, p.z - on.z);
            if off.length_squared() < best.0 {
                let right = DVec3::new(-d.z, 0.0, d.x).normalize_or_zero();
                best = (
                    off.length_squared(),
                    alongs[k] + (alongs[k + 1] - alongs[k]) * t,
                    off.dot(right),
                );
            }
        }
        (best.1, best.2)
    }
}

/// One run between stops, or a wait at one, in a round trip of the line.
#[derive(Clone, Copy, Debug)]
enum Leg {
    Wait { at: f64, seconds: f64 },
    Run { from: f64, to: f64, seconds: f64 },
}

/// How a train runs: its top speed and rate (units), and its round trip
/// from the first end to the last and back, starting with its wait at
/// the first.
#[derive(Clone, Debug)]
struct Timetable {
    speed: f64,
    rate: f64,
    legs: Vec<Leg>,
    period: f64,
}

impl Timetable {
    /// Seconds to run `distance` units from a stand to a stand.
    fn run_seconds(&self, distance: f64) -> f64 {
        let (v, a) = (self.speed, self.rate);
        if distance >= v * v / a {
            distance / v + v / a
        } else {
            2.0 * (distance / a).sqrt()
        }
    }

    /// How far it's gone `t` seconds into a run of `seconds` and
    /// `distance` units.
    fn run_distance(&self, distance: f64, seconds: f64, t: f64) -> f64 {
        let (v, a) = (self.speed, self.rate);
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
    }

    fn new(stops: &[f64], wait: f64, speed: f64, rate: f64) -> Timetable {
        let mut table = Timetable {
            speed,
            rate,
            legs: Vec::new(),
            period: 0.0,
        };
        let mut way: Vec<f64> = stops.to_vec();
        way.extend(stops.iter().rev().skip(1).copied());
        for pair in way.windows(2) {
            table.legs.push(Leg::Wait {
                at: pair[0],
                seconds: wait,
            });
            let seconds = table.run_seconds((pair[1] - pair[0]).abs());
            table.legs.push(Leg::Run {
                from: pair[0],
                to: pair[1],
                seconds,
            });
        }
        table.period = table
            .legs
            .iter()
            .map(|leg| match *leg {
                Leg::Wait { seconds, .. } | Leg::Run { seconds, .. } => seconds,
            })
            .sum();
        table
    }

    /// Where it is `t` seconds into its round trip.
    fn at(&self, t: f64) -> f64 {
        let mut t = if self.period > 0.0 {
            t.rem_euclid(self.period)
        } else {
            0.0
        };
        for leg in &self.legs {
            match *leg {
                Leg::Wait { at, seconds } => {
                    if t < seconds {
                        return at;
                    }
                    t -= seconds;
                }
                Leg::Run { from, to, seconds } => {
                    if t < seconds {
                        let gone = self.run_distance((to - from).abs(), seconds, t);
                        return from + (to - from).signum() * gone;
                    }
                    t -= seconds;
                }
            }
        }
        self.legs.first().map_or(0.0, |leg| match *leg {
            Leg::Wait { at, .. } => at,
            Leg::Run { from, .. } => from,
        })
    }

    /// Seconds into its round trip it gets to `stop` going `forward`.
    fn arrival(&self, stop: f64, forward: bool) -> f64 {
        let mut t = 0.0;
        for leg in &self.legs {
            match *leg {
                Leg::Wait { seconds, .. } => t += seconds,
                Leg::Run { from, to, seconds } => {
                    t += seconds;
                    if (to - stop).abs() < 1e-6 && (to > from) == forward {
                        return t;
                    }
                }
            }
        }
        // The first end, got to going back: the start of the trip.
        0.0
    }
}

/// What a Train made, and how it runs.
struct Rig {
    cars: Vec<(InstanceId, Vec3, bool)>,
    track: Track,
    /// Units between car middles, and where its middle was put.
    spacing: f64,
    start: f64,
    forward: bool,
    stops: Vec<f64>,
    /// Its railway's LineSpeed, km/h (no limit when it has none).
    line_speed: f64,
    /// The middle it's shown at now.
    shown: Option<f64>,
}

/// Every Train's cars, and the car models they share.
#[derive(Default)]
pub(crate) struct Trains {
    rigs: HashMap<InstanceId, Rig>,
    assets: Option<Assets>,
    /// The cab car's model and the middle car's: id, middle, size.
    models: HashMap<bool, (String, Vec3, Vec3)>,
}

impl Trains {
    pub(crate) fn use_assets(&mut self, assets: &Assets) {
        if !self.assets.as_ref().is_some_and(|old| old.same_as(assets)) {
            self.models.clear();
            self.assets = Some(assets.clone());
        }
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.rigs.remove(&id);
    }

    pub(crate) fn models(&self) -> impl Iterator<Item = &String> {
        self.models.values().map(|(id, _, _)| id)
    }

    /// The model of a car (with a cab or without), made the first time.
    fn model(&mut self, cab: bool) -> Option<(String, Vec3, Vec3)> {
        if let Some(made) = self.models.get(&cab) {
            return Some(made.clone());
        }
        let assets = self.assets.as_ref()?;
        let model = stock::regional_car(cab).model()?;
        let id = format!(
            ":runtime/train{}.glb",
            NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let made = (id.clone(), Vec3::from(model.center), Vec3::from(model.size));
        assets.insert(&id, model);
        self.models.insert(cab, made.clone());
        Some(made)
    }

    /// Puts each Train's cars where they are `now` (seconds of the shared
    /// clock): with `playing` each runs from when it set off, and with
    /// `leads` (the device running the game) one not yet set off sets off
    /// now; a device following waits for the time it set off.
    pub(crate) fn run(&mut self, world: &mut World, now: f64, playing: bool, leads: bool) {
        for (&id, rig) in &mut self.rigs {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let number = |name: &str, or: f64| {
                instance
                    .property(name)
                    .and_then(Value::as_number)
                    .unwrap_or(or)
            };
            let (departed, speed, wait, delay) = (
                number("Departed", 0.0),
                number("Speed", 100.0),
                number("StopTime", 30.0),
                number("StartDelay", 0.0),
            );
            let departed = if playing && leads && departed <= 0.0 {
                let _ = world.set_property(id, "Departed", Value::Number(now));
                now
            } else {
                departed
            };
            let middle = if playing && departed > 0.0 {
                let kmh = speed.clamp(5.0, 300.0).min(rig.line_speed);
                let table = Timetable::new(
                    &rig.stops,
                    wait.clamp(0.0, 3600.0),
                    u(kmh / 3.6),
                    u(ACCELERATION),
                );
                where_at(
                    &table,
                    &rig.stops,
                    rig.start,
                    rig.forward,
                    now - departed - delay.max(0.0),
                )
            } else {
                rig.start
            };
            if rig.shown.is_some_and(|shown| (shown - middle).abs() < 1e-4) {
                continue;
            }
            rig.shown = Some(middle);
            let n = rig.cars.len();
            for (k, &(car, center, turned)) in rig.cars.iter().enumerate() {
                let along = middle + ((n as f64 - 1.0) / 2.0 - k as f64) * rig.spacing;
                let (place, turn) = car_at(&rig.track, along, turned);
                let position = place.as_vec3() + turn * center;
                let _ = world.set_property(car, "Position", Value::Vector3(vector3(position)));
                let _ = world.set_property(
                    car,
                    "Orientation",
                    Value::Vector3(orientation_from_rotation(turn)),
                );
            }
        }
    }
}

/// Where a car whose middle is `along` its track stands (the rails' top
/// under its middle) and how it's turned: its front (+X) toward the line's
/// end, or its start when `turned`, level across, pitched with the line
/// between its bogies.
fn car_at(track: &Track, along: f64, turned: bool) -> (DVec3, Quat) {
    let (place, _) = track.at(along);
    let bogie = u(BOGIE_CENTRES);
    let (front, _) = track.at(along + bogie);
    let (back, _) = track.at(along - bogie);
    let mut x = (front - back).normalize_or_zero();
    if x == DVec3::ZERO {
        x = track.at(along).1;
    }
    if turned {
        x = -x;
    }
    let z = x.cross(DVec3::Y).normalize_or_zero();
    let y = z.cross(x);
    let turn = DQuat::from_mat3(&DMat3::from_cols(x, y, z)).as_quat();
    (place, turn)
}

/// Where its middle is `t` seconds after it set off from `start`, going
/// `forward` (toward the line's end) first, between `stops` (the ends of
/// the line and the stations, in order along it).
fn where_at(table: &Timetable, stops: &[f64], start: f64, forward: bool, t: f64) -> f64 {
    if stops.len() < 2 || t <= 0.0 {
        return start;
    }
    // First on to the next stop the way it's going.
    let ahead = |forward: bool| {
        if forward {
            stops.iter().copied().find(|&s| s > start + 1e-6)
        } else {
            stops.iter().rev().copied().find(|&s| s < start - 1e-6)
        }
    };
    let (first, forward) = match ahead(forward) {
        Some(stop) => (stop, forward),
        None => match ahead(!forward) {
            Some(stop) => (stop, !forward),
            None => return start,
        },
    };
    let seconds = table.run_seconds((first - start).abs());
    if t < seconds {
        let gone = table.run_distance((first - start).abs(), seconds, t);
        return start + (first - start).signum() * gone;
    }
    table.at(table.arrival(first, forward) + t - seconds)
}

/// Feeds what `train` is made from into `hasher`: its own settings but
/// those for how it runs.
pub(crate) fn inputs(world: &World, train: InstanceId, hasher: &mut impl Hasher) {
    let Some(instance) = world.get(train) else {
        return;
    };
    for (name, value) in instance.properties() {
        if !RUNNING.contains(&name) {
            name.hash(hasher);
            format!("{value:?}").hash(hasher);
        }
    }
}

/// The railways in `world`: each TerrainPath with a Track surface.
fn railways(world: &World) -> Vec<InstanceId> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .and_then(PathSettings::of)
                .is_some_and(|path| path.surface == Surface::Track)
        })
        .collect()
}

/// The railway line nearest where a train was put: how far off it is,
/// the line and the distances along it, and where along and to the side
/// the train is.
struct Nearest {
    away: f64,
    railway: InstanceId,
    line: Vec<DVec3>,
    alongs: Vec<f64>,
    along: f64,
    right: f64,
}

/// A Train's cars, as MeshParts named Car1, Car2, … in it.
pub(crate) fn make_train(
    world: &mut World,
    _assets: &Assets,
    id: InstanceId,
    trains: &mut Trains,
) -> Outcome {
    trains.forget(id);
    let nothing = |problem: Option<String>| (Vec::new(), Vec::new(), problem);
    let Some(instance) = world.get(id) else {
        return nothing(None);
    };
    let name = instance.name().to_owned();
    let position = instance
        .property("Position")
        .and_then(Value::as_vector3)
        .map_or(DVec3::ZERO, |v| {
            DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z))
        });
    let cars = instance
        .property("Cars")
        .and_then(Value::as_number)
        .map_or(2, |n| n.round().clamp(1.0, MOST_CARS as f64) as usize);
    let forward = !matches!(
        instance.property("Direction"),
        Some(Value::EnumItem(EnumItem { item, .. })) if item == "Backward"
    );
    let can_collide = instance
        .property("CanCollide")
        .cloned()
        .unwrap_or(Value::Bool(true));
    let chosen = match instance.property("Railway") {
        Some(Value::Instance(Some(railway))) => Some(*railway),
        _ => None,
    };
    // Its railway's line, and the track on it nearest where it was put.
    let candidates = chosen.map_or_else(|| railways(world), |railway| vec![railway]);
    let mut best: Option<Nearest> = None;
    for railway in candidates {
        let Some(line) = road_line(world, railway, crate::roads::SPACING) else {
            continue;
        };
        let line: Vec<DVec3> = line.into_iter().map(Vec3::as_dvec3).collect();
        if line.len() < 2 {
            continue;
        }
        let mut alongs = vec![0.0];
        for pair in line.windows(2) {
            let last = *alongs.last().unwrap_or(&0.0);
            alongs.push(last + crate::roads::flat(pair[0], pair[1]));
        }
        let (along, right) = Track::nearest(&line, &alongs, position);
        let away = right.abs();
        if best.as_ref().is_none_or(|b| away < b.away) {
            best = Some(Nearest {
                away,
                railway,
                line,
                alongs,
                along,
                right,
            });
        }
    }
    let Some(Nearest {
        railway,
        line,
        alongs,
        along,
        right,
        ..
    }) = best
    else {
        return nothing(Some(format!(
            "The Train `{name}` has no railway to run on: draw a Terrain Path with a Track surface (Insert ▸ Terrain Path, preset Railway) and put the train on it."
        )));
    };
    let Some(path) = world.get(railway).and_then(PathSettings::of) else {
        return nothing(None);
    };
    let middles = super::track_middles(&path);
    let right = middles
        .iter()
        .copied()
        .min_by(|a, b| (a - right).abs().total_cmp(&(b - right).abs()))
        .unwrap_or(0.0);
    let track = Track {
        line,
        alongs,
        right,
        rail_top: super::rail_top(&path),
    };
    let length = track.length();
    let spacing = u(CAR_SPACING);
    let half = ((cars as f64 - 1.0) * spacing + u(BODY_LENGTH)) / 2.0;
    let (low, high) = (half + u(END_MARGIN), length - half - u(END_MARGIN));
    if high <= low {
        return nothing(Some(format!(
            "The Train `{name}` doesn't fit on its railway: make the railway longer than {:.0} m, or give the train fewer Cars.",
            (2.0 * half) * 0.35 + 2.0 * END_MARGIN
        )));
    }
    let start = along.clamp(low, high);
    // Where it stops: each end of the line, and the station's middle.
    let mut stops = vec![low];
    if let Some((from, to)) = super::platforms::stretch(&path, length) {
        let middle = ((from + to) / 2.0).clamp(low, high);
        if middle - low > 1.0 && high - middle > 1.0 {
            stops.push(middle);
        }
    }
    stops.push(high);
    // The cars: a cab at each end, the first facing the line's end.
    let mut made = Vec::new();
    let mut results = Vec::new();
    for k in 0..cars {
        let cab = k == 0 || k == cars - 1;
        let Some((model, center, size)) = trains.model(cab) else {
            return nothing(None);
        };
        let turned = k == cars - 1 && cars > 1;
        let properties = vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model)),
            ("Size", Value::Vector3(vector3(size))),
            ("CanCollide", can_collide.clone()),
        ];
        if let Some(car) = add_result(world, id, &format!("Car{}", k + 1), properties) {
            made.push((car, center, turned));
            results.push(car);
        }
    }
    trains.rigs.insert(
        id,
        Rig {
            cars: made,
            track,
            spacing,
            start,
            forward,
            stops,
            line_speed: if path.line_speed > 0.0 {
                f64::from(path.line_speed)
            } else {
                f64::INFINITY
            },
            shown: None,
        },
    );
    (results, Vec::new(), None)
}

#[cfg(test)]
#[path = "train_tests.rs"]
mod tests;
