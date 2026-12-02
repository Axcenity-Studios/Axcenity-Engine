//! Advanced physics AP2a: a player pushes a crate the server's physics
//! moves, under 150 ms round trips with jitter and 2% loss, with the device
//! moving its character (`CharacterAuthority` Client: the device sends what
//! it pushed, and the server checks it) and with the server moving it
//! (Server: the server's own controller pushes).

use std::collections::BTreeSet;
use std::time::Duration;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;
use crate::character_tests::{Device, forward, frames, game_with, spawn_arena};
use crate::motion::Motion;
use crate::ownership::{Owned, controller_of};
use crate::push::Pushes;

/// The spawn arena with a loose 2×2×2 crate on the floor ahead of the
/// spawn (the way characters face).
fn yard() -> World {
    let mut world = spawn_arena();
    let id = world.create(ClassName::Part).unwrap();
    world.set_name(id, "Crate").unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Vector3::new(0.0, 1.0, -10.0)),
        ("Size", Vector3::new(2.0, 2.0, 2.0)),
    ] {
        world.set_property(id, name, Value::Vector3(value)).unwrap();
    }
    world
}

fn server_yard() -> World {
    let mut world = yard();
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

fn find(device: &Device, name: &str) -> InstanceId {
    let world = &device.world;
    world
        .descendants_iter(world.workspace())
        .find(|&id| world.get(id).is_some_and(|i| i.name() == name))
        .unwrap()
}

fn at(device: &Device, id: InstanceId) -> Vector3 {
    device
        .world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn a_player_pushes_a_crate_the_servers_physics_moves_with_either_authority() {
    for (make, authority) in [
        (yard as fn() -> World, "Client"),
        (server_yard as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions());
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 60, &[]);
        // The game gives the player's character a push (the server's
        // world, replicated to the device).
        let character = server.character(me).unwrap();
        let controller = controller_of(&server.world, character).unwrap();
        server
            .world
            .set_property(controller, "PushForce", Value::Number(1500.0))
            .unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let crate_id = find(&server, "Crate");
        let start = at(&server, crate_id);
        // Walk into it and on for two seconds.
        frames(&mut server, &mut players, 120, &[forward()]);
        frames(&mut server, &mut players, 60, &[]);
        let pushed = start.z - at(&server, crate_id).z;
        assert!(pushed >= 2.0, "{authority}: the crate went {pushed}");
        let device = players[0].character_at(me).unwrap();
        let held = server.character_at(me).unwrap();
        // It followed the crate, and the device and the server agree.
        assert!(
            device.z < start.z + 2.0,
            "{authority}: the character is at {device:?}"
        );
        assert!(
            (device.x - held.x).abs() < 0.1 && (device.z - held.z).abs() < 0.1,
            "{authority}: device {device:?}, server {held:?}"
        );
        assert_eq!(
            server.network.flag_count(),
            0,
            "{authority}: pushing isn't cheating: {:?}",
            server.log
        );
        assert_eq!(
            players[0].network.corrections(),
            0,
            "{authority}: {:?}",
            players[0].log
        );
    }
}

/// A server world with a player whose character is a 2×5×2 root at the
/// origin with a controller, and a loose 2×2×2 crate at `crate_at`.
fn checked(push_force: f64, crate_at: Vector3) -> (World, InstanceId, InstanceId) {
    let mut world = spawn_arena();
    let player = world.create(ClassName::Player).unwrap();
    world.set_parent(player, Some(world.players())).unwrap();
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let root = world.create(ClassName::Part).unwrap();
    world.set_name(root, "HumanoidRootPart").unwrap();
    world.set_parent(root, Some(model)).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, 3.5, 0.0))),
        ("Size", Value::Vector3(Vector3::new(2.0, 5.0, 2.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(root, name, value).unwrap();
    }
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    world
        .set_property(controller, "PushForce", Value::Number(push_force))
        .unwrap();
    world
        .set_property(player, "Character", Value::Instance(Some(model)))
        .unwrap();
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", crate_at),
        ("Size", Vector3::new(2.0, 2.0, 2.0)),
    ] {
        world
            .set_property(part, name, Value::Vector3(value))
            .unwrap();
    }
    (world, player, part)
}

fn speed(world: &World, part: InstanceId) -> Vector3 {
    world
        .get(part)
        .unwrap()
        .property("AssemblyLinearVelocity")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn the_server_makes_only_the_pushes_a_character_could() {
    let assets = Assets::default();
    let owned = BTreeSet::new();
    let ask = |part: InstanceId, x: f32, z: f32| vec![(part.to_bits(), [x, z])];
    // An honest push, a frame's worth: 1500 / 8 / 60 ≈ 3.1.
    let (mut world, player, part) = checked(1500.0, Vector3::new(0.0, 1.0, -3.0));
    let mut pushes = Pushes::default();
    let done = pushes.receive(
        &mut world,
        &assets,
        1,
        player,
        &ask(part, 0.0, -3.0),
        &owned,
        0.0,
    );
    assert_eq!(done, 1);
    assert!((speed(&world, part).z + 3.0).abs() < 1e-4);
    // Asking for far more in the next frame gets what PushForce gives its
    // mass in that time (with 15% for timing), not more.
    pushes.receive(
        &mut world,
        &assets,
        1,
        player,
        &ask(part, 0.0, -50.0),
        &owned,
        1.0 / 60.0,
    );
    let most = 3.0 + 1500.0 / 8.0 / 60.0 * 1.15;
    assert!(
        (speed(&world, part).z + most).abs() < 1e-3,
        "{:?}",
        speed(&world, part)
    );
    // And never past the character's speed (RunSpeed 32, with 15%).
    for n in 2..200 {
        pushes.receive(
            &mut world,
            &assets,
            1,
            player,
            &ask(part, 0.0, -50.0),
            &owned,
            f64::from(n) / 60.0,
        );
    }
    assert!(
        speed(&world, part).z >= -32.0 * 1.15 - 1e-3,
        "{:?}",
        speed(&world, part)
    );

    // A crate out of reach isn't pushed.
    let (mut world, player, part) = checked(1500.0, Vector3::new(0.0, 1.0, -20.0));
    let done = Pushes::default().receive(
        &mut world,
        &assets,
        1,
        player,
        &ask(part, 0.0, -3.0),
        &owned,
        0.0,
    );
    assert_eq!(done, 0);
    // Nor by a character without a push.
    let (mut world, player, part) = checked(0.0, Vector3::new(0.0, 1.0, -3.0));
    let done = Pushes::default().receive(
        &mut world,
        &assets,
        1,
        player,
        &ask(part, 0.0, -3.0),
        &owned,
        0.0,
    );
    assert_eq!(done, 0);
    // Nor a part a device moves.
    let (mut world, player, part) = checked(1500.0, Vector3::new(0.0, 1.0, -3.0));
    let theirs = BTreeSet::from([part]);
    let done = Pushes::default().receive(
        &mut world,
        &assets,
        1,
        player,
        &ask(part, 0.0, -3.0),
        &theirs,
        0.0,
    );
    assert_eq!(done, 0);
    // Nor an anchored one, nor a character's own part.
    let (mut world, player, part) = checked(1500.0, Vector3::new(0.0, 1.0, -3.0));
    world
        .set_property(part, "Anchored", Value::Bool(true))
        .unwrap();
    let root = world
        .find_first_child(
            world
                .get(player)
                .unwrap()
                .property("Character")
                .unwrap()
                .as_instance()
                .unwrap(),
            "HumanoidRootPart",
        )
        .unwrap();
    world
        .set_property(root, "Anchored", Value::Bool(false))
        .unwrap();
    let asked = [(part.to_bits(), [0.0, -3.0]), (root.to_bits(), [0.0, -3.0])];
    let done = Pushes::default().receive(&mut world, &assets, 1, player, &asked, &owned, 0.0);
    assert_eq!(done, 0);
}

#[test]
fn pushes_go_in_the_owned_packet_and_come_back_the_same() {
    let owned = Owned {
        motion: Motion {
            time: 2.5,
            parts: Vec::new(),
        },
        running: true,
        seat: Some(9),
        pushes: vec![(7, [3.0, -1.5]), (1 << 40, [0.25, 0.0])],
    };
    assert_eq!(Owned::from_bytes(&owned.to_bytes()), Some(owned.clone()));
    let none = Owned {
        pushes: Vec::new(),
        ..owned
    };
    assert_eq!(Owned::from_bytes(&none.to_bytes()), Some(none));
}
