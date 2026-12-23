//! Floor plan doors in a networked game (architecture plan, phase A): a
//! player presses E at a door, the server toggles its `IsOpen`, and every
//! player's device swings its own copy of the door within half a second.
//! A locked door, or one asked for from out of reach, stays shut.

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, InstanceId, KeyCode, Value, Vector2, Vector3, World};
use axcenity_script::ScriptRuntime;

use super::*;
use crate::character_tests::{Device, device, spawn_arena};
use crate::replication_tests::{SECONDS, info};

/// The spawn arena with one wall 10 units in front of the spawn (along
/// x, at z -10) and a door in its middle.
fn house() -> World {
    let mut world = spawn_arena();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_name(plan, "House").unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let wall = world.create(ClassName::PlanWall).unwrap();
    world.set_parent(wall, Some(plan)).unwrap();
    for (name, value) in [
        ("Start", Value::Vector2(Vector2::new(-10.0, -10.0))),
        ("End", Value::Vector2(Vector2::new(10.0, -10.0))),
    ] {
        world.set_property(wall, name, value).unwrap();
    }
    let door = world.create(ClassName::PlanOpening).unwrap();
    world.set_name(door, "FrontDoor").unwrap();
    world.set_parent(door, Some(plan)).unwrap();
    for (name, value) in [
        ("Wall", Value::Instance(Some(wall))),
        (
            "Kind",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "PlanOpeningKind".to_owned(),
                item: "Door".to_owned(),
            }),
        ),
        ("Offset", Value::Number(10.0)),
        ("Sill", Value::Number(0.0)),
        ("Height", Value::Number(7.5)),
    ] {
        world.set_property(door, name, value).unwrap();
    }
    world
}

/// A dedicated server hosting [`house`] and two players joined, every
/// device with the game systems.
fn game() -> (Device, Vec<Device>) {
    let mut world = house();
    let mut scripts = axcenity_gameplay::script_runtime();
    scripts.set_dedicated();
    let mut network = Network::new(info()).with_discovery_port(0);
    let first = network.host_in_memory(&mut world, &mut scripts, false);
    let mut server = device(world, scripts, network);
    let mut players = Vec::new();
    let mut first = Some(first);
    for n in 0..2 {
        let client = match first.take() {
            Some(client) => client,
            None => server.network.connect_loopback().unwrap(),
        };
        let mut world = house();
        let mut scripts: ScriptRuntime = axcenity_gameplay::script_runtime();
        scripts.set_user_id(700.0 + n as f64);
        let mut network = Network::new(info());
        network.join_through(&mut world, &mut scripts, client, None);
        players.push(device(world, scripts, network));
    }
    frames(&mut server, &mut players, 90, None);
    (server, players)
}

/// `count` frames with prompts stepped on every device, player
/// `pressing` holding E.
fn frames(server: &mut Device, players: &mut [Device], count: usize, pressing: Option<usize>) {
    for _ in 0..count {
        server.scripts.step_prompts(&mut server.world, SECONDS);
        server.frame(Default::default());
        for (n, player) in players.iter_mut().enumerate() {
            let key = InputEvent::new(InputKind::Key {
                key: KeyCode::E,
                pressed: pressing == Some(n),
            });
            player.scripts.input_events(&mut player.world, &[key]);
            player.scripts.step_prompts(&mut player.world, SECONDS);
            player.frame(Default::default());
        }
    }
}

/// A server Script moves player `n`'s character to `at`.
fn stand(server: &mut Device, players: &mut [Device], n: usize, at: Vector3) {
    let me = players[n].scripts.local_player().unwrap();
    let name = server.world.get(me).unwrap().name().to_owned();
    server
        .scripts
        .run_console_lua(
            &mut server.world,
            &format!(
                "game.Players.{name}.Character:PivotTo(CFrame.new({}, {}, {}))",
                at.x, at.y, at.z
            ),
        )
        .unwrap();
    frames(server, players, 30, None);
}

fn door(device: &Device) -> InstanceId {
    let world = &device.world;
    let plan = world.find_first_child(world.workspace(), "House").unwrap();
    world.find_first_child(plan, "FrontDoor").unwrap()
}

/// Where the door's (first) leaf is on `device`.
fn leaf(device: &Device) -> Vector3 {
    let world = &device.world;
    // The handle, at the leaf's free edge: it moves furthest.
    let leaf = world
        .find_first_child(door(device), "Handle")
        .expect("a handle");
    world
        .get(leaf)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn is_open(device: &Device) -> bool {
    device.world.get(door(device)).unwrap().property("IsOpen") == Some(&Value::Bool(true))
}

fn moved(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

#[test]
fn a_player_opens_a_door_and_both_players_see_it_swing_within_half_a_second() {
    let (mut server, mut players) = game();
    stand(&mut server, &mut players, 0, Vector3::new(0.0, 3.0, -6.0));
    stand(&mut server, &mut players, 1, Vector3::new(30.0, 3.0, 10.0));
    let shut = [leaf(&players[0]), leaf(&players[1])];
    // The door's prompt shows on the near player's device only.
    assert_eq!(players[0].scripts.shown_prompts().len(), 1);
    assert!(players[1].scripts.shown_prompts().is_empty());

    frames(&mut server, &mut players, 2, Some(0));
    let mut seen = [None, None];
    for frame in 0..60 {
        frames(&mut server, &mut players, 1, None);
        for (n, player) in players.iter().enumerate() {
            if seen[n].is_none() && moved(leaf(player), shut[n]) > 0.1 {
                seen[n] = Some(frame);
            }
        }
    }
    assert!(is_open(&server), "{:?}", server.log);
    for (n, frame) in seen.iter().enumerate() {
        let frame = frame.unwrap_or_else(|| panic!("player {n} never saw it move"));
        assert!(
            (frame as f64) * SECONDS <= 0.5,
            "player {n} saw it after {frame} frames"
        );
        // Swung all the way round by now, the same on both devices.
        assert!(moved(leaf(&players[n]), shut[n]) > 1.5);
    }
    assert!(moved(leaf(&players[0]), leaf(&players[1])) < 1e-3);

    // Pressed again: it shuts.
    frames(&mut server, &mut players, 2, Some(0));
    frames(&mut server, &mut players, 70, None);
    assert!(!is_open(&server));
    assert!(moved(leaf(&players[1]), shut[1]) < 1e-3);
}

#[test]
fn a_locked_door_or_one_out_of_reach_stays_shut() {
    let (mut server, mut players) = game();
    let id = door(&server);
    server
        .world
        .set_property(id, "IsLocked", Value::Bool(true))
        .unwrap();
    stand(&mut server, &mut players, 0, Vector3::new(0.0, 3.0, -6.0));
    frames(&mut server, &mut players, 2, Some(0));
    frames(&mut server, &mut players, 30, None);
    assert!(!is_open(&server));

    // Unlocked, but asked for by the far player through the door system's
    // request, as a modified device could.
    server
        .world
        .set_property(id, "IsLocked", Value::Bool(false))
        .unwrap();
    frames(&mut server, &mut players, 10, None);
    stand(&mut server, &mut players, 1, Vector3::new(30.0, 3.0, 10.0));
    let far = players[1].scripts.local_player().unwrap();
    assert!(axcenity_gameplay::doors::toggle(&mut server.world, far, id).is_err());
    assert!(!is_open(&server));
    let near = players[0].scripts.local_player().unwrap();
    assert!(axcenity_gameplay::doors::toggle(&mut server.world, near, id).is_ok());
    assert!(is_open(&server));
}

#[test]
fn a_locked_door_denies_a_player_until_they_hold_its_key() {
    let (mut server, mut players) = game();
    let id = door(&server);
    for (name, value) in [
        ("IsLocked", Value::Bool(true)),
        ("KeyItem", Value::String("Cellar Key".to_owned())),
    ] {
        server.world.set_property(id, name, value).unwrap();
    }
    server
        .scripts
        .run_console_lua(
            &mut server.world,
            "local door = workspace.House.FrontDoor
            door.Denied:Connect(function(player, why) print('denied', why) end)
            door.StateChanged:Connect(function(state) print('state', state) end)",
        )
        .unwrap();
    stand(&mut server, &mut players, 0, Vector3::new(0.0, 3.0, -6.0));
    server.scripts.take_output();
    // Its prompt says what the key does, on the player's device.
    let prompt = players[0].scripts.shown_prompts()[0].prompt;
    let text = players[0].world.get(prompt).unwrap().property("ActionText");
    assert_eq!(text, Some(&Value::String("Unlock".to_owned())));

    let said = |server: &mut Device| -> Vec<String> {
        let lines = server.scripts.take_output().into_iter();
        lines.map(|line| line.text.replace('\t', " ")).collect()
    };
    frames(&mut server, &mut players, 2, Some(0));
    frames(&mut server, &mut players, 30, None);
    assert!(!is_open(&server));
    assert_eq!(said(&mut server), ["denied Locked"]);

    // Holding a Tool named like the key, the same press unlocks and opens.
    let me = players[0].scripts.local_player().unwrap();
    let name = server.world.get(me).unwrap().name().to_owned();
    server
        .scripts
        .run_console_lua(
            &mut server.world,
            &format!(
                "local key = Instance.new('Tool') key.Name = 'Cellar Key' \
                 key.Parent = game.Players.{name}"
            ),
        )
        .unwrap();
    frames(&mut server, &mut players, 2, Some(0));
    frames(&mut server, &mut players, 30, None);
    assert!(is_open(&server));
    assert_eq!(said(&mut server), ["state Unlocked", "state Open"]);
}
