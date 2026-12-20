//! Vehicles' gearbox, brakes, Ackermann steering, steering at speed,
//! anti-roll bars and surface grip (the VehicleSeat's presets).

use axcenity_core::{ClassName, Material, Value, Vector3, World};

use super::vehicle_tests::{Car, car, floor, part, rotate, run, set, speed, vector};
use super::*;
use crate::vehicles::{SNOW_GRIP, WET_GRIP, weather_grip};

fn number(world: &World, id: axcenity_core::InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_number)
        .unwrap()
}

/// A settled car on the long floor with `preset` picked and someone in it.
fn driven_car(world: &mut World, physics: &mut Physics, preset: &str) -> Car {
    floor(world);
    let car = car(world, Vector3::new(0.0, 2.5, 0.0));
    set(
        world,
        car.seat,
        "VehiclePreset",
        Value::String(preset.into()),
    );
    let driver = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(driver, Some(world.workspace())).unwrap();
    set(world, car.seat, "Occupant", Value::Instance(Some(driver)));
    run(physics, world, 1.0);
    car
}

/// The heading of a wheel part's axle, in degrees about Y.
fn axle(world: &World, shown: axcenity_core::InstanceId) -> f32 {
    let axle = rotate(
        vector(world, shown, "Orientation"),
        Vector3::new(1.0, 0.0, 0.0),
    );
    axle.z.atan2(axle.x).to_degrees()
}

fn turned(a: f32, b: f32) -> f32 {
    (a - b + 180.0).rem_euclid(360.0) - 180.0
}

#[test]
fn the_gearbox_shifts_up_as_the_car_speeds_up_and_never_passes_the_redline() {
    let mut world = World::new();
    let mut physics = Physics::new();
    let car = driven_car(&mut world, &mut physics, "Car");
    // A floor long enough for top speed.
    part(
        &mut world,
        Vector3::new(0.0, -0.5, -900.0),
        Vector3::new(600.0, 1.0, 1600.0),
        true,
    );
    assert_eq!(number(&world, car.seat, "Gear"), 0.0, "parked: no gear yet");
    set(&mut world, car.seat, "Throttle", Value::Number(1.0));
    let redline = number(&world, car.seat, "RedlineRpm");
    let mut gears = Vec::new();
    for _ in 0..(12 * 60) {
        run(&mut physics, &mut world, 1.0 / 60.0);
        let gear = number(&world, car.seat, "Gear");
        if gears.last() != Some(&gear) {
            gears.push(gear);
        }
        assert!(number(&world, car.seat, "Rpm") <= redline + 1.0);
    }
    assert_eq!(gears, [1.0, 2.0, 3.0, 4.0, 5.0], "one gear at a time");
    let top = speed(&world, &car);
    let max = number(&world, car.seat, "MaxSpeed") as f32;
    assert!(top > max * 0.85 && top <= max + 1.0, "{top} of {max}");
    let shown = number(&world, car.seat, "Speed") as f32;
    assert!((shown - top).abs() < 1.0, "Speed {shown}, moving {top}");
    let rpm = number(&world, car.seat, "Rpm");
    assert!(rpm > redline * 0.8, "near the redline in top gear: {rpm}");
}

#[test]
fn throttle_against_the_roll_brakes_to_a_stop_and_then_reverses_in_a_short_gear() {
    let mut world = World::new();
    let mut physics = Physics::new();
    let car = driven_car(&mut world, &mut physics, "Car");
    set(&mut world, car.seat, "Throttle", Value::Number(1.0));
    run(&mut physics, &mut world, 3.0);
    let fast = speed(&world, &car);
    assert!(fast > 30.0, "{fast}");
    let from = vector(&world, car.chassis, "Position");
    set(&mut world, car.seat, "Throttle", Value::Number(-1.0));
    // 110 units a second squared stop it from `fast` in under half a second
    // and within fast² / 2a units (plus the rolling resistance's help).
    let mut stopped_at = None;
    for _ in 0..90 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        let v = vector(&world, car.chassis, "AssemblyLinearVelocity");
        if stopped_at.is_none() && v.z >= 0.0 {
            stopped_at = Some(vector(&world, car.chassis, "Position"));
        }
    }
    let stopped_at = stopped_at.expect("it stops");
    let distance = from.z - stopped_at.z;
    assert!(
        distance < fast * fast / (2.0 * 80.0) + 2.0,
        "{distance} from {fast}"
    );
    run(&mut physics, &mut world, 4.0);
    assert_eq!(number(&world, car.seat, "Gear"), -1.0);
    let back = vector(&world, car.chassis, "AssemblyLinearVelocity").z;
    // Reverse is first gear's ratio: no faster than MaxSpeed over the spread.
    let max = number(&world, car.seat, "MaxSpeed") as f32;
    assert!(back > 5.0 && back < max / 2.5, "{back}");
    assert!(number(&world, car.seat, "Speed") < 0.0);
}

#[test]
fn with_ackermann_the_inside_front_wheel_turns_tighter_than_the_outside_one() {
    let mut world = World::new();
    let mut physics = Physics::new();
    let car = driven_car(&mut world, &mut physics, "Car");
    set(&mut world, car.seat, "Steer", Value::Number(1.0));
    run(&mut physics, &mut world, 1.0);
    let back = axle(&world, car.wheel_parts[2]);
    let outside = turned(axle(&world, car.wheel_parts[0]), back);
    let inside = turned(axle(&world, car.wheel_parts[1]), back);
    // Turning right (clockwise from above), the right wheel is inside. The
    // wheels are 7 apart along the car and 7 across, steering 35° in the
    // middle: the middle turns round a point 10 to the right of it.
    let middle = 7.0 / 35.0_f32.to_radians().tan();
    let expect = |across: f32| (7.0 / (middle - across)).atan().to_degrees();
    assert!(
        (inside - expect(3.5)).abs() < 1.5,
        "inside {inside}, expected {}",
        expect(3.5)
    );
    assert!(
        (outside - expect(-3.5)).abs() < 1.5,
        "outside {outside}, expected {}",
        expect(-3.5)
    );
    assert!(inside > outside + 5.0, "{inside} {outside}");
}

#[test]
fn steering_lessens_at_speed_down_to_steer_at_speed() {
    let mut world = World::new();
    let mut physics = Physics::new();
    let car = driven_car(&mut world, &mut physics, "Car");
    set(&mut world, car.seat, "Ackermann", Value::Number(0.0));
    set(&mut world, car.seat, "Steer", Value::Number(1.0));
    run(&mut physics, &mut world, 0.5);
    let back = axle(&world, car.wheel_parts[2]);
    let parked = turned(axle(&world, car.wheel_parts[0]), back);
    assert!((parked - 35.0).abs() < 1.0, "{parked}");
    // A long floor, and straight on to speed before steering.
    part(
        &mut world,
        Vector3::new(0.0, -0.5, -900.0),
        Vector3::new(600.0, 1.0, 1600.0),
        true,
    );
    set(&mut world, car.seat, "Steer", Value::Number(0.0));
    set(&mut world, car.seat, "Throttle", Value::Number(1.0));
    run(&mut physics, &mut world, 6.0);
    let fast = speed(&world, &car);
    let max = number(&world, car.seat, "MaxSpeed") as f32;
    set(&mut world, car.seat, "Steer", Value::Number(1.0));
    run(&mut physics, &mut world, 0.2);
    let back = axle(&world, car.wheel_parts[2]);
    let moving = turned(axle(&world, car.wheel_parts[0]), back);
    let share = fast.min(max) / max;
    let expect = 35.0 * (1.0 - 0.55 * share);
    assert!(moving < 30.0, "{moving} at {fast}");
    assert!(
        (moving - expect).abs() < 4.0,
        "{moving}, expected about {expect}"
    );
}

/// How far the car leans (degrees about its length) in a hard right turn
/// at speed, with `anti_roll`.
fn lean_in_a_turn(anti_roll: f64) -> f32 {
    let mut world = World::new();
    let mut physics = Physics::new();
    let car = driven_car(&mut world, &mut physics, "Car");
    part(
        &mut world,
        Vector3::new(0.0, -0.5, -100.0),
        Vector3::new(400.0, 1.0, 400.0),
        true,
    );
    set(&mut world, car.seat, "AntiRoll", Value::Number(anti_roll));
    set(&mut world, car.seat, "BodyRoll", Value::Number(1.0));
    set(&mut world, car.seat, "Throttle", Value::Number(0.6));
    run(&mut physics, &mut world, 1.5);
    set(&mut world, car.seat, "Steer", Value::Number(1.0));
    let mut most = 0.0f32;
    for _ in 0..90 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        let lean = vector(&world, car.chassis, "Orientation").z;
        most = most.max(lean.abs());
    }
    most
}

#[test]
fn anti_roll_bars_keep_the_car_flatter_in_a_turn() {
    let soft = lean_in_a_turn(0.0);
    let stiff = lean_in_a_turn(60.0);
    assert!(soft > 1.0, "without bars it leans: {soft}");
    assert!(stiff < soft * 0.75, "{stiff} vs {soft}");
}

/// How far the Car brakes from full speed after 2 seconds on `material`.
fn braking_distance(material: Material) -> f32 {
    braking_distance_in(material, None, |_| {})
}

/// [`braking_distance`] with brakes of `strength` (the preset's when
/// None), in a world `weather` sets up.
fn braking_distance_in(
    material: Material,
    strength: Option<f64>,
    weather: impl FnOnce(&mut World),
) -> f32 {
    let mut world = World::new();
    weather(&mut world);
    let mut physics = Physics::new();
    let car = driven_car(&mut world, &mut physics, "Car");
    if let Some(strength) = strength {
        set(
            &mut world,
            car.seat,
            "BrakeStrength",
            Value::Number(strength),
        );
    }
    let ground = part(
        &mut world,
        Vector3::new(0.0, -0.5, -300.0),
        Vector3::new(40.0, 1.0, 600.0),
        true,
    );
    set(&mut world, ground, "Material", Value::Material(material));
    set(&mut world, car.seat, "Throttle", Value::Number(1.0));
    run(&mut physics, &mut world, 1.5);
    // Speed it up the same on either ground: hold it for the test.
    let velocity = Vector3::new(0.0, 0.0, -40.0);
    set(
        &mut world,
        car.chassis,
        "AssemblyLinearVelocity",
        Value::Vector3(velocity),
    );
    let from = vector(&world, car.chassis, "Position");
    set(&mut world, car.seat, "Throttle", Value::Number(-1.0));
    for _ in 0..(6 * 60) {
        run(&mut physics, &mut world, 1.0 / 60.0);
        if vector(&world, car.chassis, "AssemblyLinearVelocity").z >= 0.0 {
            break;
        }
    }
    from.z - vector(&world, car.chassis, "Position").z
}

#[test]
fn a_car_on_ice_brakes_at_least_three_times_further_than_on_concrete() {
    let concrete = braking_distance(Material::Concrete);
    let ice = braking_distance(Material::Ice);
    assert!(concrete > 1.0, "{concrete}");
    assert!(ice > concrete * 3.0, "ice {ice}, concrete {concrete}");
}

/// A Weather with nothing falling and `name` (Wetness, SnowCover) at 1.
fn weather(name: &'static str) -> impl FnOnce(&mut World) {
    move |world: &mut World| {
        let weather = world.create(ClassName::Weather).unwrap();
        world.set_parent(weather, Some(world.lighting())).unwrap();
        set(
            world,
            weather,
            "Precipitation",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "Precipitation".into(),
                item: "None".into(),
            }),
        );
        set(world, weather, "TransitionTime", Value::Number(0.0));
        set(world, weather, name, Value::Number(1.0));
    }
}

#[test]
fn a_wet_road_and_lying_snow_take_grip_away_but_not_under_a_roof() {
    // Brakes that would stop the car well inside its dry grip...
    let gentle = |weather: Box<dyn FnOnce(&mut World)>| {
        braking_distance_in(Material::Concrete, None, weather)
    };
    let (dry, wet) = (
        gentle(Box::new(|_: &mut World| {})),
        gentle(Box::new(weather("Wetness"))),
    );
    assert!(
        (wet - dry).abs() < dry * 0.1,
        "gentle: wet {wet}, dry {dry}"
    );
    // ...and as hard as the tyres let them.
    let hard = |weather: Box<dyn FnOnce(&mut World)>| {
        braking_distance_in(Material::Concrete, Some(800.0), weather)
    };
    let dry = hard(Box::new(|_: &mut World| {}));
    let wet = hard(Box::new(weather("Wetness")));
    let snowed = hard(Box::new(weather("SnowCover")));
    // About 1.2 and 2.4 times as far as dry (a real car with ABS: about
    // 1.3 and 3).
    assert!(wet > dry * 1.12, "wet {wet}, dry {dry}");
    assert!(snowed > wet * 1.8, "snow {snowed}, wet {wet}");
    // Under a long roof the road is dry.
    let roofed = hard(Box::new(|world: &mut World| {
        weather("SnowCover")(world);
        part(
            world,
            Vector3::new(0.0, 20.0, -300.0),
            Vector3::new(40.0, 1.0, 640.0),
            true,
        );
    }));
    assert!(
        (roofed - dry).abs() < dry * 0.05,
        "roofed {roofed}, dry {dry}"
    );
}

#[test]
fn the_weathers_grip_is_the_worse_of_wet_and_snow() {
    assert_eq!(weather_grip(0.0, 0.0), 1.0);
    assert!((weather_grip(1.0, 0.0) - WET_GRIP).abs() < 1e-6);
    assert!((weather_grip(1.0, 1.0) - SNOW_GRIP).abs() < 1e-6);
    assert!((weather_grip(0.5, 0.0) - (1.0 + WET_GRIP) / 2.0).abs() < 1e-6);
    // Half a cover of snow on a soaked road: the snow's the worse.
    assert!((weather_grip(1.0, 0.5) - (1.0 + SNOW_GRIP) / 2.0).abs() < 1e-6);
}

#[test]
fn every_preset_drives_off_straight_and_settles_again() {
    for preset in axcenity_core::vehicle_preset::VEHICLE_PRESETS {
        let mut world = World::new();
        let mut physics = Physics::new();
        let car = driven_car(&mut world, &mut physics, preset.name);
        set(&mut world, car.seat, "Throttle", Value::Number(1.0));
        run(&mut physics, &mut world, 2.0);
        let at = vector(&world, car.chassis, "Position");
        assert!(at.z < -20.0 && at.x.abs() < 1.0, "{}: {at:?}", preset.name);
        let tilt = vector(&world, car.chassis, "Orientation");
        assert!(tilt.z.abs() < 3.0, "{}: {tilt:?}", preset.name);
        set(&mut world, car.seat, "Throttle", Value::Number(0.0));
        set(&mut world, car.seat, "HandBrake", Value::Bool(true));
        run(&mut physics, &mut world, 3.0);
        assert!(speed(&world, &car) < 0.5, "{}", preset.name);
    }
}

#[test]
fn every_preset_at_speed_on_full_lock_stays_on_its_wheels() {
    for preset in axcenity_core::vehicle_preset::VEHICLE_PRESETS {
        let mut world = World::new();
        let mut physics = Physics::new();
        let car = driven_car(&mut world, &mut physics, preset.name);
        part(
            &mut world,
            Vector3::new(0.0, -0.5, -200.0),
            Vector3::new(800.0, 1.0, 800.0),
            true,
        );
        set(&mut world, car.seat, "Throttle", Value::Number(1.0));
        run(&mut physics, &mut world, 4.0);
        set(&mut world, car.seat, "Steer", Value::Number(1.0));
        let mut most = 0.0f32;
        for _ in 0..(3 * 60) {
            run(&mut physics, &mut world, 1.0 / 60.0);
            let tilt = vector(&world, car.chassis, "Orientation");
            most = most.max(tilt.z.abs()).max(tilt.x.abs());
        }
        let at = vector(&world, car.chassis, "Position");
        assert!(most < 25.0, "{} leaned {most}", preset.name);
        assert!(at.y > 0.5 && at.y < 3.0, "{}: {at:?}", preset.name);
    }
}

#[test]
fn a_car_whose_driver_was_destroyed_in_the_seat_brakes_as_an_empty_one() {
    let mut world = World::new();
    let mut physics = Physics::new();
    let car = driven_car(&mut world, &mut physics, "Classic");
    part(
        &mut world,
        Vector3::new(0.0, -0.5, -300.0),
        Vector3::new(600.0, 1.0, 700.0),
        true,
    );
    set(&mut world, car.seat, "Throttle", Value::Number(1.0));
    run(&mut physics, &mut world, 1.5);
    assert!(speed(&world, &car) > 20.0, "{}", speed(&world, &car));
    // A script takes the character away while it still sits there: the
    // seat's Occupant names an Instance that's gone.
    set(&mut world, car.seat, "Throttle", Value::Number(0.0));
    let driver = world
        .get(car.seat)
        .unwrap()
        .property("Occupant")
        .and_then(Value::as_instance)
        .unwrap();
    world.destroy(driver).unwrap();
    run(&mut physics, &mut world, 2.0);
    assert!(speed(&world, &car) < 0.5, "{}", speed(&world, &car));
}
