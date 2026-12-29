//! Model pieces a PlanOpening wears (`Shutters`, `ShutterColor`,
//! `HandleModel`, `DeadboltModel`, `KickplateModel`;
//! `floor_plan/shutters.rs`).

use axcenity_assets::Assets;
use axcenity_core::{EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::Generators;
use crate::floor_plan_bracket_tests::block_model;
use crate::floor_plan_tests::{assets, floor_plan, opening, square};
use crate::{SHUTTER_TINT, rotation_from_orientation, v3};

const SHUTTERS: &str = "assets/models/shutters.glb";
const HANDLE: &str = "assets/models/lever.glb";
const DEADBOLT: &str = "assets/models/deadbolt.glb";
const KICKPLATE: &str = "assets/models/kickplate.glb";

fn make_with(world: &mut World, assets: &Assets) {
    let problems = Generators::default().update(world, assets);
    assert!(problems.is_empty(), "{problems:?}");
}

/// What `id` made named `name`: each one's MeshId (if a MeshPart),
/// position, size and the way its front (-Z) faces.
fn made(world: &World, id: InstanceId, name: &str) -> Vec<(String, Vec3, Vec3, Vec3)> {
    world
        .get(id)
        .unwrap()
        .children()
        .iter()
        .map(|&child| world.get(child).unwrap())
        .filter(|part| part.name() == name)
        .map(|part| {
            let vector = |name| v3(part.property(name).unwrap().as_vector3().unwrap());
            let mesh = match part.property("MeshId") {
                Some(Value::String(mesh)) => mesh.clone(),
                _ => String::new(),
            };
            let front = rotation_from_orientation(vector("Orientation")) * -Vec3::Z;
            (mesh, vector("Position"), vector("Size"), front)
        })
        .collect()
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn window(world: &mut World) -> (InstanceId, InstanceId) {
    let plan = floor_plan(world);
    let walls = square(world, plan);
    let id = opening(world, plan, walls[0], "Window");
    set(world, id, "Offset", Value::Number(10.0));
    set(world, id, "Width", Value::Number(4.0));
    set(world, id, "Height", Value::Number(4.0));
    set(world, id, "Sill", Value::Number(3.0));
    (plan, id)
}

#[test]
fn shutters_hang_outside_each_side_of_a_window_painted_their_color() {
    let assets = assets();
    assets.insert(
        &format!("{SHUTTERS}#Left"),
        block_model(Vec3::new(1.0, 4.0, 0.2)),
    );
    assets.insert(
        &format!("{SHUTTERS}#Right"),
        block_model(Vec3::new(1.0, 4.0, 0.2)),
    );
    let mut world = World::new();
    let (_, id) = window(&mut world);
    make_with(&mut world, &assets);
    assert!(made(&world, id, "Shutter").is_empty(), "none until named");
    set(&mut world, id, "Shutters", Value::String(SHUTTERS.into()));
    let green = axcenity_core::Color3::new(0.1, 0.4, 0.2);
    set(&mut world, id, "ShutterColor", Value::Color3(green));
    make_with(&mut world, &assets);
    let shutters = made(&world, id, "Shutter");
    assert_eq!(shutters.len(), 2, "{shutters:?}");
    // The square's first wall runs along X with the room on +Z, so the
    // outside is -Z: seen from there, the left is +X.
    for (mesh, at, size, front) in &shutters {
        let left = mesh.ends_with("#Left");
        // Each half the window wide, 0.04 clear of it, as tall as it.
        let x = 10.0 + if left { 1.0 } else { -1.0 } * (2.0 + 0.04 + 1.0);
        assert!((at.x - x).abs() < 1e-3, "{mesh} at {at}");
        assert!(
            (size.x - 2.0).abs() < 1e-4 && (size.y - 4.0).abs() < 1e-4,
            "{size}"
        );
        assert!((at.y - 5.0).abs() < 1e-4, "from the sill to the head: {at}");
        // Its depth keeps the model's proportions: 0.2 deep for 4 tall.
        assert!((size.z - 0.2).abs() < 1e-4, "{size}");
        // Its back on the wall's outside face (0.5 out), 0.02 off it.
        assert!((at.z - (-0.5 - 0.02 - 0.1)).abs() < 1e-4, "{at}");
        assert!(front.z < -0.999, "it faces out: {front}");
        let part = world
            .get(id)
            .unwrap()
            .children()
            .iter()
            .map(|&c| world.get(c).unwrap())
            .find(|p| p.name() == "Shutter")
            .unwrap();
        assert_eq!(part.attribute(SHUTTER_TINT), Some(&Value::Color3(green)));
    }
    assert!(shutters.iter().any(|s| s.0.ends_with("#Left")));
    assert!(shutters.iter().any(|s| s.0.ends_with("#Right")));
}

#[test]
fn a_shutter_that_would_run_off_its_wall_is_left_off() {
    let assets = assets();
    assets.insert(SHUTTERS, block_model(Vec3::new(1.0, 4.0, 0.2)));
    let mut world = World::new();
    let (_, id) = window(&mut world);
    // Near the wall's start: the shutter on that side has no wall.
    set(&mut world, id, "Offset", Value::Number(3.0));
    set(&mut world, id, "Shutters", Value::String(SHUTTERS.into()));
    make_with(&mut world, &assets);
    let shutters = made(&world, id, "Shutter");
    assert_eq!(shutters.len(), 1, "{shutters:?}");
    // A file without Left and Right objects is used whole.
    assert_eq!(shutters[0].0, SHUTTERS);
    assert!(shutters[0].1.x > 3.0);
}

fn door(world: &mut World) -> InstanceId {
    let plan = floor_plan(world);
    let walls = square(world, plan);
    let id = opening(world, plan, walls[0], "Door");
    set(world, id, "Offset", Value::Number(10.0));
    set(world, id, "Width", Value::Number(3.0));
    set(world, id, "Height", Value::Number(7.0));
    id
}

fn hinge(world: &mut World, id: InstanceId, side: &str) {
    let side = Value::EnumItem(EnumItem {
        enum_name: "PlanOpeningHinge".to_owned(),
        item: side.to_owned(),
    });
    set(world, id, "Hinge", side);
}

#[test]
fn door_hardware_models_go_on_both_faces_of_the_leaf_and_swing_with_it() {
    let assets = assets();
    for hand in ["Right", "Left"] {
        assets.insert(
            &format!("{HANDLE}#{hand}"),
            block_model(Vec3::new(0.4, 0.6, 0.15)),
        );
    }
    assets.insert(DEADBOLT, block_model(Vec3::new(0.2, 0.2, 0.08)));
    assets.insert(KICKPLATE, block_model(Vec3::new(2.0, 0.7, 0.02)));
    let mut world = World::new();
    let id = door(&mut world);
    make_with(&mut world, &assets);
    let built_in = made(&world, id, "Handle").len();
    assert!(built_in >= 4, "the built-in lever: {built_in}");
    set(&mut world, id, "HandleModel", Value::String(HANDLE.into()));
    set(
        &mut world,
        id,
        "DeadboltModel",
        Value::String(DEADBOLT.into()),
    );
    set(
        &mut world,
        id,
        "KickplateModel",
        Value::String(KICKPLATE.into()),
    );
    make_with(&mut world, &assets);
    let handles = made(&world, id, "Handle");
    assert_eq!(handles.len(), 2, "one each face: {handles:?}");
    assert!(handles.iter().all(|h| h.0.starts_with(HANDLE)));
    // One faces out (-Z), one in, each at its own size.
    assert!(handles.iter().any(|h| h.3.z < -0.999) && handles.iter().any(|h| h.3.z > 0.999));
    assert!(
        handles
            .iter()
            .all(|h| (h.2 - Vec3::new(0.4, 0.6, 0.15)).length() < 1e-4)
    );
    // Seen from either face, its lever points to the hinge, so the two
    // faces take opposite hands.
    assert_ne!(handles[0].0, handles[1].0);
    let bolts = made(&world, id, "Deadbolt");
    assert_eq!(bolts.len(), 2, "{bolts:?}");
    assert!(
        bolts.iter().all(|b| b.1.y > handles[0].1.y + 0.3),
        "over the handle"
    );
    let kick = made(&world, id, "Kickplate");
    assert_eq!(kick.len(), 1);
    assert!(kick[0].3.z < -0.999, "on the outside: {:?}", kick[0]);
    assert!(
        kick[0].2.x > 2.0 && kick[0].2.x < 3.0,
        "across the leaf: {:?}",
        kick[0]
    );
    // Its foot is well under the handle, whatever height the floor is at.
    assert!(
        kick[0].1.y < handles[0].1.y - 2.5,
        "at its foot: {:?}",
        kick[0]
    );

    // The other hinge swaps the hands.
    let outside = |world: &World| {
        made(world, id, "Handle")
            .into_iter()
            .find(|h| h.3.z < 0.0)
            .unwrap()
    };
    let left_hung = outside(&world);
    hinge(&mut world, id, "Right");
    make_with(&mut world, &assets);
    let right_hung = outside(&world);
    assert_ne!(left_hung.0, right_hung.0);

    // Ajar, the same pieces stand turned with the leaf.
    let count = world.get(id).unwrap().children().len();
    set(&mut world, id, "Open", Value::Number(60.0));
    make_with(&mut world, &assets);
    assert_eq!(world.get(id).unwrap().children().len(), count);
    let turned = made(&world, id, "Handle");
    assert!(turned.iter().all(|h| h.3.z.abs() < 0.9), "{turned:?}");
}

#[test]
fn model_files_that_arent_there_make_nothing_and_keep_the_built_in_handle() {
    let assets = assets();
    let mut world = World::new();
    let id = door(&mut world);
    let missing = Value::String("assets/models/none.glb".into());
    for name in ["HandleModel", "DeadboltModel", "KickplateModel"] {
        set(&mut world, id, name, missing.clone());
    }
    make_with(&mut world, &assets);
    assert!(made(&world, id, "Handle").len() >= 4);
    // The built-in deadbolt (a rose on each face) stays too.
    assert_eq!(made(&world, id, "Deadbolt").len(), 2);
    assert!(made(&world, id, "Kickplate").is_empty());
    let mut world = World::new();
    let (_, window) = window(&mut world);
    set(&mut world, window, "Shutters", missing);
    make_with(&mut world, &assets);
    assert!(made(&world, window, "Shutter").is_empty());
}
