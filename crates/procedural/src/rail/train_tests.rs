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

/// The made parts of `train` named `name`.
fn named(world: &World, train: InstanceId, name: impl Fn(&str) -> bool) -> Vec<InstanceId> {
    world
        .get(train)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| name(world.get(id).unwrap().name()))
        .collect()
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap()
}

/// Where each car's middle is: Car1, Car2, ….
fn cars(world: &World, train: InstanceId) -> Vec<Vector3> {
    named(world, train, |name| {
        name.strip_prefix("Car")
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
    })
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

/// How far each of `car`'s door leaves stands from its car's middle,
/// across the track (units), and the leaves' spread along it.
fn leaves(world: &World, train: InstanceId, car: usize) -> Vec<Vector3> {
    named(world, train, |name| name == format!("Car{car}Door"))
        .iter()
        .map(|&leaf| position(world, leaf))
        .collect()
}

#[test]
fn at_the_station_the_platform_sides_doors_open_and_shut_before_it_leaves() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, 1500.0, true);
    // A platform on the line's right only (seen from its start, -X: the
    // right is +Z).
    let item = EnumItem {
        enum_name: "TerrainPathPlatforms".into(),
        item: "Right".into(),
    };
    set(&mut world, path, "Platforms", Value::EnumItem(item));
    let train = train(&mut world, Vector3::new(-1200.0, 0.0, 0.0));
    set(&mut world, train, "StopTime", Value::Number(20.0));
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let start = 5000.0;
    generators.run_trains(&mut world, start, true, true);
    // Each car has two doorways a side, two leaves each.
    assert_eq!(leaves(&world, train, 1).len(), 8);
    assert_eq!(leaves(&world, train, 2).len(), 8);
    let shut: Vec<Vector3> = leaves(&world, train, 1)
        .iter()
        .map(|p| sub(*p, cars(&world, train)[0]))
        .collect();
    // Find when it stops at the station.
    let middle = |world: &World| {
        let cars = cars(world, train);
        (cars[0].x + cars[1].x) / 2.0
    };
    let mut t = 0.0;
    let mut stopped = None;
    while t < 300.0 {
        t += 0.5;
        generators.run_trains(&mut world, start + t, true, true);
        let a = middle(&world);
        generators.run_trains(&mut world, start + t + 0.5, true, true);
        if (middle(&world) - a).abs() < 1e-4 && a.abs() < 1.0 {
            stopped = Some(t);
            break;
        }
    }
    let stopped = stopped.expect("it stops at the station");
    // Halfway through its wait: on the right (+Z), each leaf has slid
    // along off its doorway; on the left, each is as it was.
    generators.run_trains(&mut world, start + stopped + 10.0, true, true);
    for car in [1, 2] {
        let middle = cars(&world, train)[car - 1];
        for (k, leaf) in leaves(&world, train, car).iter().enumerate() {
            let now = sub(*leaf, middle);
            if now.z > 0.0 {
                let was = if car == 1 { shut[k] } else { now };
                assert!(
                    car == 2 || (now.x - was.x).abs() * 0.35 > 0.6,
                    "car {car} leaf {k} at {now:?}, shut {was:?}"
                );
            } else if car == 1 {
                assert!(length(sub(now, shut[k])) < 0.01, "{now:?} {:?}", shut[k]);
            }
        }
    }
    // Opened on the right of car 2 too: no two of its right-side leaves
    // are where a shut pair would be (meeting at a doorway's middle).
    let right: Vec<Vector3> = leaves(&world, train, 2)
        .iter()
        .map(|p| sub(*p, cars(&world, train)[1]))
        .filter(|p| p.z > 0.0)
        .collect();
    for a in &right {
        for b in &right {
            let gap = (a.x - b.x).abs() * 0.35;
            assert!(!(0.01..=1.9).contains(&gap), "{gap}");
        }
    }
    // Shut again just before it leaves, and as it goes.
    for at in [stopped + 19.5, stopped + 25.0] {
        generators.run_trains(&mut world, start + at, true, true);
        let middle = cars(&world, train)[0];
        for (k, leaf) in leaves(&world, train, 1).iter().enumerate() {
            let now = sub(*leaf, middle);
            assert!(
                length(sub(now, shut[k])) < 0.05,
                "{at}: {now:?} {:?}",
                shut[k]
            );
        }
    }
}

#[test]
fn the_leading_cab_shows_headlights_and_the_last_its_tail_lights_turning_back() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    railway(&mut world, 800.0, false);
    let train = train(&mut world, Vector3::new(0.0, 0.0, 0.0));
    set(&mut world, train, "StopTime", Value::Number(10.0));
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let lamps = |world: &World| -> Vec<String> {
        named(world, train, |name| name.ends_with("Lamps"))
            .iter()
            .map(|&id| {
                let mesh = world.get(id).unwrap().property("MeshId").cloned();
                match mesh {
                    Some(Value::String(mesh)) => mesh,
                    other => panic!("{other:?}"),
                }
            })
            .collect()
    };
    generators.run_trains(&mut world, 1000.0, true, true);
    let first = lamps(&world);
    assert_eq!(first.len(), 2);
    // Car 1 leads toward the line's end; its lamps aren't car 2's.
    assert_ne!(first[0], first[1]);
    // On to the end, and back: the lamps swap.
    let mut t = 1000.0;
    let mut swapped = false;
    let mut middle_was = cars(&world, train)[0].x;
    while t < 1400.0 {
        t += 1.0;
        generators.run_trains(&mut world, t, true, true);
        let now = lamps(&world);
        if now[0] == first[1] && now[1] == first[0] {
            swapped = true;
            // It's at the end of the line, not on its way.
            let x = cars(&world, train)[0].x;
            assert!((x - middle_was).abs() < 1e-3 || x > 500.0, "{x}");
            break;
        }
        middle_was = cars(&world, train)[0].x;
    }
    assert!(swapped, "never swapped");
    // Only the leading cab's headlights throw their beam down the track,
    // ahead of it.
    let beams: Vec<(bool, Vector3)> = named(&world, train, |name| name.ends_with("Lamps"))
        .iter()
        .map(|&lamps| {
            let beam = world.find_first_child(lamps, "Headlight").unwrap();
            let light = world.get(beam).unwrap();
            assert_eq!(light.class(), ClassName::SpotLight);
            assert_eq!(light.property("SitsOnPart"), Some(&Value::Bool(false)));
            let on = light.property("Enabled") == Some(&Value::Bool(true));
            let toward = light
                .property("Direction")
                .and_then(Value::as_vector3)
                .unwrap();
            (on, toward)
        })
        .collect();
    assert_eq!(beams.iter().filter(|(on, _)| *on).count(), 1, "{beams:?}");
    // Car 2 leads now, back toward the line's start.
    assert!(beams[1].0, "{beams:?}");
    // Ahead in its own car's space, a little down.
    assert!(beams[1].1.x > 0.95 && beams[1].1.y < 0.0, "{beams:?}");
    // Lit bulbs are emissive; the others aren't (the reflector cups come
    // first, then the headlights' bulbs, then the tail lights').
    let model = |mesh: &str| assets.model_ready(mesh).unwrap();
    let glows = |mesh: &str| {
        model(mesh)
            .primitives
            .iter()
            .map(|p| p.material.emissive.iter().copied().sum::<f32>())
            .collect::<Vec<f32>>()
    };
    let (a, b) = (glows(&first[0]), glows(&first[1]));
    assert!(a[1] > 0.1 && a[2] < 0.1, "leading {a:?}");
    assert!(b[1] < 0.1 && b[2] > 0.1, "trailing {b:?}");
}

fn sub(a: Vector3, b: Vector3) -> Vector3 {
    Vector3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn length(a: Vector3) -> f32 {
    (a.x * a.x + a.y * a.y + a.z * a.z).sqrt()
}

#[test]
fn each_car_is_lit_inside_by_lights_that_ride_with_it() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    railway(&mut world, 800.0, false);
    let train = train(&mut world, Vector3::new(0.0, 0.0, 0.0));
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    generators.run_trains(&mut world, 1000.0, true, true);
    let car = named(&world, train, |name| name == "Car1")[0];
    let size = world
        .get(car)
        .unwrap()
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    let lights: Vec<_> = world
        .get(car)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::PointLight)
        .collect();
    assert_eq!(lights.len(), 3);
    for id in lights {
        let light = world.get(id).unwrap();
        assert_eq!(light.property("SitsOnPart"), Some(&Value::Bool(false)));
        assert_eq!(light.property("Shadows"), Some(&Value::Bool(false)));
        // Kept inside the car's box, as an offset from its middle.
        let at = light
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        assert!(
            at.x.abs() < size.x / 2.0 && at.y.abs() < size.y / 2.0 && at.z.abs() < 0.1,
            "{at:?} in {size:?}"
        );
    }
}

#[test]
fn a_metro_train_has_three_doorways_a_side_whose_leaves_slide_into_its_walls() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    railway(&mut world, 1500.0, true);
    let train = train(&mut world, Vector3::new(-1200.0, 0.0, 0.0));
    let metro = EnumItem {
        enum_name: "TrainStock".into(),
        item: "Metro".into(),
    };
    set(&mut world, train, "Stock", Value::EnumItem(metro));
    set(&mut world, train, "Cars", Value::Number(3.0));
    set(&mut world, train, "StopTime", Value::Number(20.0));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let start = 5000.0;
    generators.run_trains(&mut world, start, true, true);
    let at = cars(&world, train);
    assert_eq!(at.len(), 3);
    // Coupled a metro car apart.
    let apart = (at[0].x - at[1].x).abs() * 0.35;
    assert!((apart - 23.2).abs() < 0.1, "{apart}");
    // Three doorways a side, two leaves each, in every car.
    for car in 1..=3 {
        assert_eq!(leaves(&world, train, car).len(), 12);
    }
    let shut: Vec<Vector3> = leaves(&world, train, 2)
        .iter()
        .map(|p| sub(*p, cars(&world, train)[1]))
        .collect();
    // Find it waiting at the station, then look halfway through.
    let middle = |world: &World| cars(world, train)[1].x;
    let mut t = 0.0;
    let mut stopped = None;
    while t < 300.0 {
        t += 0.5;
        generators.run_trains(&mut world, start + t, true, true);
        let a = middle(&world);
        generators.run_trains(&mut world, start + t + 0.5, true, true);
        if (middle(&world) - a).abs() < 1e-4 && a.abs() < 1.0 {
            stopped = Some(t);
            break;
        }
    }
    let stopped = stopped.expect("it stops at the station");
    generators.run_trains(&mut world, start + stopped + 10.0, true, true);
    let car = cars(&world, train)[1];
    for (k, leaf) in leaves(&world, train, 2).iter().enumerate() {
        let now = sub(*leaf, car);
        let was = shut[k];
        // Slid along off its doorway, and in, not out, from its side.
        assert!(
            (now.x - was.x).abs() * 0.35 > 0.6,
            "leaf {k}: {now:?} {was:?}"
        );
        assert!(now.z.abs() < was.z.abs(), "leaf {k}: {now:?} {was:?}");
    }
}

#[test]
fn a_metro_stations_edge_lights_flash_as_a_train_pulls_in_and_stop_once_it_stands() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world, 1500.0, true);
    let underground = EnumItem {
        enum_name: "TerrainPathStationStyle".into(),
        item: "Underground".into(),
    };
    set(
        &mut world,
        path,
        "StationStyle",
        Value::EnumItem(underground),
    );
    let train = train(&mut world, Vector3::new(-1200.0, 0.0, 0.0));
    let metro = EnumItem {
        enum_name: "TrainStock".into(),
        item: "Metro".into(),
    };
    set(&mut world, train, "Stock", Value::EnumItem(metro));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let lights: Vec<InstanceId> = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&c| world.get(c).unwrap().name() == "PlatformEdgeLights")
        .collect();
    assert!(!lights.is_empty());
    let shown = |world: &World| {
        world.get(lights[0]).unwrap().property("Transparency") != Some(&Value::Number(1.0))
    };
    let start = 5000.0;
    generators.run_trains(&mut world, start, true, true);
    assert!(shown(&world), "lit while the train is far off");
    // Every quarter second until it stands at the station.
    let (mut hidden, mut lit_near, mut t) = (0, 0, 0.0);
    let middle = |world: &World| {
        let cars = cars(world, train);
        (cars[0].x + cars[1].x) / 2.0
    };
    loop {
        t += 0.25;
        assert!(t < 300.0, "it never stopped");
        generators.run_trains(&mut world, start + t, true, true);
        let at = middle(&world);
        if (at * 0.35).abs() < 140.0 {
            if shown(&world) {
                lit_near += 1;
            } else {
                hidden += 1;
            }
        }
        if at.abs() < 0.5 {
            break;
        }
    }
    assert!(hidden > 2 && lit_near > 2, "{hidden} dark, {lit_near} lit");
    // Standing at the station, they stay lit.
    for k in 1..8 {
        generators.run_trains(&mut world, start + t + 1.0 + k as f64 * 0.3, true, true);
        assert!(shown(&world), "dark while it stands");
    }
}

/// Where a lit headlight's beam is in the world: from (units), toward.
fn beam_in_world(world: &World, lamps: InstanceId) -> Option<(glam::Vec3, glam::Vec3)> {
    let beam = world.find_first_child(lamps, "Headlight")?;
    let light = world.get(beam)?;
    if light.property("Enabled") != Some(&Value::Bool(true)) {
        return None;
    }
    let v = |id: InstanceId, name: &str| {
        let p = world
            .get(id)
            .unwrap()
            .property(name)
            .unwrap()
            .as_vector3()
            .unwrap();
        glam::Vec3::new(p.x, p.y, p.z)
    };
    let turn = crate::rotation_from_orientation(v(lamps, "Orientation"));
    let at = v(lamps, "Position") + turn * v(beam, "Position");
    Some((at, (turn * v(beam, "Direction")).normalize()))
}

/// Where a beam from `at` toward `toward` (units) comes down to the
/// level `y`, if it does.
fn lands(at: glam::Vec3, toward: glam::Vec3, y: f32) -> Option<glam::Vec3> {
    (toward.y < 0.0).then(|| at + toward * ((at.y - y) / -toward.y))
}

#[test]
fn the_leading_headlights_beam_lands_on_the_track_ahead_from_either_end() {
    for stock in ["Regional", "Metro"] {
        beam_lands_ahead(stock);
    }
}

fn beam_lands_ahead(stock: &str) {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // A railway at a slant across the world, so a beam aimed in the
    // world's frame instead of the car's would miss it.
    let path = railway(&mut world, 800.0, false);
    let spline = world.get(path).unwrap().parent().unwrap();
    let way = glam::Vec3::new(1.0, 0.0, 0.6).normalize();
    for point in world.get(spline).unwrap().children().to_vec() {
        if world.get(point).unwrap().class() == ClassName::SplinePoint {
            let x = position(&world, point).x;
            let p = way * x.abs() * x.signum();
            set(
                &mut world,
                point,
                "Position",
                Value::Vector3(Vector3::new(p.x, 0.0, p.z)),
            );
        }
    }
    let train = train(&mut world, Vector3::new(0.0, 0.0, 0.0));
    set(&mut world, train, "StopTime", Value::Number(10.0));
    let item = EnumItem {
        enum_name: "TrainStock".into(),
        item: stock.into(),
    };
    set(&mut world, train, "Stock", Value::EnumItem(item));
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let settings = crate::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
    let rail_top = crate::rail::rail_top(&settings) as f32;
    if stock == "Metro" {
        // A metro saloon's lamps shine down only: its low ceiling burned
        // white over all-round ones.
        let car = named(&world, train, |n| n == "Car1")[0];
        let lamps: Vec<InstanceId> = world.get(car).unwrap().children().to_vec();
        assert!(!lamps.is_empty());
        for lamp in lamps {
            let light = world.get(lamp).unwrap();
            if light.name() != "SaloonLight" {
                continue;
            }
            assert_eq!(light.class(), ClassName::SpotLight);
            let down = light.property("Direction").unwrap().as_vector3().unwrap();
            assert!(down.y < -0.99, "{down:?}");
        }
    }
    let middle = |world: &World| {
        let c = cars(world, train);
        c.iter()
            .map(|v| glam::Vec3::new(v.x, v.y, v.z))
            .sum::<glam::Vec3>()
            / c.len() as f32
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut t = 1000.0;
    while t < 1700.0 && seen.len() < 2 {
        generators.run_trains(&mut world, t, true, true);
        let before = middle(&world);
        generators.run_trains(&mut world, t + 0.5, true, true);
        let moving = middle(&world) - before;
        t += 7.0;
        if moving.length() < 0.5 {
            continue;
        }
        let ahead = moving.normalize();
        let lit: Vec<(usize, InstanceId)> = named(&world, train, |n| n.ends_with("Lamps"))
            .into_iter()
            .enumerate()
            .filter(|&(_, lamps)| beam_in_world(&world, lamps).is_some())
            .collect();
        assert_eq!(lit.len(), 1, "one lit headlight at {t}");
        let (k, lamps) = lit[0];
        let (at, toward) = beam_in_world(&world, lamps).unwrap();
        let hit = lands(at, toward, rail_top).expect("aimed down");
        // On the track's line, between 15 and 60 m ahead of the lamps,
        // the way the train is going.
        let along = (hit - at).dot(ahead) * 0.35;
        let off = hit - at - ahead * (hit - at).dot(ahead);
        let off_line = {
            let h = glam::Vec3::new(hit.x, 0.0, hit.z);
            (h - way * h.dot(way)).length() * 0.35
        };
        assert!(
            (15.0..45.0).contains(&along),
            "lands {along} m ahead at {t}"
        );
        // Where it lands, it lights the track better than a road is lit
        // midway between streetlights (brightness 2, 8 m up, 30 m apart).
        let beam = world.find_first_child(lamps, "Headlight").unwrap();
        let light = world.get(beam).unwrap();
        let bright = light.property("Brightness").unwrap().as_number().unwrap() as f32;
        let d = (hit - at).length();
        let lit = bright / (d * d + 1.0) * -toward.y;
        let street = (8.0f32 / 0.35).hypot(15.0 / 0.35);
        let midway = 2.0 / (street * street + 1.0) * (8.0 / 17.0);
        assert!(
            lit > midway * 1.5,
            "lights the track {lit} against a street's {midway}"
        );
        assert!(
            off.y.abs() < 1e3 && off_line < 0.5,
            "{off_line} m off the track at {t}"
        );
        seen.insert(k);
    }
    assert_eq!(seen.len(), 2, "{stock}: both ends led in turn: {seen:?}");
}

/// A metro line running straight along X from 0 to 1000 units and back:
/// a stop at 100 with doors on one side only, and one at 900 with both.
fn out_and_back() -> crate::transit::route::Route {
    use crate::transit::route::{Leg, Route, RouteStop};
    let line: Vec<glam::DVec3> = (0..=100)
        .map(|k| glam::DVec3::new(k as f64 * 10.0, 0.0, 0.0))
        .collect();
    let alongs: Vec<f64> = (0..=100).map(|k| k as f64 * 10.0).collect();
    let stop = |along: f64, stop: usize, left_doors: bool, right_doors: bool| RouteStop {
        along,
        stop,
        left_doors,
        right_doors,
    };
    Route {
        legs: vec![
            Leg {
                line: line.clone(),
                alongs: alongs.clone(),
                stops: vec![stop(100.0, 0, false, true), stop(900.0, 1, true, true)],
                turns: Vec::new(),
                crossovers: Vec::new(),
                rail_crossovers: Vec::new(),
                level_crossings: Vec::new(),
            },
            // Back again, seen the way it runs: from 1000 to 0, so the
            // sides swap.
            Leg {
                line: line.iter().rev().copied().collect(),
                alongs,
                stops: vec![stop(100.0, 1, true, true), stop(900.0, 0, true, false)],
                turns: Vec::new(),
                crossovers: Vec::new(),
                rail_crossovers: Vec::new(),
                level_crossings: Vec::new(),
            },
        ],
        looped: false,
        single_track: false,
    }
}

#[test]
fn a_lines_train_rides_its_route_by_its_timetable_opening_doors_at_each_stop_and_turning_back() {
    use std::sync::Arc;

    use crate::transit::timetable::LineTimetable;
    use crate::transit::{LineSettings, Mode};

    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let holder = world.create(ClassName::Model).unwrap();
    world.set_parent(holder, Some(world.workspace())).unwrap();
    let route = out_and_back();
    let settings = LineSettings {
        name: "Copper Line".into(),
        color: axcenity_core::Color3::new(0.7, 0.4, 0.2),
        mode: Mode::Metro,
        badge: String::new(),
        every: 10.0,
        looped: false,
        cars: 2,
        speed_kmh: 60.0,
        stop_secs: 20.0,
    };
    let table = Arc::new(LineTimetable::new(&route, &settings).unwrap());
    let mut trains = super::Trains::default();
    trains.use_assets(&assets);
    let run = super::RouteRun {
        table: table.clone(),
        train: 0,
        stock: super::Stock::Metro,
        cars: 2,
    };
    let (made, _, problem) = super::make_on_route(&mut world, holder, &route, run, &mut trains);
    assert!(problem.is_none(), "{problem:?}");
    assert!(!made.is_empty());
    let parts = trains.cars_of(holder);
    assert_eq!(parts.len(), 2, "a car each");
    assert_eq!(world.get(parts[0]).unwrap().name(), "Car1");

    // While editing it stands still once shown.
    let start = 1_798_000_000.0;
    trains.run(&mut world, start, false, true);
    let shown = position(&world, parts[0]);
    trains.run(&mut world, start + 20.0, false, true);
    assert_eq!(position(&world, parts[0]), shown);

    // Once round in a game: its middle is where the timetable says, Car1
    // stays at the far (+X) end both ways, and at each stop the doors
    // open on that stop's sides only.
    let shut: Vec<Vector3> = {
        let mut t = start;
        while table.place(table.phase(0, t)).standing.is_some() {
            t += 1.0;
        }
        trains.run(&mut world, t, true, true);
        let car = position(&world, parts[0]);
        leaves(&world, holder, 1)
            .iter()
            .map(|&leaf| sub(leaf, car))
            .collect()
    };
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    let mut opened: Vec<(f32, Vec<f32>)> = Vec::new();
    let mut t = start;
    while t < start + table.period + 1.0 {
        trains.run(&mut world, t, true, true);
        let (a, z) = (position(&world, parts[0]), position(&world, parts[1]));
        let middle = (a.x + z.x) / 2.0;
        least = least.min(middle);
        most = most.max(middle);
        assert!(a.x > z.x, "Car1 ahead at {t}");
        let place = table.place(table.phase(0, t));
        let along = if place.leg == 1 {
            1000.0 - place.along
        } else {
            place.along
        };
        // Never so near the track's ends that a car passes its buffers.
        let sizes = super::Stock::Metro.sizes();
        let clear = (sizes.spacing + sizes.length) / 2.0 / 0.35 + super::END_MARGIN / 0.35;
        let along = along.clamp(clear, 1000.0 - clear);
        assert!(
            (f64::from(middle) - along).abs() < 1.0,
            "{middle} vs {along} at {t}"
        );
        // Halfway through a wait the doors stand open: which sides moved.
        if let Some(stop) = place.standing {
            let into = table.phase(0, t);
            let (_, _, arrive, leave) = table
                .stop_times()
                .find(|s| s.0 == place.leg && s.1 == stop)
                .unwrap();
            if (into - (arrive + leave) / 2.0).abs() < 0.5 {
                let car = position(&world, parts[0]);
                let moved = leaves(&world, holder, 1)
                    .iter()
                    .zip(&shut)
                    .filter(|&(&leaf, &was)| length(sub(sub(leaf, car), was)) > 0.5)
                    .map(|(_, was)| was.z.signum())
                    .collect();
                opened.push((middle, moved));
            }
        }
        t += 0.5;
    }
    assert!(least < 150.0 && most > 850.0, "rode {least}..{most}");
    let sides = |x: f32| -> Vec<f32> {
        let mut all: Vec<f32> = opened
            .iter()
            .filter(|(m, _)| (m - x).abs() < 2.0)
            .flat_map(|(_, s)| s.iter().copied())
            .collect();
        all.sort_by(f32::total_cmp);
        all.dedup();
        all
    };
    // At 100 one side opens, the same one both ways (the platform is
    // on one side of the track); at 900 both.
    assert_eq!(sides(100.0).len(), 1, "{opened:?}");
    assert_eq!(sides(900.0).len(), 2, "{opened:?}");
}
