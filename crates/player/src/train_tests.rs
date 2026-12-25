//! A player riding a Train (trains stage R8): standing in a car's saloon
//! as it speeds up, stops at the station and goes on, the character is
//! carried with it, on its floor, without sliding along it or falling
//! through, in the player's frame order (characters, then the trains on
//! the shared clock).

use axcenity_core::{EnumItem, InstanceId, Value, Vector3};
use axcenity_procedural::{Generators, PathPreset};

use super::*;

const FRAME: f32 = 1.0 / 60.0;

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

/// A straight railway along X from -1500 to 1500 with a station in its
/// middle, on a wide floor.
fn railway(world: &mut World) -> InstanceId {
    let floor = world.create(ClassName::Part).unwrap();
    world.set_parent(floor, Some(world.workspace())).unwrap();
    set(world, floor, "Anchored", Value::Bool(true));
    set(
        world,
        floor,
        "Size",
        Value::Vector3(Vector3::new(3200.0, 1.0, 200.0)),
    );
    set(
        world,
        floor,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for x in [-1500.0, 1500.0] {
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
    set(world, path, "FollowGround", Value::Bool(false));
    let both = EnumItem {
        enum_name: "TerrainPathPlatforms".into(),
        item: "Both".into(),
    };
    set(world, path, "Platforms", Value::EnumItem(both));
    path
}

/// A character standing where it's put: a Model with a 2×2×2 body and a
/// third-person controller.
fn character(world: &mut World, at: Vector3) -> InstanceId {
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
        Value::Vector3(Vector3::new(2.0, 2.0, 2.0)),
    );
    set(world, body, "Position", Value::Vector3(at));
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    body
}

#[test]
fn a_player_standing_in_a_moving_train_rides_along_on_its_floor() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world);
    let train = world.create(ClassName::Train).unwrap();
    world.set_parent(train, Some(world.workspace())).unwrap();
    set(
        &mut world,
        train,
        "Position",
        Value::Vector3(Vector3::new(-1200.0, 0.0, 0.0)),
    );
    set(&mut world, train, "Speed", Value::Number(100.0));
    set(&mut world, train, "StopTime", Value::Number(10.0));
    set(&mut world, train, "StartDelay", Value::Number(2.0));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let start = 5000.0;
    generators.run_trains(&mut world, start, true, true);
    let car = world.find_first_child(train, "Car1").unwrap();
    // Its saloon's floor is 1.15 m over the rails, between the doorways.
    let settings = axcenity_procedural::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
    let floor = (axcenity_procedural::rail::rail_top(&settings) + 1.15 / 0.35) as f32;
    let middle = position(&world, car);
    let body = character(
        &mut world,
        Vector3::new(middle.x + 3.0, floor + 1.5, middle.z + 1.0),
    );
    let mut characters = Controllers::default();
    let mut t = 0.0f64;
    let mut frame = |world: &mut World, t: &mut f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        *t += f64::from(FRAME);
        generators.run_trains(world, start + *t, true, true);
    };
    // Settled on the floor before it sets off.
    while t < 1.5 {
        frame(&mut world, &mut t);
    }
    let feet = |world: &World| position(world, body).y - 1.0;
    assert!(
        (feet(&world) - floor).abs() < 0.1,
        "{} {floor}",
        feet(&world)
    );
    let offset = |world: &World| {
        let (b, c) = (position(world, body), position(world, car));
        (b.x - c.x, b.z - c.z)
    };
    let standing = offset(&world);
    // Through the run to the station (speeding up to 100 km/h and
    // braking), the wait and away again: it keeps its place in the car to
    // within a frame of the train's travel, and stays on its floor.
    let mut furthest: f32 = 0.0;
    let mut car_went: f32 = 0.0;
    let car_from = position(&world, car).x;
    while t < 90.0 {
        frame(&mut world, &mut t);
        let (x, z) = offset(&world);
        furthest = furthest.max((x - standing.0).abs().max((z - standing.1).abs()));
        assert!(
            (feet(&world) - floor).abs() < 0.3,
            "{t:.2}: feet at {} over a floor at {floor}",
            feet(&world)
        );
        car_went = car_went.max(position(&world, car).x - car_from);
    }
    // 100 km/h is 79 units a second: about 1.3 a frame.
    assert!(furthest < 1.5, "slid {furthest} along the car");
    assert!(car_went > 1000.0, "the train went only {car_went}");
}
