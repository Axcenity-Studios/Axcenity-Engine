//! Advanced physics AP2a: a player rides a platform the server's physics
//! slides, under 150 ms round trips with jitter and 2% loss, with the
//! device moving its character (`CharacterAuthority` Client, checked by
//! the server) and with the server moving it (Server, predicted).

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use super::*;
use crate::character_tests::{Device, forward, frames, game_with, spawn_arena};

/// The spawn arena with a 12×1×12 platform physics moves just past the
/// spawn (the way characters face), its top level with the spawn's, on a
/// PrismaticConstraint motor along X that starts still.
fn dock() -> World {
    let mut world = spawn_arena();
    let mut part = |name: &str, at: Vector3, size: Vector3, anchored: bool| {
        let id = world.create(ClassName::Part).unwrap();
        world.set_name(id, name).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Position", Value::Vector3(at)),
            ("Size", Value::Vector3(size)),
            ("Anchored", Value::Bool(anchored)),
            ("CanCollide", Value::Bool(name != "Rail")),
        ] {
            world.set_property(id, name, value).unwrap();
        }
        id
    };
    let rail = part(
        "Rail",
        Vector3::new(0.0, 0.5, -14.0),
        Vector3::new(1.0, 1.0, 1.0),
        true,
    );
    let platform = part(
        "Platform",
        Vector3::new(0.0, 0.5, -14.0),
        Vector3::new(12.0, 1.0, 12.0),
        false,
    );
    let mut attachment = |part: InstanceId| {
        let id = world.create(ClassName::Attachment).unwrap();
        world.set_parent(id, Some(part)).unwrap();
        id
    };
    let (a0, a1) = (attachment(rail), attachment(platform));
    let prismatic = world.create(ClassName::PrismaticConstraint).unwrap();
    world.set_name(prismatic, "Slide").unwrap();
    world.set_parent(prismatic, Some(rail)).unwrap();
    for (name, value) in [
        ("Attachment0", Value::Instance(Some(a0))),
        ("Attachment1", Value::Instance(Some(a1))),
        (
            "ActuatorType",
            Value::EnumItem(EnumItem {
                enum_name: "ActuatorType".to_owned(),
                item: "Motor".to_owned(),
            }),
        ),
        ("Velocity", Value::Number(0.0)),
    ] {
        world.set_property(prismatic, name, value).unwrap();
    }
    world
}

fn server_dock() -> World {
    let mut world = dock();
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

fn x_of(device: &Device, id: InstanceId) -> f32 {
    device
        .world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
        .x
}

#[test]
fn a_player_rides_a_platform_the_servers_physics_slides_with_either_authority() {
    for (make, authority) in [
        (dock as fn() -> World, "Client"),
        (server_dock as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions());
        let me = players[0].scripts.local_player().unwrap();
        // Settle, then walk onto the middle of the platform.
        frames(&mut server, &mut players, 60, &[]);
        frames(&mut server, &mut players, 50, &[forward()]);
        frames(&mut server, &mut players, 30, &[MoveInput::default()]);
        let on = server.character_at(me).unwrap();
        assert!((on.z + 14.0).abs() < 5.0, "{authority}: on it: {on:?}");
        // The server slides it at 30 units a second (nearly twice walking
        // speed) for a second.
        let slide = find(&server, "Slide");
        server
            .world
            .set_property(slide, "Velocity", Value::Number(30.0))
            .unwrap();
        let platform = find(&server, "Platform");
        frames(&mut server, &mut players, 60, &[]);
        server
            .world
            .set_property(slide, "Velocity", Value::Number(0.0))
            .unwrap();
        frames(&mut server, &mut players, 90, &[]);
        let moved = x_of(&server, platform);
        assert!(moved > 20.0, "{authority}: the platform slid to {moved}");
        let device = players[0].character_at(me).unwrap();
        let held = server.character_at(me).unwrap();
        // It rode along: still over the platform, on the device and on the
        // server, and they agree.
        assert!(
            (device.x - moved).abs() < 5.0 && (held.x - moved).abs() < 5.0,
            "{authority}: platform at {moved}, device {device:?}, server {held:?}"
        );
        assert!(
            (device.x - held.x).abs() < 0.1 && (device.y - held.y).abs() < 0.1,
            "{authority}: device {device:?}, server {held:?}"
        );
        assert_eq!(
            server.network.flag_count(),
            0,
            "{authority}: riding isn't speeding: {:?}",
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
