//! Riding parts that physics moves (advanced physics AP2a, EA05-05).

use axcenity_core::EnumItem;

use super::*;

/// The frame loop's order for one frame: the character, holding it still
/// for physics, the riders, then physics.
fn frame(
    world: &mut World,
    controllers: &mut Controllers,
    physics: &mut Physics,
    input: MoveInput,
) {
    let assets = Assets::default();
    controllers.step(world, &assets, input, FRAME);
    controllers.keep_kinematic(world);
    physics.add_riders(controllers.riders(world));
    physics.step(world, f64::from(FRAME));
}

fn attachment(world: &mut World, part: InstanceId, at: Vector3, turn: Vector3) -> InstanceId {
    let id = world.create(ClassName::Attachment).unwrap();
    world.set_parent(id, Some(part)).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(at))
        .unwrap();
    world
        .set_property(id, "Orientation", Value::Vector3(turn))
        .unwrap();
    id
}

/// A 6×1×6 platform at `at` that a PrismaticConstraint motor drives at
/// `speed` along `turn` (the attachments' X axis turned: `(0, 0, 90)` is
/// up), from an anchored rail under it.
fn platform(world: &mut World, at: Vector3, turn: Vector3, speed: f64) -> InstanceId {
    let rail = solid(
        world,
        PartType::Block,
        Vector3::new(1.0, 1.0, 1.0),
        Vector3::new(at.x, at.y - 1.0, at.z),
    );
    world
        .set_property(rail, "CanCollide", Value::Bool(false))
        .unwrap();
    let lift = world.create(ClassName::Part).unwrap();
    world.set_parent(lift, Some(world.workspace())).unwrap();
    world
        .set_property(lift, "Size", Value::Vector3(Vector3::new(6.0, 1.0, 6.0)))
        .unwrap();
    world
        .set_property(lift, "Position", Value::Vector3(at))
        .unwrap();
    let a0 = attachment(world, rail, Vector3::new(0.0, 1.0, 0.0), turn);
    let a1 = attachment(world, lift, Vector3::new(0.0, 0.0, 0.0), turn);
    let prismatic = world.create(ClassName::PrismaticConstraint).unwrap();
    world.set_parent(prismatic, Some(rail)).unwrap();
    for (name, value) in [
        ("Attachment0", Value::Instance(Some(a0))),
        ("Attachment1", Value::Instance(Some(a1))),
        (
            "ActuatorType",
            Value::EnumItem(EnumItem {
                enum_name: "ActuatorType".to_owned(),
                item: "Motor".to_owned(),
            }),
        ),
        ("Velocity", Value::Number(speed)),
        ("LimitsEnabled", Value::Bool(true)),
        ("LowerLimit", Value::Number(-1.0)),
        ("UpperLimit", Value::Number(40.0)),
    ] {
        world.set_property(prismatic, name, value).unwrap();
    }
    lift
}

#[test]
fn a_character_on_a_rising_physics_lift_rides_it_up() {
    let (mut world, _, body) = standing();
    // Its top at y = 2, off the floor.
    let lift = platform(
        &mut world,
        Vector3::new(10.0, 1.5, 0.0),
        Vector3::new(0.0, 0.0, 90.0),
        4.0,
    );
    let mut controllers = Controllers::default();
    controllers.teleport(&mut world, Vector3::new(10.0, 2.0, 0.0));
    let mut physics = Physics::new();
    let still = MoveInput::default();
    for _ in 0..30 {
        frame(&mut world, &mut controllers, &mut physics, still);
    }
    let start = pos(&world, lift).y;
    for n in 0..180 {
        frame(&mut world, &mut controllers, &mut physics, still);
        let top = pos(&world, lift).y + 0.5;
        let feet = pos(&world, body).y - 1.0;
        assert!(
            (feet - top).abs() < 0.1,
            "frame {n}: feet at {feet}, the lift's top at {top}"
        );
    }
    // It rose at its 4 units a second, not stalled under the character.
    let risen = pos(&world, lift).y - start;
    assert!((risen - 12.0).abs() < 0.6, "rose {risen}");
    assert!(!controllers.riders(&world).is_empty());
}

#[test]
fn a_character_rides_a_platform_physics_slides_and_walks_off_it() {
    let (mut world, _, body) = standing();
    // Sliding toward +X at 6 units a second, its top at y = 2.
    let platform = platform(
        &mut world,
        Vector3::new(10.0, 1.5, 0.0),
        Vector3::new(0.0, 0.0, 0.0),
        6.0,
    );
    let mut controllers = Controllers::default();
    controllers.teleport(&mut world, Vector3::new(10.0, 2.0, 0.0));
    let mut physics = Physics::new();
    let still = MoveInput::default();
    for _ in 0..10 {
        frame(&mut world, &mut controllers, &mut physics, still);
    }
    let offset = pos(&world, body).x - pos(&world, platform).x;
    for n in 0..120 {
        frame(&mut world, &mut controllers, &mut physics, still);
        let now = pos(&world, body).x - pos(&world, platform).x;
        assert!(
            (now - offset).abs() < 0.1,
            "frame {n}: {now} from the platform's middle, was {offset}"
        );
        assert!((pos(&world, body).y - 3.0).abs() < 0.05);
    }
    assert!(pos(&world, platform).x > 20.0);
}

#[test]
fn standing_on_a_crate_physics_holds_moves_neither() {
    let (mut world, _, body) = standing();
    let crate_id = world.create(ClassName::Part).unwrap();
    world.set_parent(crate_id, Some(world.workspace())).unwrap();
    world
        .set_property(
            crate_id,
            "Size",
            Value::Vector3(Vector3::new(4.0, 2.0, 4.0)),
        )
        .unwrap();
    world
        .set_property(
            crate_id,
            "Position",
            Value::Vector3(Vector3::new(10.0, 1.0, 0.0)),
        )
        .unwrap();
    let mut controllers = Controllers::default();
    let mut physics = Physics::new();
    let still = MoveInput::default();
    // The crate settles on the floor first.
    for _ in 0..30 {
        frame(&mut world, &mut controllers, &mut physics, still);
    }
    controllers.teleport(&mut world, Vector3::new(10.0, 2.0, 0.0));
    for _ in 0..30 {
        frame(&mut world, &mut controllers, &mut physics, still);
    }
    let (crate_at, body_at) = (pos(&world, crate_id), pos(&world, body));
    for _ in 0..120 {
        frame(&mut world, &mut controllers, &mut physics, still);
    }
    let (crate_now, body_now) = (pos(&world, crate_id), pos(&world, body));
    for (was, now) in [(crate_at, crate_now), (body_at, body_now)] {
        let moved =
            ((now.x - was.x).powi(2) + (now.y - was.y).powi(2) + (now.z - was.z).powi(2)).sqrt();
        assert!(moved < 0.01, "{was:?} -> {now:?}");
    }
    assert!((body_now.y - 3.0).abs() < 0.05, "{body_now:?}");
}
