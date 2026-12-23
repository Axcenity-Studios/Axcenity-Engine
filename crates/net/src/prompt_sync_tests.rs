//! InteractPrompts and seats' prompts for players who joined a game: the
//! device steps prompts for its own player's character, fires their events
//! for its LocalScripts and asks the server to fire them for its Scripts,
//! which checks each ask (`script::prompt::remote_event`).

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, InstanceId, KeyCode, Value, Vector3, World};
use axcenity_script::{OutputKind, ScriptRuntime};

use super::*;
use crate::character_tests::{Device, device, spawn_arena};
use crate::handshake::Message;
use crate::replication_tests::{SECONDS, info};
use crate::wire::{WireArg, WireKind, WireMessage};

/// Prints who used each booth's prompt.
const SERVER: &str = r#"
for _, booth in { world.Booth, world.FarBooth, world.ClosedBooth } do
    booth.Prompt.Triggered:Connect(function(player)
        print("used " .. booth.Name .. " " .. player.UserId)
    end)
    -- A dedicated server shows no prompts: its players' devices do.
    booth.Prompt.PromptShown:Connect(function()
        booth:SetAttribute("ShownOnServer", true)
    end)
end
"#;

/// The spawn arena with three booths, each with an InteractPrompt named
/// Prompt: Booth 6 units past the spawn, FarBooth 40, and ClosedBooth
/// beside Booth with its prompt not Enabled; and a free Seat with a Ride
/// prompt beside them.
fn booths() -> World {
    let mut world = spawn_arena();
    for (name, at, enabled) in [
        ("Booth", Vector3::new(-2.0, 2.0, -6.0), true),
        ("FarBooth", Vector3::new(0.0, 2.0, -40.0), true),
        ("ClosedBooth", Vector3::new(2.0, 2.0, -6.0), false),
    ] {
        let booth = part(&mut world, name, ClassName::Part, at);
        let prompt = world.create(ClassName::ProximityPrompt).unwrap();
        world.set_name(prompt, "Prompt").unwrap();
        world.set_parent(prompt, Some(booth)).unwrap();
        world
            .set_property(prompt, "Enabled", Value::Bool(enabled))
            .unwrap();
        world
            .set_property(prompt, "RequiresLineOfSight", Value::Bool(false))
            .unwrap();
    }
    let seat = part(
        &mut world,
        "Bench",
        ClassName::Seat,
        Vector3::new(16.0, 1.0, -2.0),
    );
    let prompt = world.create(ClassName::ProximityPrompt).unwrap();
    world.set_name(prompt, "Ride").unwrap();
    world.set_parent(prompt, Some(seat)).unwrap();
    world
        .set_property(prompt, "RequiresLineOfSight", Value::Bool(false))
        .unwrap();
    world
}

fn part(world: &mut World, name: &str, class: ClassName, at: Vector3) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (property, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(Vector3::new(2.0, 1.0, 2.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(id, property, value).unwrap();
    }
    id
}

/// A server hosting [`booths`] with [`SERVER`], and two players joined.
fn game() -> (Device, Vec<Device>) {
    game_on(ScriptRuntime::new)
}

/// [`game`] with each device's runtime from `runtime`.
fn game_on(runtime: impl Fn() -> ScriptRuntime) -> (Device, Vec<Device>) {
    let mut world = booths();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let mut scripts = runtime();
    scripts.set_dedicated();
    scripts.start_script(&mut world, script, "scripts/booths.server.lua", SERVER);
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
        let mut world = booths();
        let mut scripts = runtime();
        scripts.set_user_id(500.0 + n as f64);
        let mut network = Network::new(info());
        network.join_through(&mut world, &mut scripts, client, None);
        players.push(device(world, scripts, network));
    }
    let mut said = Vec::new();
    frames(&mut server, &mut players, 90, None, &mut said);
    (server, players)
}

/// `count` frames with prompts stepped on every device, player
/// `pressing` holding E; the server's printed lines go into `said`.
fn frames(
    server: &mut Device,
    players: &mut [Device],
    count: usize,
    pressing: Option<usize>,
    said: &mut Vec<String>,
) {
    for _ in 0..count {
        server.scripts.step_prompts(&mut server.world, SECONDS);
        server.frame(Default::default());
        for line in server.scripts.take_output() {
            if line.kind == OutputKind::Print {
                said.push(line.text);
            }
        }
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

/// A server Script moves `player`'s character to `at`, as a teleport
/// does, so the test needn't walk it there.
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
    let mut said = Vec::new();
    frames(server, players, 30, None, &mut said);
}

fn find(device: &Device, name: &str) -> InstanceId {
    let world = &device.world;
    world.find_first_child(world.workspace(), name).unwrap()
}

/// From `player`'s device, past its own prompt step: asks the server to
/// fire `event` on `target`, as a modified client could.
fn forge(player: &mut Device, target: InstanceId, event: &str) {
    let me = player.scripts.local_player().unwrap();
    let ask = Message::Remote {
        message: WireMessage {
            remote: target.to_bits(),
            player: me.to_bits(),
            kind: WireKind::Request {
                name: "Prompt.Event".to_owned(),
            },
            args: vec![WireArg::String(event.as_bytes().to_vec())],
        },
    };
    player.network.send_raw_reliable(ask.to_bytes());
}

#[test]
fn the_second_player_presses_e_at_a_booth_and_the_servers_script_hears_it_from_them() {
    let (mut server, mut players) = game();
    let mut said = Vec::new();
    stand(&mut server, &mut players, 0, Vector3::new(14.0, 3.0, 8.0));
    stand(&mut server, &mut players, 1, Vector3::new(-2.0, 3.0, -2.0));
    frames(&mut server, &mut players, 20, None, &mut said);
    let shown: Vec<_> = players[1]
        .scripts
        .shown_prompts()
        .iter()
        .map(|shown| shown.prompt)
        .collect();
    let booth = find(&players[1], "Booth");
    let prompt = players[1].world.find_first_child(booth, "Prompt").unwrap();
    assert_eq!(shown, vec![prompt], "only the open booth shows");
    // The first player is far from it: their device shows nothing.
    assert!(players[0].scripts.shown_prompts().is_empty());

    frames(&mut server, &mut players, 20, Some(1), &mut said);
    assert_eq!(said, vec!["used Booth 501"], "{:?}", server.log);
}

#[test]
fn asks_from_out_of_reach_for_a_closed_prompt_or_for_another_event_fire_nothing() {
    let (mut server, mut players) = game();
    let mut said = Vec::new();
    stand(&mut server, &mut players, 0, Vector3::new(0.0, 3.0, -2.0));
    frames(&mut server, &mut players, 20, None, &mut said);
    let booth = find(&server, "Booth");
    let prompt = |server: &Device, name: &str| {
        let part = find(server, name);
        server.world.find_first_child(part, "Prompt").unwrap()
    };
    let (far, closed, open) = (
        prompt(&server, "FarBooth"),
        prompt(&server, "ClosedBooth"),
        prompt(&server, "Booth"),
    );
    forge(&mut players[0], far, "Triggered");
    forge(&mut players[0], closed, "Triggered");
    forge(&mut players[0], open, "Destroying");
    forge(&mut players[0], booth, "Triggered");
    frames(&mut server, &mut players, 20, None, &mut said);
    assert!(said.is_empty(), "{said:?}");
    let shown = server.world.get(booth).unwrap().attribute("ShownOnServer");
    assert_eq!(
        shown, None,
        "the first player stands by it, but on their own device"
    );

    // The same ask for the booth in reach is served.
    forge(&mut players[0], open, "Triggered");
    frames(&mut server, &mut players, 20, None, &mut said);
    assert_eq!(said, vec!["used Booth 500"]);
}

#[test]
fn the_second_player_takes_a_seat_by_its_prompt_and_the_server_seats_them_not_the_first() {
    let (mut server, mut players) = game();
    let mut said = Vec::new();
    // Both stand by the bench; the second presses E.
    stand(&mut server, &mut players, 0, Vector3::new(23.0, 3.0, -2.0));
    stand(&mut server, &mut players, 1, Vector3::new(16.0, 3.0, 5.0));
    frames(&mut server, &mut players, 20, None, &mut said);
    let bench = find(&server, "Bench");
    let sitting = |server: &Device| {
        server
            .world
            .get(bench)
            .unwrap()
            .property("Occupant")
            .and_then(Value::as_instance)
    };
    let who = sitting(&server).map(|id| {
        server
            .world
            .get(id)
            .unwrap()
            .parent()
            .map(|p| server.world.get(p).unwrap().name().to_owned())
    });
    let c0 = server.character_at(players[0].scripts.local_player().unwrap());
    let c1 = server.character_at(players[1].scripts.local_player().unwrap());
    assert_eq!(
        sitting(&server),
        None,
        "nobody sits before E: {who:?} {c0:?} {c1:?}"
    );
    frames(&mut server, &mut players, 30, Some(1), &mut said);
    let me = players[1].scripts.local_player().unwrap();
    let occupant = server
        .world
        .get(bench)
        .unwrap()
        .property("Occupant")
        .and_then(Value::as_instance)
        .expect("someone sits on the server");
    let character = server.character(me).unwrap();
    assert_eq!(
        server.world.get(occupant).and_then(|c| c.parent()),
        Some(character),
        "the player who pressed E sits: {:?}",
        server.log
    );
}

/// A game folder with a two-line dialogue, `assets/dialogue/Host.dialogue.json`.
fn dialogue_project() -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-prompt-sync-{}",
        axcenity_platform::process_id()
    ));
    let file = folder.join("assets/dialogue/Host.dialogue.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let dialogue = r#"{"format_version": 1,
        "nodes": [
            {"id": 1, "kind": "start", "position": [0, 0], "values": {}},
            {"id": 2, "kind": "line", "position": [0, 0], "values": {"Text": "Welcome to the pier!"}},
            {"id": 3, "kind": "line", "position": [0, 0], "values": {"Text": "Have fun."}},
            {"id": 4, "kind": "end", "position": [0, 0], "values": {"Ending": "done"}}
        ],
        "wires": [
            {"from": {"node": 1, "pin": ""}, "to": {"node": 2, "pin": ""}},
            {"from": {"node": 2, "pin": ""}, "to": {"node": 3, "pin": ""}},
            {"from": {"node": 3, "pin": ""}, "to": {"node": 4, "pin": ""}}
        ]}"#;
    std::fs::write(&file, dialogue).unwrap();
    folder
}

#[test]
fn a_joined_player_talks_to_a_booth_with_a_dialogue_and_reads_it_to_the_end_with_e() {
    let folder = dialogue_project();
    let runtime = || {
        let mut runtime = axcenity_gameplay::script_runtime();
        runtime.set_assets(axcenity_assets::Assets::new(&folder));
        runtime
    };
    let (mut server, mut players) = game_on(runtime);
    let mut said = Vec::new();
    let booth = find(&server, "Booth");
    let prompt = server.world.find_first_child(booth, "Prompt").unwrap();
    server
        .world
        .set_property(
            prompt,
            "Dialogue",
            Value::String("assets/dialogue/Host.dialogue.json".to_owned()),
        )
        .unwrap();
    stand(&mut server, &mut players, 0, Vector3::new(14.0, 3.0, 8.0));
    stand(&mut server, &mut players, 1, Vector3::new(-2.0, 3.0, -2.0));
    let line = |player: &Device| {
        axcenity_gameplay::dialogue_view(&player.scripts, &player.world).map(|view| view.text)
    };
    frames(&mut server, &mut players, 10, Some(1), &mut said);
    frames(&mut server, &mut players, 10, None, &mut said);
    assert_eq!(line(&players[1]).as_deref(), Some("Welcome to the pier!"));
    assert_eq!(line(&players[0]), None, "only on the device that talked");
    for expected in [Some("Have fun."), None] {
        frames(&mut server, &mut players, 10, Some(1), &mut said);
        frames(&mut server, &mut players, 10, None, &mut said);
        assert_eq!(line(&players[1]).as_deref(), expected);
    }
    assert!(!axcenity_gameplay::dialogue_active(&players[1].scripts));
    let _ = std::fs::remove_dir_all(&folder);
}
