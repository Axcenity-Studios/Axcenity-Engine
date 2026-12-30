//! Stations on a railway: several on one, each with its platforms where
//! it was put, kept clear of the ends and of each other, and a train
//! stopping at each in turn with the doors on its platforms' side open.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use super::{
    END_CLEAR, STATION_GAP, STATION_LENGTH, TooClose, platform_for, station_at, station_footprint,
    stations_on, two_stations_need,
};
use crate::Generators;
use crate::paths::PathPreset;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A straight railway along X from -`half` to `half` units, no platforms
/// of its own.
fn railway(world: &mut World, half: f32) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for x in [-half, half] {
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
    for (name, value) in PathPreset::Railway.properties() {
        set(world, path, name, value);
    }
    path
}

/// A Station put at `x` along the railway, beside it, on `sides`.
fn station(world: &mut World, x: f32, name: &str, sides: &str) -> InstanceId {
    let id = world.create(ClassName::Station).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(
        world,
        id,
        "Position",
        Value::Vector3(Vector3::new(x, 0.0, 8.0)),
    );
    set(world, id, "StationName", Value::String(name.into()));
    let item = EnumItem {
        enum_name: "StationPlatforms".into(),
        item: sides.into(),
    };
    set(world, id, "Platforms", Value::EnumItem(item));
    id
}

/// How far the made parts of `id` named `name` reach: x from, x to, z
/// from, z to (units, from each part's box).
fn spread(world: &World, id: InstanceId, name: &str) -> Option<(f32, f32, f32, f32)> {
    let mut out: Option<(f32, f32, f32, f32)> = None;
    for &c in world.get(id)?.children() {
        let Some(part) = world.get(c).filter(|i| i.name() == name) else {
            continue;
        };
        let at = part.property("Position")?.as_vector3()?;
        let size = part.property("Size")?.as_vector3()?;
        let (x0, x1) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
        let (z0, z1) = (at.z - size.z / 2.0, at.z + size.z / 2.0);
        out = Some(match out {
            None => (x0, x1, z0, z1),
            Some((a, b, c, d)) => (a.min(x0), b.max(x1), c.min(z0), d.max(z1)),
        });
    }
    out
}

#[test]
fn a_railway_takes_two_stations_each_with_its_platforms_where_it_was_put() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let line = railway(&mut world, 1500.0);
    let west = station(&mut world, -700.0, "West Quay", "Both");
    let east = station(&mut world, 700.0, "Elm Park", "Left");
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // Each has its platform walls, round where it was put.
    let (x0, x1, z0, z1) = spread(&world, west, "PlatformWalls").expect("west's platforms");
    assert!(x0 > -1000.0 && x1 < -400.0, "{x0}..{x1}");
    assert!(z0 < 0.0 && z1 > 0.0, "both sides: {z0}..{z1}");
    let (x0, x1, z0, z1) = spread(&world, east, "PlatformWalls").expect("east's platforms");
    assert!(x0 > 400.0 && x1 < 1000.0, "{x0}..{x1}");
    // Left of the line seen from its first point (-X), going +X: -Z.
    assert!(z1 < 0.0, "left only: {z0}..{z1}");
    // And its name boards.
    assert!(spread(&world, east, "StationNameBoards").is_some());
    // The railway knows both, in order.
    let on = stations_on(&world, line);
    let names: Vec<&str> = on.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["West Quay", "Elm Park"]);
}

#[test]
fn a_ghost_station_keeps_clear_of_the_ends_and_of_other_stations() {
    let mut world = World::new();
    let line = railway(&mut world, 1500.0);
    station(&mut world, -700.0, "West Quay", "Both");
    // Measured from the line's first point (x -1500).
    let at = |x: f64| x + 1500.0;
    // Near an end.
    match station_footprint(&world, line, at(1400.0), STATION_LENGTH) {
        Err(TooClose::NearEnd { metres }) => assert!(metres < 10.0, "{metres}"),
        other => panic!("{other:?}"),
    }
    // Overlapping West Quay.
    match station_footprint(&world, line, at(-500.0), STATION_LENGTH) {
        Err(TooClose::NearStation { name, metres }) => {
            assert_eq!(name, "West Quay");
            assert!(metres < STATION_GAP, "{metres}");
        }
        other => panic!("{other:?}"),
    }
    // In the clear: both sides' platforms, at platform height, along it.
    let ghost = station_footprint(&world, line, at(600.0), STATION_LENGTH).expect("it fits");
    assert!(ghost.left > 0.0 && ghost.right > 0.0);
    assert!((ghost.to - ghost.from - 400.0).abs() < 1e-6);
    assert!(!ghost.outline.is_empty());
    for quad in &ghost.outline {
        for p in quad {
            assert!(p.x > 300.0 && p.x < 900.0, "{p}");
            assert!(p.y > 2.0 && p.y < 8.0, "{p}");
            assert!(p.z.abs() > 3.0 && p.z.abs() < 25.0, "{p}");
        }
    }
}

#[test]
fn a_station_put_by_the_panel_stands_where_it_was_asked_and_one_too_near_says_so() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let line = railway(&mut world, 1500.0);
    let first = station_at(&mut world, line, 800.0, "King Street");
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let (x0, x1, ..) = spread(&world, first, "PlatformWalls").expect("its platforms");
    assert!(((x0 + x1) / 2.0 + 700.0).abs() < 30.0, "{x0}..{x1}");
    // A second one overlapping it is made, but says why it shouldn't be.
    station_at(&mut world, line, 1000.0, "Crowded");
    let problems = generators.update(&mut world, &assets);
    assert!(
        problems.iter().any(|p| p.contains("King Street")),
        "{problems:?}"
    );
}

#[test]
fn a_train_stops_at_each_station_in_turn_opening_the_doors_on_its_platforms_side() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    railway(&mut world, 1500.0);
    station(&mut world, -700.0, "West Quay", "Both");
    station(&mut world, 700.0, "Elm Park", "Left");
    let train = world.create(ClassName::Train).unwrap();
    world.set_parent(train, Some(world.workspace())).unwrap();
    set(
        &mut world,
        train,
        "Position",
        Value::Vector3(Vector3::new(-1300.0, 0.0, 0.0)),
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let cars = |world: &World| -> Vec<Vector3> {
        world
            .get(train)
            .unwrap()
            .children()
            .iter()
            .filter(|&&c| {
                let name = world.get(c).unwrap().name();
                name.strip_prefix("Car")
                    .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
            })
            .map(|&c| {
                let i = world.get(c).unwrap();
                i.property("Position").unwrap().as_vector3().unwrap()
            })
            .collect()
    };
    let middle = |world: &World| {
        let c = cars(world);
        c.iter().map(|p| p.x).sum::<f32>() / c.len() as f32
    };
    // Car 1's door leaves, as offsets from its middle.
    let leaves = |world: &World| -> Vec<Vector3> {
        let car = cars(world)[0];
        world
            .get(train)
            .unwrap()
            .children()
            .iter()
            .filter(|&&c| world.get(c).unwrap().name() == "Car1Door")
            .map(|&c| {
                let i = world.get(c).unwrap();
                let p = i.property("Position").unwrap().as_vector3().unwrap();
                Vector3::new(p.x - car.x, p.y - car.y, p.z - car.z)
            })
            .collect()
    };
    let start = 5000.0;
    generators.run_trains(&mut world, start, true, true);
    let shut = leaves(&world);
    assert_eq!(shut.len(), 8);
    // Which sides' leaves have slid off their doorways: (-Z, +Z).
    let opened = |world: &World| {
        let mut sides = (false, false);
        for (now, was) in leaves(world).iter().zip(&shut) {
            if (now.x - was.x).abs() * 0.35 > 0.6 {
                if now.z < 0.0 {
                    sides.0 = true;
                } else {
                    sides.1 = true;
                }
            }
        }
        sides
    };
    let mut stops = Vec::new();
    let mut doors = Vec::new();
    let mut t = 0.0;
    while t < 900.0 && stops.len() < 2 {
        t += 1.0;
        generators.run_trains(&mut world, start + t, true, true);
        let a = middle(&world);
        generators.run_trains(&mut world, start + t + 1.0, true, true);
        if (middle(&world) - a).abs() < 1e-3 {
            stops.push(a);
            // Well into the wait (30 s), its doors are open.
            generators.run_trains(&mut world, start + t + 8.0, true, true);
            doors.push(opened(&world));
            t += 40.0;
        }
    }
    assert_eq!(stops.len(), 2, "{stops:?}");
    assert!(
        (stops[0] + 700.0).abs() < 2.0 && (stops[1] - 700.0).abs() < 2.0,
        "{stops:?}"
    );
    // West Quay has platforms both sides, Elm Park only on the left (-Z).
    assert_eq!(doors, [(true, true), (true, false)]);
}

#[test]
fn platforms_follow_the_train_and_two_stations_need_what_the_click_asks() {
    // Six metro cars: today's 140 m; two: about 50 m.
    assert!((platform_for(6) * 0.35 - 140.0).abs() < 1e-6);
    let short = platform_for(2);
    assert!((short * 0.35 - 49.6).abs() < 0.1, "{}", short * 0.35);
    assert!((two_stations_need(STATION_LENGTH) - 330.0).abs() < 1e-6);
    let need = two_stations_need(short);
    assert!((need - 149.2).abs() < 0.1, "{need}");
    // A railway that long takes two such stations; a little shorter, the
    // second is refused, as the panel's note says.
    for (metres, fits) in [(need + 0.5, true), (need - 2.0, false)] {
        let mut world = World::new();
        let half = metres / 2.0 / 0.35;
        let line = railway(&mut world, half as f32);
        let first = (END_CLEAR / 0.35) + short / 2.0;
        let id = station(&mut world, (first - half) as f32, "Elm", "Both");
        set(&mut world, id, "PlatformLength", Value::Number(short));
        let second = 2.0 * half - first;
        let there = station_footprint(&world, line, second, short);
        assert_eq!(there.is_ok(), fits, "{metres} m: {there:?}");
        // The short platform fits where a six-car one doesn't.
        assert!(station_footprint(&world, line, second, STATION_LENGTH).is_err());
    }
}

#[test]
fn every_part_of_a_station_has_some_thickness_so_it_is_drawn() {
    // The Way out signs of both platforms stand at one place along the
    // line, so each face lies in one plane: a part squashed flat isn't
    // drawn at all.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    railway(&mut world, 1500.0);
    let id = station(&mut world, 0.0, "West Quay", "Both");
    Generators::default().update(&mut world, &assets);
    let mut signs = 0;
    for &c in world.get(id).unwrap().children() {
        let part = world.get(c).unwrap();
        let Some(size) = part.property("Size").and_then(Value::as_vector3) else {
            continue;
        };
        assert!(
            size.x > 0.0 && size.y > 0.0 && size.z > 0.0,
            "{} {size:?}",
            part.name()
        );
        signs += usize::from(part.name().starts_with("WayOutSigns"));
    }
    assert_eq!(signs, 2);
}
