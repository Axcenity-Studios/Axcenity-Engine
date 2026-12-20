//! Advanced physics AP2a: a player rides a platform the server's physics
//! slides, under 150 ms round trips with jitter and 2% loss, with the
//! device moving its character (`CharacterAuthority` Client, checked by
//! the server) and with the server moving it (Server, predicted).

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use super::*;
use crate::character_tests::{Device, forward, frames, game_with, position, spawn_arena};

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

/// The spawn arena with a `Disabled` 2×0.2×2 seat 15 units ahead, which a
/// Script moves: a Ferris wheel's car, say.
fn ride_car() -> World {
    let mut world = spawn_arena();
    let seat = world.create(ClassName::Seat).unwrap();
    world.set_name(seat, "Car").unwrap();
    world.set_parent(seat, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, 1.0, -15.0))),
        ("Size", Value::Vector3(Vector3::new(2.0, 0.2, 2.0))),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(false)),
        ("Disabled", Value::Bool(true)),
    ] {
        world.set_property(seat, name, value).unwrap();
    }
    world
}

#[test]
fn a_server_script_seats_a_joined_player_in_a_moving_ride_car_and_it_carries_them() {
    let (mut server, mut players) = game_with(ride_car, 1, conditions());
    let me = players[0].scripts.local_player().unwrap();
    frames(&mut server, &mut players, 60, &[]);
    let car = find(&server, "Car");
    let character = server.character(me).unwrap();
    let controller = server
        .world
        .descendants(character)
        .into_iter()
        .find(|&id| server.world.get(id).unwrap().class() == ClassName::ThirdPersonController)
        .unwrap();
    // What the ride's gate does: `seat:Sit(controller)`, from the server.
    server
        .world
        .set_property(car, "Occupant", Value::Instance(Some(controller)))
        .unwrap();
    server
        .world
        .set_property(controller, "Sit", Value::Bool(true))
        .unwrap();
    frames(&mut server, &mut players, 30, &[]);
    let seated = players[0].character_at(me).unwrap();
    assert!(
        (seated.z + 15.0).abs() < 1.5,
        "seated on the device: {seated:?}"
    );
    // The script lifts the car 40 units in two seconds, turning it.
    for frame in 1..=120 {
        let t = frame as f32 / 60.0;
        server
            .world
            .set_property(
                car,
                "Position",
                Value::Vector3(Vector3::new(t * 3.0, 1.0 + t * 20.0, -15.0)),
            )
            .unwrap();
        server
            .world
            .set_property(
                car,
                "Orientation",
                Value::Vector3(Vector3::new(0.0, t * 45.0, 0.0)),
            )
            .unwrap();
        frames(&mut server, &mut players, 1, &[]);
    }
    frames(&mut server, &mut players, 30, &[]);
    let device = players[0].character_at(me).unwrap();
    let held = server.character_at(me).unwrap();
    assert!(device.y > 38.0, "carried up on the device: {device:?}");
    assert!(
        held.y > 38.0,
        "and on the server: {held:?}, flags {}, log {:?}, device log {:?}",
        server.network.flag_count(),
        server.log,
        players[0].log
    );
    let occupant = server
        .world
        .get(car)
        .unwrap()
        .property("Occupant")
        .and_then(Value::as_instance);
    assert_eq!(
        occupant,
        Some(controller),
        "still in the car: {:?}",
        server.log
    );
    assert_eq!(
        server.network.flag_count(),
        0,
        "a ride isn't a cheat: {:?}",
        server.log
    );
}

#[test]
fn a_device_that_sits_and_then_flies_off_at_speed_is_still_refused() {
    // Sitting lets a rider go as fast as the seat does, only beside it.
    let (mut server, mut players) = game_with(ride_car, 1, Conditions::default());
    let me = players[0].scripts.local_player().unwrap();
    frames(&mut server, &mut players, 60, &[]);
    let car = find(&server, "Car");
    let character = server.character(me).unwrap();
    let controller = server
        .world
        .descendants(character)
        .into_iter()
        .find(|&id| server.world.get(id).unwrap().class() == ClassName::ThirdPersonController)
        .unwrap();
    server
        .world
        .set_property(car, "Occupant", Value::Instance(Some(controller)))
        .unwrap();
    server
        .world
        .set_property(controller, "Sit", Value::Bool(true))
        .unwrap();
    frames(&mut server, &mut players, 30, &[]);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
    // A modified device drags its seated character 60 units a second
    // sideways, away from the car that stays put. (Unanchoring its copy of
    // the car keeps its controller from putting the character back on it.)
    let device_car = find(&players[0], "Car");
    players[0]
        .world
        .set_property(device_car, "Anchored", Value::Bool(false))
        .unwrap();
    let device_character = players[0].character(me).unwrap();
    let parts: Vec<InstanceId> = players[0]
        .world
        .descendants(device_character)
        .into_iter()
        .filter(|&id| players[0].world.get(id).unwrap().class().is_base_part())
        .collect();
    for _ in 0..90 {
        for &part in &parts {
            let at = position(&players[0].world, part).unwrap();
            players[0]
                .world
                .set_property(
                    part,
                    "Position",
                    Value::Vector3(Vector3::new(at.x + 1.0, at.y, at.z)),
                )
                .unwrap();
        }
        frames(&mut server, &mut players, 1, &[]);
    }
    // The device has it 90 units off. The server let it leave the seat's
    // reach (6 units round its box, twice over) and then walk on, no
    // faster than WalkSpeed allows: refused and moved back from there.
    let held = server.character_at(me).unwrap();
    assert!(held.x < 50.0, "the server didn't follow it far: {held:?}");
    assert!(
        players[0]
            .log
            .iter()
            .any(|line| line.contains("moved your character back")),
        "{:?}",
        players[0].log
    );
}
