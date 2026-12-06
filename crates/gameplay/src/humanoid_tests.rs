//! Humanoids' `MoveTo` plans on the game's one navigation mesh (M13).

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_character::Controllers;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_nav::{Agents, SharedNavMesh};

use crate::humanoid::{Humanoids, Request};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn child(world: &mut World, class: ClassName, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A floor and a character with a Humanoid standing on it at (-10, 0, 0).
fn floor_and_character() -> (World, InstanceId) {
    let mut world = World::new();
    let workspace = world.workspace();
    let floor = child(&mut world, ClassName::Part, workspace);
    set(
        &mut world,
        floor,
        "Size",
        Value::Vector3(Vector3::new(40.0, 1.0, 40.0)),
    );
    set(
        &mut world,
        floor,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let model = child(&mut world, ClassName::Model, workspace);
    let body = child(&mut world, ClassName::Part, model);
    set(
        &mut world,
        body,
        "Size",
        Value::Vector3(Vector3::new(2.0, 5.0, 1.0)),
    );
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(-10.0, 2.5, 0.0)),
    );
    let humanoid = child(&mut world, ClassName::Humanoid, model);
    (world, humanoid)
}

fn walk_east(humanoids: &mut Humanoids, world: &mut World, humanoid: InstanceId) {
    humanoids.requests.0.borrow_mut().push(Request::MoveTo {
        humanoid,
        target: Vector3::new(10.0, 0.0, 0.0),
        part: None,
    });
    humanoids.step(
        world,
        &Assets::default(),
        &Controllers::default(),
        1.0 / 60.0,
    );
}

#[test]
fn move_to_plans_on_the_mesh_the_agents_walk_on() {
    let (mut world, humanoid) = floor_and_character();
    let agents = Agents::default();
    let shared = agents.nav_mesh();
    let mut humanoids = Humanoids::default();
    humanoids.share_nav_mesh(agents.nav_mesh());
    walk_east(&mut humanoids, &mut world, humanoid);
    // No agents stepped, so the Humanoid built the shared mesh.
    let mesh = shared.current().expect("built for the MoveTo").mesh;
    assert!(mesh.cell_at(Vector3::new(0.0, 0.0, 0.0)).is_some());

    // Planning again uses the same mesh; nothing is built twice.
    walk_east(&mut humanoids, &mut world, humanoid);
    assert!(Arc::ptr_eq(&shared.current().unwrap().mesh, &mesh));
}

#[test]
fn without_a_shared_mesh_move_to_builds_its_own() {
    let (mut world, humanoid) = floor_and_character();
    let unrelated = SharedNavMesh::default();
    let mut humanoids = Humanoids::default();
    walk_east(&mut humanoids, &mut world, humanoid);
    assert!(unrelated.current().is_none());
    // It found a path on a mesh of its own and set off east.
    let model = world.get(humanoid).unwrap().parent().unwrap();
    let controller = world
        .find_first_child(model, "ThirdPersonController")
        .unwrap();
    let direction = world.get(controller).unwrap().property("MoveDirection");
    match direction {
        Some(Value::Vector3(direction)) => assert!(direction.x > 0.9, "{direction:?}"),
        other => panic!("{other:?}"),
    }
}

/// How fast the Humanoid's Animator says it walks (its `Speed`) while a
/// carried part (a magazine taken to the hand: Massless, not colliding)
/// moves about inside the character for a second.
fn speed_with_a_carried_part(root: bool) -> f64 {
    let (mut world, humanoid) = floor_and_character();
    let model = world.get(humanoid).unwrap().parent().unwrap();
    if root {
        let body = world.get(model).unwrap().children()[0];
        world.set_name(body, "HumanoidRootPart").unwrap();
    }
    let animator = child(&mut world, ClassName::Animator, model);
    world
        .animator_mut(animator)
        .unwrap()
        .parameters
        .insert("Speed".into(), axcenity_core::Parameter::Number(0.0));
    let magazine = child(&mut world, ClassName::Part, model);
    set(&mut world, magazine, "Massless", Value::Bool(true));
    set(&mut world, magazine, "CanCollide", Value::Bool(false));
    set(
        &mut world,
        magazine,
        "Size",
        Value::Vector3(Vector3::new(0.1, 0.4, 0.2)),
    );
    let mut humanoids = Humanoids::default();
    let mut fastest: f64 = 0.0;
    for frame in 0..60 {
        // Out from the body and back, about 0.67 units, as a reload moves
        // it from the well to the pouch.
        let out = (frame as f32 / 60.0 * std::f32::consts::TAU).sin() * 0.67;
        set(
            &mut world,
            magazine,
            "Position",
            Value::Vector3(Vector3::new(-10.0 + 1.0 + out.abs(), 2.5, out)),
        );
        humanoids.step(
            &mut world,
            &Assets::default(),
            &Controllers::default(),
            1.0 / 60.0,
        );
        if let Some(axcenity_core::Parameter::Number(speed)) =
            world.animator(animator).unwrap().parameters.get("Speed")
        {
            fastest = fastest.max(*speed);
        }
    }
    fastest
}

#[test]
fn a_part_carried_inside_the_character_does_not_count_as_walking() {
    // E3 (weapons POC L-POC-1): a magazine reparented to the character
    // moved its feet, so Walk replaced the reload.
    let with_root = speed_with_a_carried_part(true);
    assert!(with_root < 0.01, "measured by the root part: {with_root}");
    let without_root = speed_with_a_carried_part(false);
    assert!(
        without_root < 0.01,
        "a Massless part that doesn't collide is left out: {without_root}"
    );
}
