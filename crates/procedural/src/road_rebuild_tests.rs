//! Which roads a change to one makes again (Paul, 2026-12-29: road tools
//! "incredibly laggy"): only the roads near enough to meet it.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::paths::PathPreset;

fn road(world: &mut World, points: &[(f32, f32)]) -> (InstanceId, Vec<InstanceId>) {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    let mut made = Vec::new();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
            .unwrap();
        world.set_parent(point, Some(spline)).unwrap();
        made.push(point);
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::Street.properties() {
        let _ = world.set_property(path, name, value);
    }
    (path, made)
}

fn pieces(world: &World, path: InstanceId) -> Vec<InstanceId> {
    world.get(path).unwrap().children().to_vec()
}

#[test]
fn moving_a_road_makes_again_only_the_roads_it_may_meet() {
    let mut world = World::new();
    let (moved, points) = road(&mut world, &[(-80.0, 0.0), (80.0, 0.0)]);
    let (crossing, _) = road(&mut world, &[(0.0, -80.0), (0.0, 80.0)]);
    let (far, _) = road(&mut world, &[(-80.0, 600.0), (80.0, 600.0)]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let (crossing_was, far_was) = (pieces(&world, crossing), pieces(&world, far));
    assert!(!far_was.is_empty(), "the far road is laid");
    world
        .set_property(
            points[1],
            "Position",
            Value::Vector3(Vector3::new(80.0, 0.0, 10.0)),
        )
        .unwrap();
    let moved_was = pieces(&world, moved);
    assert!(generators.update(&mut world, &assets).is_empty());
    assert_ne!(
        pieces(&world, moved),
        moved_was,
        "the moved road is made again"
    );
    assert_ne!(
        pieces(&world, crossing),
        crossing_was,
        "the road it crosses is made again: their junction changed"
    );
    assert_eq!(
        pieces(&world, far),
        far_was,
        "a road 600 units off is left alone"
    );
    // Moved near it, the far road is made again too.
    world
        .set_property(
            points[1],
            "Position",
            Value::Vector3(Vector3::new(80.0, 0.0, 560.0)),
        )
        .unwrap();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert_ne!(pieces(&world, far), far_was, "now it may meet it");
}

#[test]
fn ground_changed_far_off_leaves_a_road_that_follows_the_ground_alone() {
    use std::sync::Arc;

    use axcenity_core::{SampleRect, TerrainData};

    let mut world = World::new();
    let workspace = world.workspace();
    let land = world.create(ClassName::Terrain).unwrap();
    world.set_parent(land, Some(workspace)).unwrap();
    world
        .set_property(
            land,
            "Size",
            Value::Vector3(Vector3::new(1024.0, 100.0, 1024.0)),
        )
        .unwrap();
    world.set_terrain(land, Arc::new(TerrainData::flat(257, 257, 0.1).unwrap()));
    let (near, _) = road(&mut world, &[(-100.0, -300.0), (100.0, -300.0)]);
    let (far, _) = road(&mut world, &[(-100.0, 300.0), (100.0, 300.0)]);
    for path in [near, far] {
        world
            .set_property(path, "FollowGround", Value::Bool(true))
            .unwrap();
    }
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let (near_was, far_was) = (pieces(&world, near), pieces(&world, far));
    assert!(!near_was.is_empty() && !far_was.is_empty(), "both are laid");
    // The ground under the far road rises (as laying a road there does).
    let raise = |world: &mut World, rows: std::ops::Range<usize>| {
        let data = world.terrain_mut(land).unwrap();
        let heights = data.heights_mut_in(SampleRect::new(0, rows.start, 257, rows.end));
        for z in rows {
            for x in 0..257 {
                heights[z * 257 + x] += 0.02;
            }
        }
    };
    // Sample rows 195 to 210 lie 268 to 328 units along Z: round z = 300.
    raise(&mut world, 195..211);
    assert!(generators.update(&mut world, &assets).is_empty());
    assert_ne!(
        pieces(&world, far),
        far_was,
        "the road on the raised ground is made again"
    );
    assert_eq!(
        pieces(&world, near),
        near_was,
        "a road 600 units off is left alone"
    );
    // And the near one is made again once the ground under it changes.
    raise(&mut world, 45..61);
    assert!(generators.update(&mut world, &assets).is_empty());
    assert_ne!(pieces(&world, near), near_was, "the ground under it rose");
}

#[test]
fn ground_changed_along_a_long_road_it_crosses_leaves_a_road_alone() {
    use std::sync::Arc;

    use axcenity_core::{SampleRect, TerrainData};

    let mut world = World::new();
    let workspace = world.workspace();
    let land = world.create(ClassName::Terrain).unwrap();
    world.set_parent(land, Some(workspace)).unwrap();
    world
        .set_property(
            land,
            "Size",
            Value::Vector3(Vector3::new(1024.0, 100.0, 1024.0)),
        )
        .unwrap();
    world.set_terrain(land, Arc::new(TerrainData::flat(257, 257, 0.1).unwrap()));
    // A long road crossing two others 600 units apart, as a town's long
    // streets cross every road across them.
    let (near, _) = road(&mut world, &[(-100.0, -300.0), (100.0, -300.0)]);
    let (far, _) = road(&mut world, &[(-100.0, 300.0), (100.0, 300.0)]);
    let (long, _) = road(&mut world, &[(0.0, -400.0), (0.0, 400.0)]);
    for path in [near, far, long] {
        world
            .set_property(path, "FollowGround", Value::Bool(true))
            .unwrap();
    }
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let (near_was, far_was) = (pieces(&world, near), pieces(&world, far));
    // The ground rises round the far road (rows 195 to 210 lie 268 to 328
    // units along Z), where the long road crosses it: in a copy of the
    // terrain's data, as a road's Apply changes it.
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    let heights = data.heights_mut_in(SampleRect::new(0, 195, 257, 211));
    for z in 195..211 {
        for x in 0..257 {
            heights[z * 257 + x] += 0.02;
        }
    }
    world.set_terrain(land, Arc::new(data));
    assert!(generators.update(&mut world, &assets).is_empty());
    assert_ne!(pieces(&world, far), far_was, "the far road is made again");
    assert_eq!(
        pieces(&world, near),
        near_was,
        "the near road is left alone: the long road's ground changed only far from it"
    );
}
