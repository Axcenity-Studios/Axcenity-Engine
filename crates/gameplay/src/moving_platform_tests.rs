//! Moving platforms (the obstacle course walk, 2026-12-31): one goes to
//! its End and back, waits at each end, carries what's welded to it, hides
//! its End, and only the server moves it.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::moving_platform::Platforms;
use crate::script_runtime;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn x_of(world: &World, id: InstanceId) -> f32 {
    let at = world.get(id).unwrap().property("Position").unwrap();
    at.as_vector3().unwrap().x
}

fn part(world: &mut World, name: &str, at: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Anchored", Value::Bool(true));
    set(
        world,
        id,
        "Size",
        Value::Vector3(Vector3::new(8.0, 1.0, 8.0)),
    );
    set(world, id, "Position", Value::Vector3(at));
    id
}

/// A platform at x 0 going to an End at x 12, at 6 a second, waiting a
/// second at each end: (platform, End).
fn platform(world: &mut World) -> (InstanceId, InstanceId) {
    let platform = part(world, "Moving Platform", Vector3::new(0.0, 5.0, 0.0));
    let end = part(world, "Moving Platform End", Vector3::new(12.0, 5.0, 0.0));
    let mover = world.create(ClassName::MovingPlatform).unwrap();
    world.set_parent(mover, Some(platform)).unwrap();
    set(world, mover, "End", Value::Instance(Some(end)));
    (platform, end)
}

fn step(platforms: &mut Platforms, world: &mut World, seconds: f64, frames: usize) {
    for _ in 0..frames {
        platforms.step(world, seconds / frames as f64);
    }
}

#[test]
fn it_goes_to_its_end_waits_and_comes_back() {
    let mut world = World::new();
    let (platform, end) = platform(&mut world);
    let mut platforms = Platforms::default();
    platforms.step(&mut world, 0.0);
    assert_eq!(x_of(&world, platform), 0.0);
    step(&mut platforms, &mut world, 1.0, 60);
    assert!((x_of(&world, platform) - 6.0).abs() < 0.05, "halfway");
    step(&mut platforms, &mut world, 1.5, 90);
    assert!(
        (x_of(&world, platform) - 12.0).abs() < 0.01,
        "waits at the end"
    );
    step(&mut platforms, &mut world, 1.0, 60);
    assert!(
        (x_of(&world, platform) - 9.0).abs() < 0.05,
        "on its way back"
    );
    // A late frame of 4 s: back at the start (1.5 s), a second's wait,
    // then 1.5 s out again.
    platforms.step(&mut world, 4.0);
    assert!(
        (x_of(&world, platform) - 9.0).abs() < 0.05,
        "{}",
        x_of(&world, platform)
    );
    // The End is hidden and doesn't collide; the platform carries riders.
    let end_part = world.get(end).unwrap();
    assert_eq!(end_part.property("Transparency"), Some(&Value::Number(1.0)));
    assert_eq!(end_part.property("CanCollide"), Some(&Value::Bool(false)));
    assert_eq!(x_of(&world, end), 12.0, "the End stays put");
    let carries = world
        .get(platform)
        .unwrap()
        .attribute(axcenity_character::CARRIES_RIDERS)
        .cloned();
    assert_eq!(carries, Some(Value::Bool(true)));
}

#[test]
fn what_is_welded_to_it_goes_with_it_and_off_it_stays_put() {
    let mut world = World::new();
    let (platform, _) = platform(&mut world);
    let rail = part(&mut world, "Rail", Vector3::new(0.0, 6.0, 3.5));
    let weld = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(weld, Some(platform)).unwrap();
    set(&mut world, weld, "Part0", Value::Instance(Some(platform)));
    set(&mut world, weld, "Part1", Value::Instance(Some(rail)));
    let mover = world.get(platform).unwrap().children()[0];
    let mut platforms = Platforms::default();
    step(&mut platforms, &mut world, 1.0, 60);
    assert!((x_of(&world, rail) - x_of(&world, platform)).abs() < 1e-3);
    // Off, it stays where it is.
    set(&mut world, mover, "Enabled", Value::Bool(false));
    let x = x_of(&world, platform);
    step(&mut platforms, &mut world, 1.0, 60);
    assert_eq!(x_of(&world, platform), x);
}

#[test]
fn the_server_moves_it_in_play() {
    let mut world = World::new();
    let (platform, _) = platform(&mut world);
    let mut runtime = script_runtime();
    for _ in 0..90 {
        runtime.step(&mut world, 1.0 / 60.0);
    }
    let x = x_of(&world, platform);
    assert!(x > 5.0 && x < 12.0, "moved to {x}");
}
