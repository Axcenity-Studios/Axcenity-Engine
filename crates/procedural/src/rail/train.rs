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
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, World};
use glam::{DMat3, DQuat, DVec3, Quat, Vec3};

use super::stock::{self, Stock};
use crate::paths::{PathSettings, Surface, road_line};
use crate::{NEXT_MODEL, Outcome, add_instance, add_result, orientation_from_rotation, vector3};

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
/// Metres out from a station's stop a train is pulling in from, while
/// the station's edge lights flash.
const ARRIVING: f64 = 150.0;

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

    /// Where it is `t` seconds into its round trip, which way it's facing
    /// (toward the line's end), and, while it waits, where, how long it
    /// has waited and how long it waits there. Waiting, it faces the way
    /// it came for the first half of its wait and the way it'll go for
    /// the second, as a driver changes ends.
    fn state(&self, t: f64) -> State {
        let mut t = if self.period > 0.0 {
            t.rem_euclid(self.period)
        } else {
            0.0
        };
        let heading = |k: usize| match self.legs.get(k % self.legs.len().max(1)) {
            Some(&Leg::Run { from, to, .. }) => to > from,
            _ => true,
        };
        let n = self.legs.len();
        for (k, leg) in self.legs.iter().enumerate() {
            match *leg {
                Leg::Wait { at, seconds } => {
                    if t < seconds {
                        let forward = if t < seconds / 2.0 {
                            heading(k + n - 1)
                        } else {
                            heading(k + 1)
                        };
                        return State {
                            middle: at,
                            forward,
                            wait: Some((at, t, seconds)),
                        };
                    }
                    t -= seconds;
                }
                Leg::Run { from, to, seconds } => {
                    if t < seconds {
                        let gone = self.run_distance((to - from).abs(), seconds, t);
                        return State {
                            middle: from + (to - from).signum() * gone,
                            forward: to > from,
                            wait: None,
                        };
                    }
                    t -= seconds;
                }
            }
        }
        State {
            middle: self.at(0.0),
            forward: true,
            wait: None,
        }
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

/// What there's a model of, of a stock: a car (with a cab or not), a
/// door's leaf, or a cab's lamps lit for leading or trailing.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind {
    Car(Stock, bool),
    Leaf(Stock),
    Lamps(Stock, bool),
}

/// A model made: its id, middle and size.
#[derive(Clone)]
struct Made {
    id: String,
    center: Vec3,
    size: Vec3,
}

/// A car a Train made: its MeshPart and its model's middle, whether it's
/// turned (its cab toward the line's start), its doors' leaves and, with
/// a cab, its lamps.
struct Car {
    part: InstanceId,
    center: Vec3,
    turned: bool,
    leaves: Vec<Leaf>,
    lamps: Option<Lamps>,
}

/// A cab's lamps: their MeshPart, its model's middle, and the headlights'
/// beam (a SpotLight in it).
struct Lamps {
    part: InstanceId,
    center: Vec3,
    beam: Option<InstanceId>,
}

/// One leaf of a car's doors: its MeshPart, which doorway (its middle
/// along the car, metres), which way it slides (+1 toward the car's
/// front) and on which side (+1 is the car's +Z).
struct Leaf {
    part: InstanceId,
    center: Vec3,
    doorway: f64,
    way: f64,
    side: f64,
}

/// What a Train made, and how it runs.
struct Rig {
    /// What its cars are.
    stock: Stock,
    cars: Vec<Car>,
    /// The sides of the line its station's platforms stand on (seen from
    /// its start): left, right.
    platforms: (bool, bool),
    track: Track,
    /// Units between car middles, and where its middle was put.
    spacing: f64,
    start: f64,
    forward: bool,
    stops: Vec<f64>,
    /// Its railway's LineSpeed, km/h (no limit when it has none).
    line_speed: f64,
    /// What's shown now: its middle, which way it faces, how far open
    /// its doors are.
    shown: Option<(f64, bool, f64)>,
    /// Its railway's platform edge lights (a metro station's), which
    /// flash as it pulls in, and whether they're shown now.
    edge_lights: Vec<InstanceId>,
    lights_on: bool,
}

/// Every Train's cars, and the car models they share.
#[derive(Default)]
pub(crate) struct Trains {
    rigs: HashMap<InstanceId, Rig>,
    assets: Option<Assets>,
    /// The models its cars, doors and lamps share.
    models: HashMap<Kind, Made>,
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
        self.models.values().map(|made| &made.id)
    }

    /// The model of `kind`, made the first time.
    fn model(&mut self, kind: Kind) -> Option<Made> {
        if let Some(made) = self.models.get(&kind) {
            return Some(made.clone());
        }
        let assets = self.assets.as_ref()?;
        let fixture = match kind {
            Kind::Car(stock, cab) => stock.car(cab),
            Kind::Leaf(stock) => stock.door_leaf(),
            Kind::Lamps(stock, leads) => stock.cab_lamps(leads),
        };
        let model = fixture.model()?;
        let id = format!(
            ":runtime/train{}.glb",
            NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let made = Made {
            id: id.clone(),
            center: Vec3::from(model.center),
            size: Vec3::from(model.size),
        };
        assets.insert(&id, model);
        self.models.insert(kind, made.clone());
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
            let can_collide = !matches!(instance.property("CanCollide"), Some(Value::Bool(false)));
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
            let state = if playing && departed > 0.0 {
                let kmh = speed.clamp(5.0, 300.0).min(rig.line_speed);
                let table = Timetable::new(
                    &rig.stops,
                    wait.clamp(0.0, 3600.0),
                    u(kmh / 3.6),
                    u(ACCELERATION),
                );
                state_at(
                    &table,
                    &rig.stops,
                    rig.start,
                    rig.forward,
                    now - departed - delay.max(0.0),
                )
            } else {
                State {
                    middle: rig.start,
                    forward: rig.forward,
                    wait: None,
                }
            };
            // Its doors open at a station, never at the ends of the line.
            let station = |stop: f64| {
                rig.stops.len() > 2
                    && rig.stops[1..rig.stops.len() - 1]
                        .iter()
                        .any(|&s| (s - stop).abs() < 1e-6)
            };
            let open = match state.wait {
                Some((stop, into, seconds)) if station(stop) => doors_open(into, seconds),
                _ => 0.0,
            };
            // A metro station's edge lights flash as it pulls in: from
            // ARRIVING metres out until it stops, twice a second.
            if !rig.edge_lights.is_empty() {
                let arriving = state.wait.is_none()
                    && rig.stops[1..rig.stops.len() - 1].iter().any(|&stop| {
                        let ahead = (stop - state.middle) * if state.forward { 1.0 } else { -1.0 };
                        ahead > 0.0 && ahead < u(ARRIVING)
                    });
                let on = !arriving || (now * 2.0).fract() < 0.5;
                if on != rig.lights_on {
                    rig.lights_on = on;
                    let hidden = Value::Number(if on { 0.0 } else { 1.0 });
                    for &part in &rig.edge_lights {
                        let _ = world.set_property(part, "Transparency", hidden.clone());
                    }
                }
            }
            let shown = (state.middle, state.forward, open);
            if let Some((middle, forward, doors)) = rig.shown
                && (middle - shown.0).abs() < 1e-4
                && forward == shown.1
                && (doors - shown.2).abs() < 1e-4
            {
                continue;
            }
            let lamps_changed = rig.shown.is_none_or(|(_, forward, _)| forward != shown.1);
            let moving = |open: f64| open > 1e-4 && open < 0.999;
            let leaves_changed = rig
                .shown
                .is_none_or(|(_, _, was)| moving(was) != moving(open));
            // Closing: anyone in a doorway is put clear of the leaves.
            let closing = match state.wait {
                Some((stop, into, seconds)) if station(stop) => into > seconds / 2.0 && open < 0.75,
                _ => false,
            };
            let riders = if closing && open > 0.0 {
                characters(world)
            } else {
                Vec::new()
            };
            rig.shown = Some(shown);
            let n = rig.cars.len();
            let (left, right) = rig.platforms;
            let sizes = rig.stock.sizes();
            for (k, car) in rig.cars.iter().enumerate() {
                let along = state.middle + ((n as f64 - 1.0) / 2.0 - k as f64) * rig.spacing;
                let (place, turn) = car_at(&rig.track, along, car.turned, u(sizes.bogie_centres));
                let put = |world: &mut World,
                           part: InstanceId,
                           offset: DVec3,
                           turn: Quat,
                           center: Vec3| {
                    let origin = place.as_vec3() + turn * (offset / 0.35).as_vec3();
                    let _ = world.set_property(
                        part,
                        "Position",
                        Value::Vector3(vector3(origin + turn * center)),
                    );
                    let _ = world.set_property(
                        part,
                        "Orientation",
                        Value::Vector3(orientation_from_rotation(turn)),
                    );
                };
                put(world, car.part, DVec3::ZERO, turn, car.center);
                // The doors on a platform's side: the car's +Z is the
                // line's right, or its left when the car is turned.
                for leaf in &car.leaves {
                    let on_right = (leaf.side > 0.0) != car.turned;
                    let opens = if on_right { right } else { left };
                    let offset = leaf_offset(
                        &sizes,
                        leaf.doorway,
                        leaf.way,
                        leaf.side,
                        if opens { open } else { 0.0 },
                    );
                    // A leaf on the -Z side is the +Z one turned round, so
                    // its offset (in the car's space) is turned back first.
                    let (offset, leaf_turn) = if leaf.side > 0.0 {
                        (offset, turn)
                    } else {
                        (
                            DVec3::new(-offset.x, offset.y, -offset.z),
                            turn * Quat::from_rotation_y(std::f32::consts::PI),
                        )
                    };
                    put(world, leaf.part, offset, leaf_turn, leaf.center);
                    // A leaf on its way collides with nothing, so it
                    // never shoves or snags anyone; open or shut it does.
                    if leaves_changed {
                        let collides = can_collide && !(opens && moving(open));
                        let _ = world.set_property(leaf.part, "CanCollide", Value::Bool(collides));
                    }
                }
                for (parts, at) in &riders {
                    for &doorway in sizes.doorways {
                        for side in [-1.0, 1.0] {
                            let on_right = (side > 0.0) != car.turned;
                            if !(if on_right { right } else { left }) {
                                continue;
                            }
                            if let Some(by) =
                                clear_of_doorway(&sizes, place, turn, *at, doorway, side)
                            {
                                shift(world, parts, by);
                            }
                        }
                    }
                }
                if let Some(lamps) = &car.lamps {
                    put(world, lamps.part, DVec3::ZERO, turn, lamps.center);
                    if lamps_changed {
                        let leads = state.forward != car.turned;
                        if let Some(made) = self.models.get(&Kind::Lamps(rig.stock, leads)) {
                            let _ = world.set_property(
                                lamps.part,
                                "MeshId",
                                Value::String(made.id.clone()),
                            );
                        }
                        if let Some(beam) = lamps.beam {
                            let _ = world.set_property(beam, "Enabled", Value::Bool(leads));
                        }
                    }
                }
            }
        }
    }
}

/// A headlight's beam: how wide (degrees, edge to edge) and how bright.
/// Lights fall off with the square of their distance in units, so a beam
/// that reaches 20 to 40 m down the track, striking it at a slant, needs
/// many times a lamp's brightness overhead (a streetlight's is 2 from
/// 8 m up) to light it as well as a street is lit between its lamps: at
/// 6 the track ahead stayed as dark as the night.
pub(super) const HEADLIGHT_ANGLE: f64 = 28.0;
pub(super) const HEADLIGHT_BRIGHTNESS: f64 = 60.0;

/// A saloon light that shines down and out only: everything under the
/// ceiling, not the ceiling.
fn saloon_down() -> [(&'static str, Value); 3] {
    [
        ("Direction", Value::Vector3(vector3(Vec3::NEG_Y))),
        ("Angle", Value::Number(150.0)),
        ("ConeSoftness", Value::Number(0.6)),
    ]
}

/// A light's settings in a part of a car whose model's middle is
/// `center`: at `at` (metres in the car's space), kept there as the part
/// moves; a headlight's beam `toward` a way, a saloon light (`None`) all
/// round. Neither casts shadows, so a train costs little to light.
fn light_properties(at: DVec3, center: Vec3, toward: Option<DVec3>) -> Vec<(&'static str, Value)> {
    let offset = (at / 0.35).as_vec3() - center;
    let mut properties = vec![
        ("SitsOnPart", Value::Bool(false)),
        ("Position", Value::Vector3(vector3(offset))),
        ("Shadows", Value::Bool(false)),
    ];
    match toward {
        Some(toward) => properties.extend([
            ("Direction", Value::Vector3(vector3(toward.as_vec3()))),
            ("Angle", Value::Number(HEADLIGHT_ANGLE)),
            ("ConeSoftness", Value::Number(0.5)),
            ("Range", Value::Number(u(70.0))),
            ("Brightness", Value::Number(HEADLIGHT_BRIGHTNESS)),
            ("Lumens", Value::Number(60_000.0)),
            ("Color", Value::Color3(Color3::new(1.0, 0.97, 0.9))),
        ]),
        None => properties.extend([
            ("Range", Value::Number(u(6.5))),
            ("Brightness", Value::Number(1.5)),
            ("Lumens", Value::Number(2_500.0)),
            ("Color", Value::Color3(Color3::new(1.0, 0.95, 0.86))),
        ]),
    }
    properties
}

/// Every character in the world: the parts its controller moves, and
/// their middle.
fn characters(world: &World) -> Vec<(Vec<InstanceId>, Vec3)> {
    let mut found = Vec::new();
    for controller in world.all_below(world.workspace(), ClassName::is_character_controller) {
        let Some(model) = world.get(controller).and_then(|c| c.parent()) else {
            continue;
        };
        let parts: Vec<(InstanceId, Vec3)> = world
            .descendants_iter(model)
            .filter_map(|id| {
                let instance = world.get(id)?;
                if !instance.class().is_base_part() {
                    return None;
                }
                let p = instance.property("Position")?.as_vector3()?;
                Some((id, Vec3::new(p.x, p.y, p.z)))
            })
            .collect();
        if parts.is_empty() {
            continue;
        }
        let middle = parts.iter().map(|&(_, p)| p).sum::<Vec3>() / parts.len() as f32;
        found.push((parts.into_iter().map(|(id, _)| id).collect(), middle));
    }
    found
}

/// How far to move a character whose middle is `at` so it's clear of a
/// car's closing doorway (its middle `doorway` metres along the car, on
/// `side`): standing in it, it's put inside the car if it's more in than
/// out, or out on the platform past the step if not. `None` when it's
/// not in the doorway.
fn clear_of_doorway(
    sizes: &stock::Sizes,
    place: DVec3,
    turn: Quat,
    at: Vec3,
    doorway: f64,
    side: f64,
) -> Option<Vec3> {
    let local = (turn.inverse() * (at - place.as_vec3())).as_dvec3() * 0.35;
    let out = side * local.z;
    let inside = (local.x - doorway).abs() < sizes.door_half + 0.25
        && out > 0.95
        && out < sizes.step_out + 0.3
        && local.y > 0.4
        && local.y < sizes.door_top + 0.5;
    if !inside {
        return None;
    }
    let to = if out < sizes.half_width - 0.05 {
        0.85
    } else {
        sizes.step_out + 0.55
    };
    let by = DVec3::new(0.0, 0.0, side * (to - out)) / 0.35;
    Some(turn * by.as_vec3())
}

/// Moves each of `parts` by `by`.
fn shift(world: &mut World, parts: &[InstanceId], by: Vec3) {
    for &part in parts {
        if let Some(p) = world
            .get(part)
            .and_then(|i| i.property("Position"))
            .and_then(Value::as_vector3)
        {
            let moved = Vec3::new(p.x, p.y, p.z) + by;
            let _ = world.set_property(part, "Position", Value::Vector3(vector3(moved)));
        }
    }
}

/// Where a car whose middle is `along` its track stands (the rails' top
/// under its middle) and how it's turned: its front (+X) toward the line's
/// end, or its start when `turned`, level across, pitched with the line
/// between its bogies, `bogie` units either side of its middle.
fn car_at(track: &Track, along: f64, turned: bool, bogie: f64) -> (DVec3, Quat) {
    let (place, _) = track.at(along);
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

/// Where a train is at a moment, and what it's doing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct State {
    /// Where its middle is along its track.
    middle: f64,
    /// Whether it faces (and runs, or last ran) toward the line's end.
    forward: bool,
    /// While it waits at a stop: the stop, how long it's waited there,
    /// and how long it waits.
    wait: Option<(f64, f64, f64)>,
}

/// Where its middle is `t` seconds after it set off from `start`, going
/// `forward` (toward the line's end) first, between `stops` (the ends of
/// the line and the stations, in order along it).
#[cfg(test)]
fn where_at(table: &Timetable, stops: &[f64], start: f64, forward: bool, t: f64) -> f64 {
    state_at(table, stops, start, forward, t).middle
}

/// [`where_at`], with which way it faces and whether it waits.
fn state_at(table: &Timetable, stops: &[f64], start: f64, forward: bool, t: f64) -> State {
    let standing = State {
        middle: start,
        forward,
        wait: None,
    };
    if stops.len() < 2 || t <= 0.0 {
        return standing;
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
            None => return standing,
        },
    };
    let seconds = table.run_seconds((first - start).abs());
    if t < seconds {
        let gone = table.run_distance((first - start).abs(), seconds, t);
        return State {
            middle: start + (first - start).signum() * gone,
            forward,
            wait: None,
        };
    }
    table.state(table.arrival(first, forward) + t - seconds)
}

/// How far open a station's doors are, 0 to 1, `into` seconds into a
/// wait of `seconds`: opening over 2.5 s from a second after it stops,
/// shut 1 s before it leaves.
fn doors_open(into: f64, seconds: f64) -> f64 {
    let opening = ((into - 1.0) / 2.5).clamp(0.0, 1.0);
    let closing = ((seconds - 1.0 - into) / 2.5).clamp(0.0, 1.0);
    opening.min(closing)
}

fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a door leaf is, `open` (0 to 1) of the way open, in its car's
/// space (metres): first out from the side (or in, for a door that
/// slides into the wall), then along it away from the doorway's middle.
fn leaf_offset(sizes: &stock::Sizes, doorway: f64, way: f64, side: f64, open: f64) -> DVec3 {
    let out = sizes.leaf_out * smoothstep(0.0, 0.3, open);
    let slide = (2.0 * sizes.leaf_half + 0.02) * smoothstep(0.25, 1.0, open);
    DVec3::new(doorway + way * (sizes.leaf_half + slide), 0.0, side * out)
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
    let stock = match instance.property("Stock") {
        Some(Value::EnumItem(EnumItem { item, .. })) => Stock::named(item),
        _ => Stock::Regional,
    };
    let sizes = stock.sizes();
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
    let spacing = u(sizes.spacing);
    let half = ((cars as f64 - 1.0) * spacing + u(sizes.length)) / 2.0;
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
    // The cars: a cab at each end, the first facing the line's end; each
    // with its doors' leaves, and each cab its lamps.
    let (Some(leaf), Some(_), Some(_)) = (
        trains.model(Kind::Leaf(stock)),
        trains.model(Kind::Lamps(stock, true)),
        trains.model(Kind::Lamps(stock, false)),
    ) else {
        return nothing(None);
    };
    let mut made = Vec::new();
    let mut results = Vec::new();
    for k in 0..cars {
        let cab = k == 0 || k == cars - 1;
        let Some(model) = trains.model(Kind::Car(stock, cab)) else {
            return nothing(None);
        };
        let turned = k == cars - 1 && cars > 1;
        let part = |world: &mut World, name: String, made: &Made| {
            add_result(
                world,
                id,
                &name,
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(made.id.clone())),
                    ("Size", Value::Vector3(vector3(made.size))),
                    ("CanCollide", can_collide.clone()),
                ],
            )
        };
        let Some(car) = part(world, format!("Car{}", k + 1), &model) else {
            continue;
        };
        results.push(car);
        // The lights that light its saloon, carried along with it.
        for at in stock.saloon_lights(cab) {
            let mut properties = light_properties(at, model.center, None);
            let class = if stock.saloon_lights_down() {
                properties.extend(saloon_down());
                ClassName::SpotLight
            } else {
                ClassName::PointLight
            };
            add_instance(world, car, class, "SaloonLight", properties);
        }
        let mut leaves = Vec::new();
        for &doorway in sizes.doorways {
            for side in [-1.0, 1.0] {
                for way in [-1.0, 1.0] {
                    if let Some(part) = part(world, format!("Car{}Door", k + 1), &leaf) {
                        results.push(part);
                        leaves.push(Leaf {
                            part,
                            center: leaf.center,
                            doorway,
                            way,
                            side,
                        });
                    }
                }
            }
        }
        let lamps = if cab {
            let leads = forward != turned;
            trains.model(Kind::Lamps(stock, leads)).and_then(|lit| {
                let lamps = part(world, format!("Car{}Lamps", k + 1), &lit)?;
                results.push(lamps);
                // Its headlights' beam down the track, on when it leads.
                let (at, toward) = stock.headlight();
                let mut properties = light_properties(at, lit.center, Some(toward));
                properties.push(("Enabled", Value::Bool(leads)));
                let beam =
                    add_instance(world, lamps, ClassName::SpotLight, "Headlight", properties);
                Some(Lamps {
                    part: lamps,
                    center: lit.center,
                    beam,
                })
            })
        } else {
            None
        };
        made.push(Car {
            part: car,
            center: model.center,
            turned,
            leaves,
            lamps,
        });
    }
    trains.rigs.insert(
        id,
        Rig {
            stock,
            cars: made,
            platforms: match path.platforms {
                super::Platforms::None => (false, false),
                super::Platforms::Left => (true, false),
                super::Platforms::Right => (false, true),
                super::Platforms::Both => (true, true),
            },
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
            edge_lights: world
                .get(railway)
                .map(|r| r.children().to_vec())
                .unwrap_or_default()
                .into_iter()
                .filter(|&c| {
                    world
                        .get(c)
                        .is_some_and(|c| c.name() == "PlatformEdgeLights")
                })
                .collect(),
            lights_on: true,
        },
    );
    (results, Vec::new(), None)
}

#[cfg(test)]
#[path = "train_tests.rs"]
mod tests;
