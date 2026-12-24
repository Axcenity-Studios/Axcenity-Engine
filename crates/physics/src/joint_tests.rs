//! Phase 36: hinges, motors, servos, springs, ropes and the other joints.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use super::*;

fn part(world: &mut World, position: Vector3, size: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(position));
    set(world, id, "Size", Value::Vector3(size));
    set(world, id, "Anchored", Value::Bool(anchored));
    id
}

fn attachment(world: &mut World, part: InstanceId, at: Vector3, turn: Vector3) -> InstanceId {
    let id = world.create(ClassName::Attachment).unwrap();
    world.set_parent(id, Some(part)).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(world, id, "Orientation", Value::Vector3(turn));
    id
}

fn constraint(
    world: &mut World,
    class: ClassName,
    attachment0: InstanceId,
    attachment1: InstanceId,
) -> InstanceId {
    let id = world.create(class).unwrap();
    let parent = world.get(attachment0).unwrap().parent().unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    set(world, id, "Attachment0", Value::Instance(Some(attachment0)));
    set(world, id, "Attachment1", Value::Instance(Some(attachment1)));
    id
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn number(world: &mut World, id: InstanceId, name: &str, n: f64) {
    set(world, id, name, Value::Number(n));
}

fn actuator(world: &mut World, id: InstanceId, name: &str, item: &str) {
    let item = EnumItem {
        enum_name: "ActuatorType".to_owned(),
        item: item.to_owned(),
    };
    set(world, id, name, Value::EnumItem(item));
}

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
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

/// Attachments turned this way point their X axis (the hinge's) up.
const UP: Vector3 = Vector3::new(0.0, 0.0, 90.0);

/// An anchored post and a door hinged to its side around a vertical axis,
/// limited to 0..110 degrees. Returns the door and the hinge.
fn door(world: &mut World) -> (InstanceId, InstanceId) {
    let post = part(world, v(0.0, 5.0, 0.0), v(1.0, 10.0, 1.0), true);
    let door = part(world, v(2.5, 5.0, 0.0), v(4.0, 8.0, 0.5), false);
    let a0 = attachment(world, post, v(0.5, 0.0, 0.0), UP);
    let a1 = attachment(world, door, v(-2.0, 0.0, 0.0), UP);
    let hinge = constraint(world, ClassName::HingeConstraint, a0, a1);
    set(world, hinge, "LimitsEnabled", Value::Bool(true));
    number(world, hinge, "LowerAngle", 0.0);
    number(world, hinge, "UpperAngle", 110.0);
    (door, hinge)
}

#[test]
fn a_hinged_door_swings_when_pushed_and_stops_at_its_limits() {
    let mut world = World::new();
    let (door, hinge) = door(&mut world);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.5);
    assert!(current(&world, hinge, "CurrentAngle").abs() < 1.0);
    // It hangs on its hinge without falling.
    assert!((vector(&world, door, "Position").y - 5.0).abs() < 0.1);

    // Pushed open hard, it swings to its upper limit and stays within it.
    set(
        &mut world,
        door,
        "AssemblyAngularVelocity",
        Value::Vector3(v(0.0, 6.0, 0.0)),
    );
    let mut widest: f64 = 0.0;
    for _ in 0..120 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        widest = widest.max(current(&world, hinge, "CurrentAngle"));
    }
    assert!(widest > 105.0, "it swung open to {widest}");
    assert!(widest < 113.0, "it went past its limit: {widest}");
    // The door still turns around the post's edge.
    let at = vector(&world, door, "Position");
    let from_hinge = ((at.x - 0.5).powi(2) + at.z.powi(2)).sqrt();
    assert!((from_hinge - 2.0).abs() < 0.1, "{at:?}");

    // Pushed shut, it stops at 0 rather than swinging through the post.
    set(
        &mut world,
        door,
        "AssemblyAngularVelocity",
        Value::Vector3(v(0.0, -6.0, 0.0)),
    );
    let mut narrowest: f64 = 180.0;
    for _ in 0..120 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        narrowest = narrowest.min(current(&world, hinge, "CurrentAngle"));
    }
    assert!(narrowest > -3.0, "it went past 0: {narrowest}");
    assert!(narrowest < 5.0, "it swung shut to {narrowest}");
}

/// An anchored post and an arm hinged to it around a horizontal axis (X),
/// sticking out sideways so gravity pulls it down. Returns the hinge.
fn arm(world: &mut World) -> InstanceId {
    let post = part(world, v(0.0, 10.0, 0.0), v(1.0, 1.0, 1.0), true);
    let arm = part(world, v(1.0, 10.0, 3.0), v(1.0, 1.0, 5.0), false);
    let a0 = attachment(world, post, v(0.5, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(world, arm, v(-0.5, 0.0, -3.0), v(0.0, 0.0, 0.0));
    constraint(world, ClassName::HingeConstraint, a0, a1)
}

#[test]
fn a_servo_hinge_turns_to_its_target_angle_and_holds_it_under_load() {
    let mut world = World::new();
    let hinge = arm(&mut world);
    actuator(&mut world, hinge, "ActuatorType", "Servo");
    number(&mut world, hinge, "TargetAngle", 30.0);
    number(&mut world, hinge, "AngularSpeed", 3.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 2.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!((angle - 30.0).abs() < 1.0, "it turned to {angle}");
    // Gravity keeps pulling on the arm, and it keeps holding.
    run(&mut physics, &mut world, 3.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!((angle - 30.0).abs() < 1.0, "it sagged to {angle}");

    // A new target, the other way.
    number(&mut world, hinge, "TargetAngle", -60.0);
    run(&mut physics, &mut world, 0.2);
    let moving = current(&world, hinge, "CurrentAngle");
    assert!(moving < 29.0 && moving > -60.0, "on its way: {moving}");
    run(&mut physics, &mut world, 2.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!((angle + 60.0).abs() < 1.0, "it turned to {angle}");
}

#[test]
fn a_servo_too_weak_for_its_load_sags() {
    let mut world = World::new();
    let hinge = arm(&mut world);
    actuator(&mut world, hinge, "ActuatorType", "Servo");
    number(&mut world, hinge, "TargetAngle", 30.0);
    number(&mut world, hinge, "ServoMaxTorque", 10.0);
    let mut physics = Physics::new();
    let mut lowest: f64 = 0.0;
    for _ in 0..120 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        // Gravity turns the arm the positive way, down.
        lowest = lowest.max(current(&world, hinge, "CurrentAngle"));
    }
    assert!(lowest > 80.0, "the arm swings down: {lowest}");
}

#[test]
fn a_motor_hinge_spins_a_wheel_at_its_angular_velocity() {
    let mut world = World::new();
    let axle = part(&mut world, v(0.0, 10.0, 0.0), v(1.0, 1.0, 1.0), true);
    let wheel = part(&mut world, v(1.0, 10.0, 0.0), v(1.0, 4.0, 4.0), false);
    set(
        &mut world,
        wheel,
        "Shape",
        Value::PartType(axcenity_core::PartType::Cylinder),
    );
    let a0 = attachment(&mut world, axle, v(0.5, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, wheel, v(-0.5, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let hinge = constraint(&mut world, ClassName::HingeConstraint, a0, a1);
    actuator(&mut world, hinge, "ActuatorType", "Motor");
    number(&mut world, hinge, "AngularVelocity", 4.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    let spin = vector(&world, wheel, "AssemblyAngularVelocity");
    assert!((spin.x - 4.0).abs() < 0.1, "{spin:?}");
    assert!(spin.y.abs() < 0.1 && spin.z.abs() < 0.1, "{spin:?}");
    let at = vector(&world, wheel, "Position");
    assert!(
        (at.y - 10.0).abs() < 0.05,
        "the wheel stays on its axle: {at:?}"
    );

    // Turned off, the motor stops driving it.
    actuator(&mut world, hinge, "ActuatorType", "None");
    number(&mut world, hinge, "AngularVelocity", 0.0);
    run(&mut physics, &mut world, 0.5);
    let spin = vector(&world, wheel, "AssemblyAngularVelocity");
    assert!(spin.x > 2.0, "it coasts: {spin:?}");
}

#[test]
fn a_part_on_a_spring_bounces_and_settles_at_its_free_length() {
    let mut world = World::new();
    // No gravity, so it settles at the free length itself.
    let workspace = world.workspace();
    set(&mut world, workspace, "Gravity", Value::Number(0.0));
    let anchor = part(&mut world, v(0.0, 5.0, 0.0), v(1.0, 1.0, 1.0), true);
    let ball = part(&mut world, v(9.0, 5.0, 0.0), v(1.0, 1.0, 1.0), false);
    let a0 = attachment(&mut world, anchor, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, ball, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let spring = constraint(&mut world, ClassName::SpringConstraint, a0, a1);
    number(&mut world, spring, "FreeLength", 5.0);
    number(&mut world, spring, "Stiffness", 100.0);
    number(&mut world, spring, "Damping", 2.0);
    let mut physics = Physics::new();
    let mut shortest: f64 = 9.0;
    for _ in 0..60 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        shortest = shortest.min(current(&world, spring, "CurrentLength"));
    }
    assert!(
        shortest < 4.5,
        "it bounces past its free length: {shortest}"
    );
    run(&mut physics, &mut world, 15.0);
    let length = current(&world, spring, "CurrentLength");
    assert!((length - 5.0).abs() < 0.05, "it settled at {length}");
}

#[test]
fn a_spring_never_stretches_past_its_max_length() {
    let mut world = World::new();
    let anchor = part(&mut world, v(0.0, 20.0, 0.0), v(1.0, 1.0, 1.0), true);
    let weight = part(&mut world, v(0.0, 15.0, 0.0), v(2.0, 2.0, 2.0), false);
    let a0 = attachment(&mut world, anchor, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, weight, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let spring = constraint(&mut world, ClassName::SpringConstraint, a0, a1);
    number(&mut world, spring, "Stiffness", 1.0);
    number(&mut world, spring, "MaxLength", 8.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let length = current(&world, spring, "CurrentLength");
    assert!(
        (length - 8.0).abs() < 0.1,
        "it hangs at its max length: {length}"
    );
}

/// An anchored beam high up, and a crate `height` up (1 is on the floor)
/// tied to it by a rope of `length`. Returns the crate and the rope.
fn crane(world: &mut World, height: f32, length: f64) -> (InstanceId, InstanceId) {
    part(world, v(0.0, -0.5, 0.0), v(40.0, 1.0, 40.0), true);
    let beam = part(world, v(0.0, 20.0, 0.0), v(4.0, 1.0, 1.0), true);
    let crate_ = part(world, v(0.0, height, 0.0), v(2.0, 2.0, 2.0), false);
    let a0 = attachment(world, beam, v(0.0, -0.5, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(world, crate_, v(0.0, 1.0, 0.0), v(0.0, 0.0, 0.0));
    let rope = constraint(world, ClassName::RopeConstraint, a0, a1);
    number(world, rope, "Length", length);
    (crate_, rope)
}

#[test]
fn a_rope_only_keeps_parts_from_going_too_far_apart() {
    let mut world = World::new();
    // Slack: the crate sits on the floor.
    let (crate_, _) = crane(&mut world, 1.0, 25.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    assert!((vector(&world, crate_, "Position").y - 1.0).abs() < 0.05);

    // Dropped from higher up, the crate hangs from it.
    let mut world = World::new();
    let (crate_, rope) = crane(&mut world, 12.0, 10.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 2.0);
    let length = current(&world, rope, "CurrentLength");
    assert!((length - 10.0).abs() < 0.1, "{length}");
    let y = vector(&world, crate_, "Position").y;
    assert!((y - 8.5).abs() < 0.2, "it hangs: {y}");
}

#[test]
fn a_rope_winch_lifts_a_crate() {
    let mut world = World::new();
    let (crate_, rope) = crane(&mut world, 1.0, 18.5);
    set(&mut world, rope, "WinchEnabled", Value::Bool(true));
    number(&mut world, rope, "WinchTarget", 4.0);
    number(&mut world, rope, "WinchSpeed", 4.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    let rising = vector(&world, crate_, "Position").y;
    assert!(rising > 2.0 && rising < 10.0, "it's lifting: {rising}");
    run(&mut physics, &mut world, 4.0);
    let length = current(&world, rope, "CurrentLength");
    assert!((length - 4.0).abs() < 0.1, "reeled in to {length}");
    let y = vector(&world, crate_, "Position").y;
    assert!((y - 14.5).abs() < 0.2, "lifted to {y}");

    // A winch too weak for the crate can't lift it.
    let mut world = World::new();
    let (crate_, rope) = crane(&mut world, 1.0, 18.5);
    set(&mut world, rope, "WinchEnabled", Value::Bool(true));
    number(&mut world, rope, "WinchTarget", 4.0);
    number(&mut world, rope, "WinchForce", 100.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let y = vector(&world, crate_, "Position").y;
    assert!(y < 2.0, "it stays down: {y}");
}

#[test]
fn a_rod_holds_its_length_and_a_ball_socket_holds_its_point() {
    let mut world = World::new();
    let top = part(&mut world, v(0.0, 20.0, 0.0), v(1.0, 1.0, 1.0), true);
    let bob = part(&mut world, v(6.0, 20.0, 0.0), v(1.0, 1.0, 1.0), false);
    let a0 = attachment(&mut world, top, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, bob, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let rod = constraint(&mut world, ClassName::RodConstraint, a0, a1);
    number(&mut world, rod, "Length", 6.0);

    let pivot = part(&mut world, v(20.0, 20.0, 0.0), v(1.0, 1.0, 1.0), true);
    let pendulum = part(&mut world, v(23.0, 20.0, 0.0), v(5.0, 1.0, 1.0), false);
    let b0 = attachment(&mut world, pivot, v(0.5, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let b1 = attachment(&mut world, pendulum, v(-2.5, 0.0, 0.0), v(0.0, 0.0, 0.0));
    constraint(&mut world, ClassName::BallSocketConstraint, b0, b1);

    let mut physics = Physics::new();
    let (mut lowest, mut swung) = (20.0_f32, 20.0_f32);
    for _ in 0..90 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        let length = current(&world, rod, "CurrentLength");
        assert!((length - 6.0).abs() < 0.1, "{length}");
        lowest = lowest.min(vector(&world, bob, "Position").y);
        // The pendulum swings down from the pivot's side, its end on it.
        let at = vector(&world, pendulum, "Position");
        swung = swung.min(at.y);
        let reach = ((at.x - 20.5).powi(2) + (at.y - 20.0).powi(2) + at.z.powi(2)).sqrt();
        assert!((reach - 2.5).abs() < 0.1, "{reach}");
    }
    assert!(lowest < 15.0, "the rod swings down: {lowest}");
    assert!(swung < 18.0, "the pendulum swings down: {swung}");
}

#[test]
fn a_prismatic_servo_slides_to_its_target_within_its_limits() {
    let mut world = World::new();
    let workspace = world.workspace();
    set(&mut world, workspace, "Gravity", Value::Number(0.0));
    let rail = part(&mut world, v(0.0, 5.0, 0.0), v(1.0, 1.0, 1.0), true);
    let slider = part(&mut world, v(0.0, 5.0, 0.0), v(1.0, 1.0, 1.0), false);
    let a0 = attachment(&mut world, rail, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, slider, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let prismatic = constraint(&mut world, ClassName::PrismaticConstraint, a0, a1);
    actuator(&mut world, prismatic, "ActuatorType", "Servo");
    number(&mut world, prismatic, "TargetPosition", 3.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 2.0);
    let at = vector(&world, slider, "Position");
    assert!(
        (at.x - 3.0).abs() < 0.05 && at.y == 5.0 && at.z == 0.0,
        "{at:?}"
    );
    assert!((current(&world, prismatic, "CurrentPosition") - 3.0).abs() < 0.05);

    // Past its upper limit, it stops there.
    set(&mut world, prismatic, "LimitsEnabled", Value::Bool(true));
    number(&mut world, prismatic, "UpperLimit", 4.0);
    number(&mut world, prismatic, "TargetPosition", 8.0);
    run(&mut physics, &mut world, 2.0);
    let position = current(&world, prismatic, "CurrentPosition");
    assert!((position - 4.0).abs() < 0.1, "{position}");
}

#[test]
fn a_cylindrical_constraint_slides_and_spins_on_one_axis() {
    let mut world = World::new();
    let workspace = world.workspace();
    set(&mut world, workspace, "Gravity", Value::Number(0.0));
    let rail = part(&mut world, v(0.0, 5.0, 0.0), v(1.0, 1.0, 1.0), true);
    let drill = part(&mut world, v(0.0, 5.0, 0.0), v(1.0, 1.0, 1.0), false);
    let a0 = attachment(&mut world, rail, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, drill, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let cylindrical = constraint(&mut world, ClassName::CylindricalConstraint, a0, a1);
    actuator(&mut world, cylindrical, "ActuatorType", "Motor");
    number(&mut world, cylindrical, "Velocity", 2.0);
    actuator(&mut world, cylindrical, "AngularActuatorType", "Motor");
    number(&mut world, cylindrical, "AngularVelocity", 3.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    let velocity = vector(&world, drill, "AssemblyLinearVelocity");
    let spin = vector(&world, drill, "AssemblyAngularVelocity");
    assert!((velocity.x - 2.0).abs() < 0.05, "{velocity:?}");
    assert!((spin.x - 3.0).abs() < 0.05, "{spin:?}");
    assert!(
        velocity.y.abs() < 0.01 && spin.y.abs() < 0.01,
        "{velocity:?} {spin:?}"
    );
    assert!((current(&world, cylindrical, "CurrentPosition") - 2.0).abs() < 0.1);
}

#[test]
fn a_disabled_constraint_holds_nothing_and_enabling_it_joins_again() {
    let mut world = World::new();
    let (crate_, rope) = crane(&mut world, 12.0, 10.0);
    // Lift it off the floor first: hanging from the rope.
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    assert!((vector(&world, crate_, "Position").y - 8.5).abs() < 0.2);
    set(&mut world, rope, "Enabled", Value::Bool(false));
    run(&mut physics, &mut world, 2.0);
    assert!((vector(&world, crate_, "Position").y - 1.0).abs() < 0.05);
    assert_eq!(physics.joints.len(), 0);
    // Enabled again, it pulls the crate back up. Rapier closes a joint's
    // gap at 3 units a second, so that takes a moment.
    set(&mut world, rope, "Enabled", Value::Bool(true));
    run(&mut physics, &mut world, 4.0);
    assert!((vector(&world, crate_, "Position").y - 8.5).abs() < 0.2);
}

#[test]
fn a_joint_survives_its_part_being_welded_into_an_assembly() {
    let mut world = World::new();
    let (door, hinge) = door(&mut world);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.2);
    // A handle welded on rebuilds the door's body; the hinge follows it.
    let handle = part(&mut world, v(4.0, 5.0, 0.5), v(0.3, 1.0, 0.5), false);
    let weld = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(weld, Some(handle)).unwrap();
    set(&mut world, weld, "Part0", Value::Instance(Some(door)));
    set(&mut world, weld, "Part1", Value::Instance(Some(handle)));
    run(&mut physics, &mut world, 1.0);
    let at = vector(&world, door, "Position");
    assert!((at.y - 5.0).abs() < 0.1, "the door still hangs: {at:?}");
    assert!(current(&world, hinge, "CurrentAngle").abs() < 5.0);
}

#[test]
fn current_values_belong_to_their_classes() {
    let mut world = World::new();
    let (_, hinge) = door(&mut world);
    assert!(joints::current(&world, hinge, "CurrentAngle").is_some());
    assert_eq!(joints::current(&world, hinge, "CurrentLength"), None);
    let (_, rope) = crane(&mut world, 12.0, 10.0);
    let length = joints::current(&world, rope, "CurrentLength").unwrap();
    assert!((length - 6.5).abs() < 1e-4, "{length}");
}

/// A bridge of 12 planks 1.5 long, joined edge to edge by two ball sockets
/// in each gap and to an anchored post at each end, `span` between the
/// posts' attachments. Returns the planks.
fn plank_bridge(world: &mut World, span: f32) -> Vec<InstanceId> {
    let post_x = span / 2.0 + 0.5;
    let left = part(world, v(-post_x, 3.5, 0.0), v(1.0, 7.0, 4.0), true);
    let right = part(world, v(post_x, 3.5, 0.0), v(1.0, 7.0, 4.0), true);
    let level = v(0.0, 0.0, 0.0);
    let ends = |world: &mut World, part, x| {
        (
            attachment(world, part, v(x, 0.0, 1.3), level),
            attachment(world, part, v(x, 0.0, -1.3), level),
        )
    };
    let mut held = (
        attachment(world, left, v(0.5, 2.5, 1.3), level),
        attachment(world, left, v(0.5, 2.5, -1.3), level),
    );
    let mut planks = Vec::new();
    for i in 0..12 {
        let x = -8.91 + i as f32 * 1.62;
        let plank = part(world, v(x, 6.0, 0.0), v(1.5, 0.3, 3.2), false);
        let near = ends(world, plank, -0.75);
        constraint(world, ClassName::BallSocketConstraint, held.0, near.0);
        constraint(world, ClassName::BallSocketConstraint, held.1, near.1);
        held = ends(world, plank, 0.75);
        planks.push(plank);
    }
    let far = (
        attachment(world, right, v(-0.5, 2.5, 1.3), level),
        attachment(world, right, v(-0.5, 2.5, -1.3), level),
    );
    constraint(world, ClassName::BallSocketConstraint, held.0, far.0);
    constraint(world, ClassName::BallSocketConstraint, held.1, far.1);
    planks
}

/// A bridge with slack (its 18 units of planks over 17 between the posts)
/// sags, and a crate dropped onto it stays there. The showcase's bridge
/// threw its crate off like a trampoline: its planks were 1.5 units short
/// of the span, so the joints, which pull their attachments together, were
/// stretched tight all the time.
#[test]
fn a_ball_socket_plank_bridge_with_slack_sags_and_catches_a_dropped_crate() {
    let mut world = World::new();
    part(&mut world, v(0.0, -0.5, 0.0), v(60.0, 1.0, 20.0), true);
    let planks = plank_bridge(&mut world, 17.0);
    let crate_box = part(&mut world, v(-2.0, 16.0, 0.0), v(2.4, 2.4, 2.4), true);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 4.0);
    let middle = vector(&world, planks[5], "Position").y;
    assert!(middle < 4.5, "the bridge sags: its middle is at {middle}");

    set(&mut world, crate_box, "Anchored", Value::Bool(false));
    // How far the crate's middle is above the planks under it: 1.35 resting
    // on them.
    let above = |world: &World| {
        let under = vector(world, planks[4], "Position")
            .y
            .max(vector(world, planks[5], "Position").y);
        vector(world, crate_box, "Position").y - under
    };
    let mut landed = false;
    let mut highest = f32::MIN;
    for _ in 0..6 * 60 {
        physics.step(&mut world, 1.0 / 60.0);
        landed |= above(&world) < 1.6;
        if landed {
            highest = highest.max(above(&world));
        }
    }
    assert!(landed, "the crate fell onto the bridge");
    assert!(
        highest < 3.0,
        "the bridge doesn't throw the crate off: it rose {highest} above the planks"
    );
    let at = vector(&world, crate_box, "Position");
    let under = vector(&world, planks[5], "Position").y;
    assert!(
        at.z.abs() < 1.6 && at.y > under && at.y < under + 2.5,
        "the crate is still on the bridge: {at:?}, planks at {under}"
    );
}

#[test]
fn a_spring_hinge_swings_a_pushed_door_shut_again() {
    let mut world = World::new();
    let (door, hinge) = door(&mut world);
    actuator(&mut world, hinge, "ActuatorType", "Spring");
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.5);
    set(
        &mut world,
        door,
        "AssemblyAngularVelocity",
        Value::Vector3(v(0.0, 6.0, 0.0)),
    );
    let mut widest: f64 = 0.0;
    for _ in 0..30 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        widest = widest.max(current(&world, hinge, "CurrentAngle"));
    }
    assert!(widest > 20.0, "the push swung it open to {widest}");
    // The spring pulls it back, and its damping settles it at 0.
    run(&mut physics, &mut world, 4.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!(angle.abs() < 2.0, "it settled at {angle}");

    // Its rest angle is TargetAngle: a door that stands ajar.
    number(&mut world, hinge, "TargetAngle", 45.0);
    run(&mut physics, &mut world, 4.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!((angle - 45.0).abs() < 2.0, "it settled at {angle}");
}

#[test]
fn hinge_friction_holds_an_arm_up_until_it_is_too_little() {
    let mut world = World::new();
    let hinge = arm(&mut world);
    // Its weight turns it with about 3000.
    number(&mut world, hinge, "AngularFriction", 5_000.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 2.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!(angle.abs() < 2.0, "friction holds it where it was: {angle}");

    // Too little to hold its weight, and it swings down.
    number(&mut world, hinge, "AngularFriction", 500.0);
    run(&mut physics, &mut world, 2.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!(angle > 60.0, "the arm swings down: {angle}");
}

#[test]
fn hinge_friction_stops_a_pushed_door_where_it_got_to() {
    let mut world = World::new();
    let (door, hinge) = door(&mut world);
    number(&mut world, hinge, "AngularFriction", 100.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.5);
    set(
        &mut world,
        door,
        "AssemblyAngularVelocity",
        Value::Vector3(v(0.0, 3.0, 0.0)),
    );
    run(&mut physics, &mut world, 2.0);
    let stopped = current(&world, hinge, "CurrentAngle");
    assert!(stopped > 2.0 && stopped < 100.0, "it stopped at {stopped}");
    run(&mut physics, &mut world, 2.0);
    let angle = current(&world, hinge, "CurrentAngle");
    assert!((angle - stopped).abs() < 0.5, "it stays put: {angle}");
}

/// A rail and a free block sliding along X on it, with no gravity. Returns
/// the block and the prismatic constraint.
fn drawer(world: &mut World) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    set(world, workspace, "Gravity", Value::Number(0.0));
    let rail = part(world, v(0.0, 5.0, 0.0), v(1.0, 1.0, 1.0), true);
    let block = part(world, v(0.0, 5.0, 0.0), v(2.0, 1.0, 2.0), false);
    let a0 = attachment(world, rail, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(world, block, v(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let prismatic = constraint(world, ClassName::PrismaticConstraint, a0, a1);
    (block, prismatic)
}

#[test]
fn a_spring_slide_pulls_a_pushed_block_back_to_its_target_position() {
    let mut world = World::new();
    let (block, prismatic) = drawer(&mut world);
    actuator(&mut world, prismatic, "ActuatorType", "Spring");
    set(
        &mut world,
        block,
        "AssemblyLinearVelocity",
        Value::Vector3(v(12.0, 0.0, 0.0)),
    );
    let mut physics = Physics::new();
    let mut furthest: f64 = 0.0;
    for _ in 0..30 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        furthest = furthest.max(current(&world, prismatic, "CurrentPosition"));
    }
    assert!(furthest > 0.5, "the push slid it out to {furthest}");
    run(&mut physics, &mut world, 4.0);
    let at = current(&world, prismatic, "CurrentPosition");
    assert!(at.abs() < 0.1, "it settled at {at}");

    number(&mut world, prismatic, "TargetPosition", 2.0);
    run(&mut physics, &mut world, 4.0);
    let at = current(&world, prismatic, "CurrentPosition");
    assert!((at - 2.0).abs() < 0.1, "it settled at {at}");
}

#[test]
fn slide_friction_stops_a_pushed_block_sooner() {
    let slid = |friction: f64| {
        let mut world = World::new();
        let (block, prismatic) = drawer(&mut world);
        number(&mut world, prismatic, "Friction", friction);
        set(
            &mut world,
            block,
            "AssemblyLinearVelocity",
            Value::Vector3(v(6.0, 0.0, 0.0)),
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 1.0);
        current(&world, prismatic, "CurrentPosition")
    };
    let (free, stiff) = (slid(0.0), slid(60.0));
    assert!(free > 5.0, "with no friction it keeps sliding: {free}");
    assert!(
        stiff > 0.1 && stiff < free / 2.0,
        "friction slows it: {stiff}"
    );
}

/// An anchored post and a 5-long arm out along +X on a ball socket at its
/// side, the joint's frame turned by `turn` (an `Orientation`) on both.
/// Returns the world, the constraint and the arm.
fn arm_on_socket(turn: Vector3) -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let post = part(&mut world, v(0.0, 20.0, 0.0), v(1.0, 1.0, 1.0), true);
    let arm = part(&mut world, v(3.0, 20.0, 0.0), v(5.0, 0.6, 0.6), false);
    let a0 = attachment(&mut world, post, v(0.5, 0.0, 0.0), turn);
    let a1 = attachment(&mut world, arm, v(-2.5, 0.0, 0.0), turn);
    let socket = constraint(&mut world, ClassName::BallSocketConstraint, a0, a1);
    (world, socket, arm)
}

/// How far (degrees) the arm's far end hangs below level, worst over
/// `seconds`.
fn droop(world: &mut World, arm: InstanceId, seconds: f64) -> f32 {
    let mut physics = Physics::new();
    let mut most = 0.0f32;
    for _ in 0..(seconds * 60.0) as u32 {
        run(&mut physics, world, 1.0 / 60.0);
        let at = vector(world, arm, "Position");
        let (out, down) = (at.x - 0.5, 20.0 - at.y);
        most = most.max(down.atan2(out.hypot(at.z)).to_degrees());
    }
    most
}

#[test]
fn a_ball_socket_swing_limit_holds_each_way_on_its_own() {
    // The arm falls the way gravity pulls it in the joint's frame: away
    // from its Y axis, toward it (frame upside down), away from Z and
    // toward it (frame turned a quarter about X). Each limit is different.
    let cases = [
        (v(0.0, 0.0, 0.0), 10.0),
        (v(180.0, 0.0, 0.0), 60.0),
        (v(-90.0, 0.0, 0.0), 25.0),
        (v(90.0, 0.0, 0.0), 40.0),
    ];
    for (turn, wanted) in cases {
        let (mut world, socket, arm) = arm_on_socket(turn);
        set(&mut world, socket, "SwingLimitsEnabled", Value::Bool(true));
        number(&mut world, socket, "SwingDownAngle", 10.0);
        number(&mut world, socket, "SwingUpAngle", 60.0);
        number(&mut world, socket, "SwingLeftAngle", 25.0);
        number(&mut world, socket, "SwingRightAngle", 40.0);
        let hung = droop(&mut world, arm, 2.0);
        assert!(
            (hung - wanted).abs() < 3.0,
            "frame {turn:?}: hangs {hung}°, its limit that way is {wanted}°"
        );
    }
}

#[test]
fn a_damped_ball_socket_lowers_its_arm_without_swinging_through() {
    // Released level with only swing limits (wide), a free arm swings down
    // and up the other side; a damped one sinks slowly to hanging and
    // stops there.
    let swing = |damping: f64| {
        let (mut world, socket, arm) = arm_on_socket(v(0.0, 0.0, 0.0));
        set(&mut world, socket, "SwingLimitsEnabled", Value::Bool(true));
        for way in ["Up", "Down", "Left", "Right"] {
            number(&mut world, socket, &format!("Swing{way}Angle"), 170.0);
        }
        number(&mut world, socket, "AngularDamping", damping);
        let mut physics = Physics::new();
        let (mut past, mut down_at) = (0.0f32, None);
        for frame in 0..180 {
            run(&mut physics, &mut world, 1.0 / 60.0);
            let at = vector(&world, arm, "Position");
            // Past straight down, toward -X.
            past = past.max(0.5 - at.x);
            if down_at.is_none() && 20.0 - at.y > 2.0 {
                down_at = Some(frame);
            }
        }
        let end = 20.0 - vector(&world, arm, "Position").y;
        (past, down_at.unwrap_or(999), end)
    };
    let (free_past, free_down, _) = swing(0.0);
    assert!(free_past > 1.5, "a free arm swings through: {free_past}");
    let (past, down, end) = swing(400.0);
    assert!(past < 0.3, "a damped one doesn't: {past}");
    assert!(
        down > 2 * free_down,
        "it comes down slower: frame {down} vs {free_down}"
    );
    assert!(end > 2.0, "but still comes down: {end}");
}

#[test]
fn a_ball_socket_held_at_two_swing_limits_at_once_stays_within_both() {
    // Gravity pulls the arm between two ways (the frame turned about X), so
    // it hangs where both limits stop it. Physics reads each way on the
    // turn's swing, its twist about X taken out; with the plain axis as
    // each row's gradient it slid tens of degrees past one of them.
    let cases = [
        (v(45.0, 0.0, 0.0), (-40.0, -10.0)),
        (v(-45.0, 0.0, 0.0), (25.0, -10.0)),
        (v(135.0, 0.0, 0.0), (-40.0, 60.0)),
    ];
    for (turn, (wanted_y, wanted_z)) in cases {
        let (mut world, socket, arm) = arm_on_socket(turn);
        set(&mut world, socket, "SwingLimitsEnabled", Value::Bool(true));
        number(&mut world, socket, "SwingDownAngle", 10.0);
        number(&mut world, socket, "SwingUpAngle", 60.0);
        number(&mut world, socket, "SwingLeftAngle", 25.0);
        number(&mut world, socket, "SwingRightAngle", 40.0);
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 3.0);
        let frame = rotation(vector(&world, arm, "Orientation"));
        let turned = rotation(turn);
        let q = turned.inverse() * frame * turned;
        let q = if q.w < 0.0 { -q } else { q };
        let (w, x) = (q.w, q.x);
        let angle = |sin: f32| (2.0 * sin.atan2(w * w + x * x)).to_degrees();
        let (y, z) = (angle(w * q.y - x * q.z), angle(w * q.z + x * q.y));
        assert!(
            (y - wanted_y).abs() < 1.5 && (z - wanted_z).abs() < 1.5,
            "frame {turn:?}: held at {y}°, {z}°, its limits there {wanted_y}°, {wanted_z}°"
        );
    }
}

/// The turn an `Orientation` (degrees, Y then X then Z) stands for.
fn rotation(o: Vector3) -> rapier3d::glamx::Quat {
    use rapier3d::glamx::{EulerRot, Quat};
    Quat::from_euler(
        EulerRot::YXZ,
        o.y.to_radians(),
        o.x.to_radians(),
        o.z.to_radians(),
    )
}

#[test]
fn a_ball_socket_twist_limit_holds_while_it_is_swung_to_a_limit() {
    // The arm droops onto its 10° down limit and is spun about its own
    // length: the twist must stop at ±10° though the swing rows are busy
    // too (each axis is read on the swing with the twist taken out).
    let (mut world, socket, arm) = arm_on_socket(v(0.0, 0.0, 0.0));
    set(&mut world, socket, "SwingLimitsEnabled", Value::Bool(true));
    for way in ["Up", "Down", "Left", "Right"] {
        number(&mut world, socket, &format!("Swing{way}Angle"), 10.0);
    }
    set(&mut world, socket, "TwistLimitsEnabled", Value::Bool(true));
    number(&mut world, socket, "TwistLowerAngle", -10.0);
    number(&mut world, socket, "TwistUpperAngle", 10.0);
    set(
        &mut world,
        arm,
        "AssemblyAngularVelocity",
        Value::Vector3(v(8.0, 0.0, 0.0)),
    );
    let mut physics = Physics::new();
    let mut most = 0.0f32;
    for _ in 0..120 {
        run(&mut physics, &mut world, 1.0 / 60.0);
        let q = rotation(vector(&world, arm, "Orientation"));
        let q = if q.w < 0.0 { -q } else { q };
        most = most.max((2.0 * q.x.atan2(q.w)).to_degrees().abs());
    }
    assert!(most < 11.0, "twisted {most}°");
}

#[test]
fn a_stiff_ball_socket_holds_its_arm_at_its_target_orientation() {
    // A powered ragdoll's joint: a spring toward a turn of Attachment1's
    // frame from Attachment0's, held against gravity, each way as the
    // limits read it.
    for target in [
        v(0.0, 0.0, 30.0),
        v(0.0, 25.0, -20.0),
        v(40.0, 0.0, 20.0),
        v(-30.0, 50.0, 35.0),
    ] {
        let (mut world, socket, arm) = arm_on_socket(v(0.0, 0.0, 0.0));
        set(&mut world, socket, "SwingLimitsEnabled", Value::Bool(true));
        for way in ["Up", "Down", "Left", "Right"] {
            number(&mut world, socket, &format!("Swing{way}Angle"), 90.0);
        }
        // The arm weighs about 200 here: its gravity is ~1e5 about the
        // pivot, so this sags it about a sixth of a degree.
        number(&mut world, socket, "AngularStiffness", 50_000_000.0);
        number(&mut world, socket, "AngularDamping", 1_000_000.0);
        set(
            &mut world,
            socket,
            "TargetOrientation",
            Value::Vector3(target),
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 2.0);
        let q = rotation(vector(&world, arm, "Orientation"));
        let q = if q.w < 0.0 { -q } else { q };
        let (w, x) = (q.w, q.x);
        let angle = |sin: f32, cos: f32| (2.0 * sin.atan2(cos)).to_degrees();
        let got = (
            angle(x, w),
            angle(w * q.y - x * q.z, w * w + x * x),
            angle(w * q.z + x * q.y, w * w + x * x),
        );
        let wanted = {
            let t = rotation(target);
            let t = if t.w < 0.0 { -t } else { t };
            (
                angle(t.x, t.w),
                angle(t.w * t.y - t.x * t.z, t.w * t.w + t.x * t.x),
                angle(t.w * t.z + t.x * t.y, t.w * t.w + t.x * t.x),
            )
        };
        let off = (got.0 - wanted.0)
            .abs()
            .max((got.1 - wanted.1).abs())
            .max((got.2 - wanted.2).abs());
        assert!(
            off < 2.0,
            "target {target:?}: held at {got:?}, wanted {wanted:?}"
        );
    }
}

/// An anchored capsule lying along X (a ragdoll's chest, 4 long and 2
/// thick), and a capsule arm 3 long ball-socketed inside the end of it,
/// at x 1.8, held out level along +X. Returns the world, the socket and
/// the arm.
fn arm_in_a_shoulder() -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let capsule = |world: &mut World, at: Vector3, size: Vector3, anchored: bool| {
        let id = part(world, at, size, anchored);
        set(
            world,
            id,
            "Shape",
            Value::PartType(axcenity_core::PartType::Capsule),
        );
        id
    };
    let chest = capsule(&mut world, v(0.0, 20.0, 0.0), v(4.0, 2.0, 2.0), true);
    let arm = capsule(&mut world, v(3.3, 20.0, 0.0), v(3.0, 0.6, 0.6), false);
    let a0 = attachment(&mut world, chest, v(1.8, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let a1 = attachment(&mut world, arm, v(-1.5, 0.0, 0.0), v(0.0, 0.0, 0.0));
    let socket = constraint(&mut world, ClassName::BallSocketConstraint, a0, a1);
    (world, socket, arm)
}

/// How far (degrees) past hanging straight down toward the chest the arm
/// swings in `seconds`, at most, and where it is at the end.
fn swing_in(world: &mut World, arm: InstanceId, seconds: f64) -> (f32, f32) {
    let mut physics = Physics::new();
    let (mut most, mut now) = (f32::MIN, 0.0);
    for _ in 0..(seconds * 60.0) as u32 {
        run(&mut physics, world, 1.0 / 60.0);
        let at = vector(world, arm, "Position");
        now = (1.8 - at.x).atan2(20.0 - at.y).to_degrees();
        most = most.max(now);
    }
    (most, now)
}

#[test]
fn a_ball_socket_with_collide_beyond_keeps_its_arm_out_of_the_body_it_hangs_from() {
    // Joined parts don't collide: released level, the arm swings down and
    // on up through the chest, nearly level the other way.
    let (mut world, _, arm) = arm_in_a_shoulder();
    let (through, _) = swing_in(&mut world, arm, 1.0);
    assert!(through > 75.0, "it swings through the chest: {through}°");

    // Colliding beyond 1.1 (where an arm hanging straight down just clears
    // the chest), it stops against the chest a little past hanging.
    let (mut world, socket, arm) = arm_in_a_shoulder();
    number(&mut world, socket, "CollideBeyond", 1.1);
    let (stopped, _) = swing_in(&mut world, arm, 1.0);
    assert!(stopped < 15.0, "it stops at the chest: {stopped}°");

    // Near the joint it still doesn't collide: its top, inside the chest's
    // end, isn't pushed out, so damped it comes to hang straight down.
    let (mut world, socket, arm) = arm_in_a_shoulder();
    number(&mut world, socket, "CollideBeyond", 1.1);
    number(&mut world, socket, "AngularDamping", 2000.0);
    let (_, hanging) = swing_in(&mut world, arm, 6.0);
    assert!(hanging.abs() < 3.0, "it hangs straight down: {hanging}°");
    let at = vector(&world, arm, "Position");
    assert!((at.x - 1.8).abs() < 0.05, "from the joint: {at:?}");
}
