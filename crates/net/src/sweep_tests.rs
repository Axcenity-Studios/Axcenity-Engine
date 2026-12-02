//! Advanced physics AP2c: a character with `CollisionMode` "Sweep" walks
//! round a thin pillar the rays miss and into a wall under 150 ms round
//! trips with jitter and 2% loss (`--emulate 75,10,2`), with the device
//! moving it (`CharacterAuthority` Client, checked by the server) and with
//! the server moving it (Server, predicted).

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, Value, Vector3, World};

use super::*;
use crate::character_tests::{forward, frames, game_with, spawn_arena};
use crate::ownership::controller_of;

/// An anchored block in the Workspace.
fn block(world: &mut World, size: Vector3, position: Vector3) {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        ("Size", Value::Vector3(size)),
        ("Position", Value::Vector3(position)),
    ] {
        world.set_property(id, name, value).unwrap();
    }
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
fn a_sweeping_character_moves_without_corrections_with_either_authority() {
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
        let character = server.character(me).unwrap();
        let controller = controller_of(&server.world, character).unwrap();
        server
            .world
            .set_property(
                controller,
                "CollisionMode",
                Value::String("Sweep".to_owned()),
            )
            .unwrap();
        // A thin pillar just off its walk line ahead (the rays pass it)
        // and a wall behind that, sent to the device.
        let start = server.character_at(me).unwrap();
        let pillar = (start.x + 0.6, start.z - 10.0);
        let wall = start.z - 20.0;
        block(
            &mut server.world,
            Vector3::new(0.2, 8.0, 0.2),
            Vector3::new(pillar.0, 4.0, pillar.1),
        );
        block(
            &mut server.world,
            Vector3::new(30.0, 8.0, 1.0),
            Vector3::new(start.x, 4.0, wall - 0.5),
        );
        frames(&mut server, &mut players, 30, &[]);
        let right = MoveInput {
            right: true,
            ..MoveInput::default()
        };
        let back = MoveInput {
            back: true,
            ..MoveInput::default()
        };
        // Past the pillar into the wall, along it, and back.
        let mut nearest = f32::MAX;
        for (input, count) in [(forward(), 120), (right, 30), (back, 30)] {
            for _ in 0..count {
                frames(&mut server, &mut players, 1, &[input]);
                let at = server.character_at(me).unwrap();
                nearest = nearest.min((at.x - pillar.0).hypot(at.z - pillar.1));
                assert!(at.z > wall, "{authority}: through the wall: {at:?}");
            }
        }
        // Round the pillar, never through it (the rays alone pass it at
        // 0.61, inside the body).
        assert!(nearest > 1.5, "{authority}: {nearest}");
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
