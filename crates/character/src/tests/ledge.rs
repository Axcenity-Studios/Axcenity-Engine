//! Mantling, vaulting and hanging from ledges (advanced physics AP2d,
//! part 2): `MantleHeight` and `LedgeGrab`, both off by default.

use super::*;
use crate::climb::HoldKind;

fn feet(world: &World, body: InstanceId) -> f32 {
    pos(world, body).y - 1.0
}

fn left() -> MoveInput {
    MoveInput {
        left: true,
        ..MoveInput::default()
    }
}

fn crouching() -> MoveInput {
    MoveInput {
        crouch: true,
        ..MoveInput::default()
    }
}

/// [`standing`] (a 2×2×2 body, feet at 0, the step limit 1) before a box
/// `height` high and 20 deep whose face is at z = -3, with `MantleHeight`
/// `mantle`.
fn before_a_box(height: f32, mantle: f64) -> (World, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, height, 20.0),
        Vector3::new(0.0, height * 0.5, -13.0),
    );
    set(&mut world, controller, "MantleHeight", mantle);
    (world, controller, body)
}

#[test]
fn mantling_and_ledge_grabs_are_off_by_default() {
    let (world, controller, _) = standing();
    let instance = world.get(controller).unwrap();
    assert_eq!(
        instance.property("MantleHeight").and_then(Value::as_number),
        Some(0.0)
    );
    assert_eq!(
        instance.property("LedgeGrab").and_then(Value::as_bool),
        Some(false)
    );
    // And a box over the step limit stops the character, as it did.
    let (mut world, controller, body) = before_a_box(1.8, 0.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, forward(), 120);
    assert!(controllers.hold(controller).is_none());
    assert!(feet(&world, body).abs() < 1e-3);
    assert!(pos(&world, body).z > -2.0 - 1e-3, "{:?}", pos(&world, body));
}

#[test]
fn a_ledge_under_mantle_height_is_climbed_onto() {
    let (mut world, controller, body) = before_a_box(2.0, 2.5);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let mut mantled = false;
    for _ in 0..60 {
        run(&mut world, &mut controllers, forward(), 1);
        mantled |= controllers.hold(controller) == Some(HoldKind::Mantle);
    }
    assert!(mantled);
    assert!(controllers.hold(controller).is_none());
    assert!(
        (feet(&world, body) - 2.0).abs() < 1e-3,
        "{}",
        feet(&world, body)
    );
    assert!(pos(&world, body).z < -5.0, "{:?}", pos(&world, body));
    assert!(controllers.take_landings().is_empty());
}

#[test]
fn a_ledge_over_mantle_height_or_without_room_on_top_stops_the_character() {
    // Too high.
    let (mut world, controller, body) = before_a_box(3.0, 2.5);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, forward(), 120);
    assert!(controllers.hold(controller).is_none());
    assert!(feet(&world, body).abs() < 1e-3);
    // Low enough, but a slab a unit over its top leaves no room to stand.
    let (mut world, controller, body) = before_a_box(2.0, 2.5);
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 1.0, 20.0),
        Vector3::new(0.0, 3.5, -13.0),
    );
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, forward(), 120);
    assert!(controllers.hold(controller).is_none());
    assert!(feet(&world, body).abs() < 1e-3);
}

#[test]
fn a_thin_wall_is_vaulted_and_the_walk_goes_on_beyond_it() {
    let (mut world, controller, body) = standing();
    set(&mut world, controller, "MantleHeight", 2.5);
    // 0.3 thick, 1.8 high, its near face at z = -3.
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 1.8, 0.3),
        Vector3::new(0.0, 0.9, -3.15),
    );
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let mut highest = 0.0_f32;
    for _ in 0..90 {
        run(&mut world, &mut controllers, forward(), 1);
        highest = highest.max(feet(&world, body));
    }
    assert!((highest - 1.8).abs() < 0.01, "{highest}");
    assert!(pos(&world, body).z < -6.0, "{:?}", pos(&world, body));
    assert!(feet(&world, body).abs() < 1e-3);
    assert!(controllers.hold(controller).is_none());
}

/// A wall 6 high and 10 wide whose face is at z = -1.2, and the character
/// falling beside it from feet at 4.6 with `LedgeGrab` on, held toward it
/// until it hangs.
fn hanging() -> (World, InstanceId, InstanceId, Controllers) {
    let (mut world, controller, body) = standing();
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(10.0, 6.0, 10.0),
        Vector3::new(0.0, 3.0, -6.2),
    );
    world
        .set_property(controller, "LedgeGrab", Value::Bool(true))
        .unwrap();
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 5.6, 0.0)),
        )
        .unwrap();
    let mut controllers = Controllers::default();
    for _ in 0..60 {
        run(&mut world, &mut controllers, forward(), 1);
        if controllers.hold(controller) == Some(HoldKind::Hang) {
            break;
        }
    }
    assert_eq!(controllers.hold(controller), Some(HoldKind::Hang));
    (world, controller, body, controllers)
}

#[test]
fn falling_past_a_ledge_hangs_from_it_with_ledge_grab_on_only() {
    let (mut world, controller, body, mut controllers) = hanging();
    // Its head at the top.
    assert!(
        (feet(&world, body) - 4.0).abs() < 1e-3,
        "{}",
        feet(&world, body)
    );
    run(&mut world, &mut controllers, MoveInput::default(), 60);
    assert_eq!(controllers.hold(controller), Some(HoldKind::Hang));
    assert!((feet(&world, body) - 4.0).abs() < 1e-3);
    // Off, it falls past to the floor.
    world
        .set_property(controller, "LedgeGrab", Value::Bool(false))
        .unwrap();
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 5.6, 0.0)),
        )
        .unwrap();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, forward(), 60);
    assert!(controllers.hold(controller).is_none());
    assert!(feet(&world, body).abs() < 1e-3);
}

#[test]
fn a_hang_goes_along_the_ledge_to_its_end_and_pulls_up_onto_it() {
    let (mut world, controller, body, mut controllers) = hanging();
    run(&mut world, &mut controllers, left(), 120);
    assert_eq!(controllers.hold(controller), Some(HoldKind::Hang));
    let at = pos(&world, body);
    // The ledge ends at x = -5: its middle stays on it.
    assert!(at.x < -4.5 && at.x >= -5.0 - 1e-3, "{at:?}");
    assert!((feet(&world, body) - 4.0).abs() < 1e-3);
    // Toward the wall pulls up, and it walks on along the top.
    let mut pulled = false;
    for _ in 0..40 {
        run(&mut world, &mut controllers, forward(), 1);
        pulled |= controllers.hold(controller) == Some(HoldKind::Mantle);
    }
    assert!(pulled);
    assert!(controllers.hold(controller).is_none());
    assert!(
        (feet(&world, body) - 6.0).abs() < 1e-3,
        "{}",
        feet(&world, body)
    );
    assert!(pos(&world, body).z < -3.0);
    assert!(controllers.take_landings().is_empty());
}

#[test]
fn pushing_away_or_crouch_drops_from_a_hang_and_lands() {
    for input in [back(), crouching()] {
        let (mut world, controller, body, mut controllers) = hanging();
        controllers.take_landings();
        run(&mut world, &mut controllers, input, 1);
        assert!(controllers.hold(controller).is_none(), "{input:?}");
        run(&mut world, &mut controllers, MoveInput::default(), 90);
        assert!(feet(&world, body).abs() < 1e-3, "{}", feet(&world, body));
        assert_eq!(controllers.take_landings().len(), 1, "{input:?}");
    }
}

#[test]
fn a_hangers_steps_taken_again_from_its_state_end_the_same() {
    let (mut world, controller, body, mut controllers) = hanging();
    let assets = Assets::default();
    let start = controllers.state(&world, controller).unwrap();
    assert_eq!(start.climb.hold.map(|hold| hold.kind), Some(HoldKind::Hang));
    let drives: Vec<Drive> = [MoveInput::default(), left(), forward(), forward()]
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
    assert_eq!(controllers.hold(controller), Some(HoldKind::Hang));
    for &drive in &drives {
        controllers.drive_again(&mut world, &assets, controller, drive);
    }
    let again = controllers.state(&world, controller).unwrap();
    assert!(first.matches(&again), "{first:?} {again:?}");
    assert_eq!(first_at, pos(&world, body));
}

#[test]
fn a_hang_goes_along_at_climb_speed_with_acceleration_on() {
    // On a hold the walk's momentum is cleared every step: the hang reads
    // the keys as asked, or with `Acceleration` it crept along.
    let (mut world, controller, body, mut controllers) = hanging();
    set(&mut world, controller, "ClimbSpeed", 2.0);
    set(&mut world, controller, "Acceleration", 24.0);
    set(&mut world, controller, "Deceleration", 36.0);
    let start = pos(&world, body).x;
    run(&mut world, &mut controllers, left(), 30);
    let moved = start - pos(&world, body).x;
    assert!((moved - 1.0).abs() < 0.05, "{moved}");
    assert_eq!(controllers.hold(controller), Some(HoldKind::Hang));
}

#[test]
fn shimmy_speed_sets_how_fast_a_hang_goes_along_its_ledge() {
    let (mut world, controller, body, mut controllers) = hanging();
    set(&mut world, controller, "ShimmySpeed", 2.0);
    let start = pos(&world, body).x;
    run(&mut world, &mut controllers, left(), 30);
    let moved = start - pos(&world, body).x;
    assert!((moved - 1.0).abs() < 0.05, "{moved}");
    // Climbing up and over still goes at ClimbSpeed.
    assert_eq!(controllers.hold(controller), Some(HoldKind::Hang));
}

#[test]
fn pull_up_speed_sets_how_fast_a_pull_up_rises_and_how_far_onto_the_top_it_ends() {
    let (mut world, controller, body, mut controllers) = hanging();
    set(&mut world, controller, "PullUpSpeed", 2.0);
    let start = pos(&world, body);
    // Toward the wall starts it, once settled; let go, it goes on by
    // itself.
    for _ in 0..60 {
        run(&mut world, &mut controllers, forward(), 1);
        if controllers.hold(controller) == Some(HoldKind::PullUp) {
            break;
        }
    }
    assert_eq!(controllers.hold(controller), Some(HoldKind::PullUp));
    let begun = feet(&world, body);
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    // Up at 2 units a second, not at ClimbSpeed.
    let risen = feet(&world, body) - begun;
    assert!((risen - 1.0).abs() < 0.05, "{risen}");
    assert_eq!(controllers.hold(controller), Some(HoldKind::PullUp));
    // Up in 1 s, then on along the top for another.
    run(&mut world, &mut controllers, MoveInput::default(), 100);
    assert!(controllers.hold(controller).is_none());
    assert!(
        (feet(&world, body) - 6.0).abs() < 1e-3,
        "{}",
        feet(&world, body)
    );
    // On until the whole box (2 deep) and a skin is on the top, standing
    // there.
    let onto = start.z - pos(&world, body).z;
    assert!((onto - 2.05).abs() < 0.02, "{onto}");
    assert!(controllers.take_landings().is_empty());
}
