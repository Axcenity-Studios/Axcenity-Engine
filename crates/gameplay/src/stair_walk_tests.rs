//! A character walking up a floor plan's stairs (Paul's building list,
//! stair details): with `SmoothCollision` on it goes up one smooth slope,
//! not a bump at each step.

use axcenity_assets::Assets;
use axcenity_character::{Controllers, MoveInput};
use axcenity_core::{ClassName, InstanceId, Value, Vector2, Vector3, World};
use axcenity_procedural::Generators;

const FRAME: f32 = 1.0 / 60.0;

fn child(world: &mut World, class: ClassName, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn block(world: &mut World, size: Vector3, position: Vector3) {
    let workspace = world.workspace();
    let part = child(world, ClassName::Part, workspace);
    for (name, value) in [("Size", size), ("Position", position)] {
        world
            .set_property(part, name, Value::Vector3(value))
            .unwrap();
    }
    world
        .set_property(part, "Anchored", Value::Bool(true))
        .unwrap();
}

/// The body's height each frame as a character walks up a flight of
/// stairs from 2 to 14 along +Z (11 up), onto a floor at its top.
fn walk_up(smooth: bool) -> Vec<(f32, f32)> {
    let mut world = World::new();
    let workspace = world.workspace();
    block(
        &mut world,
        Vector3::new(40.0, 1.0, 40.0),
        Vector3::new(0.0, -0.5, 0.0),
    );
    block(
        &mut world,
        Vector3::new(8.0, 11.0, 10.0),
        Vector3::new(0.0, 5.5, 19.0),
    );
    let plan = child(&mut world, ClassName::FloorPlan, workspace);
    let stair = child(&mut world, ClassName::PlanStair, plan);
    for (name, at) in [("Start", (0.0, 2.0)), ("End", (0.0, 14.0))] {
        world
            .set_property(stair, name, Value::Vector2(Vector2::new(at.0, at.1)))
            .unwrap();
    }
    world
        .set_property(stair, "SmoothCollision", Value::Bool(smooth))
        .unwrap();
    let assets = Assets::default();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let model = child(&mut world, ClassName::Model, workspace);
    let body = child(&mut world, ClassName::Part, model);
    world.set_name(body, "Body").unwrap();
    world
        .set_property(body, "Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0)))
        .unwrap();
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 1.0, -2.0)),
        )
        .unwrap();
    child(&mut world, ClassName::ThirdPersonController, model);
    let mut controllers = Controllers::default();
    // Away from the camera behind it: towards +Z.
    let input = MoveInput {
        back: true,
        ..MoveInput::default()
    };
    // Up and a little way onto the floor at the top, or 3 seconds.
    let mut path = Vec::new();
    for _ in 0..180 {
        controllers.step(&mut world, &assets, input, FRAME);
        let at = world.get(body).unwrap().property("Position").unwrap();
        let at = at.as_vector3().unwrap();
        path.push((at.z, at.y));
        if at.z > 16.0 {
            break;
        }
    }
    path
}

#[test]
fn a_character_walks_up_smooth_stairs_in_one_slope_and_steps_climb_in_bumps() {
    let biggest_rise = |path: &[(f32, f32)]| {
        path.windows(2)
            .map(|pair| pair[1].1 - pair[0].1)
            .fold(0.0, f32::max)
    };
    let smooth = walk_up(true);
    let &(z, y) = smooth.last().unwrap();
    // On the floor at the top: 11 up, the body's middle 1 above.
    assert!(z > 16.0 && (y - 12.0).abs() < 0.1, "{z} {y}: {smooth:?}");
    // Never higher than a slope climbs in a frame, never dropping back.
    assert!(
        biggest_rise(&smooth) < 0.3,
        "{}: {smooth:?}",
        biggest_rise(&smooth)
    );
    let drops = smooth
        .windows(2)
        .filter(|pair| pair[1].1 < pair[0].1 - 0.02)
        .count();
    assert_eq!(drops, 0, "{smooth:?}");
    // Step by step it gets up too, a riser (11/15) at a time.
    let steps = walk_up(false);
    let &(z, y) = steps.last().unwrap();
    assert!(z > 16.0 && (y - 12.0).abs() < 0.1, "{z} {y}: {steps:?}");
    assert!(
        biggest_rise(&steps) > 0.5,
        "{}: {steps:?}",
        biggest_rise(&steps)
    );
}

/// Up a PlanRamp from 2 to 34 along +Z, 2 up (1 in 16), onto a floor at
/// its top: the body's height when it's past the top.
#[test]
fn a_character_walks_up_a_ramp_onto_the_floor_at_its_top() {
    let mut world = World::new();
    let workspace = world.workspace();
    block(
        &mut world,
        Vector3::new(40.0, 1.0, 80.0),
        Vector3::new(0.0, -0.5, 10.0),
    );
    block(
        &mut world,
        Vector3::new(8.0, 2.0, 10.0),
        Vector3::new(0.0, 1.0, 39.0),
    );
    let plan = child(&mut world, ClassName::FloorPlan, workspace);
    let ramp = child(&mut world, ClassName::PlanRamp, plan);
    for (name, at) in [("Start", (0.0, 2.0)), ("End", (0.0, 34.0))] {
        world
            .set_property(ramp, name, Value::Vector2(Vector2::new(at.0, at.1)))
            .unwrap();
    }
    let assets = Assets::default();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let model = child(&mut world, ClassName::Model, workspace);
    let body = child(&mut world, ClassName::Part, model);
    world.set_name(body, "Body").unwrap();
    world
        .set_property(body, "Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0)))
        .unwrap();
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 1.0, -2.0)),
        )
        .unwrap();
    child(&mut world, ClassName::ThirdPersonController, model);
    let mut controllers = Controllers::default();
    let input = MoveInput {
        back: true,
        ..MoveInput::default()
    };
    let mut at = Vector3::new(0.0, 0.0, 0.0);
    for _ in 0..300 {
        controllers.step(&mut world, &assets, input, FRAME);
        at = world
            .get(body)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap();
        if at.z > 36.0 {
            break;
        }
    }
    assert!(at.z > 36.0 && (at.y - 3.0).abs() < 0.1, "{at:?}");
}
