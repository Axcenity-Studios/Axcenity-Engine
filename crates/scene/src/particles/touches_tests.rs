//! Plants pushed aside (vegetation touch).

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_render::PlantTouch;

use super::{PlantTouches, SPRING_BACK};

const FRAME: f32 = 1.0 / 60.0;

fn part(
    world: &mut World,
    parent: InstanceId,
    at: Vector3,
    size: Vector3,
    anchored: bool,
) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(parent)).unwrap();
    world
        .set_property(part, "Size", Value::Vector3(size))
        .unwrap();
    world
        .set_property(part, "Position", Value::Vector3(at))
        .unwrap();
    world
        .set_property(part, "Anchored", Value::Bool(anchored))
        .unwrap();
    part
}

fn crate_at(world: &mut World, x: f32, anchored: bool) -> InstanceId {
    let workspace = world.workspace();
    part(
        world,
        workspace,
        Vector3::new(x, 1.0, 0.0),
        Vector3::new(2.0, 2.0, 2.0),
        anchored,
    )
}

fn move_to(world: &mut World, id: InstanceId, x: f32) {
    let at = world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    world
        .set_property(id, "Position", Value::Vector3(Vector3::new(x, at.y, at.z)))
        .unwrap();
}

fn touches(t: &PlantTouches) -> Vec<PlantTouch> {
    t.touches().collect()
}

#[test]
fn an_unanchored_crate_presses_plants_from_the_first_look_and_an_anchored_one_does_not() {
    let mut world = World::new();
    crate_at(&mut world, 0.0, false);
    crate_at(&mut world, 20.0, true);
    let mut t = PlantTouches::default();
    t.update(&world, FRAME);
    let found = touches(&t);
    assert_eq!(found.len(), 1, "{found:?}");
    let touch = found[0];
    assert!(!touch.trodden && touch.strength == 1.0);
    assert!((touch.bottom - 0.0).abs() < 1e-4 && (touch.top - 2.0).abs() < 1e-4);
    assert!((touch.radius - 1.0).abs() < 1e-4, "{touch:?}");
    assert!(
        touch.from.distance(touch.to) < 1e-4,
        "a square crate presses round its middle"
    );
    assert!(!t.is_active(), "nothing to spring back yet");
}

#[test]
fn what_moves_leaves_a_trail_that_springs_back() {
    let mut world = World::new();
    let block = crate_at(&mut world, 0.0, false);
    let mut t = PlantTouches::default();
    t.update(&world, FRAME);
    for step in 1..=30 {
        move_to(&mut world, block, step as f32 * 0.2);
        t.update(&world, FRAME);
    }
    let trail: Vec<_> = touches(&t)
        .into_iter()
        .filter(|touch| touch.trodden)
        .collect();
    assert!(trail.len() >= 3, "{trail:?}");
    assert!(t.is_active());
    // Every stretch runs the way it went.
    assert!(trail.iter().all(|touch| touch.to.x >= touch.from.x));
    // Older stretches have sprung back more.
    let first = trail.iter().map(|t| t.strength).fold(1.0, f32::min);
    assert!(first < 1.0, "{trail:?}");
    // Long after, only the crate itself is left.
    let mut left = SPRING_BACK + 0.1;
    while left > 0.0 {
        t.update(&world, 0.25);
        left -= 0.25;
    }
    assert!(!t.is_active());
    let found = touches(&t);
    assert_eq!(
        found.len(),
        2,
        "the crate, and the stretch since its last mark: {found:?}"
    );
    assert!((found[0].from.x - 6.0).abs() < 1.1, "{found:?}");
}

#[test]
fn a_character_presses_as_one_round_body() {
    let mut world = World::new();
    let workspace = world.workspace();
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(workspace)).unwrap();
    let humanoid = world.create(ClassName::Humanoid).unwrap();
    world.set_parent(humanoid, Some(model)).unwrap();
    part(
        &mut world,
        model,
        Vector3::new(0.0, 3.0, 0.0),
        Vector3::new(2.0, 2.0, 1.0),
        false,
    );
    part(
        &mut world,
        model,
        Vector3::new(-0.5, 1.0, 0.0),
        Vector3::new(1.0, 2.0, 1.0),
        false,
    );
    part(
        &mut world,
        model,
        Vector3::new(0.5, 1.0, 0.0),
        Vector3::new(1.0, 2.0, 1.0),
        false,
    );
    let mut t = PlantTouches::default();
    t.update(&world, FRAME);
    let found = touches(&t);
    assert_eq!(found.len(), 1, "{found:?}");
    let body = found[0];
    assert!(
        body.from == body.to && body.from.length() < 1e-4,
        "{body:?}"
    );
    assert!((body.bottom - 0.0).abs() < 1e-4 && (body.top - 4.0).abs() < 1e-4);
    assert!((body.radius - 0.75).abs() < 1e-4, "{body:?}");
}

#[test]
fn an_anchored_part_presses_only_while_it_moves_and_a_deleted_one_not_at_all() {
    let mut world = World::new();
    let door = crate_at(&mut world, 0.0, true);
    let rolling = crate_at(&mut world, 30.0, false);
    let mut t = PlantTouches::default();
    t.update(&world, FRAME);
    move_to(&mut world, door, 0.3);
    t.update(&world, FRAME);
    assert_eq!(touches(&t).iter().filter(|touch| !touch.trodden).count(), 2);
    for _ in 0..8 {
        t.update(&world, 0.25);
    }
    let left: Vec<_> = touches(&t)
        .into_iter()
        .filter(|touch| !touch.trodden)
        .collect();
    assert_eq!(left.len(), 1, "the door was let go: {left:?}");
    assert!(left[0].from.x > 20.0);
    world.destroy(rolling).unwrap();
    t.update(&world, FRAME);
    assert!(
        touches(&t).iter().all(|touch| touch.trodden),
        "{:?}",
        touches(&t)
    );
}

#[test]
fn a_long_part_presses_along_its_length_and_a_floor_not_at_all() {
    let mut world = World::new();
    let workspace = world.workspace();
    part(
        &mut world,
        workspace,
        Vector3::new(0.0, 0.5, 0.0),
        Vector3::new(1.0, 1.0, 6.0),
        false,
    );
    part(
        &mut world,
        workspace,
        Vector3::new(50.0, 0.5, 0.0),
        Vector3::new(40.0, 1.0, 40.0),
        false,
    );
    let mut t = PlantTouches::default();
    t.update(&world, FRAME);
    let found = touches(&t);
    assert_eq!(found.len(), 1, "{found:?}");
    let log = found[0];
    assert!((log.radius - 0.5).abs() < 1e-4);
    assert!(
        (log.from.y + 2.5).abs() < 1e-4 && (log.to.y - 2.5).abs() < 1e-4,
        "{log:?}"
    );
}
