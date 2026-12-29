//! A road that follows the ground lies on the blocks it's drawn on
//! (`part_tops.rs`): flat on a flat one, up a tilted one, and Apply leaves
//! the terrain under them alone.

use std::sync::Arc;

use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use axcenity_terrain::Placement;

use crate::paths::{PathPreset, PathSettings, apply_line_held, road_line, road_line_held};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A flat 256-unit terrain round the origin, its ground at height 0.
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

/// An anchored block of `size` at `at`, turned by `orientation` degrees.
fn block(world: &mut World, at: Vector3, size: Vector3, orientation: Vector3) -> InstanceId {
    let workspace = world.workspace();
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(workspace)).unwrap();
    set(world, part, "Position", Value::Vector3(at));
    set(world, part, "Size", Value::Vector3(size));
    set(world, part, "Orientation", Value::Vector3(orientation));
    set(world, part, "Anchored", Value::Bool(true));
    set(world, part, "CanCollide", Value::Bool(true));
    part
}

/// A Street through `points`, following the ground.
fn street(world: &mut World, points: &[(f32, f32, f32)]) -> InstanceId {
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
    for (name, value) in PathPreset::Street.properties() {
        set(world, path, name, value);
    }
    set(world, path, "FollowGround", Value::Bool(true));
    path
}

#[test]
fn a_road_drawn_on_a_baseplate_lies_flat_on_it_and_leaves_the_terrain_under_it_alone() {
    let mut world = World::new();
    let land = terrain(&mut world);
    // A baseplate 10 over the terrain, its top at 11.
    block(
        &mut world,
        Vector3::new(0.0, 10.0, 0.0),
        Vector3::new(120.0, 2.0, 120.0),
        Vector3::default(),
    );
    // Points clicked a little off its top, as a click lands.
    let path = street(
        &mut world,
        &[(-40.0, 11.3, 0.0), (0.0, 10.9, 5.0), (40.0, 11.6, 0.0)],
    );
    let line = road_line(&world, path, 1.0).unwrap();
    let worst = line.iter().map(|p| (p.y - 11.0).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-3, "flat on the block: {worst} off");
    // Apply changes nothing under the block.
    let (line, held) = road_line_held(&world, path, 1.0).unwrap();
    assert!(held.iter().all(|h| h.on_part));
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    let before = data.heights().to_vec();
    apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
    assert_eq!(data.heights(), &before[..]);
}

#[test]
fn a_road_follows_a_tilted_block_up_and_keeps_to_the_terrain_under_a_high_one() {
    let mut world = World::new();
    terrain(&mut world);
    // A ramp along X, 6 degrees up, its top at 5 over its middle.
    let tilt: f32 = 6.0;
    block(
        &mut world,
        Vector3::new(0.0, 4.0, 0.0),
        Vector3::new(80.0, 2.0, 30.0),
        Vector3::new(0.0, 0.0, tilt),
    );
    // A deck far over the road's points, at 40.
    block(
        &mut world,
        Vector3::new(0.0, 40.0, 60.0),
        Vector3::new(80.0, 2.0, 20.0),
        Vector3::default(),
    );
    // Clicked on its top at each end.
    let slope = tilt.to_radians().tan();
    let top_at = |x: f32| 4.0 + 1.0 / tilt.to_radians().cos() + x * slope;
    let up = street(
        &mut world,
        &[(-30.0, top_at(-30.0), 0.0), (30.0, top_at(30.0), 0.0)],
    );
    let under = street(&mut world, &[(-30.0, 0.0, 60.0), (30.0, 0.0, 60.0)]);
    for p in road_line(&world, up, 1.0).unwrap() {
        // The block's top over this X: 5 at the middle, rising with X.
        let top = top_at(p.x);
        assert!((p.y - top).abs() < 0.02, "at {}: {} not {top}", p.x, p.y);
    }
    for p in road_line(&world, under, 1.0).unwrap() {
        assert!(p.y.abs() < 0.05, "on the terrain under the deck: {}", p.y);
    }
}
