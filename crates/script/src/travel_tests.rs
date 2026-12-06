//! Roblox parity RP-04: `TravelService` queues moves for the host, checks
//! what it's given, hands arrival data to the room's Scripts before
//! `PlayerAdded`, and is the server's alone.

use axcenity_core::{ClassName, World};

use super::*;

fn run(runtime: &mut ScriptRuntime, world: &mut World, class: ClassName, source: &str) {
    let parent = match class {
        ClassName::LocalScript => world.starter_player_scripts(),
        _ => world.server_script_service(),
    };
    let script = world.create(class).unwrap();
    world.set_parent(script, Some(parent)).unwrap();
    runtime.start_script(world, script, "scripts/main.server.lua", source);
}

fn output(runtime: &mut ScriptRuntime, world: &mut World) -> Vec<String> {
    runtime.step(world, 1.0 / 60.0);
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

#[test]
fn moves_are_queued_for_the_host_with_their_data_and_mistakes_are_errors() {
    let mut runtime = ScriptRuntime::new();
    runtime.set_dedicated();
    let mut world = World::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local travel = game:GetService("TravelService")
        local players = game:GetService("Players")
        players.PlayerAdded:Connect(function(player)
            local data = travel:GetArrivalData(player)
            print("added", player.Name, data and data.team or "nothing")
            travel:MoveToRoom(player, "new", { team = "red", score = 3 })
            travel:MoveToRoom(player)
            travel:SendToServer(player, "axcenity://join/example.org:47800#abc")
            print(pcall(travel.MoveToRoom, travel, "Ada"))
            print(pcall(travel.MoveToRoom, travel, player, 5))
            print(pcall(travel.MoveToRoom, travel, player, "new", function() end))
            print(pcall(travel.MoveToRoom, travel, player, "new", string.rep("x", 70000)))
            print(pcall(travel.SendToServer, travel, player, ""))
            print(pcall(function() return travel.Teleport end))
        end)
    "#,
    );
    output(&mut runtime, &mut world);
    let ada = runtime.add_arriving_player(
        &mut world,
        "Ada",
        "Ada",
        7.0,
        Some(r#"{"team":"blue"}"#.to_owned()),
    );
    let lines = output(&mut runtime, &mut world);
    assert_eq!(lines[0], "added Ada blue", "{lines:?}");
    assert!(
        lines[1].starts_with("false") && lines[1].contains("needs a Player"),
        "{lines:?}"
    );
    assert!(lines[2].contains("room's ID"), "{lines:?}");
    assert!(lines[3].contains("JSONEncode"), "{lines:?}");
    assert!(lines[4].contains("at most 65536"), "{lines:?}");
    assert!(lines[5].contains("join link"), "{lines:?}");
    assert!(lines[6].contains("has no Teleport"), "{lines:?}");
    let requests = runtime.take_travel_requests();
    assert_eq!(requests.len(), 3, "{requests:?}");
    let TravelRequest::Room { player, to, data } = &requests[0] else {
        panic!("{requests:?}");
    };
    assert_eq!((*player, to.as_str()), (ada, "new"));
    let data: serde_json::Value = serde_json::from_str(data.as_deref().unwrap()).unwrap();
    assert_eq!(data, serde_json::json!({ "team": "red", "score": 3 }));
    assert_eq!(
        requests[1],
        TravelRequest::Room {
            player: ada,
            to: String::new(),
            data: None
        }
    );
    assert_eq!(
        requests[2],
        TravelRequest::Server {
            player: ada,
            link: "axcenity://join/example.org:47800#abc".to_owned()
        }
    );
    assert!(runtime.take_travel_requests().is_empty(), "taken once");
}

#[test]
fn a_move_that_failed_reaches_the_scripts_and_client_scripts_cannot_reach_the_service() {
    let mut runtime = ScriptRuntime::new();
    runtime.set_dedicated();
    let mut world = World::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        game:GetService("TravelService").MoveFailed:Connect(function(player, reason)
            print("failed", player.Name, reason)
        end)
    "#,
    );
    output(&mut runtime, &mut world);
    let ada = runtime.add_remote_player(&mut world, "Ada", "Ada", 7.0);
    output(&mut runtime, &mut world);
    runtime.fire_move_failed(&mut world, ada, "The server is full.");
    let lines = output(&mut runtime, &mut world);
    assert!(
        lines.contains(&"failed Ada The server is full.".to_owned()),
        "{lines:?}"
    );

    let mut client = ScriptRuntime::new();
    let mut world = World::new();
    run(
        &mut client,
        &mut world,
        ClassName::LocalScript,
        r#"
        print(pcall(function() return game:GetService("TravelService") end))
    "#,
    );
    let lines = output(&mut client, &mut world);
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("false") && line.contains("TravelService")),
        "{lines:?}"
    );
}
