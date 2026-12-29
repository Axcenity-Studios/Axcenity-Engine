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
use axcenity_core::{InstanceId, Value, Vector3, World};
use glam::{DQuat, DVec3, Vec3};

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

/// The Ferry `id`: the car ferry, its keel `FERRY_DRAUGHT` under the
/// water at its Position (or under its Position, with no water there).
pub(crate) fn make_ferry(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let Some((position, orientation)) = placement(world, id) else {
        return (Vec::new(), Vec::new(), None);
    };
    // Its own origin is its keel's middle.
    let water = water_under(world, position).unwrap_or(position.y);
    let keel = DVec3::new(position.x, water - m(super::FERRY_DRAUGHT), position.z);
    put(
        world,
        assets,
        id,
        "Ferry",
        super::car_ferry(),
        keel,
        orientation,
    )
}

/// The FerrySlip `id`: a slip whose ramp is hinged at its Position (the
/// quay's top), its tip level with the car deck of a ferry on the water
/// under the ramp's far end.
pub(crate) fn make_slip(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let Some((position, orientation)) = placement(world, id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let tip = position + turn(orientation) * DVec3::X * m(super::slip::RAMP_LENGTH);
    let below = water_under(world, tip)
        .map(|water| (position.y - water) * 0.35)
        .unwrap_or(QUAY_OVER_WATER);
    let slip = super::ferry_slip(below);
    put(world, assets, id, "FerrySlip", slip, position, orientation)
}

/// `fixture` as one MeshPart named `name` in `id`, its own origin at
/// `origin` turned by `orientation`. Its parts don't collide yet (riding
/// one comes with its decks' own collision).
fn put(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    name: &str,
    fixture: Fixture,
    origin: DVec3,
    orientation: Vec3,
) -> Outcome {
    let Some(model) = fixture.model() else {
        return (Vec::new(), Vec::new(), None);
    };
    let rotation = turn(orientation);
    let center = origin + rotation * Vec3::from(model.center).as_dvec3();
    let size = Vec3::from(model.size);
    let model_id = format!(
        ":runtime/ferry{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    assets.insert(&model_id, model);
    let results = add_result(
        world,
        id,
        name,
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(center.as_vec3()))),
            (
                "Orientation",
                Value::Vector3(crate::orientation_from_rotation(rotation.as_quat())),
            ),
            ("Size", Value::Vector3(vector3(size))),
            ("CanCollide", Value::Bool(false)),
        ],
    );
    (results.into_iter().collect(), vec![model_id], None)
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
    for point in [position, tip] {
        water_under(world, point).map(f64::to_bits).hash(hasher);
    }
}

#[cfg(test)]
#[path = "placed_tests.rs"]
mod tests;
