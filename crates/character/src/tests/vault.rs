//! Vaulting a thin wall at a run (`vault.rs`, 2026-12-29): one movement
//! over at the speed it ran, taking off before the wall.

use super::*;
use crate::climb::HoldKind;
use axcenity_core::locomotion::{Interrupt, MoveKind};

/// The wall's near face (z) and top.
const FACE: f32 = -20.0;
const TOP: f32 = 2.5;

/// A body 5 high and 2 wide (radius 1, feet at 0) with `MantleHeight` 4,
/// before a wall `height` high and `depth` thick whose near face is at
/// [`FACE`]: knee to hip high on a body that size.
fn before_a_wall(height: f32, depth: f32) -> (World, InstanceId, InstanceId) {
    let (mut world, controller, body) = standing();
    world
        .set_property(body, "Size", Value::Vector3(Vector3::new(2.0, 5.0, 2.0)))
        .unwrap();
    world
        .set_property(
            body,
            "Position",
            Value::Vector3(Vector3::new(0.0, 2.5, 0.0)),
        )
        .unwrap();
    set(&mut world, controller, "MantleHeight", 4.0);
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(20.0, height, depth),
        Vector3::new(0.0, height * 0.5, FACE - depth * 0.5),
    );
    (world, controller, body)
}

fn running() -> MoveInput {
    MoveInput {
        run: true,
        ..forward()
    }
}

fn feet(world: &World, body: InstanceId) -> f32 {
    pos(world, body).y - 2.5
}

fn across(controllers: &Controllers, world: &World, controller: InstanceId) -> f32 {
    let state = controllers.state(world, controller).unwrap();
    state.feel.run[0].hypot(state.feel.run[1])
}

#[test]
fn running_at_a_thin_wall_vaults_it_in_one_movement() {
    let (mut world, controller, body) = before_a_wall(TOP, 0.4);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let (mut frames, mut took_off, mut highest, mut speed) = (0, None, 0.0_f32, 0.0);
    let mut phases = Vec::new();
    // Off the ground's far edge (z = -40) by 80 frames.
    for _ in 0..70 {
        if !controllers.vaulting(controller) {
            speed = across(&controllers, &world, controller);
        }
        run(&mut world, &mut controllers, running(), 1);
        assert!(controllers.hold(controller).is_none(), "it never holds on");
        if controllers.vaulting(controller) {
            frames += 1;
            took_off.get_or_insert(pos(&world, body).z);
            highest = highest.max(feet(&world, body));
            let frame = controllers.movement(controller).unwrap();
            assert_eq!(frame.kind, MoveKind::Vault);
            phases.push(frame.phase.unwrap());
            let ledge = frame.ledge.expect("the wall's top is held");
            assert!(
                (ledge.top - TOP).abs() < 0.01 && ledge.depth.is_some(),
                "{ledge:?}"
            );
        }
    }
    // It left the ground well before the wall (a run's rise ahead of its
    // front), went over in the course's time, and its box sank below the
    // top going over (the legs are drawn up), never climbing it.
    let took_off = took_off.expect("it vaulted");
    assert!(took_off > FACE + 1.0 + 4.0, "took off at {took_off}");
    let seconds = frames as f32 * FRAME;
    assert!(
        (seconds - crate::vault::SECONDS).abs() <= FRAME * 1.5,
        "{seconds} s"
    );
    assert!(highest > 0.5 && highest < TOP, "{highest}");
    assert!(
        phases.windows(2).all(|pair| pair[1] >= pair[0]),
        "{phases:?}"
    );
    assert!(
        phases[0] < 0.05 && *phases.last().unwrap() > 0.95,
        "{phases:?}"
    );
    // Down on the far side, running on at the speed it ran, no landing.
    assert!(feet(&world, body).abs() < 1e-3);
    assert!(
        pos(&world, body).z < FACE - 0.4 - 10.0,
        "{:?}",
        pos(&world, body)
    );
    let after = across(&controllers, &world, controller);
    assert!(
        speed > 30.0 && (after - speed).abs() < 1.0,
        "{speed} then {after}"
    );
    assert!(controllers.take_landings().is_empty());
}

/// Whether running at what `make` puts before it vaults it.
fn vaults(make: impl FnOnce(&mut World, InstanceId), input: MoveInput) -> (bool, bool) {
    let (mut world, controller, _) = before_a_wall(0.0001, 0.0001);
    make(&mut world, controller);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let (mut vaulted, mut mantled) = (false, false);
    for _ in 0..120 {
        run(&mut world, &mut controllers, input, 1);
        vaulted |= controllers.vaulting(controller);
        mantled |= controllers.hold(controller) == Some(HoldKind::Mantle);
    }
    (vaulted, mantled)
}

fn wall(world: &mut World, height: f32, depth: f32) {
    solid(
        world,
        PartType::Block,
        Vector3::new(20.0, height, depth),
        Vector3::new(0.0, height * 0.5, FACE - depth * 0.5),
    );
}

#[test]
fn a_vault_needs_a_run_a_low_thin_wall_and_a_clear_way_over() {
    // The wall it vaults, run at: as a check of the cases below.
    assert_eq!(
        vaults(|world, _| wall(world, TOP, 0.4), running()),
        (true, false)
    );
    // Walked at, it steps over (2026-12-31).
    assert_eq!(
        vaults(|world, _| wall(world, TOP, 0.4), forward()),
        (true, false)
    );
    // Without MantleHeight it's a wall.
    let off = |world: &mut World, controller| {
        wall(world, TOP, 0.4);
        set(world, controller, "MantleHeight", 0.0);
    };
    assert_eq!(vaults(off, running()), (false, false));
    // Higher than 0.62 of its height (3.1) at a run: stepped over, up to
    // 0.75 of it (3.75); higher, mantled.
    assert_eq!(
        vaults(|world, _| wall(world, 3.5, 0.4), running()),
        (true, false)
    );
    assert_eq!(
        vaults(|world, _| wall(world, 4.0, 0.4), forward()),
        (false, true)
    );
    // Deep enough to stand on: mantled onto.
    assert_eq!(
        vaults(|world, _| wall(world, TOP, 6.0), running()),
        (false, true)
    );
    // A bar over the wall at head height going over: not vaulted.
    let barred = |world: &mut World, _| {
        wall(world, TOP, 0.4);
        solid(
            world,
            PartType::Block,
            Vector3::new(20.0, 0.5, 0.5),
            Vector3::new(0.0, 5.5, FACE - 0.2),
        );
    };
    assert!(!vaults(barred, running()).0);
}

#[test]
fn a_hit_drops_a_vault_and_it_falls_from_there() {
    let (mut world, controller, body) = before_a_wall(TOP, 0.4);
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    for _ in 0..120 {
        run(&mut world, &mut controllers, running(), 1);
        if controllers.vaulting(controller) && feet(&world, body) > 0.5 {
            break;
        }
    }
    assert!(controllers.vaulting(controller));
    controllers.interrupt(
        controller,
        Interrupt {
            kind: MoveKind::Stagger,
            seconds: 0.3,
            push: Vector3::new(0.0, 0.0, 0.0),
        },
    );
    run(&mut world, &mut controllers, running(), 1);
    assert!(!controllers.vaulting(controller));
    assert!(controllers.in_air(controller).is_some());
    run(&mut world, &mut controllers, MoveInput::default(), 120);
    assert!(controllers.in_air(controller).is_none());
}

#[test]
fn a_vaulters_steps_taken_again_from_its_state_end_the_same() {
    let (mut world, controller, body) = before_a_wall(TOP, 0.4);
    let assets = Assets::default();
    let mut controllers = Controllers::default();
    run(&mut world, &mut controllers, MoveInput::default(), 5);
    let drive = Drive {
        input: running(),
        yaw: 0.0,
        seconds: FRAME,
        eyes: false,
    };
    while !controllers.vaulting(controller) {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    for _ in 0..8 {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    let start = controllers.state(&world, controller).unwrap();
    assert!(start.climb.vault.is_some());
    for _ in 0..40 {
        controllers.drive(&mut world, &assets, controller, drive);
    }
    let first = controllers.state(&world, controller).unwrap();
    let first_at = pos(&world, body);
    controllers.set_state(&mut world, &assets, controller, &start);
    assert!(controllers.vaulting(controller));
    for _ in 0..40 {
        controllers.drive_again(&mut world, &assets, controller, drive);
    }
    let again = controllers.state(&world, controller).unwrap();
    assert!(first.matches(&again), "{first:?} {again:?}");
    assert!((first_at.z - pos(&world, body).z).abs() < 1e-3);
}

/// Walking at a box knee to chest high and up to half its height deep, it
/// steps over in one movement (2026-12-31): hardly rising until the
/// leading foot is on the top (the other still on the ground), then up
/// onto it (its box about a fifth of its height under the top), a little
/// lower while the other leg swings over, then down beyond, quickening,
/// and walking on, its take keyed where the leading foot is.
#[test]
fn walking_at_a_box_it_steps_over_it() {
    for (height, depth) in [(1.3, 1.5), (2.4, 1.5), (2.8, 1.9), (3.7, 2.4), (2.4, 0.4)] {
        let (mut world, controller, body) = before_a_wall(height, depth);
        // The default character's walk (1.75 m/s).
        set(&mut world, controller, "WalkSpeed", 5.0);
        let mut controllers = Controllers::default();
        run(&mut world, &mut controllers, MoveInput::default(), 5);
        let (mut started, mut highest, mut frames) = (None, 0.0_f32, 0);
        let (mut phases, mut down) = (Vec::new(), Vec::new());
        let mut on_top = None;
        for _ in 0..360 {
            run(&mut world, &mut controllers, forward(), 1);
            assert!(
                controllers.hold(controller).is_none(),
                "{height} {depth}: it never mantles"
            );
            if controllers.vaulting(controller) {
                assert!(controllers.stepping_over(controller));
                frames += 1;
                let z = pos(&world, body).z;
                started.get_or_insert(z);
                let feet = feet(&world, body);
                highest = highest.max(feet);
                let frame = controllers.movement(controller).unwrap();
                assert_eq!(frame.kind, MoveKind::Vault);
                let phase = frame.phase.unwrap();
                if on_top.is_none() && phase >= crate::vault::STEP_ON_PHASE {
                    on_top = Some((z, feet));
                }
                if (crate::vault::STEP_OFF_PHASE..crate::vault::STEP_DOWN_PHASE).contains(&phase) {
                    down.push(feet);
                }
                phases.push(phase);
            }
        }
        let started = started.unwrap_or_else(|| panic!("{height} {depth}: it stepped over"));
        // It starts about half its height out from the face, and is highest
        // a quarter of its height under the top (or just off the ground over
        // a low one), as the leading foot is on the top.
        assert!(
            (started - FACE - crate::vault::STEP_REACH * 5.0).abs() < 0.3,
            "{height} {depth}: from {started}"
        );
        let crest = (height - crate::vault::STEP_UNDER * 5.0).max(0.1);
        assert!(
            (highest - crest).abs() < 0.05,
            "{height} {depth}: {highest} vs {crest}"
        );
        // As the leading foot goes on, the hips no more than 0.45 of its
        // height under the top: up only a little from the ground for a box up to
        // about hip high.
        let early = (height - 0.45 * 5.0).clamp(0.1, crest);
        let (z, feet_on) = on_top.unwrap();
        assert!(
            (feet_on - early).abs() < 0.12,
            "{height} {depth}: {feet_on} vs {early}"
        );
        // Coming down beyond, quicker in its second half.
        let half = down.len() / 2;
        assert!(
            down[half] - down[down.len() - 1] > (down[0] - down[half]) * 1.3,
            "{height} {depth}: {down:?}"
        );
        // The leading foot (a quarter of its height ahead) on the top.
        let foot = z - 0.27 * 5.0;
        assert!(
            foot < FACE && foot > FACE - depth,
            "{height} {depth}: foot at {foot}"
        );
        assert!(
            phases.windows(2).all(|pair| pair[1] >= pair[0]),
            "{phases:?}"
        );
        assert!(
            phases[0] < 0.05 && *phases.last().unwrap() > 0.95,
            "{phases:?}"
        );
        // Over at the pace it walks (about a second), down beyond, walking
        // on.
        let seconds = frames as f32 * FRAME;
        assert!(
            seconds > 0.8 && seconds < 1.7,
            "{height} {depth}: {seconds} s"
        );
        assert!(feet(&world, body).abs() < 1e-3, "{height} {depth}");
        assert!(pos(&world, body).z < FACE - depth - 1.0);
        assert!(controllers.take_landings().is_empty());
    }
}

/// Deeper than half its height, it climbs onto the top as before.
#[test]
fn a_box_too_deep_to_step_over_is_climbed_onto() {
    assert_eq!(
        vaults(|world, _| wall(world, TOP, 2.8), forward()),
        (false, true)
    );
}
