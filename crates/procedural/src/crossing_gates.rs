//! A level crossing's signals at work in a game: their lamps flash and
//! their gates come down across the road as a train comes, and go back up
//! once it has gone by.
//!
//! [`stand`] makes what moves on each signal (its gate's arm and its lamps
//! lit) as MeshParts of their own beside the road's pieces, with
//! attributes saying what each is, and its bell's Sound; [`Gates::run`]
//! moves them and rings the bell.

use std::collections::HashMap;
use std::f64::consts::FRAC_PI_2;

use axcenity_assets::{Assets, Model, Primitive};
use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, Vector3, World};
use axcenity_mesh_edit::profile::Body;
use glam::{DQuat, DVec3, Vec3};

use crate::rail::train::AHEAD_STEP;
use crate::rail_crossings::Signal;
use crate::sketch::material_look;
use crate::street_kit::railroad::{LENS_LIT, crossing_signal_rig};
use crate::street_kit::shapes::Place;
use crate::{NEXT_MODEL, add_result, vector3};

/// Seconds ahead a train sets a crossing's lamps flashing (US rules ask
/// for at least 20), how long after they start its gates begin to come
/// down (3 to 5), and the seconds its gates take to come down and to go
/// back up.
pub(crate) const WARNING: f64 = 25.0;
pub(crate) const GATE_DELAY: f64 = 4.0;
pub(crate) const GATE_LOWERS: f64 = 10.0;
pub(crate) const GATE_RISES: f64 = 7.0;
/// Each lamp of a pair flashes 45 times a minute, the two in turn.
const FLASHES_A_SECOND: f64 = 45.0 / 60.0;
/// Seconds after [`WARNING`] a crossing whose gates are down looks for
/// the next train: one that close behind keeps them down, rather than
/// their going up and straight back down (they stay up, dark, at least
/// this less [`GATE_RISES`]).
pub(crate) const KEEP_DOWN: f64 = 15.0;
/// Units past the road a train still counts as on it.
pub(crate) const ON_PAST: f64 = 3.0;

/// Seconds more than [`WARNING`] less its run to the road a train standing
/// before a crossing waits, so the lamps light a moment after it stops.
const HOLD_PAST_STOP: f64 = 1.0;

/// The least a train must wait at a stop where its middle is at `from`,
/// before running on to `to` (units along its way), so that every level
/// crossing between (`crossings`: along and how far either way of it a
/// train is on the road) has warned for [`WARNING`] seconds by the time
/// it reaches the road: the lamps light while it stands, and its gates
/// are down before it moves off far enough to reach the road. `half` is
/// half the train's length; it runs up to `speed` units/s, speeding up
/// at `rate`. 0 where none needs it; a crossing it stands on (its train
/// over the road) needs none: its gates are down already.
pub(crate) fn hold_before(
    crossings: &[(f64, f64)],
    (from, to): (f64, f64),
    half: f64,
    (speed, rate): (f64, f64),
) -> f64 {
    let way = if to >= from { 1.0 } else { -1.0 };
    crossings
        .iter()
        .filter(|&&(at, _)| (at - from) * way > 0.0 && (to - at) * way >= -1e-6)
        .filter_map(|&(at, clear)| {
            let gap = (at - from) * way - clear - ON_PAST - half;
            (gap > 0.0).then(|| WARNING + HOLD_PAST_STOP - from_rest(gap, speed, rate))
        })
        .fold(0.0, f64::max)
}

/// Seconds a train takes to run `distance` units from a stand, speeding
/// up at `rate` units/s² to `speed` units/s.
fn from_rest(distance: f64, speed: f64, rate: f64) -> f64 {
    let (v, a) = (speed.max(1e-6), rate.max(1e-6));
    if distance <= v * v / (2.0 * a) {
        (2.0 * distance / a).sqrt()
    } else {
        distance / v + v / (2.0 * a)
    }
}

/// The attributes on a moving part: the crossing it guards (`Crossing`:
/// where the road's middle meets the track's; `CrossingClear`: units from
/// there a train is on the road); on its gate's arm, where it turns about
/// (`GatePivot`, `GateAxis`) and its middle raised (`GateRaised`); and on
/// a lamp lit, which it is (`Flashes`: 0 or 1 for each of a pair flashing
/// in turn, 2 steady).
const CROSSING: &str = "Crossing";
const CLEAR: &str = "CrossingClear";
const PIVOT: &str = "GatePivot";
const AXIS: &str = "GateAxis";
const RAISED: &str = "GateRaised";
const FLASHES: &str = "Flashes";
/// On every moving part, whether the crossing is closed: true from when
/// its lamps light till its gates are up and dark again, for a script
/// (a car that stops for it) to read with `GetAttribute`.
const CLOSED: &str = "CrossingClosed";
/// On every moving part, the middle of its signal's lanes' stop line at
/// its edge toward the traffic coming in: where a car waits.
const STOP_LINE: &str = "CrossingStopLine";
/// The Sound on each signal's first lamp lit that rings its bell.
const BELL: &str = "CrossingBell";

/// Makes the moving parts of each of `signals` (a level crossing's, by
/// the road `road`): its gate's arm raised and its lamps lit, hidden. Their
/// models go in `assets` and their ids in `models`.
pub(crate) fn stand(
    world: &mut World,
    assets: &Assets,
    road: InstanceId,
    signals: &[Signal],
    models: &mut Vec<String>,
) -> Vec<InstanceId> {
    let mut out = Vec::new();
    if !signals.is_empty() {
        crate::crossing_bell::keep(assets);
    }
    for signal in signals {
        let rig = crossing_signal_rig(signal.arm);
        let place = Place::upright(signal.foot, signal.toward_road);
        let guards = [
            (CROSSING, Value::Vector3(vector3(signal.crossing.as_vec3()))),
            (CLEAR, Value::Number(signal.clear)),
            (CLOSED, Value::Bool(false)),
            (
                STOP_LINE,
                Value::Vector3(vector3(signal.stop_line.as_vec3())),
            ),
        ];
        let turns = [
            (
                PIVOT,
                Value::Vector3(vector3(place.point(rig.pivot).as_vec3())),
            ),
            (AXIS, Value::Vector3(vector3(place.z.as_vec3()))),
        ];
        let mut add = |world: &mut World,
                       made: Option<(InstanceId, String, Vec3)>,
                       more: &[(&str, Value)]| {
            let Some((part, model, center)) = made else {
                return;
            };
            for (name, value) in guards.iter().chain(more) {
                let _ = world.set_attribute(part, name, Some(value.clone()));
            }
            if more.iter().any(|(name, _)| *name == PIVOT) {
                let _ = world.set_attribute(part, RAISED, Some(Value::Vector3(vector3(center))));
            }
            out.push(part);
            models.push(model);
        };
        for part in &rig.arm {
            let look = Look {
                material: part.material,
                color: part.color,
                lit: false,
            };
            let made = make(
                world,
                assets,
                road,
                part.name,
                &place.body(&part.body),
                look,
            );
            add(world, made, &turns);
        }
        let lit = Look {
            material: Material::Neon,
            color: LENS_LIT,
            lit: true,
        };
        for (k, body) in rig.lit.iter().enumerate() {
            let made = make(
                world,
                assets,
                road,
                "CrossingLampsLit",
                &place.body(body),
                lit,
            );
            let lamp = made.as_ref().map(|(part, _, _)| *part);
            add(world, made, &[(FLASHES, Value::Number(k as f64))]);
            if k == 0
                && let Some(lamp) = lamp
            {
                bell(world, lamp);
            }
        }
        for (k, body) in rig.arm_lit.iter().enumerate() {
            let made = make(
                world,
                assets,
                road,
                "CrossingGateLampsLit",
                &place.body(body),
                lit,
            );
            let mut more = turns.to_vec();
            more.push((FLASHES, Value::Number(k as f64)));
            add(world, made, &more);
        }
    }
    out
}

/// A bell's Sound on `part`: looped, heard at full loudness near the
/// signal and fading out with distance ([`crossing_bell::HEARD`](crate::crossing_bell::HEARD)).
fn bell(world: &mut World, part: InstanceId) -> Option<InstanceId> {
    let sound = world.create(ClassName::Sound).ok()?;
    let _ = world.set_name(sound, BELL);
    let (near, far) = crate::crossing_bell::HEARD;
    for (key, value) in [
        (
            "SoundId",
            Value::String(crate::crossing_bell::BELL.to_owned()),
        ),
        ("Volume", Value::Number(0.8)),
        ("Looped", Value::Bool(true)),
        ("Spatial", Value::Bool(true)),
        ("RollOffMinDistance", Value::Number(near / 0.35)),
        ("RollOffMaxDistance", Value::Number(far / 0.35)),
    ] {
        let _ = world.set_property(sound, key, value);
    }
    world.set_parent(sound, Some(part)).ok()?;
    Some(sound)
}

#[derive(Clone, Copy)]
struct Look {
    material: Material,
    color: Color3,
    /// A lamp lit: hidden till it flashes, casting no shadow.
    lit: bool,
}

/// A MeshPart of `body` (world units) in `road`: its id, its model's and
/// its middle.
fn make(
    world: &mut World,
    assets: &Assets,
    road: InstanceId,
    name: &str,
    body: &Body,
    look: Look,
) -> Option<(InstanceId, String, Vec3)> {
    if body.indices.is_empty() {
        return None;
    }
    let primitive = Primitive::new(
        body.positions.clone(),
        body.normals.clone(),
        body.uvs.clone(),
        body.indices.clone(),
        material_look(look.material, look.color),
    );
    let model = Model::from_primitives_with_copies(vec![primitive], body.pieces.clone()).ok()?;
    let model_id = format!(
        ":runtime/road{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let center = Vec3::from(model.center);
    let size = crate::roads::drawn_size(Vec3::from(model.size));
    assets.insert(&model_id, model);
    let mut properties = vec![
        ("Anchored", Value::Bool(true)),
        ("MeshId", Value::String(model_id.clone())),
        ("Position", Value::Vector3(vector3(center))),
        ("Size", Value::Vector3(vector3(size))),
        ("Material", Value::Material(look.material)),
        ("Color", Value::Color3(look.color)),
        ("CanCollide", Value::Bool(false)),
        ("CastShadow", Value::Bool(!look.lit)),
    ];
    if look.lit {
        properties.push(("Transparency", Value::Number(1.0)));
    }
    let part = add_result(world, road, name, properties)?;
    Some((part, model_id, center))
}

/// Every level crossing's signals, as they're shown now.
#[derive(Default)]
pub(crate) struct Gates {
    /// Each road's crossings, as found among its parts as made with the
    /// signature.
    roads: HashMap<InstanceId, (u64, Vec<Crossing>)>,
    /// When they last ran (seconds of the shared clock).
    last: Option<f64>,
}

/// One crossing's moving parts, and how it's going.
struct Crossing {
    at: DVec3,
    clear: f64,
    arm: Vec<Arm>,
    /// Its lamps lit: each of a pair flashing in turn, and steady.
    lamps: [Vec<InstanceId>; 3],
    /// Its signals' bells, and whether they're ringing.
    bells: Vec<InstanceId>,
    ringing: bool,
    /// All its moving parts, and whether they say it's closed.
    parts: Vec<InstanceId>,
    closed: bool,
    /// Since when trains have been coming or on it.
    warned: Option<f64>,
    /// How far its gates are down: 0 raised to 1 down.
    down: f64,
    /// How far down they're shown, and which lamps are.
    shown: (f64, [bool; 3]),
    /// Whether the game was running last time (as it starts, its gates
    /// are put as they'd be had it been running all along).
    was_playing: bool,
}

/// A part of a gate's arm: where it turns about, and its middle raised.
struct Arm {
    part: InstanceId,
    pivot: DVec3,
    axis: DVec3,
    raised: DVec3,
}

impl Gates {
    /// Shows each level crossing (made by the roads `roads`: each one's id,
    /// the signature it was made with and its parts) `now`: with `playing`,
    /// its lamps flash while any of `trains` (each one's id, its cars'
    /// middles now and every [`AHEAD_STEP`] seconds ahead, and how far
    /// each car reaches, as [`Trains::ahead`](crate::rail::train::Trains::ahead)
    /// has them) is on it or will be within [`WARNING`] seconds (within
    /// [`KEEP_DOWN`] more while it's closed), and its gates come down;
    /// while editing they stand raised and dark.
    pub(crate) fn run<'a>(
        &mut self,
        world: &mut World,
        roads: impl Iterator<Item = (InstanceId, u64, &'a [InstanceId])>,
        trains: &[(InstanceId, Vec<Vec<DVec3>>, f64)],
        now: f64,
        playing: bool,
    ) {
        let mut seen = Vec::new();
        for (road, signature, parts) in roads {
            seen.push(road);
            if self.roads.get(&road).is_some_and(|(s, _)| *s == signature) {
                continue;
            }
            self.roads
                .insert(road, (signature, crossings(world, parts)));
        }
        self.roads.retain(|road, _| seen.contains(road));
        let step = self.last.map_or(0.0, |last| (now - last).clamp(0.0, 0.5));
        self.last = Some(now);
        let flash = (now * FLASHES_A_SECOND).fract() < 0.5;
        for (_, crossings) in self.roads.values_mut() {
            for crossing in crossings {
                crossing.run(world, trains, now, step, playing, flash);
            }
        }
    }
}

impl Crossing {
    fn run(
        &mut self,
        world: &mut World,
        trains: &[(InstanceId, Vec<Vec<DVec3>>, f64)],
        now: f64,
        step: f64,
        playing: bool,
        flash: bool,
    ) {
        // Seconds till the first train is on it (0: one is now).
        let near = self.clear + ON_PAST;
        let on_it = |middles: &Vec<DVec3>, reach: f64| {
            distance(self.at, middles, reach).is_some_and(|far| far < near)
        };
        let comes_in = trains
            .iter()
            .filter_map(|(_, samples, reach)| {
                samples
                    .iter()
                    .position(|middles| on_it(middles, *reach))
                    .map(|k| k as f64 * AHEAD_STEP)
            })
            .reduce(f64::min);
        // Its gates down (and not yet going up), it looks further ahead:
        // one more train soon after keeps them down.
        let ahead = if self.down >= 1.0 && self.warned.is_some() {
            WARNING + KEEP_DOWN
        } else {
            WARNING
        };
        let warned = playing && comes_in.is_some_and(|t| t <= ahead);
        if !playing {
            self.down = 0.0;
            self.warned = None;
        } else if !self.was_playing {
            // The game starts: as it would be had it been running, from
            // when the first train coming lit its lamps.
            match comes_in.filter(|&t| t <= WARNING) {
                Some(t) => {
                    let since = now - (WARNING - t);
                    self.warned = Some(since);
                    self.down = ((now - since - GATE_DELAY) / GATE_LOWERS).clamp(0.0, 1.0);
                }
                None => {
                    self.warned = None;
                    self.down = 0.0;
                }
            }
        } else if warned {
            let since = *self.warned.get_or_insert(now);
            if now - since >= GATE_DELAY {
                self.down = (self.down + step / GATE_LOWERS).min(1.0);
            }
        } else {
            self.warned = None;
            self.down = (self.down - step / GATE_RISES).max(0.0);
        }
        self.was_playing = playing;
        let lit = warned || self.down > 0.0;
        let lamps = [lit && flash, lit && !flash, lit];
        if lit != self.closed {
            self.closed = lit;
            for &part in &self.parts {
                let _ = world.set_attribute(part, CLOSED, Some(Value::Bool(lit)));
            }
        }
        // The bells ring from when the lamps light till the gates are
        // down, then fall quiet (as the MUTCD lets them, 8C.08), and
        // again while they go up.
        let ringing = lit && self.down < 1.0;
        if ringing != self.ringing {
            self.ringing = ringing;
            for &bell in &self.bells {
                if ringing {
                    let _ = world.set_property(bell, "TimePosition", Value::Number(0.0));
                }
                let _ = world.set_property(bell, "Playing", Value::Bool(ringing));
            }
        }
        if (self.shown.0 - self.down).abs() > 1e-6 {
            self.shown.0 = self.down;
            // Easing in and out, as its motor does.
            let eased = self.down * self.down * (3.0 - 2.0 * self.down);
            for arm in &self.arm {
                let turn = DQuat::from_axis_angle(arm.axis, -FRAC_PI_2 * eased);
                let middle = arm.pivot + turn * (arm.raised - arm.pivot);
                let _ = world.set_property(
                    arm.part,
                    "Position",
                    Value::Vector3(vector3(middle.as_vec3())),
                );
                let _ = world.set_property(
                    arm.part,
                    "Orientation",
                    Value::Vector3(crate::orientation_from_rotation(turn.as_quat())),
                );
            }
        }
        for (k, parts) in self.lamps.iter().enumerate() {
            if self.shown.1[k] != lamps[k] {
                self.shown.1[k] = lamps[k];
                let hidden = Value::Number(if lamps[k] { 0.0 } else { 1.0 });
                for &part in parts {
                    let _ = world.set_property(part, "Transparency", hidden.clone());
                }
            }
        }
    }
}

/// The crossings `parts` (a road's) guard, from their attributes.
fn crossings(world: &World, parts: &[InstanceId]) -> Vec<Crossing> {
    let mut out: Vec<Crossing> = Vec::new();
    let vector = |part: InstanceId, name: &str| -> Option<DVec3> {
        let v: Vector3 = world.get(part)?.attribute(name)?.as_vector3()?;
        Some(DVec3::new(f64::from(v.x), f64::from(v.y), f64::from(v.z)))
    };
    for &part in parts {
        let Some(at) = vector(part, CROSSING) else {
            continue;
        };
        let attribute = |name: &str| world.get(part)?.attribute(name)?.as_number();
        let k = match out.iter().position(|c| c.at.distance(at) < 1e-3) {
            Some(k) => k,
            None => {
                out.push(Crossing {
                    at,
                    clear: attribute(CLEAR).unwrap_or(0.0),
                    arm: Vec::new(),
                    lamps: Default::default(),
                    bells: Vec::new(),
                    ringing: false,
                    parts: Vec::new(),
                    closed: false,
                    warned: None,
                    down: 0.0,
                    shown: (0.0, [false; 3]),
                    was_playing: false,
                });
                out.len() - 1
            }
        };
        let crossing = &mut out[k];
        crossing.parts.push(part);
        if let (Some(pivot), Some(axis), Some(raised)) = (
            vector(part, PIVOT),
            vector(part, AXIS),
            vector(part, RAISED),
        ) {
            crossing.arm.push(Arm {
                part,
                pivot,
                axis: axis.normalize_or(DVec3::Z),
                raised,
            });
        }
        if let Some(k) = attribute(FLASHES) {
            crossing.lamps[(k as usize).min(2)].push(part);
            let bells = world
                .get(part)
                .map(|p| p.children().to_vec())
                .unwrap_or_default();
            crossing.bells.extend(
                bells
                    .into_iter()
                    .filter(|&child| world.get(child).is_some_and(|c| c.name() == BELL)),
            );
        }
    }
    out
}

/// How far (units, in plan) `at` is from a train whose cars' middles are
/// `middles`, each car reaching `reach` either side.
fn distance(at: DVec3, middles: &[DVec3], reach: f64) -> Option<f64> {
    let flat = |p: DVec3| glam::DVec2::new(p.x, p.z);
    let at = flat(at);
    let points: Vec<_> = middles.iter().map(|&p| flat(p)).collect();
    match points.as_slice() {
        [] => None,
        [one] => Some((one.distance(at) - reach).max(0.0)),
        [first, .., last] => {
            // Out past each end car's middle by its reach.
            let n = points.len();
            let out_front = *first + (*first - points[1]).normalize_or_zero() * reach;
            let out_back = *last + (*last - points[n - 2]).normalize_or_zero() * reach;
            let line: Vec<_> = std::iter::once(out_front)
                .chain(points.iter().copied())
                .chain(std::iter::once(out_back))
                .collect();
            line.windows(2)
                .map(|w| {
                    let (a, b) = (w[0], w[1]);
                    let ab = b - a;
                    let t = ((at - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
                    (a + ab * t).distance(at)
                })
                .min_by(f64::total_cmp)
        }
    }
}
