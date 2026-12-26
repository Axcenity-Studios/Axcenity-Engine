//! A line's signs: a pylon and a board for each platform at each station
//! it calls at, one set where lines share a station, and boards saying
//! where trains go from that platform.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Value, Vector3, World};

use super::{board_rows, gather};
use crate::Generators;
use crate::paths::PathPreset;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A double-track railway along X from `a` to `b` units with a station
/// named `name` `at` along it, platforms both sides.
fn railway(world: &mut World, a: f32, b: f32, name: &str, at: f64) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [a, b] {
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
    for (key, value) in PathPreset::DoubleTrack.properties() {
        set(world, path, key, value);
    }
    let both = EnumItem {
        enum_name: "TerrainPathPlatforms".to_owned(),
        item: "Both".to_owned(),
    };
    set(world, path, "Platforms", Value::EnumItem(both));
    set(world, path, "PlatformAt", Value::Number(at));
    set(world, path, "StationName", Value::String(name.to_owned()));
    path
}

fn line(world: &mut World, name: &str, badge: &str, stops: &[f32]) -> InstanceId {
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(world, line, "LineName", Value::String(name.to_owned()));
    set(world, line, "Badge", Value::String(badge.to_owned()));
    set(
        world,
        line,
        "LineColor",
        Value::Color3(Color3::new(0.2, 0.5, 0.5)),
    );
    for &x in stops {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 20.0)),
        );
    }
    line
}

/// Two stations on one railway: Elm Park at 200 units and Harbor Point at
/// 1800 (two railways meeting end to end).
fn two_stations(world: &mut World) {
    railway(world, 0.0, 1000.0, "Elm Park", 0.2);
    railway(world, 1000.0, 2000.0, "Harbor Point", 0.8);
}

fn made(world: &World, line: InstanceId, name: &str) -> Vec<InstanceId> {
    axcenity_core::spline::made_children(world, line)
        .into_iter()
        .filter(|&id| world.get(id).unwrap().name() == name)
        .collect()
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn a_line_puts_up_a_pylon_and_a_board_on_each_platform_at_its_stations() {
    let mut world = World::new();
    two_stations(&mut world);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let pylons = made(&world, copper, "StationPylon");
    let boards = made(&world, copper, "ArrivalBoard");
    assert_eq!(pylons.len(), 2);
    assert_eq!(boards.len(), 4);
    // The stops stay the line's own.
    assert_eq!(super::stops_of(&world, copper).len(), 2);
    // Elm Park's platforms run 100 m round 200 units: its pylon stands
    // just short of them, beside the tracks.
    let first = position(&world, pylons[0]);
    let start = 200.0 - 50.0 / 0.35;
    assert!(
        first.x < start && first.x > start - 10.0,
        "pylon at {first:?}, platforms from {start}"
    );
    assert!(first.z.abs() > 5.0 / 0.35, "{first:?}");
    // Each board's middle is over its platform, above head height.
    for board in boards {
        let p = position(&world, board);
        assert!(p.y > 2.0 / 0.35, "{p:?}");
        assert!(p.z.abs() > 1.65 / 0.35, "{p:?}");
    }
    // Nothing changed, nothing made again.
    let again = made(&world, copper, "StationPylon");
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, copper, "StationPylon"), again);
}

#[test]
fn lines_sharing_a_station_share_its_signs() {
    let mut world = World::new();
    two_stations(&mut world);
    let copper = line(&mut world, "Copper Line", "C", &[210.0, 1790.0]);
    let teal = line(&mut world, "Teal Line", "T", &[1790.0, 210.0]);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, copper, "StationPylon").len(), 2);
    assert!(made(&world, teal, "StationPylon").is_empty());
    assert!(made(&world, teal, "ArrivalBoard").is_empty());
    // Deleting the first line hands the station to the next.
    world.destroy(copper).unwrap();
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, teal, "StationPylon").len(), 2);
}

#[test]
fn each_platform_board_says_where_its_trains_go() {
    let mut world = World::new();
    two_stations(&mut world);
    railway(&mut world, 2000.0, 3000.0, "Mill Street", 0.5);
    line(&mut world, "Copper Line", "C", &[210.0, 1790.0, 2500.0]);
    let (lines, rails, stations) = gather(&world);
    let rows_at = |name: &str| {
        let station = stations.iter().find(|s| s.name == name).unwrap();
        let (_, piece, _) = &rails[station.railway];
        let alongs = super::alongs_of(&piece.line);
        let rail = (
            piece.line.as_slice(),
            alongs.as_slice(),
            piece.middles.as_slice(),
        );
        [1.0, -1.0].map(|side| {
            board_rows(station, &lines, rail, side)
                .into_iter()
                .map(|r| format!("{} {} {}", r.badge.letters, r.destination, r.when))
                .collect::<Vec<_>>()
        })
    };
    // In the middle, one platform for each way.
    let [a, b] = rows_at("Harbor Point");
    let mut both = [a.clone(), b.clone()].concat();
    both.sort();
    assert_eq!(
        both,
        ["C Elm Park every 6 min", "C Mill Street every 6 min"],
        "{a:?} {b:?}"
    );
    assert_eq!(a.len(), 1);
    // At the end of the line its trains come in and leave again from one
    // platform; the other has none.
    let [a, b] = rows_at("Elm Park");
    let mut both = [a.clone(), b.clone()].concat();
    both.sort();
    assert_eq!(both, ["C Mill Street every 6 min"], "{a:?} {b:?}");
}
