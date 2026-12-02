//! `CollisionMode` (advanced physics AP2c): "Rays", the default, and
//! "Sweep", which also sweeps the body's shape. Corners, slanted walls,
//! high speed, steps and slopes act the same both ways; thin rails and
//! pillars between the rays stop only a sweeping character.

use super::*;

const MODES: [&str; 2] = ["Rays", "Sweep"];

/// [`standing`] (a 2×2×2 body, feet at y = 0, rays at y = 1.1 and 1.95
/// above the 1-unit step limit) walking at `speed` with `mode`.
fn standing_with(mode: &str, speed: f64) -> (World, InstanceId, InstanceId, Controllers) {
    let (mut world, controller, body) = standing();
    world
        .set_property(controller, "CollisionMode", Value::String(mode.to_owned()))
        .unwrap();
    set(&mut world, controller, "WalkSpeed", speed);
    (world, controller, body, Controllers::default())
}

fn walk() -> MoveInput {
    forward()
}

/// A wall turned `degrees` about the vertical.
fn turned(world: &mut World, size: Vector3, position: Vector3, degrees: f32) -> InstanceId {
    let wall = solid(world, PartType::Block, size, position);
    world
        .set_property(
            wall,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, degrees, 0.0)),
        )
        .unwrap();
    wall
}

/// The least distance across the ground between the body's middle and
/// `point` over `frames` frames of `input`.
fn closest(
    world: &mut World,
    controllers: &mut Controllers,
    body: InstanceId,
    input: MoveInput,
    frames: usize,
    point: (f32, f32),
) -> f32 {
    let mut least = f32::MAX;
    for _ in 0..frames {
        run(world, controllers, input, 1);
        let at = pos(world, body);
        least = least.min((at.x - point.0).hypot(at.z - point.1));
    }
    least
}

#[test]
fn rays_are_the_default() {
    let (world, controller, _) = standing();
    assert_eq!(
        world
            .get(controller)
            .unwrap()
            .property("CollisionMode")
            .and_then(Value::as_str),
        Some("Rays")
    );
}

#[test]
fn a_thin_rail_between_the_rays_stops_only_a_sweeping_character() {
    for mode in MODES {
        let (mut world, _, body, mut controllers) = standing_with(mode, 16.0);
        // 0.2 thick, from y = 1.4 to 1.6: between the rays, over the step.
        solid(
            &mut world,
            PartType::Block,
            Vector3::new(8.0, 0.2, 0.2),
            Vector3::new(0.0, 1.5, -4.0),
        );
        run(&mut world, &mut controllers, walk(), 60);
        let z = pos(&world, body).z;
        if mode == "Sweep" {
            // Its middle stops a radius short of the rail's near side.
            assert!(z > -3.0 && z < -2.8, "{mode}: {z}");
        } else {
            assert!(z < -10.0, "{mode}: through the rail to {z}");
        }
    }
}

#[test]
fn a_thin_pillar_beside_the_walk_line_is_walked_round_only_when_sweeping() {
    for mode in MODES {
        let (mut world, _, body, mut controllers) = standing_with(mode, 16.0);
        // 0.2 across, 0.6 to the side: the middle ray passes it.
        solid(
            &mut world,
            PartType::Block,
            Vector3::new(0.2, 6.0, 0.2),
            Vector3::new(0.6, 3.0, -4.0),
        );
        let least = closest(&mut world, &mut controllers, body, walk(), 60, (0.6, -4.0));
        let past = pos(&world, body);
        if mode == "Sweep" {
            // It never comes nearer than its radius and the pillar's half
            // width, slides round it and keeps going (never stuck).
            assert!(least > 1.0, "{mode}: {least}");
            assert!(past.z < -6.0, "{mode}: {past:?}");
        } else {
            assert!(least < 0.7, "{mode}: {least}");
        }
    }
}

/// The [`standing_with`] character after a second and a half walking
/// diagonally into the corner of walls ahead (-Z) and to the right (+X).
fn cornered(mode: &str) -> (World, InstanceId, Controllers) {
    let (mut world, _, body, mut controllers) = standing_with(mode, 16.0);
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(12.0, 6.0, 1.0),
        Vector3::new(0.0, 3.0, -5.0),
    );
    solid(
        &mut world,
        PartType::Block,
        Vector3::new(1.0, 6.0, 12.0),
        Vector3::new(5.0, 3.0, 0.0),
    );
    let into = MoveInput {
        forward: true,
        right: true,
        ..MoveInput::default()
    };
    run(&mut world, &mut controllers, into, 90);
    (world, body, controllers)
}

#[test]
fn a_ninety_degree_corner_holds_the_character_and_never_traps_it() {
    for mode in MODES {
        let (world, body, _) = cornered(mode);
        let held = pos(&world, body);
        // Faces at z = -4.5 and x = 4.5. Sweeping, the body's middle stays
        // a radius off each; the rays, cast along the move, let it into
        // the corner a little further (as they always have).
        let off = if mode == "Sweep" { 0.9 } else { 0.6 };
        for (face, middle) in [(4.5, held.x), (4.5, -held.z)] {
            assert!(
                face - middle > off && face - middle < 1.2,
                "{mode}: {held:?}"
            );
        }
        // Along either wall, or straight back out, it moves freely.
        for input in [back(), left()] {
            let (mut world, body, mut controllers) = cornered(mode);
            run(&mut world, &mut controllers, input, 15);
            let moved = pos(&world, body);
            let gone = (moved.x - held.x).hypot(moved.z - held.z);
            assert!(gone > 3.5, "{mode}: {moved:?} from {held:?}");
        }
    }
}

fn left() -> MoveInput {
    MoveInput {
        left: true,
        ..MoveInput::default()
    }
}

#[test]
fn a_wall_at_forty_five_degrees_is_slid_along() {
    for mode in MODES {
        let (mut world, _, body, mut controllers) = standing_with(mode, 16.0);
        turned(
            &mut world,
            Vector3::new(20.0, 6.0, 1.0),
            Vector3::new(0.0, 3.0, -4.0),
            45.0,
        );
        let start = pos(&world, body);
        run(&mut world, &mut controllers, walk(), 60);
        let end = pos(&world, body);
        // Walking straight at it, it slides off sideways along the wall at
        // about 16 × cos 45° ≈ 11 units a second, never into it.
        let across = (end.x - start.x).abs();
        assert!(across > 6.0, "{mode}: {end:?}");
        let into = end.z - (-4.0 - end.x);
        // The wall's middle line is z = -4 - x (turned 45°); the body stays
        // on the near side, about a radius and a half thickness off.
        assert!(into.abs() > 1.2, "{mode}: {end:?}");
    }
}

#[test]
fn a_fast_character_never_passes_through_a_thin_wall() {
    for mode in MODES {
        // 600 units a second is 10 units a frame, fifty times the wall.
        let (mut world, _, body, mut controllers) = standing_with(mode, 600.0);
        solid(
            &mut world,
            PartType::Block,
            Vector3::new(8.0, 6.0, 0.2),
            Vector3::new(0.0, 3.0, -20.0),
        );
        run(&mut world, &mut controllers, walk(), 30);
        let z = pos(&world, body).z;
        assert!(z > -19.0, "{mode}: {z}");
        // One long step (a hitch of a second) doesn't either.
        let (mut world, _, body, mut controllers) = standing_with(mode, 600.0);
        solid(
            &mut world,
            PartType::Block,
            Vector3::new(8.0, 6.0, 0.2),
            Vector3::new(0.0, 3.0, -20.0),
        );
        controllers.step(&mut world, &Assets::default(), walk(), 1.0);
        let z = pos(&world, body).z;
        assert!(z > -19.0, "{mode}: {z}");
    }
}

#[test]
fn steps_and_slopes_are_climbed_the_same_both_ways() {
    for mode in MODES {
        let (mut world, _, body, mut controllers) = standing_with(mode, 16.0);
        ledge(&mut world, 0.8);
        run(&mut world, &mut controllers, back(), 30);
        let climbed = pos(&world, body);
        assert!(climbed.z > 4.0, "{mode}: {climbed:?}");
        assert!((climbed.y - 1.8).abs() < 1e-3, "{mode}: {climbed:?}");

        let (mut world, _, body, mut controllers) = standing_with(mode, 16.0);
        ramp(&mut world, 30.0);
        run(&mut world, &mut controllers, back(), 30);
        let climbed = pos(&world, body);
        assert!(climbed.z > 7.0, "{mode}: {climbed:?}");
        assert!(climbed.y > 3.5, "{mode}: {climbed:?}");

        let (mut world, _, body, mut controllers) = standing_with(mode, 16.0);
        ledge(&mut world, 1.5);
        run(&mut world, &mut controllers, back(), 30);
        let stopped = pos(&world, body);
        assert!(stopped.z < 1.0 && stopped.z > 0.8, "{mode}: {stopped:?}");
    }
}
