//! Parking lanes painted along a street's curbs.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::bikeways::{BikeLane, LEAST_TRAVEL_LANE};
use crate::parking_lanes::{self, PARKING_LANE};
use crate::paths::{GUTTER, PathSettings};
use crate::roads::{curb_side, lane_centres};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A straight Street 300 units long along X at `z` and `width` across,
/// with parking lanes or not.
fn street(world: &mut World, width: f64, parking: bool, z: f32) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [-150.0, 150.0] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in crate::PathPreset::Street.properties() {
        set(world, path, name, value);
    }
    set(world, path, "Width", Value::Number(width));
    set(world, path, "ParkingLanes", Value::Bool(parking));
    path
}

fn settings(world: &World, path: InstanceId) -> PathSettings {
    PathSettings::of(world.get(path).unwrap()).unwrap()
}

fn piece_names(world: &World, path: InstanceId) -> Vec<String> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap().name().to_owned())
        .collect()
}

/// The town block walk (2026-12-30) looked for a parking lane and found
/// none. A street with them keeps a 2.4 m lane inside each gutter, ticked
/// at each space, and its travel lanes move in beside them.
#[test]
fn a_street_with_parking_lanes_parks_along_each_curb_its_lanes_inside() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let plain = street(&mut world, 22.0, false, 0.0);
    let parked = street(&mut world, 22.0 + 2.0 * PARKING_LANE, true, 200.0);
    let path = settings(&world, parked);
    assert!(path.parking_lanes);
    assert!(!settings(&world, plain).parking_lanes, "off unless asked");
    let curb = f64::from(path.width) / 2.0 - f64::from(GUTTER);
    assert!((curb_side(&path) - (curb - PARKING_LANE)).abs() < 1e-9);
    // The travel lanes as wide as the plain street's.
    let plain_lane = lane_centres(&settings(&world, plain))[0];
    let parked_lane = lane_centres(&path)[0];
    assert!(
        (plain_lane - parked_lane).abs() < 1e-6,
        "{plain_lane} {parked_lane}"
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(
        piece_names(&world, parked)
            .iter()
            .any(|n| n == "ParkingMarks"),
        "{:?}",
        piece_names(&world, parked)
    );
    assert!(
        !piece_names(&world, plain)
            .iter()
            .any(|n| n == "ParkingMarks")
    );
}

/// A street too narrow for its travel lanes beside parking has none, and
/// the width the editor's switch gives it is enough.
#[test]
fn a_street_too_narrow_for_parking_has_none_until_widened() {
    let mut world = World::new();
    let path = street(&mut world, 22.0, true, 0.0);
    let narrow = settings(&world, path);
    let curb = f64::from(narrow.width) / 2.0 - f64::from(GUTTER);
    assert_eq!(parking_lanes::room(&narrow, curb), 0.0);
    let wide = parking_lanes::width_for(1, true, narrow.edge_lines, false, BikeLane::None);
    set(&mut world, path, "Width", Value::Number(f64::from(wide)));
    let wide = settings(&world, path);
    let curb = f64::from(wide.width) / 2.0 - f64::from(GUTTER);
    assert_eq!(parking_lanes::room(&wide, curb), PARKING_LANE);
    assert!(lane_centres(&wide)[0] * 2.0 >= LEAST_TRAVEL_LANE - 1e-6);
}

/// A street widened by its parking lanes is still a Street, so its kind
/// stays lit in the editor and drawing a Street on from its end carries
/// it on; the same width without parking lanes is no preset.
#[test]
fn a_street_widened_by_its_parking_lanes_is_still_a_street() {
    let mut world = World::new();
    let set_width = crate::PathPreset::Street
        .properties()
        .into_iter()
        .find(|(name, _)| *name == "Width")
        .and_then(|(_, value)| value.as_number())
        .unwrap();
    let widened = ((set_width + 2.0 * PARKING_LANE) * 10.0).round() / 10.0;
    let parked = street(&mut world, widened, true, 0.0);
    let plain = street(&mut world, widened, false, 200.0);
    let kind = |id| crate::PathPreset::of(world.get(id).unwrap());
    assert_eq!(kind(parked), Some(crate::PathPreset::Street));
    assert_eq!(kind(plain), None);
}
