//! A Ferry on its way (transit stage F2): one with a `Destination` slip
//! sails between the slip it lies at and that one for good, on the clock
//! every device shares, so every device shows it in the same place.
//!
//! At each slip it stands `StopTime` seconds, its ramp there let down for
//! all but the first and last [`SWING`] of them; between, it follows a
//! curve leaving the first slip straight out along its ramp's line and
//! coming in to the other along that one's, speeding up and slowing down
//! at a ferry's gentle rate to its `Speed`. Being double ended, it never
//! turns round: it goes back the way it came, its other end first.
//!
//! What stands on it goes with it. A character is carried by its
//! controller (it stands on the ferry's anchored part, which moves); any
//! loose part on its car deck (a parked car, a crate) is moved with it
//! here, each frame, by however much the ferry moved.

use std::collections::BTreeMap;

use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::{DQuat, DVec3, Vec3};

use super::hull::{RAMP_DOWN, RAMP_HINGE, RAMP_UP};
use super::upper::CLEAR;
use super::{FERRY_BEAM, FERRY_DEPTH, FERRY_DRAUGHT, FERRY_LENGTH};
use crate::street_kit::m;
use crate::{orientation_from_rotation, vector3};

/// Seconds a ramp takes to come down or go up.
pub const SWING: f64 = 8.0;
/// How fast a ferry speeds up and slows down, m/s².
const RATE: f64 = 0.12;
/// How many straight bits its route is measured in.
const SAMPLES: usize = 96;

/// A route between two berths: a curve through the water, flat (Y is
/// the water's), from `a` to `b`, with the water's height at each end.
#[derive(Clone, Debug)]
pub(crate) struct Route {
    points: [DVec3; 4],
    /// How far along the curve each sample is, units.
    lengths: Vec<f64>,
    water: [f64; 2],
}

impl Route {
    /// From the berth `a` (its ferry's +X way `a_way`, out from the slip)
    /// to `b`, where its ferry's +X way is `b_way` (in toward that slip).
    pub(crate) fn new(a: DVec3, a_way: DVec3, b: DVec3, b_way: DVec3, water: [f64; 2]) -> Self {
        let flat = |p: DVec3| p.with_y(0.0);
        let (a, b) = (flat(a), flat(b));
        let reach = a.distance(b) / 3.0;
        let points = [
            a,
            a + flat(a_way).normalize_or_zero() * reach,
            b - flat(b_way).normalize_or_zero() * reach,
            b,
        ];
        let mut lengths = vec![0.0];
        let mut last = a;
        for k in 1..=SAMPLES {
            let p = bezier(&points, k as f64 / SAMPLES as f64);
            lengths.push(lengths[k - 1] + p.distance(last));
            last = p;
        }
        Route {
            points,
            lengths,
            water,
        }
    }

    pub(crate) fn length(&self) -> f64 {
        self.lengths[SAMPLES]
    }

    /// The point `along` units from its start, at the water's height
    /// there, and the way along it there (flat, unit).
    pub(crate) fn at(&self, along: f64) -> (DVec3, DVec3) {
        let along = along.clamp(0.0, self.length());
        let k = self
            .lengths
            .partition_point(|&l| l < along)
            .clamp(1, SAMPLES);
        let (l0, l1) = (self.lengths[k - 1], self.lengths[k]);
        let t = (k as f64 - 1.0 + (along - l0) / (l1 - l0).max(1e-9)) / SAMPLES as f64;
        let p = bezier(&self.points, t);
        let way = bezier_way(&self.points, t).with_y(0.0).normalize_or_zero();
        let share = along / self.length().max(1e-9);
        let water = self.water[0] + (self.water[1] - self.water[0]) * share;
        (p.with_y(water), way)
    }
}

fn bezier(p: &[DVec3; 4], t: f64) -> DVec3 {
    let u = 1.0 - t;
    p[0] * u * u * u + p[1] * 3.0 * u * u * t + p[2] * 3.0 * u * t * t + p[3] * t * t * t
}

fn bezier_way(p: &[DVec3; 4], t: f64) -> DVec3 {
    let u = 1.0 - t;
    (p[1] - p[0]) * 3.0 * u * u + (p[2] - p[1]) * 6.0 * u * t + (p[3] - p[2]) * 3.0 * t * t
}

/// How long it stands at each slip and how fast it goes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timing {
    /// Seconds at each slip (at least two swings of its ramp).
    pub stop: f64,
    /// Its top speed, units a second.
    pub speed: f64,
    /// Seconds it stands at its first slip before it first sets off.
    pub delay: f64,
}

impl Timing {
    /// From a Ferry's `StopTime` (seconds), `Speed` (km/h) and
    /// `StartDelay` (seconds).
    pub(crate) fn of(stop: f64, speed: f64, delay: f64) -> Self {
        Timing {
            stop: stop.max(2.0 * SWING + 1.0),
            speed: m(speed.max(1.0) / 3.6),
            delay: delay.max(0.0),
        }
    }

    /// Seconds it takes to sail `length` units, and how far it has gone
    /// `t` seconds after it set off.
    fn sail(&self, length: f64) -> f64 {
        let rate = m(RATE);
        let speeding = self.speed / rate;
        if length >= self.speed * speeding {
            length / self.speed + speeding
        } else {
            2.0 * (length / rate).sqrt()
        }
    }

    fn along(&self, length: f64, t: f64) -> f64 {
        let rate = m(RATE);
        let total = self.sail(length);
        let t = t.clamp(0.0, total);
        let top = (self.speed).min((length * rate).sqrt());
        let speeding = top / rate;
        if t < speeding {
            rate * t * t / 2.0
        } else if t > total - speeding {
            let left = total - t;
            length - rate * left * left / 2.0
        } else {
            rate * speeding * speeding / 2.0 + top * (t - speeding)
        }
    }
}

/// Where a ferry is: how far along its route, and each end's ramp's
/// angle (degrees, up positive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub along: f64,
    pub ramps: [f64; 2],
    /// How it rides the water: how far it rises (metres), and its roll and
    /// pitch (degrees).
    pub ride: [f64; 3],
}

/// How far it rises and falls (metres), and how far it rolls and pitches
/// (degrees) at most, at sea: slightly, on still water, as a hull does
/// in a light swell. Lying at a slip, its ramp on the apron, a third of
/// that.
const RISE: f64 = 0.06;
const ROLL: f64 = 0.7;
const PITCH: f64 = 0.2;
const AT_SLIP: f64 = 0.3;

/// Its ride `seconds` into its timetable: a few slow swings of unequal
/// periods, so it never quite repeats.
fn ride(seconds: f64, at_slip: bool) -> [f64; 3] {
    let swing = |period: f64, phase: f64| (std::f64::consts::TAU * seconds / period + phase).sin();
    let share = if at_slip { AT_SLIP } else { 1.0 };
    [
        RISE * share * (0.7 * swing(6.8, 0.0) + 0.3 * swing(3.1, 1.3)),
        ROLL * share * (0.75 * swing(7.9, 0.7) + 0.25 * swing(4.3, 2.1)),
        PITCH * share * swing(5.6, 1.9),
    ]
}

/// Where a ferry on `route` with `timing` is `elapsed` seconds after it
/// set off; `docks` says whether each end meets a slip (the -X end at its
/// first, the +X end at its other), whose ramp comes down there.
pub(crate) fn place(route: &Route, timing: &Timing, docks: [bool; 2], elapsed: f64) -> Place {
    let mut place = place_on(route, timing, docks, elapsed);
    let at_slip = place.along <= 0.0 && docks[0] || place.along >= route.length() && docks[1];
    place.ride = ride(elapsed, at_slip);
    place
}

fn place_on(route: &Route, timing: &Timing, docks: [bool; 2], elapsed: f64) -> Place {
    let length = route.length();
    let (stop, sail) = (timing.stop, timing.sail(length));
    let ramp = |docked: bool, into: Option<f64>| match into {
        Some(into) if docked => {
            let eased = |t: f64| {
                let t = t.clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let down = -RAMP_DOWN;
            if into < SWING {
                RAMP_UP + (down - RAMP_UP) * eased(into / SWING)
            } else if into > stop - SWING {
                down + (RAMP_UP - down) * eased((into - (stop - SWING)) / SWING)
            } else {
                down
            }
        }
        _ => RAMP_UP,
    };
    if elapsed < timing.delay {
        return Place {
            along: 0.0,
            ramps: [ramp(docks[0], Some(SWING)), RAMP_UP],
            ride: [0.0; 3],
        };
    }
    // Set off with its ramp just down at its first slip.
    let cycle = 2.0 * (stop + sail);
    let p = (elapsed - timing.delay + SWING).rem_euclid(cycle);
    if p < stop {
        Place {
            along: 0.0,
            ramps: [ramp(docks[0], Some(p)), RAMP_UP],
            ride: [0.0; 3],
        }
    } else if p < stop + sail {
        Place {
            along: timing.along(length, p - stop),
            ramps: [RAMP_UP; 2],
            ride: [0.0; 3],
        }
    } else if p < 2.0 * stop + sail {
        Place {
            along: length,
            ramps: [RAMP_UP, ramp(docks[1], Some(p - stop - sail))],
            ride: [0.0; 3],
        }
    } else {
        Place {
            along: length - timing.along(length, p - 2.0 * stop - sail),
            ramps: [RAMP_UP; 2],
            ride: [0.0; 3],
        }
    }
}

/// Where a ferry's keel's middle is and how it's turned, at `place`.
pub(crate) fn frame(route: &Route, place: &Place) -> (DVec3, DQuat) {
    let (point, way) = route.at(place.along);
    // Its own +X along the way, rolled about it and pitched about its
    // beam at the waterline.
    let yaw = (-way.z).atan2(way.x);
    let [rise, roll, pitch] = place.ride;
    let turn = DQuat::from_rotation_y(yaw)
        * DQuat::from_rotation_x(roll.to_radians())
        * DQuat::from_rotation_z(pitch.to_radians());
    let water = point + DVec3::Y * m(rise);
    (water - turn * (DVec3::Y * m(FERRY_DRAUGHT)), turn)
}

/// A model as it lies in its part: its middle and size, in its own
/// space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    pub center: Vec3,
}

/// A ferry made to sail: its hull part and its two ramps' parts.
#[derive(Clone, Debug)]
pub(crate) struct Rig {
    pub hull: (InstanceId, Shape),
    /// Its details drawn only near (seams), which go where the hull goes.
    pub details: Option<(InstanceId, Shape)>,
    pub ramps: [(InstanceId, Shape); 2],
    pub route: Route,
    pub docks: [bool; 2],
    /// Where it was last put, to carry what's on its car deck.
    pub last: Option<(DVec3, DQuat)>,
    /// Its engines', horn's and ramps' Sounds.
    pub speakers: Option<super::sounds::Speakers>,
    /// When it was last put, how far along, its ramps and whether each
    /// was swinging: to hear how fast it goes and what just began.
    pub heard: Option<(f64, f64, [f64; 2], [bool; 2])>,
    /// The slips it sails between (its -X end's, its +X end's).
    pub slips: [Option<InstanceId>; 2],
}

/// One of a slip's gates as made: its part, its model's shape, its hinge
/// in the world, how it's turned closed and how open (raised).
#[derive(Clone, Copy, Debug)]
pub(crate) struct GateRig {
    pub part: (InstanceId, Shape),
    pub hinge: DVec3,
    pub closed: DQuat,
    pub open: DQuat,
}

/// Every sailing ferry this device shows, the slips' gates, and where
/// each ferry that doesn't sail lies.
#[derive(Default)]
pub struct Ferries {
    rigs: BTreeMap<InstanceId, Rig>,
    /// Each slip's gates, and whether they're open.
    gates: BTreeMap<InstanceId, (Vec<GateRig>, bool)>,
    /// The slip each ferry that doesn't sail lies at, its ramp down.
    moored: BTreeMap<InstanceId, InstanceId>,
}

impl Ferries {
    pub(crate) fn set(&mut self, ferry: InstanceId, rig: Option<Rig>) {
        match rig {
            Some(rig) => {
                self.rigs.insert(ferry, rig);
            }
            None => {
                self.rigs.remove(&ferry);
            }
        }
    }

    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.rigs.remove(&id);
        self.moored.remove(&id);
        self.gates.remove(&id);
    }

    /// The ferry `ferry`, which doesn't sail, lies at `slip` (or none).
    pub(crate) fn moor(&mut self, world: &mut World, ferry: InstanceId, slip: Option<InstanceId>) {
        match slip {
            Some(slip) => {
                self.moored.insert(ferry, slip);
            }
            None => {
                self.moored.remove(&ferry);
            }
        }
        self.open_moored(world);
    }

    /// The slip `slip`'s gates, as made (closed), opened straight away if
    /// a ferry that doesn't sail lies there: nothing else would open them
    /// before a ferry next runs.
    pub(crate) fn set_gates(&mut self, world: &mut World, slip: InstanceId, gates: Vec<GateRig>) {
        self.gates.insert(slip, (gates, false));
        self.open_moored(world);
    }

    /// Opens the gates of each slip a ferry that doesn't sail lies at.
    fn open_moored(&mut self, world: &mut World) {
        let moored: Vec<InstanceId> = self.moored.values().copied().collect();
        let open: Vec<InstanceId> = self
            .gates
            .iter()
            .filter(|(_, (_, open))| *open)
            .map(|(&slip, _)| slip)
            .chain(moored)
            .collect();
        self.swing_gates(world, &open);
    }

    /// Opens each slip's gates while a ferry's ramp lies on its apron and
    /// closes them while none does, so nobody walks off its tip into the
    /// water. `down` holds the slips a ferry's ramp lies at.
    fn swing_gates(&mut self, world: &mut World, down: &[InstanceId]) {
        self.gates.retain(|&slip, _| world.get(slip).is_some());
        for (slip, (gates, open)) in &mut self.gates {
            let now = down.contains(slip) || self.moored.values().any(|s| s == slip);
            if now == *open {
                continue;
            }
            *open = now;
            for gate in gates.iter() {
                put(
                    world,
                    gate.part,
                    gate.hinge,
                    if now { gate.open } else { gate.closed },
                );
                let _ = world.set_property(gate.part.0, "CanCollide", Value::Bool(!now));
            }
        }
    }

    /// Puts each sailing ferry where it is `now` (seconds of the shared
    /// clock), with `playing`; while editing each stands at its first
    /// slip, as made. With `leads` (the device running the game) one not
    /// yet set off sets off now.
    pub(crate) fn run(&mut self, world: &mut World, now: f64, playing: bool, leads: bool) {
        self.rigs.retain(|&id, _| world.get(id).is_some());
        self.moored.retain(|&id, _| world.get(id).is_some());
        // While editing each ferry stands at its first slip, its ramp down.
        let mut down: Vec<InstanceId> = Vec::new();
        if !playing {
            down.extend(
                self.rigs
                    .values()
                    .filter(|r| r.docks[0])
                    .filter_map(|r| r.slips[0]),
            );
            self.swing_gates(world, &down);
            return;
        }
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
            let timing = Timing::of(
                number("StopTime", 60.0),
                number("Speed", 22.0),
                number("StartDelay", 0.0),
            );
            let mut departed = number("Departed", 0.0);
            if departed <= 0.0 {
                if !leads {
                    // Not yet set off: at its first slip, its ramp down.
                    down.extend(rig.slips[0].filter(|_| rig.docks[0]));
                    continue;
                }
                let _ = world.set_property(id, "Departed", Value::Number(now));
                departed = now;
            }
            let place = place(&rig.route, &timing, rig.docks, now - departed);
            let at = frame(&rig.route, &place);
            if let Some(last) = rig.last.replace(at) {
                carry(world, id, last, at);
            }
            rig.show(world, &place);
            rig.sound(world, &place, timing.speed, now);
            for k in 0..2 {
                // Its ramp lying on that slip's apron.
                if rig.docks[k] && place.ramps[k] <= -RAMP_DOWN + 1.0 {
                    down.extend(rig.slips[k]);
                }
            }
        }
        self.swing_gates(world, &down);
    }
}

impl Rig {
    /// Its sounds at `place`, `now`, its top speed `top` (units a second):
    /// the engines' hum following how fast it goes, the horn as it leaves
    /// a slip, and a ramp's hydraulics as it starts to swing.
    fn sound(&mut self, world: &mut World, place: &Place, top: f64, now: f64) {
        let Some(speakers) = &self.speakers else {
            return;
        };
        let mut swinging = [false; 2];
        if let Some((then, along, ramps, swung)) = self.heard {
            let elapsed = now - then;
            if elapsed > 0.0 {
                let speed = (place.along - along).abs() / elapsed;
                speakers.hum(world, speed / top.max(1e-3));
            }
            let length = self.route.length();
            let at_slip = |along: f64| along <= 0.0 || along >= length;
            if at_slip(along) && !at_slip(place.along) {
                super::sounds::Speakers::play(world, speakers.horn);
            }
            for k in 0..2 {
                swinging[k] = (place.ramps[k] - ramps[k]).abs() > 1e-9;
                if swinging[k] && !swung[k] {
                    super::sounds::Speakers::play(world, speakers.ramps[k]);
                }
            }
        }
        self.heard = Some((now, place.along, place.ramps, swinging));
    }

    /// Puts its hull and ramps at `place`.
    pub(crate) fn show(&self, world: &mut World, place: &Place) {
        let (keel, turn) = frame(&self.route, place);
        put(world, self.hull, keel, turn);
        if let Some(details) = self.details {
            put(world, details, keel, turn);
        }
        for (k, out) in [-1.0f64, 1.0].into_iter().enumerate() {
            let hinge = keel + turn * DVec3::new(out * m(RAMP_HINGE), m(FERRY_DEPTH), 0.0);
            let end = if out < 0.0 {
                DQuat::from_rotation_y(std::f64::consts::PI)
            } else {
                DQuat::IDENTITY
            };
            let swing = DQuat::from_rotation_z(place.ramps[k].to_radians());
            put(world, self.ramps[k], hinge, turn * end * swing);
        }
    }
}

/// Puts `part` (whose model is `shape`) with its own origin at `origin`,
/// turned by `turn`.
pub(super) fn put(
    world: &mut World,
    (part, shape): (InstanceId, Shape),
    origin: DVec3,
    turn: DQuat,
) {
    let center = origin + turn * shape.center.as_dvec3();
    let _ = world.set_property(part, "Position", Value::Vector3(vector3(center.as_vec3())));
    let _ = world.set_property(
        part,
        "Orientation",
        Value::Vector3(orientation_from_rotation(turn.as_quat())),
    );
}

/// Moves every loose (unanchored) part standing on the car deck of the
/// ferry `ferry` from where it was (`from`) to where it is (`to`): a
/// parked car goes with it.
fn carry(world: &mut World, ferry: InstanceId, from: (DVec3, DQuat), to: (DVec3, DQuat)) {
    if from == to {
        return;
    }
    let half = (m(FERRY_LENGTH / 2.0), m(FERRY_BEAM / 2.0));
    let (low, high) = (m(FERRY_DEPTH - 0.5), m(FERRY_DEPTH + CLEAR));
    let back = from.1.inverse();
    let moved: Vec<(InstanceId, DVec3, DQuat)> = world
        .all_below(world.workspace(), ClassName::is_base_part)
        .into_iter()
        .filter(|&part| !world.is_descendant_of(part, ferry))
        .filter_map(|part| {
            let instance = world.get(part)?;
            if !matches!(instance.property("Anchored"), Some(Value::Bool(false))) {
                return None;
            }
            let at = instance.property("Position").and_then(Value::as_vector3)?;
            let at = DVec3::new(at.x.into(), at.y.into(), at.z.into());
            let local = back * (at - from.0);
            let on = local.x.abs() <= half.0
                && local.z.abs() <= half.1
                && (low..=high).contains(&local.y);
            on.then(|| {
                let turned = to.1 * back;
                let orientation = instance
                    .property("Orientation")
                    .and_then(Value::as_vector3)
                    .unwrap_or_default();
                let own = crate::rotation_from_orientation(Vec3::new(
                    orientation.x,
                    orientation.y,
                    orientation.z,
                ))
                .as_dquat();
                (part, to.0 + to.1 * local, turned * own)
            })
        })
        .collect();
    for (part, at, turn) in moved {
        let _ = world.set_property(part, "Position", Value::Vector3(vector3(at.as_vec3())));
        let _ = world.set_property(
            part,
            "Orientation",
            Value::Vector3(orientation_from_rotation(turn.as_quat())),
        );
    }
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
