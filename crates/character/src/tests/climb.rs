//! Climbing (advanced physics AP2d): ladders and, with `WallClimb`,
//! walls. Grabbed by walking into them, up, down, along, over the top,
//! off with Jump or Crouch, and the same again from a rewind.

use super::*;

fn feet(world: &World, body: InstanceId) -> f32 {
    pos(world, body).y - 1.0
}

fn left() -> MoveInput {
    MoveInput {
        left: true,
        ..MoveInput::default()
    }
}

fn jump() -> MoveInput {
    MoveInput {
        jump: true,
        ..MoveInput::default()
    }
}

fn crouching() -> MoveInput {
    MoveInput {
        crouch: true,
        ..MoveInput::default()
    }
}

fn tag(world: &mut World, id: InstanceId) {
    world.add_tag(id, crate::climb::LADDER).unwrap();
}

/// [`standing`] before a loft 6 high whose face is at z = -4, with a
/// 2-wide plank against it from the floor to its top: the ladder, tagged
/// (or, with `in_model`, in a Model that's tagged).
fn loft(in_model: bool) -> (World, InstanceId, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 6.0, 60.0),
        Vector3::new(0.0, 3.0, -34.0),
    );
    let ladder = solid(
        &mut world,
        PartType::Block,
        Vector3::new(2.0, 6.0, 0.2),
        Vector3::new(0.0, 3.0, -3.9),
    );
    if in_model {
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        world.set_parent(ladder, Some(model)).unwrap();
        tag(&mut world, model);
    } else {
        tag(&mut world, ladder);
    }
    (world, controller, body, ladder)
}

/// [`standing`] before a wall 6 wide and 20 high whose face is at z = -4,
/// with `WallClimb` on.
fn cliff() -> (World, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(6.0, 20.0, 2.0),
        Vector3::new(0.0, 10.0, -5.0),
    );
    world
        .set_property(controller, "WallClimb", Value::Bool(true))
        .unwrap();
    (world, controller, body)
}

#[test]
fn climbing_settings_default_to_ladders_only() {
    let (world, controller, _) = standing();
    let instance = world.get(controller).unwrap();
    assert_eq!(
        instance.property("ClimbSpeed").and_then(Value::as_number),
        Some(8.0)
    );
    assert_eq!(
        instance.property("WallClimb").and_then(Value::as_bool),
        Some(false)
    );
}

#[test]
fn a_ladder_is_climbed_to_the_top_and_over_onto_the_loft() {
    for in_model in [false, true] {
        let (mut world, controller, body, _) = loft(in_model);
        let mut controllers = Controllers::default();
        run(&mut world, &mut controllers, MoveInput::default(), 5);
        let mut climbed = false;
        for _ in 0..180 {
            run(&mut world, &mut controllers, forward(), 1);
            if controllers.climbing(controller) {
                climbed = true;
                // Held just off the ladder, facing it.
                assert!(
                    pos(&world, body).z > -3.8 + 1.0 - 1e-3,
                    "{:?}",
                    pos(&world, body)
                );
            }
        }
        assert!(climbed, "it grabbed the ladder (in a model: {in_model})");
        assert!(!controllers.climbing(controller));
        assert!(
            (feet(&world, body) - 6.0).abs() < 0.05,
            "{}",
            feet(&world, body)
        );
        assert!(pos(&world, body).z < -4.0, "{:?}", pos(&world, body));
        assert!(controllers.in_air(controller).is_none());
        // Climbing up and over isn't a fall: nothing landed.
        assert!(controllers.take_landings().is_empty());
    }
}

#[test]
fn climbing_goes_up_at_climb_speed() {
    let (mut world, controller, body) = cliff();
    set(&mut world, controller, "ClimbSpeed", 5.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    while !controllers.climbing(controller) {
        run(&mut world, &mut controllers, forward(), 1);
        assert!(pos(&world, body).z > -3.0, "it reached the wall");
    }
    let start = feet(&world, body);
    run(&mut world, &mut controllers, forward(), 60);
    let climbed = feet(&world, body) - start;
    assert!((climbed - 5.0).abs() < 0.1, "{climbed}");
    assert!(controllers.climbing(controller));
}

#[test]
fn climbing_goes_up_at_climb_speed_with_acceleration_on() {
    let (mut world, controller, body) = cliff();
    set(&mut world, controller, "ClimbSpeed", 5.0);
    set(&mut world, controller, "Acceleration", 24.0);
    set(&mut world, controller, "Deceleration", 36.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    while !controllers.climbing(controller) {
        run(&mut world, &mut controllers, forward(), 1);
        assert!(pos(&world, body).z > -3.0, "it reached the wall");
    }
    let start = feet(&world, body);
    run(&mut world, &mut controllers, forward(), 60);
    let climbed = feet(&world, body) - start;
    assert!((climbed - 5.0).abs() < 0.1, "{climbed}");
}

#[test]
fn without_wall_climb_or_the_tag_a_wall_stops_the_character() {
    let (mut world, controller, body) = cliff();
    world
        .set_property(controller, "WallClimb", Value::Bool(false))
        .unwrap();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, forward(), 120);
    assert!(!controllers.climbing(controller));
    assert!(feet(&world, body).abs() < 1e-3);
    assert!(
        (pos(&world, body).z + 2.95).abs() < 0.01,
        "{:?}",
        pos(&world, body)
    );
}

#[test]
fn climb_speed_0_never_climbs_a_ladder() {
    let (mut world, controller, body, _) = loft(false);
    set(&mut world, controller, "ClimbSpeed", 0.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, forward(), 120);
    assert!(!controllers.climbing(controller));
    assert!(feet(&world, body).abs() < 1e-3);
}

#[test]
fn walking_along_a_wall_doesnt_grab_it() {
    let (mut world, controller, body) = cliff();
    // Beside the wall's face, walking along it toward -X.
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(4.0, 1.0, -2.9)),
        )
        .unwrap();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, left(), 60);
    assert!(!controllers.climbing(controller));
    assert!(feet(&world, body).abs() < 1e-3);
    assert!(pos(&world, body).x < -4.0, "{:?}", pos(&world, body));
}

/// Up the cliff for a second from the ground.
fn up_the_cliff() -> (World, InstanceId, InstanceId, Controllers) {
    let (mut world, controller, body) = cliff();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    run(&mut world, &mut controllers, forward(), 90);
    assert!(controllers.climbing(controller));
    assert!(feet(&world, body) > 4.0, "{}", feet(&world, body));
    (world, controller, body, controllers)
}

#[test]
fn letting_go_of_the_keys_hangs_still_and_pulling_away_climbs_down_to_stand() {
    let (mut world, controller, body, mut controllers) = up_the_cliff();
    let at = pos(&world, body);
    run(&mut world, &mut controllers, MoveInput::default(), 60);
    assert_eq!(pos(&world, body), at, "it hangs where it was");
    assert!(controllers.climbing(controller));
    // Back pulls away from the wall: down, then it stands on the floor.
    run(&mut world, &mut controllers, back(), 90);
    assert!(!controllers.climbing(controller));
    assert!(feet(&world, body).abs() < 1e-3, "{}", feet(&world, body));
    assert!(controllers.take_landings().is_empty());
    // And walks away.
    let z = pos(&world, body).z;
    run(&mut world, &mut controllers, back(), 10);
    assert!(pos(&world, body).z > z + 1.0);
}

#[test]
fn sideways_goes_along_the_wall_and_stops_at_its_edge() {
    let (mut world, controller, body, mut controllers) = up_the_cliff();
    let height = feet(&world, body);
    run(&mut world, &mut controllers, left(), 120);
    assert!(controllers.climbing(controller));
    let at = pos(&world, body);
    // The wall's edge is at x = -3: its middle stays on it.
    assert!(at.x < -2.5 && at.x >= -3.0 - 1e-3, "{at:?}");
    assert!((feet(&world, body) - height).abs() < 1e-3);
}

#[test]
fn jump_leaps_off_and_crouch_lets_go_and_both_land() {
    for input in [jump(), crouching()] {
        let (mut world, controller, body, mut controllers) = up_the_cliff();
        let height = feet(&world, body);
        run(&mut world, &mut controllers, input, 1);
        assert!(!controllers.climbing(controller), "{input:?}");
        if input.jump {
            run(&mut world, &mut controllers, MoveInput::default(), 3);
            assert!(feet(&world, body) > height, "a leap rises first");
        }
        run(&mut world, &mut controllers, MoveInput::default(), 120);
        assert!(!controllers.climbing(controller));
        assert!(feet(&world, body).abs() < 1e-3, "{}", feet(&world, body));
        let landings = controllers.take_landings();
        assert_eq!(landings.len(), 1, "{input:?}");
    }
}

#[test]
fn a_climbers_steps_taken_again_from_its_state_end_the_same() {
    let (mut world, controller, body, mut controllers) = up_the_cliff();
    let assets = Assets::default();
    let start = controllers.state(&world, controller).unwrap();
    assert!(start.climb.hold.is_some());
    let drives: Vec<Drive> = [forward(), left(), back(), forward(), jump(), forward()]
        .into_iter()
        .flat_map(|input| std::iter::repeat_n(input, 15))
        .map(|input| Drive {
            input,
            yaw: 0.0,
            seconds: FRAME,
            eyes: false,
        })
        .collect();
    for &drive in &drives {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    let first = controllers.state(&world, controller).unwrap();
    let first_at = pos(&world, body);
    controllers.set_state(&mut world, &assets, controller, &start);
    assert!(controllers.climbing(controller));
    for &drive in &drives {
        controllers.drive_again(&mut world, &assets, controller, drive);
    }
    let again = controllers.state(&world, controller).unwrap();
    assert!(first.matches(&again), "{first:?} {again:?}");
    assert_eq!(first_at, pos(&world, body));
}
