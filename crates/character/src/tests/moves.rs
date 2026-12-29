//! The shared movement record (`Controllers::movement`) and what combat
//! asks of a character (`set_request`, `interrupt`), from
//! `axcenity_core::locomotion`.

use axcenity_core::locomotion::{Interrupt, MoveKind, MoveRequest, Warp};

use super::*;

fn kind(controllers: &Controllers, controller: InstanceId) -> Option<MoveKind> {
    controllers.movement(controller).map(|frame| frame.kind)
}

fn running() -> MoveInput {
    MoveInput {
        run: true,
        ..forward()
    }
}

#[test]
fn the_record_reads_idle_walk_run_jump_fall_and_land() {
    let (mut world, controller, _) = standing();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Idle));
    run(&mut world, &mut controllers, forward(), 5);
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Walk));
    let frame = controllers.movement(controller).unwrap();
    assert!(frame.grounded);
    assert!(
        (frame.velocity.x.hypot(frame.velocity.z) - 16.0).abs() < 0.5,
        "{frame:?}"
    );
    run(&mut world, &mut controllers, running(), 5);
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Run));
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, jump, 1);
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Jump));
    let mut seen = Vec::new();
    for _ in 0..90 {
        run(&mut world, &mut controllers, MoveInput::default(), 1);
        let now = kind(&controllers, controller).unwrap();
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    assert_eq!(
        seen,
        [
            MoveKind::Jump,
            MoveKind::Fall,
            MoveKind::Land,
            MoveKind::Idle
        ]
    );
}

#[test]
fn a_crouch_reads_crouch_and_crouch_walk_and_time_counts_up() {
    let (mut world, controller, _) = standing();
    let mut controllers = Controllers::default();
    let down = MoveInput {
        crouch: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, down, 10);
    let frame = controllers.movement(controller).unwrap();
    assert_eq!(frame.kind, MoveKind::Crouch);
    assert!(frame.time > 0.1, "{frame:?}");
    run(
        &mut world,
        &mut controllers,
        MoveInput {
            crouch: true,
            ..forward()
        },
        3,
    );
    assert_eq!(kind(&controllers, controller), Some(MoveKind::CrouchWalk));
}

#[test]
fn a_vault_and_a_mantle_carry_their_ledge_and_phase_the_whole_way() {
    // A thin wall: a vault, with a far side to land on.
    let (mut world, controller, _) = standing();
    set(&mut world, controller, "MantleHeight", 2.5);
    let wall = solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 1.8, 0.3),
        Vector3::new(0.0, 0.9, -3.15),
    );
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let mut phases = Vec::new();
    let mut ledges = Vec::new();
    for _ in 0..90 {
        run(&mut world, &mut controllers, forward(), 1);
        let frame = controllers.movement(controller).unwrap();
        if frame.kind == MoveKind::Vault {
            phases.push(frame.phase.unwrap());
            ledges.push(frame.ledge.unwrap());
        }
    }
    assert!(phases.len() > 3, "{phases:?}");
    assert!(
        phases.windows(2).all(|pair| pair[1] >= pair[0]),
        "{phases:?}"
    );
    let first = ledges[0];
    assert!(
        ledges.iter().all(|ledge| *ledge == first),
        "the ledge is kept"
    );
    assert_eq!(first.part, wall);
    assert!((first.top - 1.8).abs() < 1e-3);
    assert!((first.edge.z + 3.0).abs() < 0.05, "{first:?}");
    assert!((first.normal.z - 1.0).abs() < 1e-3, "{first:?}");
    assert!((first.along.x.abs() - 1.0).abs() < 1e-3, "{first:?}");
    let depth = first.depth.expect("thin");
    assert!((depth - 0.3).abs() < 0.1, "{depth}");
    assert!(
        first
            .land
            .is_some_and(|land| land.y.abs() < 1e-3 && land.z < -3.3)
    );

    // A deep box: a mantle, no depth.
    let (mut world, controller, _) = standing();
    set(&mut world, controller, "MantleHeight", 2.5);
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, 2.0, 20.0),
        Vector3::new(0.0, 1.0, -13.0),
    );
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let mut mantle = None;
    for _ in 0..60 {
        run(&mut world, &mut controllers, forward(), 1);
        let frame = controllers.movement(controller).unwrap();
        if frame.kind == MoveKind::Mantle {
            mantle = Some(frame);
        }
    }
    let mantle = mantle.expect("mantled");
    let ledge = mantle.ledge.unwrap();
    assert!(ledge.depth.is_none() && ledge.land.is_none(), "{mantle:?}");
    assert!((ledge.height - 2.0).abs() < 0.05, "{ledge:?}");
}

#[test]
fn a_hang_then_a_pull_up_reads_hang_shimmy_and_climb_up() {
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
        if kind(&controllers, controller) == Some(MoveKind::Hang) {
            break;
        }
    }
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Hang));
    run(&mut world, &mut controllers, MoveInput::default(), 20);
    let ledge = controllers.movement(controller).unwrap().ledge.unwrap();
    assert!((ledge.top - 6.0).abs() < 1e-3);
    run(
        &mut world,
        &mut controllers,
        MoveInput {
            left: true,
            ..MoveInput::default()
        },
        3,
    );
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Shimmy));
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, jump, 1);
    assert_eq!(kind(&controllers, controller), Some(MoveKind::ClimbUp));
    let mut last = 0.0;
    while kind(&controllers, controller) == Some(MoveKind::ClimbUp) {
        let phase = controllers.movement(controller).unwrap().phase.unwrap();
        assert!(phase >= last);
        last = phase;
        run(&mut world, &mut controllers, forward(), 1);
    }
    assert!(last > 0.9, "{last}");
}

#[test]
fn a_speed_scale_and_a_turn_limit_hold_the_character_back_until_cleared() {
    let (mut world, controller, body) = standing();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    controllers.set_request(
        controller,
        MoveRequest {
            speed_scale: 0.25,
            ..MoveRequest::default()
        },
    );
    let start = pos(&world, body).z;
    run(&mut world, &mut controllers, forward(), 60);
    let went = start - pos(&world, body).z;
    assert!((went - 4.0).abs() < 0.2, "{went}");
    controllers.clear_request(controller);
    let start = pos(&world, body).z;
    run(&mut world, &mut controllers, forward(), 60);
    assert!((start - pos(&world, body).z - 16.0).abs() < 0.2);
    // A turn held to 90 degrees a second turns a quarter in a second.
    controllers.set_request(
        controller,
        MoveRequest {
            turn_limit: Some(90.0),
            ..MoveRequest::default()
        },
    );
    let before = orientation(&world, body).y;
    run(&mut world, &mut controllers, back(), 30);
    let turned = (orientation(&world, body).y - before).abs();
    assert!(turned <= 45.0 + 1.0, "{turned}");
    assert!(turned > 30.0, "{turned}");
}

#[test]
fn a_warp_lunges_to_its_point_and_stops_at_a_wall() {
    let (mut world, controller, body) = standing();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let lunge = |to: Vector3, face: Option<Vector3>| MoveRequest {
        warp: Some(Warp {
            to,
            seconds: 0.25,
            max_distance: 6.0,
            face,
        }),
        ..MoveRequest::default()
    };
    controllers.set_request(
        controller,
        lunge(
            Vector3::new(3.0, 0.0, 0.0),
            Some(Vector3::new(10.0, 1.0, 0.0)),
        ),
    );
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    let at = pos(&world, body);
    assert!((at.x - 3.0).abs() < 0.1 && at.z.abs() < 0.1, "{at:?}");
    assert!(
        controllers.request(controller).unwrap().warp.is_none(),
        "used up"
    );
    // It faces the point (+X is -90 degrees round Y).
    assert!(
        (orientation(&world, body).y + 90.0).abs() < 5.0,
        "{:?}",
        orientation(&world, body)
    );
    // Never further than max_distance, and a wall stops it.
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(1.0, 6.0, 20.0),
        Vector3::new(6.5, 3.0, 0.0),
    );
    controllers.set_request(controller, lunge(Vector3::new(30.0, 0.0, 0.0), None));
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    let x = pos(&world, body).x;
    assert!(x < 6.0 - 1.0 + 1e-3 && x > 4.5, "{x}");
}

#[test]
fn a_lunge_stops_where_it_points_with_momentum_on() {
    // Seen on the Hand Combat sample's strips (2026-12-29): a fighter whose
    // walk keeps its speed (Deceleration) ran on a unit past where its
    // jab's lunge stopped, into the other.
    let (mut world, controller, body) = standing();
    set(&mut world, controller, "Acceleration", 60.0);
    set(&mut world, controller, "Deceleration", 40.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    controllers.set_request(
        controller,
        MoveRequest {
            warp: Some(Warp {
                to: Vector3::new(0.0, 0.0, -1.3),
                seconds: 0.08,
                max_distance: 3.0,
                face: None,
            }),
            ..MoveRequest::default()
        },
    );
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    let at = pos(&world, body);
    assert!(
        (at.z + 1.3).abs() < 0.15,
        "it ran on past the lunge: {at:?}"
    );
}

#[test]
fn a_lunge_or_push_stopped_short_leaves_no_speed_back_against_it() {
    // Seen on the strips: a shoulder charge stopped by the one it hit took
    // its whole lunge away from a step that moved less, and the attacker
    // ran 12 units backwards. A lunge keeps nothing of the walk.
    let dt = 0.1;
    assert_eq!(
        crate::moves::walk_left((0.0, 0.0), (0.0, 0.0), true, dt),
        [0.0, 0.0]
    );
    // A push stopped by a wall leaves the body still, not running back.
    assert_eq!(
        crate::moves::walk_left((0.0, 0.0), (0.0, -0.5), false, dt),
        [0.0, 0.0]
    );
    // A walk sideways under a push keeps its own speed, without the push.
    let [x, z] = crate::moves::walk_left((0.3, -0.5), (0.0, -0.5), false, dt);
    assert!((x - 3.0).abs() < 1e-4 && z.abs() < 1e-4, "{x} {z}");
    // A push cut short leaves nothing running back against it.
    let [x, z] = crate::moves::walk_left((0.0, -0.2), (0.0, -0.5), false, dt);
    assert!(x.abs() < 1e-4 && z.abs() < 1e-4, "{x} {z}");
}

#[test]
fn an_interrupt_drops_a_hang_ignores_input_pushes_back_and_ends() {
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
        if controllers.hold(controller).is_some() {
            break;
        }
    }
    assert!(controllers.hold(controller).is_some());
    controllers.interrupt(
        controller,
        Interrupt {
            kind: MoveKind::Down,
            seconds: 1.0,
            push: Vector3::new(0.0, 0.0, 10.0),
        },
    );
    run(&mut world, &mut controllers, forward(), 1);
    assert!(controllers.hold(controller).is_none());
    let frame = controllers.movement(controller).unwrap();
    assert_eq!(frame.kind, MoveKind::Down);
    assert!(frame.phase.unwrap() < 0.1);
    let z = pos(&world, body).z;
    // Forward is ignored, the push takes it away from the wall.
    run(&mut world, &mut controllers, forward(), 40);
    assert!(pos(&world, body).z > z + 1.0, "{:?}", pos(&world, body));
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Down));
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    assert_ne!(kind(&controllers, controller), Some(MoveKind::Down));
    // Its own input works again.
    let z = pos(&world, body).z;
    run(&mut world, &mut controllers, back(), 30);
    assert!(pos(&world, body).z > z + 4.0);
    // Any other kind asked for is a stagger.
    controllers.interrupt(
        controller,
        Interrupt {
            kind: MoveKind::Run,
            seconds: 0.5,
            push: Vector3::new(0.0, 0.0, 0.0),
        },
    );
    run(&mut world, &mut controllers, forward(), 1);
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Stagger));
}

#[test]
fn holding_run_builds_into_a_sprint_only_with_a_sprint_speed() {
    let speed_after = |sprint: f64, frames: usize| {
        let (mut world, controller, body) = standing();
        set(&mut world, controller, "RunSpeed", 12.0);
        set(&mut world, controller, "SprintSpeed", sprint);
        let mut controllers = Controllers::default();
        run(&mut world, &mut controllers, MoveInput::default(), 5);
        run(&mut world, &mut controllers, running(), frames);
        let start = pos(&world, body).z;
        run(&mut world, &mut controllers, running(), 6);
        (start - pos(&world, body).z) * 10.0
    };
    // Off by default: Run stays at RunSpeed however long it's held.
    assert!((speed_after(0.0, 120) - 12.0).abs() < 0.1);
    // A second of holding Run (SprintBuildTime 1) reaches SprintSpeed,
    // eased: at the start it's still the jog.
    assert!(
        (speed_after(17.0, 1) - 12.0).abs() < 0.5,
        "{}",
        speed_after(17.0, 1)
    );
    let half = speed_after(17.0, 27);
    assert!(half > 13.5 && half < 15.5, "{half}");
    assert!((speed_after(17.0, 90) - 17.0).abs() < 0.1);
    // Letting go of Run starts it again from the jog.
    let (mut world, controller, body) = standing();
    set(&mut world, controller, "RunSpeed", 12.0);
    set(&mut world, controller, "SprintSpeed", 17.0);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, running(), 90);
    run(&mut world, &mut controllers, forward(), 1);
    let start = pos(&world, body).z;
    run(&mut world, &mut controllers, running(), 1);
    let first = (start - pos(&world, body).z) * 60.0;
    assert!((first - 12.0).abs() < 0.5, "{first}");
}

#[test]
fn the_natural_preset_walks_jogs_and_sprints_at_a_persons_pace() {
    let (mut world, controller, body) = standing();
    world
        .set_property(
            controller,
            "MovementPreset",
            Value::String("Natural".into()),
        )
        .unwrap();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    // Eased in: after a second it walks at 5 units a second (1.75 m/s).
    run(&mut world, &mut controllers, forward(), 60);
    let walk = controllers.movement(controller).unwrap().velocity;
    assert!((walk.x.hypot(walk.z) - 5.0).abs() < 0.1, "{walk:?}");
    run(&mut world, &mut controllers, running(), 120);
    let start = pos(&world, body).z;
    run(&mut world, &mut controllers, running(), 6);
    let sprint = (start - pos(&world, body).z) * 10.0;
    assert!((sprint - 17.0).abs() < 0.2, "{sprint}");
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Run));
}

/// How high a character jumps from standing and how long it is in the
/// air, at 60 steps a second.
fn jump_arc(world: &mut World, controllers: &mut Controllers, body: InstanceId) -> (f32, f32) {
    run(world, controllers, MoveInput::default(), 30);
    let ground = pos(world, body).y;
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    run(world, controllers, jump, 1);
    let (mut peak, mut airborne) = (0.0_f32, 1.0 / 60.0);
    for _ in 0..240 {
        run(world, controllers, MoveInput::default(), 1);
        let height = pos(world, body).y - ground;
        peak = peak.max(height);
        if height <= 1e-3 {
            break;
        }
        airborne += 1.0 / 60.0;
    }
    (peak, airborne)
}

#[test]
fn a_gravity_scale_keeps_the_jumps_height_and_stretches_its_arc() {
    let (mut world, controller, body) = standing();
    let (full_peak, full_air) = jump_arc(&mut world, &mut Controllers::default(), body);
    assert!((full_peak - 7.2).abs() < 0.15, "{full_peak}");
    world
        .set_property(controller, "GravityScale", Value::Number(0.25))
        .unwrap();
    let (peak, air) = jump_arc(&mut world, &mut Controllers::default(), body);
    // The same height; a quarter of the pull takes twice as long.
    assert!((peak - 7.2).abs() < 0.15, "{peak}");
    assert!((air / full_air - 2.0).abs() < 0.1, "{air} vs {full_air}");
}

#[test]
fn the_natural_preset_jumps_half_a_metre_for_half_a_second() {
    let (mut world, controller, body) = standing();
    world
        .set_property(
            controller,
            "MovementPreset",
            Value::String("Natural".into()),
        )
        .unwrap();
    let (peak, air) = jump_arc(&mut world, &mut Controllers::default(), body);
    // 1.6 units (0.56 m), about 0.51 s from leaving the ground to landing:
    // a person's hop, not the old 0.25 s twitch at full gravity.
    assert!((peak - 1.6).abs() < 0.08, "{peak}");
    assert!((air - 0.51).abs() < 0.04, "{air}");
}

/// Found by the combat thread with two fighters: a controller no input
/// drives and that hasn't moved yet (an idle NPC) is stepped once combat
/// asks it to move, so a hit staggers and pushes it and a lunge moves it.
#[test]
fn an_idle_character_nothing_moves_is_knocked_back_and_lunges() {
    let (mut world, controller, body) = standing();
    let mut controllers = Controllers::default();
    controllers.set_headless(Default::default());
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    assert!(
        controllers.movement(controller).is_none(),
        "nothing moved it"
    );
    let start = pos(&world, body);
    controllers.interrupt(
        controller,
        Interrupt {
            kind: MoveKind::Stagger,
            seconds: 0.4,
            push: Vector3::new(0.0, 0.0, 8.0),
        },
    );
    run(&mut world, &mut controllers, MoveInput::default(), 1);
    assert_eq!(kind(&controllers, controller), Some(MoveKind::Stagger));
    run(&mut world, &mut controllers, MoveInput::default(), 40);
    let pushed = pos(&world, body);
    assert!(pushed.z > start.z + 0.5, "{start:?} -> {pushed:?}");

    let (mut world, controller, body) = standing();
    let mut controllers = Controllers::default();
    controllers.set_headless(Default::default());
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    controllers.set_request(
        controller,
        MoveRequest {
            warp: Some(Warp {
                to: Vector3::new(3.0, 0.0, 0.0),
                seconds: 0.25,
                max_distance: 6.0,
                face: None,
            }),
            ..MoveRequest::default()
        },
    );
    run(&mut world, &mut controllers, MoveInput::default(), 30);
    let at = pos(&world, body);
    assert!((at.x - 3.0).abs() < 0.1, "{at:?}");
}

#[test]
fn the_record_says_which_way_it_goes_next_to_where_it_faces() {
    let (mut world, controller, _) = standing_as(ClassName::FirstPersonController);
    let mut controllers = Controllers::default();
    let heading = |controllers: &Controllers| controllers.movement(controller).unwrap().heading;
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    assert_eq!(heading(&controllers), None, "standing");
    run(&mut world, &mut controllers, forward(), 20);
    assert!(heading(&controllers).unwrap().abs() < 0.05, "ahead");
    // At the eyes it faces the camera: going right is a quarter turn to
    // its right, and stays ahead of backward.
    let right = MoveInput {
        right: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, right, 20);
    let frame = controllers.movement(controller).unwrap();
    let to_the_right = frame.heading.unwrap();
    assert!(
        (to_the_right + std::f32::consts::FRAC_PI_2).abs() < 0.05,
        "{to_the_right}"
    );
    assert!(!frame.backward);
    let back = MoveInput {
        back: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, back, 20);
    let frame = controllers.movement(controller).unwrap();
    assert!(frame.heading.unwrap().abs() > 3.0, "{:?}", frame.heading);
    assert!(frame.backward);
    // Back and to the right (135°) stays backward, and so does right alone
    // (90°) coming from behind; ahead and to the right (45°) lets go.
    let back_right = MoveInput {
        back: true,
        right: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, back_right, 20);
    assert!(controllers.movement(controller).unwrap().backward);
    run(&mut world, &mut controllers, right, 20);
    assert!(controllers.movement(controller).unwrap().backward);
    let ahead_right = MoveInput {
        forward: true,
        right: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, ahead_right, 20);
    assert!(!controllers.movement(controller).unwrap().backward);
}

/// Found by the combat thread when the default character took the
/// Natural preset's momentum: a knockback's push fades by itself and is
/// not kept in the walk's momentum, which would push it again every step
/// (a jab's stagger slid the other fighter 50 units away).
#[test]
fn a_knockback_with_momentum_goes_as_far_as_its_push_and_stops() {
    let (mut world, controller, body) = standing();
    world
        .set_property(
            controller,
            "MovementPreset",
            Value::String("Natural".into()),
        )
        .unwrap();
    let mut controllers = Controllers::default();
    controllers.set_headless(Default::default());
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let start = pos(&world, body);
    controllers.interrupt(
        controller,
        Interrupt {
            kind: MoveKind::Stagger,
            seconds: 0.6,
            push: Vector3::new(0.0, 0.0, 5.0),
        },
    );
    run(&mut world, &mut controllers, MoveInput::default(), 120);
    // The push fades from 5 units a second to none over 0.4 s: a unit.
    let pushed = pos(&world, body).z - start.z;
    assert!(pushed > 0.7 && pushed < 1.3, "{pushed}");
    let still = controllers.movement(controller).unwrap().velocity;
    assert!(still.x.hypot(still.z) < 0.1, "{still:?}");
}
