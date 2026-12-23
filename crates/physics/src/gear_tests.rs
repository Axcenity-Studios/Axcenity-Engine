//! Mechanisms M3: gears, belts and racks and pinions (GearConstraint).

use axcenity_core::{ClassName, EnumItem, InstanceId, PartType, Value, Vector3, World};

use super::*;

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn number(world: &mut World, id: InstanceId, name: &str, n: f64) {
    set(world, id, name, Value::Number(n));
}

fn item(world: &mut World, id: InstanceId, name: &str, enum_name: &str, item: &str) {
    let item = EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    };
    set(world, id, name, Value::EnumItem(item));
}

fn part(world: &mut World, at: Vector3, size: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(world, id, "Size", Value::Vector3(size));
    set(world, id, "Anchored", Value::Bool(anchored));
    id
}

fn attachment(world: &mut World, part: InstanceId, at: Vector3) -> InstanceId {
    let id = world.create(ClassName::Attachment).unwrap();
    world.set_parent(id, Some(part)).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    id
}

fn joint(world: &mut World, class: ClassName, a0: InstanceId, a1: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Attachment0", Value::Instance(Some(a0)));
    set(world, id, "Attachment1", Value::Instance(Some(a1)));
    id
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

fn current(world: &World, id: InstanceId, name: &str) -> f64 {
    joints::current(world, id, name).unwrap()
}

fn run(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, 1.0 / 60.0);
    }
}

/// A gear wheel turning around the X axis on an anchored axle at `at`,
/// with no gravity. Returns the wheel and its hinge.
fn wheel(world: &mut World, at: Vector3, radius: f32) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    set(world, workspace, "Gravity", Value::Number(0.0));
    let axle = part(world, at, v(1.0, 1.0, 1.0), true);
    let wheel = part(
        world,
        v(at.x + 1.0, at.y, at.z),
        v(1.0, radius * 2.0, radius * 2.0),
        false,
    );
    set(world, wheel, "Shape", Value::PartType(PartType::Cylinder));
    let a0 = attachment(world, axle, v(0.5, 0.0, 0.0));
    let a1 = attachment(world, wheel, v(-0.5, 0.0, 0.0));
    (wheel, joint(world, ClassName::HingeConstraint, a0, a1))
}

fn gear(world: &mut World, joint0: InstanceId, joint1: InstanceId, ratio: f64) -> InstanceId {
    let gear = world.create(ClassName::GearConstraint).unwrap();
    world.set_parent(gear, Some(world.workspace())).unwrap();
    set(world, gear, "Joint0", Value::Instance(Some(joint0)));
    set(world, gear, "Joint1", Value::Instance(Some(joint1)));
    number(world, gear, "Ratio", ratio);
    gear
}

fn spin(world: &World, part: InstanceId) -> f32 {
    vector(world, part, "AssemblyAngularVelocity").x
}

#[test]
fn a_motor_on_one_gear_turns_the_other_at_the_ratio_the_other_way() {
    let mut world = World::new();
    let (small, drive) = wheel(&mut world, v(0.0, 10.0, 0.0), 1.0);
    let (big, driven) = wheel(&mut world, v(0.0, 10.0, 3.0), 2.0);
    item(&mut world, drive, "ActuatorType", "ActuatorType", "Motor");
    number(&mut world, drive, "AngularVelocity", 2.0);
    // The big wheel turns half as fast: Ratio 0.5 (its 2 over 1 teeth).
    let gear = gear(&mut world, drive, driven, 0.5);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    assert!(
        (spin(&world, small) - 2.0).abs() < 0.1,
        "{}",
        spin(&world, small)
    );
    assert!(
        (spin(&world, big) + 1.0).abs() < 0.1,
        "{}",
        spin(&world, big)
    );
    // And they stay in mesh: no drift between their angles.
    let angles = |world: &World| {
        (
            current(world, drive, "CurrentAngle"),
            current(world, driven, "CurrentAngle"),
        )
    };
    let (a, b) = angles(&world);
    // 2 rad/s for 1 s turns the small one about 115°, the big one -57°.
    assert!((b + a / 2.0).abs() < 2.0, "{a} {b}");

    // Same: like a belt, both turn the same way.
    item(&mut world, gear, "Direction", "GearDirection", "Same");
    run(&mut physics, &mut world, 1.0);
    assert!(
        (spin(&world, big) - 1.0).abs() < 0.1,
        "{}",
        spin(&world, big)
    );

    // Disabled, the big wheel coasts on at its own speed.
    set(&mut world, gear, "Enabled", Value::Bool(false));
    number(&mut world, drive, "AngularVelocity", -3.0);
    run(&mut physics, &mut world, 0.5);
    assert!(spin(&world, big) > 0.5, "{}", spin(&world, big));
}

#[test]
fn holding_the_second_gear_turns_the_first_one_back() {
    let mut world = World::new();
    let (_, free) = wheel(&mut world, v(0.0, 10.0, 0.0), 1.0);
    let (_, held) = wheel(&mut world, v(0.0, 10.0, 3.0), 1.0);
    gear(&mut world, free, held, 2.0);
    // A servo turns the second (Joint1) to 60°: the first follows to -30°.
    item(&mut world, held, "ActuatorType", "ActuatorType", "Servo");
    number(&mut world, held, "TargetAngle", 60.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 2.0);
    let (a, b) = (
        current(&world, free, "CurrentAngle"),
        current(&world, held, "CurrentAngle"),
    );
    assert!((b - 60.0).abs() < 2.0, "{b}");
    assert!((a + 30.0).abs() < 2.0, "{a}");
}

#[test]
fn a_pinion_slides_its_rack_by_ratio_units_a_turn() {
    let mut world = World::new();
    let (_, pinion) = wheel(&mut world, v(0.0, 10.0, 0.0), 1.0);
    let rail = part(&mut world, v(0.0, 7.0, 0.0), v(1.0, 1.0, 1.0), true);
    let rack = part(&mut world, v(0.0, 8.0, 0.0), v(1.0, 0.5, 6.0), false);
    let a0 = attachment(&mut world, rail, v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, rack, v(0.0, -1.0, 0.0));
    // Turned so the slide runs along Z.
    for id in [a0, a1] {
        set(
            &mut world,
            id,
            "Orientation",
            Value::Vector3(v(0.0, 90.0, 0.0)),
        );
    }
    let slide = joint(&mut world, ClassName::PrismaticConstraint, a0, a1);
    item(&mut world, pinion, "ActuatorType", "ActuatorType", "Servo");
    number(&mut world, pinion, "TargetAngle", 180.0);
    number(&mut world, pinion, "AngularSpeed", 2.0);
    // Half a turn of a pinion 1 unit round slides the rack π units.
    gear(&mut world, pinion, slide, std::f64::consts::TAU);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let angle = current(&world, pinion, "CurrentAngle").abs();
    assert!((angle - 180.0).abs() < 2.0, "{angle}");
    let slid = current(&world, slide, "CurrentPosition");
    assert!((slid.abs() - std::f64::consts::PI).abs() < 0.1, "{slid}");
}
