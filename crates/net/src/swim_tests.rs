//! Advanced physics AP1d: a player swims in, dives, comes up and swims
//! out, under 150 ms round trips with jitter and 2% loss (`--emulate
//! 75,10,2`), with the device moving its character (`CharacterAuthority`
//! Client, checked by the server) and with the server moving it from
//! the device's moves (Server, predicted).

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;
use crate::character_tests::{Device, forward, frames, game_with, spawn_arena};

/// The spawn arena, with water 10 deep over the floor beyond z = -10
/// (the way characters face).
fn pool() -> World {
    let mut world = spawn_arena();
    let water = world.create(ClassName::WaterVolume).unwrap();
    world.set_name(water, "Pool").unwrap();
    world.set_parent(water, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Vector3::new(200.0, 10.0, 80.0)),
        ("Position", Vector3::new(0.0, 5.0, -50.0)),
    ] {
        world
            .set_property(water, name, Value::Vector3(value))
            .unwrap();
    }
    world
}

/// [`pool`] with `Players.CharacterAuthority` "Server".
fn server_pool() -> World {
    let mut world = pool();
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

fn controller_of(device: &Device, player: InstanceId) -> InstanceId {
    let character = device.character(player).unwrap();
    device
        .world
        .get(character)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| {
            device
                .world
                .get(id)
                .unwrap()
                .class()
                .is_character_controller()
        })
        .unwrap()
}

/// Walks in and swims out, dives, swims up (and leaps at the surface,
/// held), floats, and swims back out of the water; for each phase but
/// the swim up, whether it was swimming at its end on the player's device.
fn swim_about(server: &mut Device, players: &mut [Device]) -> Vec<bool> {
    let me = players[0].scripts.local_player().unwrap();
    let dive = MoveInput {
        crouch: true,
        ..forward()
    };
    let up = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    let back = MoveInput {
        back: true,
        ..MoveInput::default()
    };
    let mut swimming = Vec::new();
    for (input, count) in [
        (forward(), 150),
        (dive, 60),
        (up, 90),
        (MoveInput::default(), 120),
        (back, 240),
        (MoveInput::default(), 90),
    ] {
        frames(server, players, count, &[input]);
        if input == up {
            continue;
        }
        let controller = controller_of(&players[0], me);
        swimming.push(players[0].characters.swimming(controller));
    }
    swimming
}

#[test]
fn a_player_swims_in_dives_surfaces_and_swims_out_with_either_authority() {
    for (make, authority) in [
        (pool as fn() -> World, "Client"),
        (server_pool as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions());
        let me = players[0].scripts.local_player().unwrap();
        let swimming = swim_about(&mut server, &mut players);
        // In after walking in, diving and floating; out on the floor at
        // the end.
        assert_eq!(swimming, [true, true, true, false, false], "{authority}");
        // A little longer for late answers under loss.
        frames(&mut server, &mut players, 60, &[]);
        let device = players[0].character_at(me).unwrap();
        let authority_at = server.character_at(me).unwrap();
        let gap = ((device.x - authority_at.x).powi(2)
            + (device.y - authority_at.y).powi(2)
            + (device.z - authority_at.z).powi(2))
        .sqrt();
        assert!(
            gap < 0.05,
            "{authority}: device {device:?}, server {authority_at:?}"
        );
        assert_eq!(
            server.network.flag_count(),
            0,
            "{authority}: swimming is never flying: {:?}",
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
