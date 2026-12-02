//! How movement feels (advanced physics AP2b): each setting's default is
//! the movement every other test checks, so these set them.

use axcenity_core::Material;

use super::*;

const RATES: [f32; 3] = [30.0, 60.0, 144.0];

fn jump() -> MoveInput {
    MoveInput {
        jump: true,
        ..MoveInput::default()
    }
}

fn step(world: &mut World, controllers: &mut Controllers, input: MoveInput, dt: f32) {
    controllers.step(world, &Assets::default(), input, dt);
}

fn rising(world: &World, controllers: &Controllers, controller: InstanceId) -> f32 {
    controllers.state(world, controller).unwrap().rising
}

/// [`standing`] at `rate` frames a second, settled, with `settings` on
/// its controller.
fn settled(rate: f32, settings: &[(&str, f64)]) -> (World, InstanceId, InstanceId, Controllers) {
    let (mut world, controller, body) = standing();
    for &(name, value) in settings {
        set(&mut world, controller, name, value);
    }
    let mut controllers = Controllers::default();
    for _ in 0..5 {
        step(
            &mut world,
            &mut controllers,
            MoveInput::default(),
            1.0 / rate,
        );
    }
    (world, controller, body, controllers)
}

/// [`standing`]'s floor: the Workspace's Part.
fn floor(world: &World) -> InstanceId {
    world
        .get(world.workspace())
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).is_some_and(|i| i.class() == ClassName::Part))
        .unwrap()
}

/// The floor goes (it stops colliding), as if the character walked off
/// an edge: grounded, then falling without a jump.
fn drop_the_floor(world: &mut World) {
    let floor = floor(world);
    world
        .set_property(floor, "CanCollide", Value::Bool(false))
        .unwrap();
}

/// Whether a Jump pressed `after` frames after the character starts
/// falling off an edge launches it, at `rate` with `CoyoteTime` 0.1.
fn coyote_jump(rate: f32, after: usize) -> bool {
    let dt = 1.0 / rate;
    let (mut world, controller, _, mut controllers) = settled(rate, &[("CoyoteTime", 0.1)]);
    drop_the_floor(&mut world);
    // This step finds no ground: it starts to fall.
    step(&mut world, &mut controllers, MoveInput::default(), dt);
    assert!(!controllers.state(&world, controller).unwrap().grounded);
    for _ in 0..after {
        step(&mut world, &mut controllers, MoveInput::default(), dt);
    }
    step(&mut world, &mut controllers, jump(), dt);
    rising(&world, &controllers, controller) > 0.0
}

#[test]
fn coyote_time_jumps_off_an_edge_for_its_seconds_within_a_frame_at_any_rate() {
    for rate in RATES {
        let frames = (0.1 * rate) as usize;
        // Pressed a frame inside 0.1 s it jumps; a frame past, it doesn't.
        assert!(
            coyote_jump(rate, frames - 2),
            "{rate} fps, frame {}",
            frames - 2
        );
        assert!(!coyote_jump(rate, frames), "{rate} fps, frame {}", frames);
    }
    // Without coyote time (the default) a jump off an edge never works.
    let (mut world, controller, _, mut controllers) = settled(60.0, &[]);
    drop_the_floor(&mut world);
    step(
        &mut world,
        &mut controllers,
        MoveInput::default(),
        1.0 / 60.0,
    );
    step(&mut world, &mut controllers, jump(), 1.0 / 60.0);
    assert!(rising(&world, &controllers, controller) < 0.0);
}

/// The character dropped from 6 units up at `rate` with `settings`:
/// Jump pressed (one frame) `early` frames before the frame it lands on.
/// Whether it jumped again on landing.
fn buffered_jump(rate: f32, settings: &[(&str, f64)], early: Option<usize>) -> bool {
    let dt = 1.0 / rate;
    let (mut world, controller, _, mut controllers) = settled(rate, settings);
    controllers.teleport(&mut world, Vector3::new(0.0, 6.0, 0.0));
    // When it lands without a press, the same every time.
    let landing = {
        let (mut world, controller, _, mut controllers) = settled(rate, settings);
        controllers.teleport(&mut world, Vector3::new(0.0, 6.0, 0.0));
        (0..)
            .find(|_| {
                step(&mut world, &mut controllers, MoveInput::default(), dt);
                controllers.state(&world, controller).unwrap().grounded
            })
            .unwrap()
    };
    for frame in 0..landing + (0.3 * rate) as usize {
        let pressed = early.is_some_and(|early| frame + early == landing);
        let input = if pressed {
            jump()
        } else {
            MoveInput::default()
        };
        step(&mut world, &mut controllers, input, dt);
        if frame > landing && rising(&world, &controllers, controller) > 0.0 {
            return true;
        }
    }
    false
}

#[test]
fn a_jump_buffer_keeps_a_press_for_its_seconds_within_a_frame_at_any_rate() {
    let buffer = [("JumpBuffer", 0.15)];
    for rate in RATES {
        let frames = (0.15 * rate) as usize;
        // The press is kept until the step after landing: pressed a frame
        // inside 0.15 s it jumps, a frame past it doesn't.
        assert!(
            buffered_jump(rate, &buffer, Some(frames - 2)),
            "{rate} fps, {} frames early",
            frames - 2
        );
        assert!(
            !buffered_jump(rate, &buffer, Some(frames + 1)),
            "{rate} fps, {} frames early",
            frames + 1
        );
    }
    // Without a buffer (the default) a press in the air is lost.
    assert!(!buffered_jump(60.0, &[], Some(3)));
}

#[test]
fn max_jumps_two_jumps_again_in_the_air_on_a_new_press_and_not_a_third_time() {
    let dt = 1.0 / 60.0;
    let (mut world, controller, body, mut controllers) = settled(60.0, &[("MaxJumps", 2.0)]);
    step(&mut world, &mut controllers, jump(), dt);
    for _ in 0..20 {
        step(&mut world, &mut controllers, MoveInput::default(), dt);
    }
    let first = pos(&world, body).y;
    // Holding Jump from the first jump wouldn't do: a new press does.
    step(&mut world, &mut controllers, jump(), dt);
    assert!(rising(&world, &controllers, controller) > 45.0);
    for _ in 0..20 {
        step(&mut world, &mut controllers, MoveInput::default(), dt);
    }
    assert!(pos(&world, body).y > first + 2.0, "it rose again");
    let before = rising(&world, &controllers, controller);
    step(&mut world, &mut controllers, jump(), dt);
    assert!(
        rising(&world, &controllers, controller) < before,
        "no third jump"
    );
}

/// The highest the feet get from a jump with Jump held for `held` frames.
fn peak(settings: &[(&str, f64)], held: usize) -> f32 {
    let dt = 1.0 / 60.0;
    let (mut world, _, body, mut controllers) = settled(60.0, settings);
    let mut top = 0.0_f32;
    for frame in 0..90 {
        let input = if frame < held {
            jump()
        } else {
            MoveInput::default()
        };
        step(&mut world, &mut controllers, input, dt);
        top = top.max(pos(&world, body).y - 1.0);
    }
    top
}

#[test]
fn jump_cutoff_makes_a_tap_hop_lower_than_a_hold() {
    let cut = [("JumpCutoff", 0.8)];
    let hold = peak(&cut, 25);
    let tap = peak(&cut, 3);
    assert!((hold - 7.2).abs() < 0.3, "held to the top: {hold}");
    assert!(tap < hold * 0.5, "a tap: {tap}, a hold: {hold}");
    // Without it (the default) a tap jumps the whole JumpHeight.
    assert!((peak(&[], 3) - hold).abs() < 0.05);
}

#[test]
fn terminal_velocity_caps_how_fast_it_falls() {
    let dt = 1.0 / 60.0;
    let (mut world, controller, _, mut controllers) = settled(60.0, &[("TerminalVelocity", 20.0)]);
    controllers.teleport(&mut world, Vector3::new(0.0, 60.0, 0.0));
    let mut fastest = 0.0_f32;
    for _ in 0..60 {
        step(&mut world, &mut controllers, MoveInput::default(), dt);
        fastest = fastest.min(rising(&world, &controllers, controller));
    }
    assert!((fastest + 20.0).abs() < 1e-3, "{fastest}");
}

/// How far the character goes toward -Z in `frames` frames of `input`
/// after `before` frames of walking forward.
fn walked(settings: &[(&str, f64)], before: usize, input: MoveInput, frames: usize) -> f32 {
    let dt = 1.0 / 60.0;
    let (mut world, controller, body, mut controllers) = settled(60.0, settings);
    set(&mut world, controller, "WalkSpeed", 16.0);
    for _ in 0..before {
        step(&mut world, &mut controllers, forward(), dt);
    }
    let start = pos(&world, body).z;
    for _ in 0..frames {
        step(&mut world, &mut controllers, input, dt);
    }
    start - pos(&world, body).z
}

#[test]
fn acceleration_and_deceleration_take_time_to_reach_speed_and_to_stop() {
    let feel = [("Acceleration", 64.0), ("Deceleration", 32.0)];
    // 16 units a second at 64 a second² takes a quarter of a second: half
    // its distance in that time.
    let first = walked(&feel, 0, forward(), 15);
    assert!((first - 2.0).abs() < 0.2, "{first}");
    // Then it walks at speed.
    let on = walked(&feel, 30, forward(), 60);
    assert!((on - 16.0).abs() < 0.1, "{on}");
    // Let go at full speed, it slides 16² / (2 × 32) = 4 units.
    let slid = walked(&feel, 60, MoveInput::default(), 60);
    assert!((slid - 4.0).abs() < 0.2, "{slid}");
    // By default it's at speed at once and stops at once.
    assert!((walked(&[], 0, forward(), 15) - 4.0).abs() < 1e-3);
    assert!(walked(&[], 60, MoveInput::default(), 60).abs() < 1e-3);
}

#[test]
fn without_air_control_a_jump_keeps_the_speed_it_left_the_ground_with() {
    let dt = 1.0 / 60.0;
    let leap = |settings: &[(&str, f64)]| {
        let (mut world, controller, body, mut controllers) = settled(60.0, settings);
        set(&mut world, controller, "WalkSpeed", 16.0);
        for _ in 0..30 {
            step(&mut world, &mut controllers, forward(), dt);
        }
        let start = pos(&world, body).z;
        step(
            &mut world,
            &mut controllers,
            MoveInput {
                jump: true,
                forward: true,
                ..MoveInput::default()
            },
            dt,
        );
        // Keys let go in the air.
        for _ in 0..30 {
            step(&mut world, &mut controllers, MoveInput::default(), dt);
        }
        start - pos(&world, body).z
    };
    let coasting = leap(&[("AirControl", 0.0)]);
    assert!((coasting - 16.0 * 31.0 / 60.0).abs() < 0.2, "{coasting}");
    // By default letting go stops it in the air too.
    let stopped = leap(&[]);
    assert!(stopped < 0.3, "{stopped}");
}

#[test]
fn ground_friction_lets_a_character_slide_further_on_ice() {
    let slide = |material: Material| {
        let feel = [("Deceleration", 32.0), ("GroundFriction", 1.0)];
        let dt = 1.0 / 60.0;
        let (mut world, controller, body, mut controllers) = settled(60.0, &feel);
        let floor = floor(&world);
        world
            .set_property(floor, "Material", Value::Material(material))
            .unwrap();
        set(&mut world, controller, "WalkSpeed", 16.0);
        for _ in 0..30 {
            step(&mut world, &mut controllers, forward(), dt);
        }
        let start = pos(&world, body).z;
        // Two seconds: it slows on Ice, but stays on the floor.
        for _ in 0..120 {
            step(&mut world, &mut controllers, MoveInput::default(), dt);
        }
        start - pos(&world, body).z
    };
    let plastic = slide(Material::Plastic);
    let ice = slide(Material::Ice);
    assert!((plastic - 4.0).abs() < 0.2, "on Plastic: {plastic}");
    assert!(ice > plastic * 3.0, "on Ice: {ice}, on Plastic: {plastic}");
}
