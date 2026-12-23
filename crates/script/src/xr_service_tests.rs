//! Tests for `XRService`: what LocalScripts read of a game played in a VR
//! headset, and what the host takes from them.

use axcenity_core::{ClassName, Vector3, World};
use glam::{Quat, Vec3};

use super::*;

/// Starts `source` as a LocalScript (or a Script, for a `.server.lua`
/// path) and returns what it printed, errors starting with `error: `.
fn run(runtime: &mut ScriptRuntime, world: &mut World, path: &str, source: &str) -> Vec<String> {
    let (class, service) = if path.ends_with(".client.lua") {
        (ClassName::LocalScript, world.starter_player_scripts())
    } else {
        (ClassName::Script, world.server_script_service())
    };
    let script = world.create(class).unwrap();
    world.set_parent(script, Some(service)).unwrap();
    runtime.start_script(world, script, path, source);
    printed(runtime)
}

fn printed(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text,
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

#[test]
fn outside_a_headset_the_service_is_there_and_says_so() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        "Flat.client.lua",
        "local xr = game:GetService('XRService')
        print(tostring(xr), tostring(game.XRService), xr.Enabled, xr.MovementEnabled)
        print(xr:GetHeadTransform(), xr:GetHandTransform(Enum.XRHand.Left), xr:GetAimTransform(Enum.XRHand.Right))
        print(xr.MoveMode.Name, xr.TurnMode.Name, xr:GetPinch(Enum.XRHand.Left))
        xr:Vibrate(Enum.XRHand.Right, 1, 1)",
    );
    assert_eq!(
        printed,
        [
            "XRService\tXRService\tfalse\ttrue",
            "nil\tnil\tnil",
            "Teleport\tSnap\t0"
        ]
    );
    // Nobody to buzz.
    assert!(runtime.take_xr_vibrations().is_empty());
    assert!(runtime.xr_movement_enabled());
}

#[test]
fn a_script_reads_the_head_and_hands_the_host_tracked() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_xr(XrSettings::default(), true);
    runtime.set_xr_tracked(XrTracked {
        head: Some((
            Vec3::new(1.0, 5.0, -2.0),
            Quat::from_rotation_y(90f32.to_radians()),
        )),
        hands: [Some((Vec3::new(0.5, 4.0, -2.5), Quat::IDENTITY)), None],
        aims: [None, Some((Vec3::new(1.5, 4.0, -2.5), Quat::IDENTITY))],
        pinches: [0.25, f32::NAN],
    });
    let printed = run(
        &mut runtime,
        &mut world,
        "Headset.client.lua",
        "local xr = game:GetService('XRService')
        local head = xr:GetHeadTransform()
        print(xr.Enabled, head.Position, head.LookVector.X < -0.99)
        print(xr:GetHandTransform(Enum.XRHand.Left).Position, xr:GetHandTransform(Enum.XRHand.Right))
        print(xr:GetAimTransform(Enum.XRHand.Left), xr:GetAimTransform(Enum.XRHand.Right).Position)
        print(pcall(function() return xr:GetHandTransform('Left') end))
        print(pcall(function() xr.Enabled = false end))
        print(xr:GetPinch(Enum.XRHand.Left), xr:GetPinch(Enum.XRHand.Right))",
    );
    assert_eq!(printed[0], "true\t1, 5, -2\ttrue", "{printed:?}");
    assert_eq!(printed[1], "0.5, 4, -2.5\tnil");
    assert_eq!(printed[2], "nil\t1.5, 4, -2.5");
    assert!(
        printed[3].contains("needs a hand, such as XRService:GetHandTransform(Enum.XRHand.Left)"),
        "{printed:?}"
    );
    assert!(printed[4].starts_with("false\t"), "{printed:?}");
    assert_eq!(printed[5], "0.25\t0", "a pinch it can't read is open");

    // The game leaves the headset (the editor's Play Here): nothing is
    // tracked any more.
    runtime.set_xr(XrSettings::default(), false);
    let printed = run(
        &mut runtime,
        &mut world,
        "Left.client.lua",
        "local xr = game:GetService('XRService')
        print(xr.Enabled, xr:GetHeadTransform())",
    );
    assert_eq!(printed, ["false\tnil"]);
}

#[test]
fn the_move_and_turn_modes_are_the_players_own_settings() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_xr(XrSettings::default(), true);
    let printed = run(
        &mut runtime,
        &mut world,
        "Modes.client.lua",
        "local xr = game:GetService('XRService')
        local settings = game:GetService('UserGameSettings')
        xr.MoveMode = Enum.XRMoveMode.Smooth
        xr.TurnMode = Enum.XRTurnMode.Smooth
        print(xr.MoveMode.Name, settings.XRMoveMode.Name, settings.XRTurnMode.Name)
        print(pcall(function() xr.MoveMode = 'Smooth' end))
        print(pcall(function() xr.MovementEnabled = 1 end))",
    );
    assert_eq!(printed[0], "Smooth\tSmooth\tSmooth");
    assert!(printed[1].starts_with("false\t"), "{printed:?}");
    assert!(
        printed[2].contains("XRService.MovementEnabled must be true or false"),
        "{printed:?}"
    );
    // The host applies and keeps them, as it does the menu's VR page.
    assert_eq!(
        runtime.take_xr_change(),
        Some(XrSettings {
            mode: XrMoveMode::Smooth,
            turn: XrTurnMode::Smooth,
            ..XrSettings::default()
        })
    );

    // The game's own switch for the built-in movement isn't a setting of
    // the player's.
    run(
        &mut runtime,
        &mut world,
        "Own.client.lua",
        "game:GetService('XRService').MovementEnabled = false",
    );
    assert!(!runtime.xr_movement_enabled());
    assert_eq!(runtime.take_xr_change(), None);
}

#[test]
fn vibrate_is_handed_to_the_host_within_its_limits() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_xr(XrSettings::default(), true);
    let printed = run(
        &mut runtime,
        &mut world,
        "Buzz.client.lua",
        "local xr = game:GetService('XRService')
        xr:Vibrate(Enum.XRHand.Right, 0.5, 0.1)
        xr:Vibrate(Enum.XRHand.Left)
        xr:Vibrate(Enum.XRHand.Left, 7, 60)
        xr:Vibrate(Enum.XRHand.Left, 0, 1)
        print(pcall(function() xr:Vibrate(Enum.XRHand.Left, 'hard') end))
        print(pcall(function() xr:Vibrate() end))",
    );
    assert!(
        printed[0].contains("strength must be a number"),
        "{printed:?}"
    );
    assert!(printed[1].contains("needs a hand"), "{printed:?}");
    let buzz = |hand, strength, seconds| XrVibration {
        hand,
        strength,
        seconds,
    };
    assert_eq!(
        runtime.take_xr_vibrations(),
        [
            buzz(XrHand::Right, 0.5, 0.1),
            buzz(XrHand::Left, 0.5, 0.1),
            buzz(XrHand::Left, 1.0, XR_VIBRATE_SECONDS),
        ]
    );
    assert!(runtime.take_xr_vibrations().is_empty(), "taken once");
}

#[test]
fn teleported_fires_with_where_the_wearer_stands() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_xr(XrSettings::default(), true);
    run(
        &mut runtime,
        &mut world,
        "Landed.client.lua",
        "game:GetService('XRService').Teleported:Connect(function(position)
            print('landed', position)
        end)",
    );
    runtime.xr_teleported(&mut world, Vector3::new(3.0, 0.5, -8.0));
    assert_eq!(printed(&mut runtime), ["landed\t3, 0.5, -8"]);
}

#[test]
fn pinched_fires_with_the_hand_whose_pinch_closed() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_xr(XrSettings::default(), true);
    run(
        &mut runtime,
        &mut world,
        "Pinch.client.lua",
        "game:GetService('XRService').Pinched:Connect(function(hand)
            print('pinched', hand == Enum.XRHand.Left, hand.Name)
        end)",
    );
    runtime.xr_pinched(&mut world, XrHand::Left);
    runtime.xr_pinched(&mut world, XrHand::Right);
    assert_eq!(
        printed(&mut runtime),
        ["pinched\ttrue\tLeft", "pinched\tfalse\tRight"]
    );
}

#[test]
fn the_character_samples_pinch_script_leaves_a_ball_in_the_pinching_hand() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_xr(XrSettings::default(), true);
    let hand = Vec3::new(0.5, 4.0, -2.5);
    runtime.set_xr_tracked(XrTracked {
        hands: [None, Some((hand, Quat::IDENTITY))],
        pinches: [0.0, 1.0],
        ..XrTracked::default()
    });
    let printed = run(
        &mut runtime,
        &mut world,
        "pinch.client.lua",
        include_str!("../../samples/projects/character/scripts/pinch.client.lua"),
    );
    assert!(printed.is_empty(), "{printed:?}");
    runtime.xr_pinched(&mut world, XrHand::Left);
    runtime.xr_pinched(&mut world, XrHand::Right);
    let printed = run(
        &mut runtime,
        &mut world,
        "Look.client.lua",
        "local ball = world:FindFirstChild('PinchRight')
        print(world:FindFirstChild('PinchLeft'), ball.Position, ball.Shape.Name)",
    );
    // The left hand isn't tracked: no ball for it.
    assert_eq!(printed, ["nil\t0.5, 4, -2.5\tBall"]);
}

#[test]
fn a_server_script_is_told_the_headset_is_the_players() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        "Server.server.lua",
        "print(pcall(function() return game:GetService('XRService') end))",
    );
    assert!(
        printed[0].contains("XRService only works in a")
            && printed[0].contains("a VR headset is on the player's own head"),
        "{printed:?}"
    );
}
