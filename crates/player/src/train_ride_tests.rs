//! Riding a line's metro from its first station past its last: two riders,
//! one standing in the aisle and one by the window where the seats are,
//! stay aboard as it sets off, takes a curve, climbs a slope, stops and
//! runs on past the last station to turn back. The trains run by the
//! clock, so some frames here come late (the clock jumps seconds between
//! two character steps, as a slow frame does): the cars have then gone
//! further in one step than a part that was put somewhere, and their
//! riders still go with them.

use axcenity_core::{EnumItem, InstanceId, Value, Vector3};
use axcenity_procedural::{Generators, PathPreset};

use super::*;

const FRAME: f32 = 1.0 / 60.0;
/// Seconds the clock jumps on a late frame.
const LATE: f64 = 2.5;
/// Seconds between late frames.
const LATE_EVERY: f64 = 7.0;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn yaw(world: &World, id: InstanceId) -> f32 {
    world
        .get(id)
        .unwrap()
        .property("Orientation")
        .and_then(Value::as_vector3)
        .map_or(0.0, |o| o.y)
}

/// A double track through `points`, with a station in its middle when it
/// has a name, and no buffer stops at its ends.
fn railway(world: &mut World, points: &[(f32, f32, f32)], station: Option<&str>) {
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
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::DoubleTrack.properties() {
        set(world, path, name, value);
    }
    set(world, path, "FollowGround", Value::Bool(false));
    // The three railways run on into each other (no buffer stops where
    // they meet).
    set(world, path, "BufferStops", Value::Bool(false));
    let platforms = EnumItem {
        enum_name: "TerrainPathPlatforms".into(),
        item: if station.is_some() { "Both" } else { "None" }.into(),
    };
    set(world, path, "Platforms", Value::EnumItem(platforms));
    if let Some(name) = station {
        set(world, path, "PlatformAt", Value::Number(0.5));
        set(world, path, "StationName", Value::String(name.to_owned()));
    }
}

/// A character standing where it's put, a person's size.
fn rider(world: &mut World, at: Vector3) -> InstanceId {
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, "Character").unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let body = world.create(ClassName::Part).unwrap();
    world.set_name(body, "Body").unwrap();
    world.set_parent(body, Some(model)).unwrap();
    set(
        world,
        body,
        "Size",
        Value::Vector3(Vector3::new(1.6, 5.0, 1.6)),
    );
    set(world, body, "Position", Value::Vector3(at));
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    body
}

/// Where `at` is in the car's own frame: along it and across it (turned
/// back by the car's yaw), and up from its middle.
fn in_car(world: &World, car: InstanceId, at: Vector3) -> (f32, f32, f32) {
    let c = position(world, car);
    let (sin, cos) = yaw(world, car).to_radians().sin_cos();
    let (x, z) = (at.x - c.x, at.z - c.z);
    (x * cos - z * sin, x * sin + z * cos, at.y - c.y)
}

#[test]
fn a_rider_standing_in_the_aisle_stays_aboard_a_metro_past_its_last_station() {
    ride(3.0, 0.0, "standing in the aisle");
}

/// Trains have no seat to sit on yet (their seats are drawn, not solid),
/// so this rider stands where a seated one would be: by the window, over
/// the seats of a bay, off the car's middle (so the curve swings them
/// round further than one in the aisle).
#[test]
fn a_rider_by_the_window_at_the_seats_stays_aboard_a_metro_past_its_last_station() {
    ride(-10.0, 3.0, "by the window at the seats");
}

/// Rides the line's first train with one rider put `along` and `across`
/// its first car (units, in the car's own frame; the one that runs past
/// the last station's middle as it stands there) from the first station
/// past the last and back in, asserting they keep their place in the car
/// all the way.
fn ride(along: f32, across: f32, what: &str) {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let ground = world.create(ClassName::Part).unwrap();
    world.set_parent(ground, Some(world.workspace())).unwrap();
    set(&mut world, ground, "Anchored", Value::Bool(true));
    set(
        &mut world,
        ground,
        "Size",
        Value::Vector3(Vector3::new(4000.0, 1.0, 2000.0)),
    );
    set(
        &mut world,
        ground,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    // A level, straight first station; a curve to the left that climbs
    // 4.2 m (3%); a level, straight last station.
    railway(
        &mut world,
        &[(-600.0, 0.0, 0.0), (0.0, 0.0, 0.0)],
        Some("Elm Park"),
    );
    railway(
        &mut world,
        &[(0.0, 0.0, 0.0), (250.0, 6.0, -40.0), (420.0, 12.0, -230.0)],
        None,
    );
    railway(
        &mut world,
        &[(420.0, 12.0, -230.0), (580.0, 12.0, -800.0)],
        Some("Harbor Point"),
    );
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(
        &mut world,
        line,
        "LineName",
        Value::String("Copper Line".into()),
    );
    set(&mut world, line, "Cars", Value::Number(3.0));
    let first = Vector3::new(-300.0, 0.0, 20.0);
    let last = Vector3::new(500.0, 12.0, -515.0);
    for at in [first, last] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(&mut world, stop, "Position", Value::Vector3(at));
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let start = 1_798_000_000.0;
    let car = world
        .descendants(line)
        .into_iter()
        .find(|&id| world.get(id).is_some_and(|i| i.name() == "Car1"))
        .expect("the line's first train has a leading car");
    let from = |world: &World, at: Vector3| {
        let p = position(world, car);
        Vector3::new(p.x - at.x, 0.0, p.z - at.z)
    };
    let flat = |v: Vector3| (v.x * v.x + v.z * v.z).sqrt();
    // A time it stands at the first station with its doors open.
    let mut clock = start;
    let mut was = Vector3::new(f32::NAN, 0.0, 0.0);
    let mut still = 0.0;
    while still < 4.0 {
        clock += 0.5;
        assert!(
            clock < start + 1500.0,
            "it never stood at the first station"
        );
        generators.run_trains(&mut world, clock, true, true);
        generators.run_transit(&mut world, clock, true);
        let p = position(&world, car);
        let standing = (p.x - was.x).abs() < 1e-3 && (p.z - was.z).abs() < 1e-3;
        still = if standing && flat(from(&world, first)) < 150.0 {
            still + 0.5
        } else {
            0.0
        };
        was = p;
    }
    let c = position(&world, car);
    let (sin, cos) = yaw(&world, car).to_radians().sin_cos();
    // Along the car is its local X, across it Z.
    let put = |along: f32, across: f32| {
        Vector3::new(
            c.x + along * cos + across * sin,
            c.y + 1.0,
            c.z - along * sin + across * cos,
        )
    };
    let body = rider(&mut world, put(along, across));
    let mut characters = Controllers::default();
    let mut physics = Physics::with_assets(assets.clone());
    let mut frame = |world: &mut World, clock: &mut f64, late: f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        *clock += f64::from(FRAME) + late;
        generators.run_trains(world, *clock, true, true);
        generators.run_transit(world, *clock, true);
        characters.keep_kinematic(world);
        physics.add_riders(characters.riders(world));
        physics.step(world, f64::from(FRAME));
    };
    // Settled on its floor before it sets off.
    for _ in 0..60 {
        frame(&mut world, &mut clock, 0.0);
    }
    let place = in_car(&world, car, position(&world, body));
    assert!(
        place.2 < 0.5,
        "the rider {what} didn't land on the floor: {place:?}"
    );
    // The ride, one late frame every few seconds and one as it sets off.
    let first_y = c.y;
    let first_yaw = yaw(&world, car);
    let (mut set_off, mut turned, mut climbed): (bool, f32, f32) = (false, 0.0, 0.0);
    let (mut at_last, mut past_last, mut back) = (None, f32::MIN, false);
    let mut late_at = clock + LATE_EVERY;
    let mut stood = 0.0;
    let mut was = position(&world, car);
    while !back {
        let moved = flat(Vector3::new(
            position(&world, car).x - was.x,
            0.0,
            position(&world, car).z - was.z,
        )) > 1e-3;
        was = position(&world, car);
        let late = if moved && !set_off {
            set_off = true;
            LATE
        } else if clock >= late_at {
            late_at = clock + LATE_EVERY;
            LATE
        } else {
            0.0
        };
        frame(&mut world, &mut clock, late);
        assert!(
            clock < start + 1500.0,
            "the ride never ended: stood at the last station at {at_last:?}, \
             {past_last} past its middle"
        );
        let p = position(&world, car);
        turned = turned.max((yaw(&world, car) - first_yaw).abs());
        climbed = climbed.max(p.y - first_y);
        // After a late frame a rider goes with the car at the start of the
        // next step.
        let now = in_car(&world, car, position(&world, body));
        let off = (now.0 - place.0).hypot(now.1 - place.1);
        assert!(
            late > 0.0 || (off < 2.0 && (now.2 - place.2).abs() < 1.0),
            "{:.1} s in, the rider {what} is at {now:?} in the car, not {place:?} \
             (car at {p:?})",
            clock - start
        );
        // The way on from the last station, away from the first: how far
        // past its middle the car has been.
        let beyond = Vector3::new(p.x - last.x, 0.0, p.z - last.z);
        let (ox, oz) = (580.0 - 420.0, -800.0 + 230.0);
        past_last = past_last.max((beyond.x * ox + beyond.z * oz) / (ox * ox + oz * oz).sqrt());
        // Stood at the last station, then away again, back the other way.
        let standing = !moved && flat(from(&world, last)) < 150.0;
        stood = if standing {
            stood + f64::from(FRAME)
        } else {
            0.0
        };
        if stood > 3.0 {
            at_last = Some(p);
        }
        back = at_last.is_some_and(|at| flat(Vector3::new(p.x - at.x, 0.0, p.z - at.z)) > 150.0);
    }
    assert!(
        past_last > 20.0,
        "it ran only {past_last} past the last station's middle"
    );
    assert!(turned > 20.0, "the curve turned it only {turned}°");
    assert!(climbed > 10.0, "it climbed only {climbed}");
}

/// A Moving Platform (the obstacle course walk, 2026-12-31): a rider
/// standing on it goes there and back with it, through waits at the ends
/// and late frames (the clock jumps between two character steps), as on a
/// train.
#[test]
fn a_rider_stays_on_a_moving_platform_there_and_back_through_late_frames() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let part = |world: &mut World, name: &str, at: Vector3, size: Vector3| {
        let id = world.create(ClassName::Part).unwrap();
        world.set_name(id, name).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        set(world, id, "Anchored", Value::Bool(true));
        set(world, id, "Size", Value::Vector3(size));
        set(world, id, "Position", Value::Vector3(at));
        id
    };
    part(
        &mut world,
        "Ground",
        Vector3::new(0.0, -0.5, 0.0),
        Vector3::new(200.0, 1.0, 200.0),
    );
    // A platform 6 units up, going 40 units along X and back at 8 a
    // second, waiting a second at each end.
    let from = Vector3::new(-20.0, 6.0, 0.0);
    let platform = part(
        &mut world,
        "Moving Platform",
        from,
        Vector3::new(8.0, 1.0, 8.0),
    );
    let end = part(
        &mut world,
        "Moving Platform End",
        Vector3::new(20.0, 6.0, 0.0),
        Vector3::new(8.0, 1.0, 8.0),
    );
    set(&mut world, end, "CanCollide", Value::Bool(false));
    let mover = world.create(ClassName::MovingPlatform).unwrap();
    world.set_parent(mover, Some(platform)).unwrap();
    set(&mut world, mover, "End", Value::Instance(Some(end)));
    set(&mut world, mover, "Speed", Value::Number(8.0));
    set(&mut world, mover, "Wait", Value::Number(1.0));
    let body = rider(&mut world, Vector3::new(-19.0, 9.5, 1.0));
    let mut platforms = axcenity_gameplay::moving_platform::Platforms::default();
    let mut characters = Controllers::default();
    let mut physics = Physics::with_assets(assets.clone());
    let mut frame = |world: &mut World, late: f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        platforms.step(world, f64::from(FRAME) + late);
        characters.keep_kinematic(world);
        physics.add_riders(characters.riders(world));
        physics.step(world, f64::from(FRAME));
    };
    // Settled on it.
    for _ in 0..60 {
        frame(&mut world, 0.0);
    }
    let on = |world: &World| {
        let (p, b) = (position(world, platform), position(world, body));
        (b.x - p.x, b.z - p.z, b.y - p.y)
    };
    let place = on(&world);
    assert!(
        place.0.abs() < 4.0 && place.1.abs() < 4.0 && place.2 > 0.0 && place.2 < 4.0,
        "the rider didn't land on the platform: {place:?}"
    );
    // There and back twice (about 12 s a round), with a late frame every
    // 3 s, one of them as it waits at an end; then a round of even frames,
    // to see it reach both ends (a late frame can carry it to an end,
    // through its wait and partway back between two looks).
    let (mut furthest, mut nearest) = (f32::MIN, f32::MAX);
    let mut clock = 0.0;
    let mut late_at = 0.5;
    while clock < 37.0 {
        let late = if clock >= late_at && clock < 24.0 {
            late_at += 3.0;
            LATE
        } else {
            0.0
        };
        clock += f64::from(FRAME) + late;
        frame(&mut world, late);
        let x = position(&world, platform).x;
        furthest = furthest.max(x);
        nearest = nearest.min(x);
        let now = on(&world);
        let off = (now.0 - place.0).hypot(now.1 - place.1);
        assert!(
            late > 0.0 || (off < 2.0 && (now.2 - place.2).abs() < 1.0),
            "{clock:.1} s in, the rider is at {now:?} on the platform, not {place:?} \
             (platform at x {x})"
        );
    }
    assert!(furthest > 19.0, "it only got to x {furthest}");
    assert!(nearest < -19.0, "it only came back to x {nearest}");
    // The End is a marker: hidden in the game.
    let hidden = world.get(end).unwrap().property("Transparency");
    assert_eq!(hidden, Some(&Value::Number(1.0)));
}
