use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use glam::Vec3;

use super::*;
use crate::paths::{PathPreset, PathSettings};
use crate::rail;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A TerrainPath through `points` (x, y, z) set up as `preset`, called
/// `name`; a railway with its station at `at` of the way along.
fn path(
    world: &mut World,
    preset: PathPreset,
    name: &str,
    points: &[(f32, f32, f32)],
    station: Option<f64>,
) -> InstanceId {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for &(x, y, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
        );
        set(world, point, "Elevation", item("RoadElevation", "Ground"));
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    world.set_name(path, name).unwrap();
    for (key, value) in preset.properties() {
        set(world, path, key, value);
    }
    set(world, path, "FollowGround", Value::Bool(false));
    if let Some(at) = station {
        set(
            world,
            path,
            "Platforms",
            item("TerrainPathPlatforms", "Both"),
        );
        set(world, path, "PlatformAt", Value::Number(at));
        set(
            world,
            path,
            "StationName",
            Value::String("Mill Lane".into()),
        );
    }
    path
}

/// The height a street crossing `railway` at a level crossing is drawn
/// at: its surface 6 mm under the rails' tops.
fn street_y(world: &World, railway: InstanceId) -> f32 {
    let settings = PathSettings::of(world.get(railway).unwrap()).unwrap();
    rail::rail_top(&settings) as f32 - crate::paths::SURFACE_RISE - super::super::UNDER_PANELS
}

/// A double track from x 0 to 1000 with its station's platforms about x
/// 500, and where they are along it.
fn station_world() -> (World, InstanceId, (f64, f64)) {
    let mut world = World::new();
    let railway = path(
        &mut world,
        PathPreset::DoubleTrack,
        "Railway",
        &[(0.0, 0.0, 0.0), (1000.0, 0.0, 0.0)],
        Some(0.5),
    );
    let station = rail::station::stations_on(&world, railway)
        .into_iter()
        .next()
        .expect("its platforms");
    (world, railway, (station.from, station.to))
}

#[test]
fn a_station_whose_stopped_trains_would_stand_across_a_street_says_which_and_where_is_clear() {
    let (mut world, railway, (from, to)) = station_world();
    let y = street_y(&world, railway);
    // A street across the platforms' end, and one far off.
    let end = to as f32 - 4.0;
    path(
        &mut world,
        PathPreset::Street,
        "Station Road",
        &[(end, y, -90.0), (end, y, 90.0)],
        None,
    );
    path(
        &mut world,
        PathPreset::Street,
        "Far Road",
        &[(900.0, y, -90.0), (900.0, y, 90.0)],
        None,
    );
    let blocked = stopped_trains_block(&world, railway, from, to, 1).expect("blocked");
    assert_eq!(blocked.streets, ["Station Road"]);
    // Slid along to clear it, the nearest way: back from it, clear of Far
    // Road too.
    let middle = blocked.clear_along.expect("somewhere clear");
    let half = (to - from) / 2.0;
    assert!(middle < (from + to) / 2.0, "{middle}");
    assert!(
        stopped_trains_block(&world, railway, middle - half, middle + half, 1).is_none(),
        "still blocked at {middle}"
    );
    // A station well clear of both blocks nothing.
    assert!(stopped_trains_block(&world, railway, 100.0, 100.0 + (to - from), 1).is_none());
    // Trains longer than its platforms stand that long about their
    // middle.
    let six = 6.0 * rail::stock::CAR_SPACING / 0.35;
    assert_eq!(standing((0.0, 100.0), 1), (0.0, 100.0));
    let (a, b) = standing((0.0, 100.0), 6);
    assert!((b - a - six).abs() < 1e-9 && ((a + b) / 2.0 - 50.0).abs() < 1e-9);
}

#[test]
fn a_street_drawn_where_stopped_trains_stand_says_so_and_how_far_to_move_it() {
    let (world, railway, (from, to)) = station_world();
    let y = street_y(&world, railway);
    let settings = {
        let mut apart = World::new();
        let street = path(
            &mut apart,
            PathPreset::Street,
            "Street",
            &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)],
            None,
        );
        PathSettings::of(apart.get(street).unwrap()).unwrap()
    };
    let at = ((from + to) / 2.0) as f32;
    let drawn: Vec<Vec3> = (0..=36)
        .map(|k| Vec3::new(at, y, -90.0 + 5.0 * k as f32))
        .collect();
    let across = trains_stop_across(&world, &drawn, &settings, None).expect("across");
    assert_eq!(across.station, "Mill Lane");
    assert!(
        (across.at.x - at).abs() < 1.0 && across.at.z.abs() < 6.0,
        "{:?}",
        across.at
    );
    // Moved by that, it's clear of where the trains stand.
    let by = across.clear_by.expect("somewhere clear");
    assert!(by.z.abs() < 0.01 && by.x.abs() > 1.0, "{by:?}");
    let moved: Vec<Vec3> = drawn.iter().map(|&p| p + by).collect();
    assert_eq!(trains_stop_across(&world, &moved, &settings, None), None);
    // The nearest way: past whichever end of the platforms is nearer.
    let shift = f64::from(by.x).abs();
    assert!(shift <= (to - from) / 2.0 + 40.0, "moved {shift}");
    // Far from the station, nothing to say; nor for a street that passes
    // over the railway on a bridge.
    let far: Vec<Vec3> = drawn.iter().map(|&p| Vec3::new(150.0, p.y, p.z)).collect();
    assert_eq!(trains_stop_across(&world, &far, &settings, None), None);
    let over: Vec<Vec3> = drawn.iter().map(|&p| p + Vec3::Y * 25.0).collect();
    assert_eq!(trains_stop_across(&world, &over, &settings, None), None);
}

#[test]
fn a_line_s_trains_longer_than_the_platforms_block_a_street_past_their_end() {
    let (mut world, railway, _) = station_world();
    // Short platforms (100 units) about x 500, a second station at x 900.
    set(&mut world, railway, "PlatformLength", Value::Number(100.0));
    let far = rail::station::station_at(&mut world, railway, 900.0, "Harbor Point");
    set(&mut world, far, "PlatformLength", Value::Number(100.0));
    let (from, to) = {
        let on = &rail::station::stations_on(&world, railway)[0];
        (on.from, on.to)
    };
    let y = street_y(&world, railway);
    let settings = {
        let mut apart = World::new();
        let street = path(
            &mut apart,
            PathPreset::Street,
            "Street",
            &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)],
            None,
        );
        PathSettings::of(apart.get(street).unwrap()).unwrap()
    };
    // A street 40 units past the platforms' end: clear of them.
    let x = (to + 40.0) as f32;
    let drawn: Vec<Vec3> = (0..=36)
        .map(|k| Vec3::new(x, y, -90.0 + 5.0 * k as f32))
        .collect();
    assert_eq!(trains_stop_across(&world, &drawn, &settings, None), None);
    // A line of three-car trains (196 units) calling there stands past
    // them, over the street.
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(&mut world, line, "Mode", item("TransitMode", "Train"));
    set(&mut world, line, "Cars", Value::Number(3.0));
    for at in [(from + to) / 2.0, 900.0] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            &mut world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(at as f32, 0.0, 20.0)),
        );
    }
    let across = trains_stop_across(&world, &drawn, &settings, None).expect("across");
    assert_eq!(across.station, "Mill Lane");
}
