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
