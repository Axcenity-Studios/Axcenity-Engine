//! A **Ferry** and a **FerrySlip** standing in the world: the car ferry
//! ([`super::car_ferry`]) afloat with its waterline on the water under
//! it, and a slip ([`super::ferry_slip`]) on a quay, its ramp's tip at the
//! level the water there puts a ferry's car deck.
//!
//! Both are built along their own X; in the world their length runs
//! along their -Z (their front), so a slip and a ferry turned the same
//! way line up: the slip's ramp reaches out along its front, and a ferry
//! in front of it lies end on to the ramp.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{DQuat, DVec3, Vec3};

use super::End;
use super::outside::DETAILS_DRAWN_WITHIN;
use super::run::{Ferries, GateRig, Rig, Route, Shape, Timing, place};
use crate::street_kit::{Fixture, m};
use crate::{NEXT_MODEL, Outcome, add_result, rotation_from_orientation, vector3};

/// How far under a slip's hinge the water lies when there's none under
/// its ramp, metres: a quay's top over the sea (the Coast tool's Quay,
/// 4 units), so its ramp lies level.
pub const QUAY_OVER_WATER: f64 = 1.4;

/// Where a Ferry or FerrySlip stands: its Position and its turn (its
/// Orientation, degrees).
fn placement(world: &World, id: InstanceId) -> Option<(DVec3, Vec3)> {
    let instance = world.get(id)?;
    let vector = |name: &str| {
        instance
            .property(name)
            .and_then(Value::as_vector3)
            .map_or(Vec3::ZERO, |v| Vec3::new(v.x, v.y, v.z))
    };
    Some((vector("Position").as_dvec3(), vector("Orientation")))
}

/// How its own space (X along it, metres in units) turns into the
/// world's: along its front (-Z), then by its Orientation.
fn turn(orientation: Vec3) -> DQuat {
    rotation_from_orientation(orientation).as_dquat()
        * DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2)
}

/// The water surface straight under `point` (units), if there's water
/// there or below it within [`LOOK_DOWN`] units: a ferry put a little
/// over the water floats on it, and a slip's quay stands over it.
fn water_under(world: &World, point: DVec3) -> Option<f64> {
    let bodies = axcenity_core::water::WaterBodies::of(world);
    [0.1, 2.0, 8.0, LOOK_DOWN].into_iter().find_map(|down| {
        let p = (point - DVec3::Y * down).as_vec3();
        bodies
            .at(Vector3::new(p.x, p.y, p.z))
            .map(|sample| f64::from(sample.surface))
    })
}

/// How far under a Ferry or a slip's ramp tip water is looked for, units.
const LOOK_DOWN: f64 = 40.0;

/// The attribute a sailing ferry's hull and ramps carry, so a character
/// standing on them goes with them however far they sailed in one frame:
/// the character crate's `CARRIES_RIDERS` (this crate doesn't depend on
/// that one).
const CARRIES_RIDERS: &str = "CarriesRiders";

/// How near a slip's berth a Ferry must be put to lie in it, units
/// (30 m): it then lies end on to the ramp, its car deck under the apron.
pub const DOCK_REACH: f64 = 30.0 / 0.35;

/// Where a ferry lies docked at the FerrySlip `slip`: its middle (level
/// with the slip's hinge; the water decides its height) and its turn,
/// the same as the slip's, so its -X end is under the apron.
pub fn berth(world: &World, slip: InstanceId) -> Option<(DVec3, Vec3)> {
    let (hinge, orientation) = placement(world, slip)?;
    let out =
        super::slip::RAMP_LENGTH + super::slip::APRON - APRON_ON_DECK + super::FERRY_LENGTH / 2.0;
    Some((hinge + turn(orientation) * DVec3::X * m(out), orientation))
}

/// Where a person stands to watch a ferry at the FerrySlip `slip`: on
/// the quay a little behind the ramp's hinge and beside it, at eye
/// height (1.7 m), and what they look at, the middle of the ship lying
/// in the berth, a few metres up. Units. Play to watch it sail starts
/// the Scene view's camera there, as a train line's Play does on its
/// platform.
pub fn quay_view(world: &World, slip: InstanceId) -> Option<(DVec3, DVec3)> {
    let (hinge, orientation) = placement(world, slip)?;
    let (ship, _) = berth(world, slip)?;
    let along = turn(orientation);
    let eye = hinge + along * DVec3::new(m(-6.0), 0.0, m(7.0)) + DVec3::Y * m(1.7);
    Some((eye, ship + DVec3::Y * m(3.0)))
}

/// How much of the slip's apron lies on a docked ferry's car deck,
/// metres.
const APRON_ON_DECK: f64 = 0.6;

/// The FerrySlip nearest `position` whose berth is within
/// [`DOCK_REACH`] (across the ground), and that berth.
fn nearest_berth(world: &World, position: DVec3) -> Option<(InstanceId, DVec3, Vec3)> {
    let flat = |p: DVec3| p.with_y(0.0);
    world
        .all_below(world.workspace(), |class| class == ClassName::FerrySlip)
        .into_iter()
        .filter_map(|slip| berth(world, slip).map(|(at, turn)| (slip, at, turn)))
        .map(|(slip, at, turn)| (flat(at).distance(flat(position)), slip, at, turn))
        .filter(|(away, ..)| *away <= DOCK_REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, slip, at, turn)| (slip, at, turn))
}

/// The berth of the FerrySlip nearest `near` that no Ferry lies at yet:
/// that slip, where a Ferry put there lies (units) and its Orientation.
/// What Insert ▸ Ferry puts a new ferry in, so it docks at once.
pub fn free_berth(world: &World, near: DVec3) -> Option<(InstanceId, DVec3, Vec3)> {
    let taken: Vec<InstanceId> = world
        .all_below(world.workspace(), |class| class == ClassName::Ferry)
        .into_iter()
        .filter_map(|ferry| docked_at(world, ferry))
        .collect();
    let flat = |p: DVec3| p.with_y(0.0);
    world
        .all_below(world.workspace(), |class| class == ClassName::FerrySlip)
        .into_iter()
        .filter(|slip| !taken.contains(slip))
        .filter_map(|slip| berth(world, slip).map(|(at, turn)| (slip, at, turn)))
        .min_by(|a, b| {
            flat(a.1)
                .distance(flat(near))
                .total_cmp(&flat(b.1).distance(flat(near)))
        })
}

/// The FerrySlip the Ferry `ferry` lies at: one whose berth is within
/// [`DOCK_REACH`] of where it was put.
pub fn docked_at(world: &World, ferry: InstanceId) -> Option<InstanceId> {
    let is_ferry = world
        .get(ferry)
        .is_some_and(|i| i.class() == ClassName::Ferry);
    let (position, _) = placement(world, ferry).filter(|_| is_ferry)?;
    nearest_berth(world, position).map(|(slip, ..)| slip)
}

/// The FerrySlip a Ferry sails to (its `Destination`), if it's one in
/// the world other than `from`.
fn destination(world: &World, ferry: InstanceId, from: Option<InstanceId>) -> Option<InstanceId> {
    let slip = world.get(ferry)?.property("Destination")?;
    let Value::Instance(Some(slip)) = *slip else {
        return None;
    };
    world
        .get(slip)
        .is_some_and(|i| i.class() == ClassName::FerrySlip)
        .then_some(slip)
        .filter(|&slip| Some(slip) != from)
}

/// The Ferry `id`: the car ferry, its keel `FERRY_DRAUGHT` under the
/// water at its Position (or under its Position, with no water there).
/// Put within [`DOCK_REACH`] of a FerrySlip's berth, it lies there end on
/// to the ramp, that end's ramp let down, so people and vehicles can go
/// aboard over the apron.
pub(crate) fn make_ferry(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    ferries: &mut Ferries,
) -> Outcome {
    ferries.forget(id);
    let Some((position, orientation)) = placement(world, id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let docked = nearest_berth(world, position);
    let (at, orientation) = docked.map_or((position, orientation), |(_, at, turn)| (at, turn));
    let water = |world: &World, p: DVec3| water_under(world, p).unwrap_or(p.y);
    let to_slip = destination(world, id, docked.map(|(slip, ..)| slip));
    let to = to_slip.and_then(|slip| berth(world, slip));
    // A route it can't sail stands it where it is, and says why.
    let blocked = to
        .is_some()
        .then(|| route_check(world, id).and_then(|check| check.problem))
        .flatten();
    let to = to.filter(|_| blocked.is_none());
    let Some((b_at, b_turn)) = to else {
        ferries.moor(world, id, docked.map(|(slip, ..)| slip));
        let ferry = super::docked_ferry([docked.is_some(), false]);
        // Its own origin is its keel's middle.
        let keel = DVec3::new(at.x, water(world, at) - m(super::FERRY_DRAUGHT), at.z);
        let (mut parts, mut models, _) = put(world, assets, id, "Ferry", ferry, keel, orientation);
        // Its seams and the like, drawn only near.
        if let Some((part, shape, model)) = model_part(
            world,
            assets,
            id,
            "FerryDetails",
            super::ferry_details(),
            DETAILS_DRAWN_WITHIN,
        ) {
            super::run::put(world, (part, shape), keel, turn(orientation));
            parts.push(part);
            models.push(model);
        }
        let problem = blocked.map(|problem| {
            format!(
                "This ferry can't sail to its Destination. {}",
                problem.words()
            )
        });
        return (parts, models, problem);
    };
    // A ferry on its way: its ramps are parts of their own that swing.
    let route = Route::new(
        at,
        turn(orientation) * DVec3::X,
        b_at,
        -(turn(b_turn) * DVec3::X),
        [water(world, at), water(world, b_at)],
    );
    let mut made = (Vec::new(), Vec::new(), None);
    let mut part = |world: &mut World, name: &str, fixture: Fixture, within: f32| {
        let (part, shape, model) = model_part(world, assets, id, name, fixture, within)?;
        made.0.push(part);
        made.1.push(model);
        Some((part, shape))
    };
    let hull = part(world, "Ferry", super::ferry_with([End::Apart; 2]), 0.0);
    let details = part(
        world,
        "FerryDetails",
        super::ferry_details(),
        DETAILS_DRAWN_WITHIN,
    );
    let ramps = [
        part(world, "FerryRamp1", super::ferry_ramp(), 0.0),
        part(world, "FerryRamp2", super::ferry_ramp(), 0.0),
    ];
    if let (Some(hull), [Some(r1), Some(r2)]) = (hull, ramps) {
        // It sails by the clock, so after a slow frame it's further on
        // than a part that was put somewhere: what stands on its decks and
        // ramps still goes with it (`axcenity_character::CARRIES_RIDERS`).
        for part in [hull.0, r1.0, r2.0] {
            let _ = world.set_attribute(part, CARRIES_RIDERS, Some(Value::Bool(true)));
        }
        super::sounds::keep(assets);
        let speakers = super::sounds::Speakers::on(world, hull.0, [r1.0, r2.0]);
        let rig = Rig {
            hull,
            details,
            ramps: [r1, r2],
            route,
            docks: [docked.is_some(), true],
            last: None,
            speakers,
            heard: None,
            slips: [docked.map(|(slip, ..)| slip), to_slip],
        };
        // Where it stands until it sets off: at its first slip, the ramp
        // there down.
        let timing = Timing::of(0.0, 1.0, 0.0);
        rig.show(world, &place(&rig.route, &timing, rig.docks, 0.0));
        ferries.set(id, Some(rig));
    }
    made
}

/// The FerrySlip `id`: a slip whose ramp is hinged at its Position (the
/// quay's top), its tip level with the car deck of a ferry on the water
/// under the ramp's far end.
pub(crate) fn make_slip(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    ferries: &mut Ferries,
) -> Outcome {
    ferries.forget(id);
    let Some((position, orientation)) = placement(world, id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let tip = position + turn(orientation) * DVec3::X * m(super::slip::RAMP_LENGTH);
    let below = water_under(world, tip)
        .map(|water| (position.y - water) * 0.35)
        .unwrap_or(QUAY_OVER_WATER);
    let slip = super::ferry_slip(below);
    let mut made = put(world, assets, id, "FerrySlip", slip, position, orientation);
    // Its gates, parts of their own that swing up while a ferry's ramp
    // lies on its apron; closed as made.
    let slip_turn = turn(orientation);
    let mut gates = Vec::new();
    for (k, gate) in super::slip::gates(super::slip::tip_drop(below))
        .into_iter()
        .enumerate()
    {
        let name = ["SlipGate1", "SlipGate2"][k];
        let open = gate.raised();
        let pivot = gate.pivot;
        let Some((part, shape, model)) = model_part(world, assets, id, name, gate.fixture, 0.0)
        else {
            continue;
        };
        let hinge = position + slip_turn * DVec3::new(m(pivot.x), m(pivot.y), m(pivot.z));
        let rig = GateRig {
            part: (part, shape),
            hinge,
            closed: slip_turn,
            open: slip_turn * open,
        };
        super::run::put(world, rig.part, rig.hinge, rig.closed);
        made.0.push(part);
        made.1.push(model);
        gates.push(rig);
    }
    ferries.set_gates(world, id, gates);
    made
}

/// `fixture` as one MeshPart named `name` in `id`, its own origin at
/// `origin` turned by `orientation`. It collides as its solid pieces
/// only (its decks, walls and railings), never as one hull round it.
fn put(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    name: &str,
    fixture: Fixture,
    origin: DVec3,
    orientation: Vec3,
) -> Outcome {
    let Some((part, shape, model)) = model_part(world, assets, id, name, fixture, 0.0) else {
        return (Vec::new(), Vec::new(), None);
    };
    super::run::put(world, (part, shape), origin, turn(orientation));
    (vec![part], vec![model], None)
}

/// `fixture` as one MeshPart named `name` in `id` (put anywhere), with
/// its model's shape and the model's name; drawn only `drawn_within`
/// units of the camera (0: at any distance).
fn model_part(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    name: &str,
    fixture: Fixture,
    drawn_within: f32,
) -> Option<(InstanceId, Shape, String)> {
    let mut model = fixture.model()?;
    model.drawn_within = drawn_within;
    let center = DVec3::from(model.center.map(f64::from));
    let shape = Shape {
        center: Vec3::from(model.center),
    };
    let size = Vec3::from(model.size);
    let model_id = format!(
        ":runtime/ferry{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    assets.insert(&model_id, model);
    let part = add_result(
        world,
        id,
        name,
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Size", Value::Vector3(vector3(size))),
            // Details drawn only near (seams) are never in anyone's way.
            ("CanCollide", Value::Bool(drawn_within == 0.0)),
            ("CastShadow", Value::Bool(drawn_within == 0.0)),
        ],
    )?;
    // Its lights, carried with it; none casts a shadow.
    for light in &fixture.lights {
        let (class, mut properties) =
            crate::road_props::light_properties(light, |at| at - center, |toward| toward);
        properties.push(("SitsOnPart", Value::Bool(false)));
        properties.push(("Shadows", Value::Bool(false)));
        properties.push(("ConeSoftness", Value::Number(1.0)));
        let _ = crate::add_instance(world, part, class, "FerryLight", properties);
    }
    Some((part, shape, model_id))
}

/// How deep the water must be under a ferry on its way, metres: its
/// draught and half a metre under its keel.
pub const DEEP_ENOUGH: f64 = super::FERRY_DRAUGHT + 0.5;

/// How far apart a route is checked, metres.
const CHECK_EVERY: f64 = 5.0;

/// What keeps a ferry from sailing to a slip.
#[derive(Clone, Debug, PartialEq)]
pub enum RouteProblem {
    /// It's the slip the ferry lies at.
    SameSlip,
    /// There's no water where a ferry would lie at the slip: its ramp
    /// faces land, or the water's too far below it.
    BerthDry,
    /// Land (or no water) where the route crosses `at` (units).
    Land { at: DVec3 },
    /// Water only `metres` deep where the route crosses `at`, less than
    /// [`DEEP_ENOUGH`].
    Shallow { at: DVec3, metres: f64 },
}

impl RouteProblem {
    /// What's wrong, in a sentence.
    pub fn words(&self) -> String {
        match self {
            RouteProblem::SameSlip => {
                "It's the slip the ferry lies at: pick the slip across the water.".to_owned()
            }
            RouteProblem::BerthDry => {
                "There's no water in front of that slip's ramp: turn the slip to face the water."
                    .to_owned()
            }
            RouteProblem::Land { .. } => {
                "Land is in the way: move a slip so the water between them is clear.".to_owned()
            }
            RouteProblem::Shallow { metres, .. } => {
                format!("Too shallow on the way ({metres} m deep): a ferry needs {DEEP_ENOUGH} m.")
            }
        }
    }
}

/// A ferry's route to a slip, as the editor draws it: points along it on
/// the water (units), and what's wrong with it, if anything.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteCheck {
    pub line: Vec<DVec3>,
    pub problem: Option<RouteProblem>,
}

/// The route the Ferry `ferry` would sail to the FerrySlip `slip`, from
/// the slip it lies at (or where it was put), and whether it can: `None`
/// for something that isn't a ferry and a slip.
pub fn route_to(world: &World, ferry: InstanceId, slip: InstanceId) -> Option<RouteCheck> {
    let is = |id: InstanceId, class: ClassName| world.get(id).is_some_and(|i| i.class() == class);
    if !is(ferry, ClassName::Ferry) || !is(slip, ClassName::FerrySlip) {
        return None;
    }
    let (position, orientation) = placement(world, ferry)?;
    let docked = nearest_berth(world, position);
    let (at, orientation) = docked.map_or((position, orientation), |(_, at, turn)| (at, turn));
    let (b_at, b_turn) = berth(world, slip)?;
    let level = |p: DVec3| water_under(world, p);
    let start = level(at).unwrap_or(at.y);
    let end = level(b_at);
    let route = Route::new(
        at,
        turn(orientation) * DVec3::X,
        b_at,
        -(turn(b_turn) * DVec3::X),
        [start, end.unwrap_or(start)],
    );
    let samples = ((route.length() / m(CHECK_EVERY)).ceil() as usize).max(2);
    let line: Vec<DVec3> = (0..=samples)
        .map(|k| route.at(route.length() * k as f64 / samples as f64).0)
        .collect();
    let problem = if docked.is_some_and(|(from, ..)| from == slip) {
        Some(RouteProblem::SameSlip)
    } else if end.is_none() {
        Some(RouteProblem::BerthDry)
    } else {
        let bodies = axcenity_core::water::WaterBodies::of(world);
        let terrains = crate::floor_plan::Grade::terrains(world);
        let ground = |p: DVec3| {
            terrains
                .iter()
                .filter_map(|(placement, data)| placement.ground_y(data, p.x as f32, p.z as f32))
                .map(f64::from)
                .fold(None, |high: Option<f64>, y| {
                    Some(high.map_or(y, |h| h.max(y)))
                })
        };
        let water_at = |p: DVec3, y: f64| {
            bodies
                .at(Vector3::new(p.x as f32, y as f32, p.z as f32))
                .map(|sample| f64::from(sample.surface))
        };
        // Its ends lie in the slips' berths, checked there; between, all of
        // it must be on water deep enough.
        line.iter()
            .skip(1)
            .take(line.len().saturating_sub(2))
            .find_map(|&p| {
                let Some(surface) = water_at(p, p.y - 0.05) else {
                    return Some(RouteProblem::Land { at: p });
                };
                let floor = ground(p);
                if floor.is_some_and(|floor| floor >= surface) {
                    return Some(RouteProblem::Land { at: p });
                }
                let keel = surface - m(DEEP_ENOUGH);
                let deep = water_at(p, keel).is_some() && floor.is_none_or(|floor| floor < keel);
                (!deep).then(|| {
                    // How deep it is, to the nearest 10 cm.
                    let wet = |tenths: u32| {
                        let y = surface - m(f64::from(tenths) / 10.0);
                        water_at(p, y).is_some() && floor.is_none_or(|floor| floor < y)
                    };
                    let most = (DEEP_ENOUGH * 10.0).round() as u32;
                    let tenths = (1..=most).take_while(|&k| wet(k)).last().unwrap_or(0);
                    RouteProblem::Shallow {
                        at: p,
                        metres: f64::from(tenths) / 10.0,
                    }
                })
            })
    };
    Some(RouteCheck { line, problem })
}

/// The route of the Ferry `ferry` to its own Destination, if it has one.
pub fn route_check(world: &World, ferry: InstanceId) -> Option<RouteCheck> {
    let Value::Instance(Some(slip)) = *world.get(ferry)?.property("Destination")? else {
        return None;
    };
    route_to(world, ferry, slip)
}

/// What a Ferry or FerrySlip is made from besides its own settings: the
/// water under it (and under a slip's ramp tip), so it rises and falls
/// with the water when that changes.
pub(crate) fn inputs(world: &World, id: InstanceId, hasher: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    let Some((position, orientation)) = placement(world, id) else {
        return;
    };
    let tip = position + turn(orientation) * DVec3::X * m(super::slip::RAMP_LENGTH);
    let mut points = vec![position, tip];
    // A ferry docks at the slip nearest it, so every slip counts.
    if world.get(id).is_some_and(|i| i.class() == ClassName::Ferry) {
        for slip in world.all_below(world.workspace(), |class| class == ClassName::FerrySlip) {
            if let Some((at, turn)) = berth(world, slip) {
                at.to_array().map(f64::to_bits).hash(hasher);
                turn.to_array().map(f32::to_bits).hash(hasher);
                points.push(at);
            }
        }
    }
    for point in points {
        water_under(world, point).map(f64::to_bits).hash(hasher);
    }
    // A ferry sails only where its route is clear.
    if world.get(id).is_some_and(|i| i.class() == ClassName::Ferry) {
        format!("{:?}", route_check(world, id).map(|check| check.problem)).hash(hasher);
    }
}

#[cfg(test)]
#[path = "placed_tests.rs"]
mod tests;
