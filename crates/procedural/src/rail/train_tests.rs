//! A Train on a railway: its cars on the track, standing still while
//! editing, and in a game running between the ends of the line and
//! stopping at the station on the way, the same at the same time.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use super::{Timetable, where_at};
use crate::Generators;
use crate::paths::PathPreset;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A straight railway along X from -`half` to `half` units, with a
/// station's platforms in its middle when `station`.
fn railway(world: &mut World, half: f32, station: bool) -> InstanceId {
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
    if station {
        let item = EnumItem {
            enum_name: "TerrainPathPlatforms".into(),
            item: "Both".into(),
        };
        set(world, path, "Platforms", Value::EnumItem(item));
    }
    path
}

fn train(world: &mut World, at: Vector3) -> InstanceId {
    let train = world.create(ClassName::Train).unwrap();
    world.set_parent(train, Some(world.workspace())).unwrap();
    set(world, train, "Position", Value::Vector3(at));
    train
}

fn cars(world: &World, train: InstanceId) -> Vec<Vector3> {
    world
        .get(train)
        .unwrap()
        .children()
        .iter()
        .map(|&car| {
            world
                .get(car)
                .unwrap()
                .property("Position")
                .unwrap()
                .as_vector3()
                .unwrap()
        })
        .collect()
}

#[test]
fn a_train_stands_on_the_track_nearest_where_it_was_put() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    railway(&mut world, 600.0, false);
    let train = train(&mut world, Vector3::new(-100.0, 5.0, 3.0));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    generators.run_trains(&mut world, 1000.0, false, false);
    let cars = cars(&world, train);
    assert_eq!(cars.len(), 2);
    for car in &cars {
        // On the track's middle, on the rails, not where it was put.
        assert!(car.z.abs() < 0.05, "{car:?}");
        assert!(car.y > 3.0 && car.y < 9.0, "{car:?}");
    }
    // Coupled, their middles a car apart round where it was put.
    let apart = (cars[0].x - cars[1].x).abs();
    assert!((apart * 0.35 - 22.9).abs() < 0.1, "{apart}");
    assert!(((cars[0].x + cars[1].x) / 2.0 + 100.0).abs() < 0.5);
}

#[test]
fn a_train_without_a_railway_says_so() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    train(&mut world, Vector3::new(0.0, 0.0, 0.0));
    let problems = Generators::default().update(&mut world, &assets);
    assert!(
        problems.iter().any(|p| p.contains("no railway")),
        "{problems:?}"
    );
}

#[test]
fn in_a_game_it_runs_stops_at_the_station_and_turns_back() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    railway(&mut world, 1500.0, true);
    let train = train(&mut world, Vector3::new(-1200.0, 0.0, 0.0));
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let middle = |world: &World| {
        let cars = cars(world, train);
        (cars[0].x + cars[1].x) / 2.0
    };
    let start = 5000.0;
    generators.run_trains(&mut world, start, true, true);
    // It set off now, on the clock every device shares.
    assert_eq!(
        world.get(train).unwrap().property("Departed"),
        Some(&Value::Number(start))
    );
    assert!((middle(&world) + 1200.0).abs() < 0.5);
    // Moving on toward the line's end, faster as it goes.
    let mut last = middle(&world);
    let mut gained = Vec::new();
    for t in [5.0, 10.0, 15.0] {
        generators.run_trains(&mut world, start + t, true, true);
        let now = middle(&world);
        gained.push(now - last);
        last = now;
    }
    assert!(
        gained[0] > 0.0 && gained[1] > gained[0] && gained[2] > gained[1],
        "{gained:?}"
    );
    // Some time later it waits at the station, in the line's middle.
    let mut stopped_at = None;
    let mut t = 15.0;
    while t < 600.0 {
        t += 1.0;
        generators.run_trains(&mut world, start + t, true, true);
        let a = middle(&world);
        generators.run_trains(&mut world, start + t + 1.0, true, true);
        if (middle(&world) - a).abs() < 1e-3 {
            stopped_at = Some(a);
            break;
        }
    }
    let stopped_at = stopped_at.expect("it stops");
    assert!(stopped_at.abs() < 1.0, "stopped at {stopped_at}");
    // It goes on to the end, waits, and comes back the other way.
    let mut furthest = stopped_at;
    let mut back = false;
    while t < 1500.0 {
        t += 2.0;
        generators.run_trains(&mut world, start + t, true, true);
        let at = middle(&world);
        if at < furthest - 5.0 {
            back = true;
            break;
        }
        furthest = furthest.max(at);
    }
    assert!(back, "it turned back at {furthest}");
    assert!(furthest > 1400.0 && furthest < 1500.0, "{furthest}");
}

#[test]
fn a_run_speeds_up_and_slows_down_and_takes_its_time() {
    let table = Timetable::new(&[0.0, 1000.0], 30.0, 50.0, 5.0);
    // 1000 units at 50 a second: 10 seconds (250 units) to reach it, as
    // long to stop, and 10 seconds between.
    assert!((table.run_seconds(1000.0) - 30.0).abs() < 1e-9);
    assert!((table.run_distance(1000.0, 30.0, 30.0) - 1000.0).abs() < 1e-9);
    assert!((table.run_distance(1000.0, 30.0, 15.0) - 500.0).abs() < 1e-9);
    assert!((table.run_distance(1000.0, 30.0, 10.0) - 250.0).abs() < 1e-9);
    // A short run never gets to its top speed.
    let short = table.run_seconds(100.0);
    assert!((short - 2.0 * (100.0f64 / 5.0).sqrt()).abs() < 1e-9);
    // A round trip: a wait at each end, a run each way.
    assert!((table.period - 2.0 * (30.0 + 30.0)).abs() < 1e-9);
    // Put down partway, it runs on to the end first, then follows the
    // round trip.
    let stops = [0.0, 1000.0];
    assert_eq!(where_at(&table, &stops, 400.0, true, 0.0), 400.0);
    let to_end = table.run_seconds(600.0);
    assert!((where_at(&table, &stops, 400.0, true, to_end + 10.0) - 1000.0).abs() < 1e-9);
    assert!(where_at(&table, &stops, 400.0, true, to_end + 40.0) < 1000.0);
}
