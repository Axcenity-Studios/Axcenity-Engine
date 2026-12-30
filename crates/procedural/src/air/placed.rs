//! An **Airliner** standing in the world: the airliner ([`super::airliner`])
//! parked on its wheels at its Position, its nose along its front (-Z),
//! with a set of boarding stairs at its front door when `Stairs` is on,
//! and an Attachment named `FrontDoor` where that door opens, for a
//! stair or a jet bridge to meet.
//!
//! It's parked: nothing moves it yet. Its parts are made again whenever
//! its settings change, and are never saved.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{DQuat, DVec3, Vec3};

use super::airliner::in_units;
use super::airliner_skin::front_door;
use crate::street_kit::{Fixture, Part};
use crate::{
    NEXT_MODEL, Outcome, add_instance, add_result, orientation_from_rotation,
    rotation_from_orientation, vector3,
};

/// The name of the Attachment where the front door opens.
pub const FRONT_DOOR: &str = "FrontDoor";

/// The Airliner `id`'s Position (the ground under its middle), its turn
/// (Orientation, degrees) and whether it has stairs at its door.
fn settings(world: &World, id: InstanceId) -> Option<(DVec3, Vec3, bool)> {
    let instance = world.get(id)?;
    let vector = |name: &str| {
        instance
            .property(name)
            .and_then(Value::as_vector3)
            .map_or(Vec3::ZERO, |v| Vec3::new(v.x, v.y, v.z))
    };
    let stairs = instance
        .property("Stairs")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    Some((vector("Position").as_dvec3(), vector("Orientation"), stairs))
}

/// The airliner as it's parked: its shape, its solid pieces and, with
/// `stairs`, the boarding stairs at its front door (all in units).
pub fn parked(stairs: bool) -> Fixture {
    // Boarding by its stairs, its front door stands open.
    let mut fixture = super::airliner::airliner_with(stairs);
    let mut pieces = super::solid::pieces(stairs);
    if stairs {
        super::airliner_stairs::stairs(&mut fixture.parts, &mut pieces);
    }
    // A part with pieces and no faces: what collides, drawn not at all.
    let solid = axcenity_mesh_edit::profile::Body {
        pieces,
        ..Default::default()
    };
    let mut part = Part::new(
        "AirlinerSolid",
        in_units(solid),
        axcenity_core::Material::SmoothPlastic,
        super::airliner::WHITE,
    );
    part.collides = true;
    fixture.parts.push(part);
    fixture
}

/// Where the front door opens, units in the airliner's own space, and
/// the way out of it there (-X, its left).
pub fn front_door_spot() -> (DVec3, DVec3) {
    (front_door() / 0.35, -DVec3::X)
}

/// The Airliner `id`: parked on its wheels at its Position.
pub(crate) fn make_airliner(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let Some((position, orientation, stairs)) = settings(world, id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let Some(model) = parked(stairs).model() else {
        return (Vec::new(), Vec::new(), None);
    };
    let center = DVec3::from(model.center.map(f64::from));
    let size = Vec3::from(model.size);
    let model_id = format!(
        ":runtime/airliner{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    assets.insert(&model_id, model);
    let turn: DQuat = rotation_from_orientation(orientation).as_dquat();
    let middle = position + turn * center;
    let Some(part) = add_result(
        world,
        id,
        "Airliner",
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Size", Value::Vector3(vector3(size))),
            ("CanCollide", Value::Bool(true)),
            ("Position", Value::Vector3(vector3(middle.as_vec3()))),
            (
                "Orientation",
                Value::Vector3(orientation_from_rotation(turn.as_quat())),
            ),
        ],
    ) else {
        return (Vec::new(), Vec::new(), None);
    };
    // The door's spot, in the part's own space, looking out of the door
    // (an Attachment looks along its -Z: turned a quarter, out along -X).
    let (door, _) = front_door_spot();
    let _ = add_instance(
        world,
        part,
        ClassName::Attachment,
        FRONT_DOOR,
        vec![
            (
                "Position",
                Value::Vector3(vector3((door - center).as_vec3())),
            ),
            ("Orientation", Value::Vector3(Vector3::new(0.0, 90.0, 0.0))),
        ],
    );
    (vec![part], vec![model_id], None)
}
