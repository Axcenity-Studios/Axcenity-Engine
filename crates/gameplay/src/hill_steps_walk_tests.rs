//! A character walking up and down a steep footpath's steps
//! (`procedural::hill_steps`): one smooth slope each way, not a bump at
//! each step.

use axcenity_assets::Assets;
use axcenity_character::{Controllers, MoveInput};
use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3, World};
use axcenity_procedural::Generators;
use axcenity_procedural::paths::PathPreset;

const FRAME: f32 = 1.0 / 60.0;

fn child(world: &mut World, class: ClassName, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn block(world: &mut World, size: Vector3, position: Vector3) -> InstanceId {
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
    part
}

/// A footpath along +Z climbing 3 units (about 1 m) up a hillside from z -3 to z 12,
/// level ground before and after it, and its steps made. Returns the
/// world and the names of what the path laid.
fn hill() -> (World, Assets, Generators, Vec<String>) {
    let mut world = World::new();
    let workspace = world.workspace();
    block(
        &mut world,
        Vector3::new(20.0, 1.0, 40.0),
        Vector3::new(0.0, -0.5, -23.0),
    );
    block(
        &mut world,
        Vector3::new(20.0, 4.0, 30.0),
        Vector3::new(0.0, 1.0, 27.0),
    );
    // The hillside between them, under the path.
    let slope = block(
        &mut world,
        Vector3::new(20.0, 3.0, 15.0),
        Vector3::new(0.0, 1.5, 4.5),
    );
    world
        .set_property(slope, "Shape", Value::PartType(PartType::Wedge))
        .unwrap();
    let spline = child(&mut world, ClassName::Spline, workspace);
    // Straight stretches, so the path lies on the hillside.
    for (y, z) in [(0.0, -30.0), (0.0, -3.0), (3.0, 12.0), (3.0, 40.0)] {
        let point = child(&mut world, ClassName::SplinePoint, spline);
        world
            .set_property(point, "Position", Value::Vector3(Vector3::new(0.0, y, z)))
            .unwrap();
        world
            .set_property(point, "Straight", Value::Bool(true))
            .unwrap();
    }
    let path = child(&mut world, ClassName::TerrainPath, spline);
    for (name, value) in PathPreset::Footpath.properties() {
        world.set_property(path, name, value).unwrap();
    }
    world
        .set_property(path, "FollowGround", Value::Bool(false))
        .unwrap();
    let assets = Assets::default();
    // Kept: dropped, it forgets the road's models in `assets`.
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let laid = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&c| world.get(c).unwrap().name().to_owned())
        .collect();
    // (The road's pieces' meshes are in `assets`, which the walk reads.)
    (world, assets, generators, laid)
}

/// The body's (z, height) each frame as a character walks from `from`
/// (z) along the path, up (`up`, towards +Z) or down, until it's past
/// `to` or 6 seconds.
fn walk(world: &mut World, assets: &Assets, from: f32, to: f32, up: bool) -> Vec<(f32, f32)> {
    let workspace = world.workspace();
    let model = child(world, ClassName::Model, workspace);
    let body = child(world, ClassName::Part, model);
    world.set_name(body, "Body").unwrap();
    world
        .set_property(body, "Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0)))
        .unwrap();
    let ground = if up { 0.0 } else { 3.0 };
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, ground + 1.0, from)),
        )
        .unwrap();
    child(world, ClassName::ThirdPersonController, model);
    let mut controllers = Controllers::default();
    // (Towards the camera, behind it at -Z, is forward: down the hill.)
    let input = MoveInput {
        back: up,
        forward: !up,
        ..MoveInput::default()
    };
    let mut path = Vec::new();
    for _ in 0..360 {
        controllers.step(world, assets, input, FRAME);
        let at = world.get(body).unwrap().property("Position").unwrap();
        let at = at.as_vector3().unwrap();
        path.push((at.z, at.y));
        if (up && at.z > to) || (!up && at.z < to) {
            break;
        }
    }
    path
}

/// The most the body rises and falls in one frame along `path`.
fn biggest(path: &[(f32, f32)]) -> (f32, f32) {
    path.windows(2).fold((0.0, 0.0), |(up, down), pair| {
        let d = pair[1].1 - pair[0].1;
        (up.max(d), down.max(-d))
    })
}

#[test]
fn a_character_walks_up_and_down_a_footpaths_hill_steps_smoothly() {
    let (mut world, assets, _generators, laid) = hill();
    for name in ["StepTimbers", "StepTreads", "StepsRamp"] {
        assert!(laid.iter().any(|l| l == name), "{name}: {laid:?}");
    }
    // Up: onto the level ground at the top, never dropping back, never a
    // bump bigger than a slope climbs in a frame.
    let up = walk(&mut world, &assets, -10.0, 16.0, true);
    let &(z, y) = up.last().unwrap();
    assert!(z > 16.0 && (y - 4.0).abs() < 0.15, "{z} {y}: {up:?}");
    let (rise, fall) = biggest(&up);
    assert!(rise < 0.3, "{rise}: {up:?}");
    let drops = up.windows(2).filter(|p| p[1].1 < p[0].1 - 0.02).count();
    assert_eq!(drops, 0, "fell {fall}: {up:?}");
    // Up the steps' front edges, over the hillside they're cut into.
    let hillside = |z: f32| ((z + 3.0) / 5.0).clamp(0.0, 3.0);
    let on_steps = up
        .iter()
        .filter(|&&(z, y)| y - 1.0 > hillside(z) + 0.05)
        .count();
    assert!(on_steps > 10, "{on_steps}: {up:?}");

    // Down: to the level ground at the foot, never climbing back, never a
    // drop bigger than a slope falls in a frame.
    let (mut world, assets, _generators, _) = hill();
    let down = walk(&mut world, &assets, 18.0, -8.0, false);
    let &(z, y) = down.last().unwrap();
    assert!(z < -8.0 && (y - 1.0).abs() < 0.15, "{z} {y}: {down:?}");
    let (rise, fall) = biggest(&down);
    assert!(fall < 0.3, "{fall}: {down:?}");
    let climbs = down.windows(2).filter(|p| p[1].1 > p[0].1 + 0.02).count();
    assert_eq!(climbs, 0, "rose {rise}: {down:?}");
}
