//! Advanced physics AP2d: a character climbs a ladder taller than a jump
//! onto a loft and drops back off under 150 ms round trips with jitter
//! and 2% loss (`--emulate 75,10,2`), with the device moving it
//! (`CharacterAuthority` Client: the server lets a character beside a
//! ladder be held up) and with the server moving it (Server, predicted).

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;
use crate::character_tests::{forward, frames, game_with, spawn_arena};

/// An anchored block in the Workspace.
fn block(world: &mut World, size: Vector3, position: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        ("Size", Value::Vector3(size)),
        ("Position", Value::Vector3(position)),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    id
}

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

#[test]
fn a_ladder_is_climbed_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        // A loft 12 high (far over a jump) ahead, and a ladder up its face.
        let start = server.character_at(me).unwrap();
        let face = start.z - 9.0;
        block(
            &mut server.world,
            Vector3::new(40.0, 12.0, 40.0),
            Vector3::new(start.x, 6.0, face - 20.0),
        );
        let ladder = block(
            &mut server.world,
            Vector3::new(3.0, 12.0, 0.2),
            Vector3::new(start.x, 6.0, face + 0.1),
        );
        server
            .world
            .add_tag(ladder, axcenity_character::climb::LADDER)
            .unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let back = MoveInput {
            back: true,
            ..MoveInput::default()
        };
        // Up the ladder and onto the loft.
        frames(&mut server, &mut players, 180, &[forward()]);
        let up = server.character_at(me).unwrap();
        assert!(up.y > 12.0 && up.z < face, "{authority}: {up:?}");
        frames(&mut server, &mut players, 30, &[]);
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
        // Back off the edge, down to the floor beside the ladder.
        frames(&mut server, &mut players, 90, &[back]);
        frames(&mut server, &mut players, 60, &[]);
        let down = server.character_at(me).unwrap();
        assert!(down.y < 6.0 && down.z > face, "{authority}: {down:?}");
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

/// A modified client that holds its character 20 units up beside a wall
/// is held to a jump's height and flagged, with `LedgeGrab` on too (the
/// wall's top is 10 over it); beside a ladder, it climbs.
#[test]
fn only_a_ladder_holds_a_character_up_on_the_server() {
    use crate::character_tests::game_in;
    use crate::movement_tests::{cheat, flagged};
    use crate::replication_tests::SECONDS;
    for (ladder, ledges) in [(false, false), (false, true), (true, false)] {
        let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let start = server.character_at(me).unwrap();
        let wall = block(
            &mut server.world,
            Vector3::new(6.0, 30.0, 1.0),
            Vector3::new(start.x, 15.0, start.z - 2.0),
        );
        if ladder {
            server
                .world
                .add_tag(wall, axcenity_character::climb::LADDER)
                .unwrap();
        }
        if ledges {
            let character = server.character(me).unwrap();
            let controller = crate::ownership::controller_of(&server.world, character).unwrap();
            server
                .world
                .set_property(controller, "LedgeGrab", Value::Bool(true))
                .unwrap();
        }
        frames(&mut server, &mut players, 30, &[]);
        // Up the wall at ClimbSpeed to 20 units over the ground, and held.
        let top = start.y + 20.0;
        let step = (8.0 * SECONDS) as f32;
        let mut highest = start.y;
        for _ in 0..240 {
            cheat(&mut server, &mut players, 1, |at| {
                Vector3::new(at.x, (at.y + step).min(top), at.z)
            });
            highest = highest.max(server.character_at(me).unwrap().y);
        }
        if ladder {
            assert!(highest > top - 0.5, "{highest}");
            assert_eq!(players[0].network.corrections(), 0, "{:?}", server.log);
            assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
        } else {
            assert!(highest < start.y + 1.5 + 7.2 * 1.15 + 2.5, "{highest}");
            assert!(players[0].network.corrections() > 0);
            assert!(
                flagged(&server, crate::movement::IN_THE_AIR),
                "{:?}",
                server.log
            );
        }
    }
}

/// Part 2: with `MantleHeight` 4 a character climbs onto a box 3.5 high,
/// and with `LedgeGrab` it jumps at a wall 12 high (far over a jump),
/// hangs from its top and pulls up onto it, under `--emulate 75,10,2`
/// with either authority.
#[test]
fn a_ledge_is_mantled_and_hung_from_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        for (height, setting) in [(3.5, "MantleHeight"), (12.0, "LedgeGrab")] {
            let (mut server, mut players) = game_with(make, 1, conditions);
            let me = players[0].scripts.local_player().unwrap();
            frames(&mut server, &mut players, 30, &[]);
            let character = server.character(me).unwrap();
            let controller = crate::ownership::controller_of(&server.world, character).unwrap();
            let value = if setting == "LedgeGrab" {
                Value::Bool(true)
            } else {
                Value::Number(4.0)
            };
            server
                .world
                .set_property(controller, setting, value)
                .unwrap();
            let start = server.character_at(me).unwrap();
            let face = start.z - 9.0;
            block(
                &mut server.world,
                Vector3::new(40.0, height, 40.0),
                Vector3::new(start.x, height * 0.5, face - 20.0),
            );
            frames(&mut server, &mut players, 30, &[]);
            let input = MoveInput {
                forward: true,
                jump: setting == "LedgeGrab",
                ..MoveInput::default()
            };
            frames(&mut server, &mut players, 150, &[input]);
            frames(&mut server, &mut players, 60, &[]);
            let up = server.character_at(me).unwrap();
            assert!(
                up.y > height + 1.0 && up.z < face,
                "{authority} {setting}: {up:?}"
            );
            let device = players[0].character_at(me).unwrap();
            let gap =
                ((device.x - up.x).powi(2) + (device.y - up.y).powi(2) + (device.z - up.z).powi(2))
                    .sqrt();
            assert!(
                gap < 0.05,
                "{authority} {setting}: device {device:?}, server {up:?}"
            );
            assert_eq!(
                server.network.flag_count(),
                0,
                "{authority} {setting}: {:?}",
                server.log
            );
            assert_eq!(
                players[0].network.corrections(),
                0,
                "{authority} {setting}: {:?}",
                players[0].log
            );
            let stats = players[0].network.prediction();
            assert_eq!(stats.snaps, 0, "{authority} {setting}: {stats:?}");
            assert!(stats.largest < 0.5, "{authority} {setting}: {stats:?}");
        }
    }
}
