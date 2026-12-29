//! Advanced physics AP2b: a player with every movement feel setting on
//! (momentum, little air control, coyote time, a jump buffer, a double
//! jump, a cut jump and a top falling speed) runs, jumps, double jumps and
//! slides to stops under 150 ms round trips with jitter and 2% loss
//! (`--emulate 75,10,2`), with the device moving its character
//! (`CharacterAuthority` Client, checked by the server) and with the server
//! moving it (Server, predicted).

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{Value, World};

use super::*;
use crate::character_tests::{Device, forward, frames, game_with, spawn_arena};
use crate::ownership::controller_of;

fn server_arena() -> World {
    let mut world = spawn_arena();
    let players = world.players();
    world
        .set_property(
            players,
            "CharacterAuthority",
            Value::String("Server".to_owned()),
        )
        .unwrap();
    world
}

fn conditions() -> Conditions {
    Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    }
}

/// Every feel setting on the player's character, on the server (and so on
/// the device).
fn feel(server: &mut Device, player: axcenity_core::InstanceId) {
    let character = server.character(player).unwrap();
    let controller = controller_of(&server.world, character).unwrap();
    for (name, value) in [
        ("Acceleration", 64.0),
        ("Deceleration", 32.0),
        ("AirControl", 0.3),
        ("CoyoteTime", 0.1),
        ("JumpBuffer", 0.15),
        ("MaxJumps", 2.0),
        ("JumpCutoff", 0.5),
        ("TerminalVelocity", 80.0),
    ] {
        server
            .world
            .set_property(controller, name, Value::Number(value))
            .unwrap();
    }
}

#[test]
fn a_player_with_every_feel_setting_on_moves_without_corrections_with_either_authority() {
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions());
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        feel(&mut server, me);
        frames(&mut server, &mut players, 30, &[]);
        let jump = MoveInput {
            jump: true,
            ..forward()
        };
        let back = MoveInput {
            back: true,
            ..MoveInput::default()
        };
        let right = MoveInput {
            right: true,
            ..MoveInput::default()
        };
        // Run up, a whole jump, a whole second jump in the air from its
        // top (twice JumpHeight: more than one jump's rise), steer a
        // little in the air, land and slide, back, a tapped (cut) jump, a
        // held one, a stop.
        let start = server.character_at(me).unwrap().y;
        let mut highest = start;
        for (input, count) in [
            (forward(), 45),
            (jump, 16),
            (forward(), 1),
            (jump, 16),
            (right, 30),
            (MoveInput::default(), 60),
            (back, 45),
            (jump, 3),
            (back, 40),
            (jump, 30),
            (MoveInput::default(), 90),
        ] {
            for _ in 0..count {
                frames(&mut server, &mut players, 1, &[input]);
                highest = highest.max(server.character_at(me).unwrap().y);
            }
        }
        assert!(
            highest - start > 12.0,
            "{authority}: double jumped {}",
            highest - start
        );
        // A little longer for late answers under loss.
        frames(&mut server, &mut players, 60, &[]);
        let device = players[0].character_at(me).unwrap();
        let held = server.character_at(me).unwrap();
        let gap = ((device.x - held.x).powi(2)
            + (device.y - held.y).powi(2)
            + (device.z - held.z).powi(2))
        .sqrt();
        assert!(
            gap < 0.05,
            "{authority}: device {device:?}, server {held:?}"
        );
        assert_eq!(
            server.network.flag_count(),
            0,
            "{authority}: a double jump isn't flying: {:?}",
            server.log
        );
        assert_eq!(
            players[0].network.corrections(),
            0,
            "{authority}: {:?}",
            players[0].log
        );
        let stats = players[0].network.prediction();
        assert_eq!(stats.snaps, 0, "{authority}: {stats:?}");
        assert!(stats.largest < 0.5, "{authority}: {stats:?}");
    }
}

/// The Natural preset (2026-12-25): a sprint that builds over a second
/// (`SprintSpeed` past `RunSpeed`) and a low jump under a quarter of the
/// pull (`GravityScale`), so a longer arc than the server's full-gravity
/// envelope would allow.
#[test]
fn a_natural_player_sprints_and_jumps_without_corrections_with_either_authority() {
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions());
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let character = server.character(me).unwrap();
        let controller = controller_of(&server.world, character).unwrap();
        server
            .world
            .set_property(
                controller,
                "MovementPreset",
                Value::String("Natural".to_owned()),
            )
            .unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let sprint = MoveInput {
            run: true,
            ..forward()
        };
        let leap = MoveInput {
            jump: true,
            ..sprint
        };
        let start = server.character_at(me).unwrap();
        for (input, count) in [
            (sprint, 120),
            (leap, 2),
            (sprint, 40),
            (MoveInput::default(), 30),
            (
                MoveInput {
                    jump: true,
                    ..MoveInput::default()
                },
                2,
            ),
            (MoveInput::default(), 60),
        ] {
            frames(&mut server, &mut players, count, &[input]);
        }
        let end = server.character_at(me).unwrap();
        // Two seconds at the run, most of them sprinting at 17.
        assert!(
            start.z - end.z > 25.0,
            "{authority}: went {}",
            start.z - end.z
        );
        frames(&mut server, &mut players, 60, &[]);
        assert_eq!(
            server.network.flag_count(),
            0,
            "{authority}: {:?}",
            server.log
        );
        assert_eq!(
            players[0].network.corrections(),
            0,
            "{authority}: {:?}",
            players[0].log
        );
        let stats = players[0].network.prediction();
        assert_eq!(stats.snaps, 0, "{authority}: {stats:?}");
        assert!(stats.largest < 0.5, "{authority}: {stats:?}");
    }
}
