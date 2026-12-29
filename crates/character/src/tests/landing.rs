//! Landing from high up (`landing.rs`, 2026-12-29): hard, slowed for a
//! moment, or rolled out of at a run.

use super::*;
use axcenity_core::locomotion::{Interrupt, MoveKind};

/// A body 5 high and 2 wide whose feet are `high` over the ground, with
/// `HardLandingHeight` `hard` (0: off).
fn above_the_ground(high: f32, hard: f64) -> (World, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    world
        .set_property(body, "Size", Value::Vector3(Vector3::new(2.0, 5.0, 2.0)))
        .unwrap();
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 2.5 + high, 0.0)),
        )
        .unwrap();
    set(&mut world, controller, "HardLandingHeight", hard);
    (world, controller, body)
}

fn running() -> MoveInput {
    MoveInput {
        run: true,
        ..forward()
    }
}

/// Steps until it stands on the ground, at most two seconds.
fn until_down(
    world: &mut World,
    controllers: &mut Controllers,
    controller: InstanceId,
    input: MoveInput,
) {
    run(world, controllers, input, 1);
    for _ in 0..120 {
        if controllers.in_air(controller).is_none() {
            return;
        }
        run(world, controllers, input, 1);
    }
    panic!("it never landed");
}

/// How far it goes over `frames` frames of `input`.
fn goes(
    world: &mut World,
    controllers: &mut Controllers,
    body: InstanceId,
    input: MoveInput,
    frames: usize,
) -> f32 {
    let from = pos(world, body);
    run(world, controllers, input, frames);
    let to = pos(world, body);
    (to.x - from.x).hypot(to.z - from.z)
}

#[test]
fn a_fall_from_higher_than_the_hard_height_lands_hard_and_slows_it() {
    let (mut world, controller, body) = above_the_ground(20.0, 6.0);
    let mut controllers = Controllers::default();
    until_down(&mut world, &mut controllers, controller, forward());
    let landing = controllers.landing(controller).expect("it lands hard");
    assert!(!landing.roll, "walking, it doesn't roll");
    assert!(!controllers.rolling(controller));
    let frame = controllers.movement(controller).unwrap();
    assert_eq!(frame.kind, MoveKind::Land);
    // Its legs take the fall: a fifth of the walk's 16 a second, and Jump
    // does nothing yet.
    let low = goes(&mut world, &mut controllers, body, forward(), 6);
    assert!(low < 16.0 * 0.1 * 0.3, "{low}");
    let jumping = MoveInput {
        jump: true,
        ..forward()
    };
    run(&mut world, &mut controllers, jumping, 1);
    assert!(
        controllers.in_air(controller).is_none(),
        "no jump while low"
    );
    run(&mut world, &mut controllers, forward(), 30);
    assert!(controllers.landing(controller).is_none(), "over in 0.45 s");
    let after = goes(&mut world, &mut controllers, body, forward(), 6);
    assert!((after - 16.0 * 0.1).abs() < 0.05, "{after}");
}

#[test]
fn a_low_fall_or_hard_landings_off_land_as_always() {
    for (high, hard) in [(4.0, 6.0), (20.0, 0.0)] {
        let (mut world, controller, body) = above_the_ground(high, hard);
        let mut controllers = Controllers::default();
        until_down(&mut world, &mut controllers, controller, forward());
        assert!(controllers.landing(controller).is_none(), "{high} {hard}");
        let after = goes(&mut world, &mut controllers, body, forward(), 6);
        assert!((after - 16.0 * 0.1).abs() < 0.05, "{high} {hard}: {after}");
    }
}

#[test]
fn at_a_run_a_hard_landing_rolls_on_low_at_its_speed() {
    let (mut world, controller, body) = above_the_ground(20.0, 6.0);
    world
        .set_property(controller, "LandingRoll", Value::Bool(true))
        .unwrap();
    let mut controllers = Controllers::default();
    until_down(&mut world, &mut controllers, controller, running());
    assert!(controllers.rolling(controller), "it rolls");
    // Low, going on at the run's 32 a second.
    run(&mut world, &mut controllers, running(), 1);
    assert!(controllers.crouched(controller));
    assert_eq!(
        controllers.movement(controller).unwrap().kind,
        MoveKind::Roll
    );
    let rolled = goes(&mut world, &mut controllers, body, running(), 12);
    assert!((rolled - 32.0 * 0.2).abs() < 0.2, "{rolled}");
    let mut frames = 13;
    while controllers.rolling(controller) {
        run(&mut world, &mut controllers, running(), 1);
        frames += 1;
        assert!(frames < 60, "a roll ends");
    }
    let seconds = frames as f32 * FRAME;
    assert!(
        (seconds - crate::landing::ROLL_TIME).abs() <= FRAME * 1.5,
        "{seconds} s"
    );
    // Up again, running on.
    assert!(!controllers.crouched(controller));
    let after = goes(&mut world, &mut controllers, body, running(), 3);
    assert!((after - 32.0 * 0.05).abs() < 0.1, "{after}");
    // Without LandingRoll, the same landing is hard.
    let (mut world, controller, _) = above_the_ground(20.0, 6.0);
    let mut controllers = Controllers::default();
    until_down(&mut world, &mut controllers, controller, running());
    assert!(
        controllers
            .landing(controller)
            .is_some_and(|landing| !landing.roll)
    );
}

#[test]
fn a_hit_ends_a_roll() {
    let (mut world, controller, _) = above_the_ground(20.0, 6.0);
    world
        .set_property(controller, "LandingRoll", Value::Bool(true))
        .unwrap();
    let mut controllers = Controllers::default();
    until_down(&mut world, &mut controllers, controller, running());
    assert!(controllers.rolling(controller));
    controllers.interrupt(
        controller,
        Interrupt {
            kind: MoveKind::Stagger,
            seconds: 0.3,
            push: Vector3::new(0.0, 0.0, 0.0),
        },
    );
    run(&mut world, &mut controllers, running(), 1);
    assert!(controllers.landing(controller).is_none());
}

#[test]
fn a_rollers_steps_taken_again_from_its_state_end_the_same() {
    let (mut world, controller, body) = above_the_ground(20.0, 6.0);
    world
        .set_property(controller, "LandingRoll", Value::Bool(true))
        .unwrap();
    let assets = Assets::default();
    let mut controllers = Controllers::default();
    let drive = Drive {
        input: running(),
        yaw: 0.0,
        seconds: FRAME,
        eyes: false,
    };
    controllers.drive(&mut world, &assets, controller, drive);
    while controllers.in_air(controller).is_some() {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    for _ in 0..8 {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    let start = controllers.state(&world, controller).unwrap();
    assert!(start.climb.landing.is_some_and(|landing| landing.roll));
    for _ in 0..40 {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    let first = controllers.state(&world, controller).unwrap();
    let ended = pos(&world, body);
    controllers.set_state(&mut world, &assets, controller, &start);
    assert!(controllers.rolling(controller));
    for _ in 0..40 {
        controllers.drive_again(&mut world, &assets, controller, drive);
    }
    let again = controllers.state(&world, controller).unwrap();
    assert!(first.matches(&again), "{first:?} vs {again:?}");
    assert!((pos(&world, body).z - ended.z).abs() < 1e-3);
}
