//! A painted path (Footpath, Trail, Gravel and Dirt Roads) lays a strip of
//! its own ground where there's no terrain to paint (`bare_paths.rs`).

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};

use crate::Generators;
use crate::bare_paths::{DIRT_PATH_MATERIAL, PATH_GRAVEL_MATERIAL};
use crate::paths::PathPreset;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A flat 256-unit terrain round the origin at height 0 (X and Z from -128
/// to 128).
fn terrain(world: &mut World) -> InstanceId {
    let workspace = world.workspace();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(workspace)).unwrap();
    set(
        world,
        terrain,
        "Position",
        Value::Vector3(Vector3::default()),
    );
    set(
        world,
        terrain,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    world.set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.0).unwrap()));
    terrain
}

/// A Spline through `points` with a TerrainPath set up as `preset`.
fn path(world: &mut World, preset: PathPreset, points: &[(f32, f32, f32)]) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, y, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in preset.properties() {
        set(world, path, name, value);
    }
    path
}

/// The X each of `path`'s strips (made in stretches) reaches from and to,
/// and its material file.
fn strips(world: &World, path: InstanceId) -> Vec<(f32, f32, String)> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|child| child.name() == "Strip")
        .map(|strip| {
            let at = strip
                .property("Position")
                .and_then(Value::as_vector3)
                .unwrap();
            let size = strip.property("Size").and_then(Value::as_vector3).unwrap();
            let variant = match strip.property("MaterialVariant") {
                Some(Value::String(file)) => file.clone(),
                _ => String::new(),
            };
            (at.x - size.x / 2.0, at.x + size.x / 2.0, variant)
        })
        .collect()
}

fn made(world: &mut World) {
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let problems = generators.update(world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn a_footpath_on_a_baseplate_lays_its_gravel_and_a_trail_its_earth() {
    let mut world = World::new();
    let gravel = path(
        &mut world,
        PathPreset::Footpath,
        &[(-40.0, 1.0, 0.0), (0.0, 1.0, 0.0), (40.0, 1.0, 0.0)],
    );
    let earth = path(
        &mut world,
        PathPreset::Trail,
        &[(-40.0, 1.0, 20.0), (0.0, 1.0, 20.0), (40.0, 1.0, 20.0)],
    );
    made(&mut world);
    let laid = strips(&world, gravel);
    assert!(!laid.is_empty(), "the footpath shows");
    let (from, to) = laid
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.0), b.max(s.1)));
    assert!(from < -39.0 && to > 39.0, "all along it: {from} to {to}");
    assert!(laid.iter().all(|s| s.2 == PATH_GRAVEL_MATERIAL));
    assert!(
        strips(&world, earth)
            .iter()
            .all(|s| s.2 == DIRT_PATH_MATERIAL)
    );
    assert!(!strips(&world, earth).is_empty());
}

#[test]
fn a_footpath_over_the_terrain_is_only_paint_and_lays_a_strip_past_its_edge() {
    let mut world = World::new();
    terrain(&mut world);
    let on = path(
        &mut world,
        PathPreset::Footpath,
        &[(-60.0, 0.0, 0.0), (0.0, 0.0, 0.0), (60.0, 0.0, 0.0)],
    );
    let off = path(
        &mut world,
        PathPreset::Footpath,
        &[(60.0, 0.0, 30.0), (120.0, 0.0, 30.0), (200.0, 0.0, 30.0)],
    );
    // A street lays its own surface, so never a strip.
    let street = path(
        &mut world,
        PathPreset::Street,
        &[(-60.0, 5.0, 200.0), (60.0, 5.0, 200.0)],
    );
    made(&mut world);
    assert!(strips(&world, on).is_empty(), "painted on the terrain");
    assert!(strips(&world, street).is_empty());
    let laid = strips(&world, off);
    let from = laid.iter().map(|s| s.0).fold(f32::MAX, f32::min);
    assert!(
        (126.0..=130.0).contains(&from),
        "from the terrain's edge: {from}"
    );
    // Over the terrain's edge, the paint stops and the strip goes on.
    assert!(laid.iter().map(|s| s.1).fold(f32::MIN, f32::max) > 199.0);
}

/// An anchored, colliding block `size` round `at`.
fn block(world: &mut World, parent: InstanceId, at: Vector3, size: Vector3) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(parent)).unwrap();
    set(world, part, "Position", Value::Vector3(at));
    set(world, part, "Size", Value::Vector3(size));
    set(world, part, "Anchored", Value::Bool(true));
    set(world, part, "CanCollide", Value::Bool(true));
    part
}

#[test]
fn a_walking_character_and_a_far_block_make_no_path_again() {
    // A painted path reads the blocks it may lie on. A controller anchors
    // the character's root part (kinematic), so it read as a block, and
    // each frame the character moved every such path was torn down and
    // made again: a player at 2 fps. A block moving far from the path (a
    // door, a lift) made it again too.
    // No terrain: the trail lays its strips, which are what's made again.
    let mut world = World::new();
    let trail = path(
        &mut world,
        PathPreset::Trail,
        &[(-40.0, 0.0, 0.0), (0.0, 0.0, 0.0), (40.0, 0.0, 0.0)],
    );
    let workspace = world.workspace();
    let character = world.create(ClassName::Model).unwrap();
    world.set_parent(character, Some(workspace)).unwrap();
    let root = block(
        &mut world,
        character,
        Vector3::new(0.0, 3.0, 0.0),
        Vector3::new(2.0, 2.0, 1.0),
    );
    let humanoid = world.create(ClassName::Humanoid).unwrap();
    world.set_parent(humanoid, Some(character)).unwrap();
    let far = block(
        &mut world,
        workspace,
        Vector3::new(0.0, 2.0, 100.0),
        Vector3::new(4.0, 4.0, 4.0),
    );
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let made = world.get(trail).unwrap().children().to_vec();
    assert!(!strips(&world, trail).is_empty(), "the trail shows");
    for step in 1..=5 {
        let s = step as f32;
        set(
            &mut world,
            root,
            "Position",
            Value::Vector3(Vector3::new(s * 3.0, 3.0, 0.5)),
        );
        set(
            &mut world,
            far,
            "Position",
            Value::Vector3(Vector3::new(s, 2.0, 100.0)),
        );
        assert!(generators.update(&mut world, &assets).is_empty());
        assert_eq!(
            world.get(trail).unwrap().children(),
            made.as_slice(),
            "step {step}"
        );
    }
    // A block moved under the path still makes it again.
    let under = block(
        &mut world,
        workspace,
        Vector3::new(60.0, 0.5, 0.0),
        Vector3::new(8.0, 1.0, 8.0),
    );
    generators.update(&mut world, &assets);
    let before = world.get(trail).unwrap().children().to_vec();
    set(
        &mut world,
        under,
        "Position",
        Value::Vector3(Vector3::new(20.0, 0.5, 0.0)),
    );
    generators.update(&mut world, &assets);
    assert_ne!(world.get(trail).unwrap().children(), before.as_slice());
}
