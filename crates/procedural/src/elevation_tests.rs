//! Roads off the ground: a bridge passing over a road without meeting it,
//! and what Apply does to the ground under an embankment and a bridge.

use std::sync::Arc;

use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use axcenity_terrain::Placement;

use crate::junctions::{self, Paved};
use crate::paths::{PathSettings, apply_line_held, road_line, road_line_held};
use crate::roads::SPACING;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A Spline through `points` (each with its Elevation) with an asphalt
/// TerrainPath in it, `width` across.
fn road(world: &mut World, points: &[(f32, f32, f32, &str)], width: f32) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, y, z, elevation) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
        );
        set(world, point, "Elevation", item("RoadElevation", elevation));
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(f64::from(width)));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    path
}

/// A 256-unit flat terrain round the origin, 10 high.
fn flat(world: &mut World) -> InstanceId {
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
    world.set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.1).unwrap()));
    terrain
}

/// What `road` meets, laid out as the road maker does.
fn meetings(world: &World, road: InstanceId) -> (junctions::Cuts, usize) {
    let me = Paved::of(world, road, SPACING).unwrap();
    let all = Paved::all(world, SPACING);
    let (cuts, meetings) = junctions::layout(&me, &all, |paved, along| {
        let line = road_line(world, paved.id, SPACING).unwrap();
        junctions::height_at(paved, &line, along)
    });
    (cuts, meetings.len())
}

#[test]
fn a_bridge_passes_over_the_road_it_crosses_without_meeting_it() {
    let mut world = World::new();
    let avenue = road(
        &mut world,
        &[(-100.0, 0.0, 0.0, "Ground"), (100.0, 0.0, 0.0, "Ground")],
        30.0,
    );
    let bridge = road(
        &mut world,
        &[
            (0.0, 0.0, 100.0, "Ground"),
            (0.0, 20.0, 50.0, "Bridge"),
            (0.0, 20.0, -50.0, "Bridge"),
            (0.0, 0.0, -100.0, "Ground"),
        ],
        20.0,
    );
    // Over the avenue it stays up at its curve's height (a little over
    // its points', as a smooth curve swings past them).
    let line = road_line(&world, bridge, SPACING).unwrap();
    let over = line
        .iter()
        .min_by(|a, b| a.z.abs().total_cmp(&b.z.abs()))
        .unwrap();
    assert!(over.y > 19.5 && over.y < 23.0, "{over}");
    // Neither leaves anything out for the other.
    let (cuts, met) = meetings(&world, bridge);
    assert_eq!(met, 0);
    assert!(cuts.is_empty(), "{cuts:?}");
    let (cuts, met) = meetings(&world, avenue);
    assert_eq!(met, 0);
    assert!(cuts.is_empty(), "{cuts:?}");

    // The same road on the ground, at the avenue's height, meets it.
    let street = road(
        &mut world,
        &[(40.0, 0.0, 100.0, "Ground"), (40.0, 0.0, -100.0, "Ground")],
        20.0,
    );
    let (cuts, met) = meetings(&world, street);
    assert_eq!(met, 2, "it crosses: a mouth on each side");
    assert!(!cuts.sink.is_empty());
}

#[test]
fn a_bridge_and_a_road_at_its_height_meet() {
    // Two bridges crossing at the same height make a junction up there.
    let mut world = World::new();
    let lift = |x: f32, z: f32, e| (x, 20.0, z, e);
    road(
        &mut world,
        &[lift(-100.0, 0.0, "Bridge"), lift(100.0, 0.0, "Bridge")],
        30.0,
    );
    let other = road(
        &mut world,
        &[lift(0.0, 100.0, "Bridge"), lift(0.0, -100.0, "Bridge")],
        20.0,
    );
    let (_, met) = meetings(&world, other);
    assert_eq!(met, 2);
}

#[test]
fn an_embankment_fills_the_ground_with_sloped_sides_and_a_bridge_leaves_it() {
    for (elevation, filled) in [("Embankment", true), ("Bridge", false)] {
        let mut world = World::new();
        let land = flat(&mut world);
        let path = road(
            &mut world,
            &[
                (-110.0, 10.0, 0.0, "Ground"),
                (-50.0, 30.0, 0.0, elevation),
                (50.0, 30.0, 0.0, elevation),
                (110.0, 10.0, 0.0, "Ground"),
            ],
            10.0,
        );
        set(&mut world, path, "FollowGround", Value::Bool(true));
        let (line, held) = road_line_held(&world, path, 1.0).unwrap();
        // At the curve's height (a smooth curve swings a little past its
        // points').
        let middle = line[line.len() / 2];
        assert!(middle.y > 29.5 && middle.y < 33.0, "{middle}");
        // The ends are on the ground.
        assert!((line[0].y - 10.0).abs() < 0.1, "{}", line[0]);

        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        let placement = Placement::of(world.get(land).unwrap()).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
        let ground = |z: f32| placement.ground_y(&data, 0.0, z).unwrap();
        if filled {
            // Up to the road under it, then 1 in 2 down its side, and the
            // ground as it was past the foot.
            let top = middle.y;
            assert!((ground(0.0) - top).abs() < 0.1, "{} {top}", ground(0.0));
            let side = ground(5.0 + 10.0);
            assert!((side - (top - 5.0)).abs() < 0.6, "{side} {top}");
            assert!((ground(5.0 + 50.0) - 10.0).abs() < 1e-3);
        } else {
            assert!((ground(0.0) - 10.0).abs() < 1e-3, "{}", ground(0.0));
        }
    }
}
