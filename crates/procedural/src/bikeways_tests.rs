//! Bike lanes painted along a street.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::DVec3;

use crate::Generators;
use crate::bikeways::{self, BIKE_LANE, BUFFER, BikeLane, LEAST_TRAVEL_LANE};
use crate::paths::{GUTTER, PathSettings};
use crate::roads::{LINE_WIDTH, bike_layout, painted_lines};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A straight curbed asphalt street 300 units long and `width` across,
/// `lanes` each way, with `bike` lanes.
fn street(world: &mut World, width: f64, lanes: f64, bike: &str) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [-150.0, 150.0] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 0.0)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(width));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(world, path, "Curbs", Value::Bool(true));
    set(world, path, "LanesEachWay", Value::Number(lanes));
    set(world, path, "BikeLanes", item("TerrainPathBikeLane", bike));
    path
}

fn settings(world: &World, path: InstanceId) -> PathSettings {
    PathSettings::of(world.get(path).unwrap()).unwrap()
}

#[test]
fn saved_roads_have_no_bike_lanes() {
    let mut world = World::new();
    let path = street(&mut world, 30.0, 1.0, "None");
    let path = settings(&world, path);
    assert_eq!(path.bike_lanes, BikeLane::None);
    assert!(!path.bike_lane_green);
    assert!(bike_layout(&path).is_none());
    for name in BikeLane::NAMES {
        assert_eq!(BikeLane::from_name(name).name(), name);
    }
}

#[test]
fn a_painted_bike_lane_is_one_and_a_half_metres_behind_a_solid_line() {
    let mut world = World::new();
    let path = street(&mut world, 30.0, 1.0, "Painted");
    let path = settings(&world, path);
    let lay = bike_layout(&path).expect("room for bike lanes");
    let lip = 15.0 - f64::from(GUTTER);
    assert!((lay.outer - lip).abs() < 1e-9);
    assert!((lay.inner - (lip - BIKE_LANE)).abs() < 1e-9);
    assert_eq!(lay.travel, lay.inner);
    // A solid line each side, cut at mouths as edge lines are.
    let lines = painted_lines(&path);
    let bike: Vec<_> = lines
        .iter()
        .filter(|l| (l.0.abs() - lay.inner).abs() < 1e-9)
        .collect();
    assert_eq!(bike.len(), 2);
    assert!(bike.iter().all(|l| !l.1 && l.3));
}

#[test]
fn travel_lanes_share_out_what_a_buffered_bike_lane_leaves() {
    let mut world = World::new();
    let path = street(&mut world, 60.0, 2.0, "Buffered");
    let path = settings(&world, path);
    let lay = bike_layout(&path).unwrap();
    assert!((lay.inner - lay.travel - BUFFER).abs() < 1e-9);
    let lines = painted_lines(&path);
    // The lane divider is halfway to the buffer's inner line, and both
    // the buffer's lines are solid.
    let divider = lines.iter().find(|l| l.1 && l.0 > 1.0).unwrap().0;
    assert!((divider - lay.travel / 2.0).abs() < 1e-9, "{divider}");
    for at in [lay.travel, lay.inner] {
        assert!(lines.iter().any(|l| (l.0 - at).abs() < 1e-9 && !l.1));
    }
}

#[test]
fn a_road_too_narrow_for_bike_lanes_has_none_until_widened() {
    let mut world = World::new();
    let path = street(&mut world, 16.0, 1.0, "Painted");
    let narrow = settings(&world, path);
    assert!(bike_layout(&narrow).is_none());
    assert!(painted_lines(&narrow).iter().all(|l| !l.3));
    // The width the Roads panel widens it to is just enough.
    let wide = bikeways::width_for(1, true, false, false, BikeLane::Painted);
    set(&mut world, path, "Width", Value::Number(f64::from(wide)));
    let lay = bike_layout(&settings(&world, path)).unwrap();
    assert!(lay.travel >= LEAST_TRAVEL_LANE && lay.travel < LEAST_TRAVEL_LANE + 1.0);
}

#[test]
fn symbols_lie_in_the_lane_facing_its_riders() {
    let mut world = World::new();
    let path = street(&mut world, 60.0, 1.0, "Buffered");
    let path = settings(&world, path);
    let lay = bike_layout(&path).unwrap();
    let run = [DVec3::ZERO, DVec3::new(300.0, 0.0, 0.0)];
    for left in [false, true] {
        let body = bikeways::marks(&path, lay, &run, left, 0.1, 0.07);
        let out = |p: &[f32; 3]| f64::from(p[2]) * if left { -1.0 } else { 1.0 };
        // Every mark is on its own side, between the travel lanes and the
        // lane's outer edge.
        assert!(
            body.positions
                .iter()
                .all(|p| out(p) > lay.travel && out(p) < lay.outer)
        );
        // Symbols 4 m past the start (from the rider's side) and 50 m on:
        // two on 105 m. Hatching only in the buffer.
        let along = |p: &[f32; 3]| {
            let x = f64::from(p[0]);
            if left { 300.0 - x } else { x }
        };
        let symbol: Vec<f64> = body
            .positions
            .iter()
            .filter(|p| out(p) > lay.inner)
            .map(along)
            .collect();
        let first = symbol.iter().copied().fold(f64::MAX, f64::min);
        let last = symbol.iter().copied().fold(f64::MIN, f64::max);
        assert!((first - 4.0 / 0.35).abs() < 0.5, "{first}");
        assert!(last < 300.0 - 4.0 / 0.35 && last > 50.0 / 0.35, "{last}");
        assert!(
            body.positions
                .iter()
                .any(|p| out(p) < lay.inner - LINE_WIDTH)
        );
        // The arrow is ahead of the bicycle, the way riders go: the
        // farthest symbol point is in the lane's middle (its tip).
        let tip = body
            .positions
            .iter()
            .filter(|p| out(p) > lay.inner && along(p) < 100.0)
            .max_by(|a, b| along(a).total_cmp(&along(b)))
            .unwrap();
        assert!((out(tip) - (lay.inner + lay.outer) / 2.0).abs() < 0.1);
    }
}

#[test]
fn green_bike_lanes_are_their_own_painted_piece() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, 30.0, 1.0, "Painted");
    set(&mut world, path, "BikeLaneGreen", Value::Bool(true));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap().name().to_owned())
        .collect();
    assert!(names.iter().any(|n| n == "BikeLanePaint"), "{names:?}");
    assert!(names.iter().any(|n| n == "WhiteLines"), "{names:?}");
}
