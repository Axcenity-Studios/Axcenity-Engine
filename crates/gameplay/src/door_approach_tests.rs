//! Doors that open by themselves as a player walks up (`Opens`
//! "WhenNear"): Mechanisms and floor plan doors, locked ones with a key,
//! and closing again after the player leaves (the game jobs walk,
//! 2026-12-30: a beginner's door that opens as you walk up needed a
//! script).

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use axcenity_script::ScriptRuntime;

use crate::doors::{LINGER, NEAR};
use crate::mechanism::PROMPT_NAME;
use crate::script_runtime;

const FRAME: f64 = 1.0 / 60.0;

fn steps(runtime: &mut ScriptRuntime, world: &mut World, seconds: f64) {
    for _ in 0..(seconds / FRAME).round() as usize {
        runtime.step(world, FRAME);
    }
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

fn when_near() -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "DoorOpens".to_owned(),
        item: "WhenNear".to_owned(),
    })
}

/// An anchored 4 x 7 part at `position` in `parent`.
fn part(world: &mut World, name: &str, parent: InstanceId, position: Vector3) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_name(part, name).unwrap();
    set(world, part, "Position", Value::Vector3(position));
    set(
        world,
        part,
        "Size",
        Value::Vector3(Vector3::new(4.0, 7.0, 0.2)),
    );
    set(world, part, "Anchored", Value::Bool(true));
    world.set_parent(part, Some(parent)).unwrap();
    part
}

/// The local player's character: a Model with one Body part, `x` units
/// along from the door.
fn character(runtime: &ScriptRuntime, world: &mut World, x: f32) -> (InstanceId, InstanceId) {
    let player = runtime.local_player().unwrap();
    let character = world.create(ClassName::Model).unwrap();
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    let body = part(world, "Body", character, Vector3::new(x, 3.0, 0.0));
    set(world, player, "Character", Value::Instance(Some(character)));
    (player, body)
}

fn walk_to(world: &mut World, body: InstanceId, x: f32) {
    set(
        world,
        body,
        "Position",
        Value::Vector3(Vector3::new(x, 3.0, 0.0)),
    );
}

#[test]
fn a_mechanism_door_opens_as_a_player_walks_up_and_closes_after_they_leave() {
    let mut world = World::new();
    let workspace = world.workspace();
    let door = part(&mut world, "Door", workspace, Vector3::new(2.0, 3.5, 0.0));
    let m = world.create(ClassName::Mechanism).unwrap();
    world.set_parent(m, Some(door)).unwrap();
    set(&mut world, m, "Opens", when_near());
    let mut runtime = script_runtime();
    runtime.step(&mut world, 0.0);
    let (_, body) = character(&runtime, &mut world, 40.0);
    steps(&mut runtime, &mut world, 0.5);
    assert!(!flag(&world, m, "IsOpen"), "nobody near");
    assert!(
        world.find_first_child(door, PROMPT_NAME).is_none(),
        "no prompt to press"
    );

    walk_to(&mut world, body, 2.0 + NEAR - 2.0);
    steps(&mut runtime, &mut world, 0.1);
    assert!(flag(&world, m, "IsOpen"), "opens as they come near");

    walk_to(&mut world, body, 40.0);
    steps(&mut runtime, &mut world, LINGER / 2.0);
    assert!(flag(&world, m, "IsOpen"), "stays open a moment");
    steps(&mut runtime, &mut world, LINGER);
    assert!(!flag(&world, m, "IsOpen"), "closes after they leave");
}

#[test]
fn a_locked_one_opens_only_for_a_player_holding_its_key() {
    let mut world = World::new();
    let workspace = world.workspace();
    let door = part(&mut world, "Door", workspace, Vector3::new(2.0, 3.5, 0.0));
    let m = world.create(ClassName::Mechanism).unwrap();
    world.set_parent(m, Some(door)).unwrap();
    set(&mut world, m, "Opens", when_near());
    set(&mut world, m, "IsLocked", Value::Bool(true));
    set(
        &mut world,
        m,
        "KeyItem",
        Value::String("Cellar Key".to_owned()),
    );
    let mut runtime = script_runtime();
    runtime.step(&mut world, 0.0);
    let (player, _) = character(&runtime, &mut world, 4.0);
    steps(&mut runtime, &mut world, 0.5);
    assert!(!flag(&world, m, "IsOpen"), "locked");

    let key = world.create(ClassName::Tool).unwrap();
    world.set_name(key, "Cellar Key").unwrap();
    world.set_parent(key, Some(player)).unwrap();
    steps(&mut runtime, &mut world, 0.1);
    assert!(flag(&world, m, "IsOpen"));
    assert!(!flag(&world, m, "IsLocked"), "the key unlocked it");
}

#[test]
fn a_floor_plan_door_opens_as_a_player_walks_up() {
    let mut world = World::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    // A wall 20 long along X with a door in its middle.
    let wall = world.create(ClassName::PlanWall).unwrap();
    set(
        &mut world,
        wall,
        "Start",
        Value::Vector2(Vector2::new(0.0, 0.0)),
    );
    set(
        &mut world,
        wall,
        "End",
        Value::Vector2(Vector2::new(20.0, 0.0)),
    );
    world.set_parent(wall, Some(plan)).unwrap();
    let door = world.create(ClassName::PlanOpening).unwrap();
    set(&mut world, door, "Wall", Value::Instance(Some(wall)));
    for (name, value) in [("Sill", 0.0), ("Height", 7.5), ("Offset", 10.0)] {
        set(&mut world, door, name, Value::Number(value));
    }
    world.set_parent(door, Some(plan)).unwrap();
    let mut runtime = script_runtime();
    runtime.step(&mut world, 0.0);
    // Beside the door, outside.
    let (_, body) = character(&runtime, &mut world, 10.0);
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(10.0, 3.0, -4.0)),
    );
    steps(&mut runtime, &mut world, 0.2);
    assert!(
        !world.get(door).unwrap().children().is_empty(),
        "the plan made its parts"
    );
    assert!(!flag(&world, door, "IsOpen"), "opened by pressing E");

    set(&mut world, door, "Opens", when_near());
    steps(&mut runtime, &mut world, 0.2);
    assert!(flag(&world, door, "IsOpen"), "opens as they stand near");
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(10.0, 3.0, -60.0)),
    );
    steps(&mut runtime, &mut world, LINGER + 0.2);
    assert!(!flag(&world, door, "IsOpen"));
}
