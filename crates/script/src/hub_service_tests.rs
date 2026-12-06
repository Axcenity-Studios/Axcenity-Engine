//! Roblox parity RP-03: `HubService` between two servers' runtimes on one
//! hub (rooms of a multi-room server), as Scripts use it.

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

fn server(hub: &axcenity_hub::Hub, name: &str) -> (ScriptRuntime, World) {
    let mut runtime = ScriptRuntime::new();
    runtime.set_dedicated();
    runtime.set_hub(Some(hub.connect(name)), name);
    (runtime, World::new())
}

#[test]
fn a_message_published_on_one_server_reaches_another_s_subscribers() {
    let hub = axcenity_hub::Hub::new();
    let (mut lobby, mut lobby_world) = server(&hub, "lobby");
    let (mut arena, mut arena_world) = server(&hub, "arena");
    run(
        &mut arena,
        &mut arena_world,
        ClassName::Script,
        r#"
        local hub = game:GetService("HubService")
        local connection
        connection = hub:Subscribe("announcements", function(data, info)
            print("heard", data.text, data.seconds, "from", info.From, type(info.Sent))
            if data.text == "last" then connection:Disconnect() end
        end)
        print("I am", hub.ServerName)
    "#,
    );
    assert_eq!(output(&mut arena, &mut arena_world), ["I am arena"]);
    run(
        &mut lobby,
        &mut lobby_world,
        ClassName::Script,
        r#"
        local hub = game:GetService("HubService")
        hub:Publish("announcements", { text = "double xp", seconds = 600 })
        hub:Publish("elsewhere", "nobody listens")
        hub:Publish("announcements", { text = "last", seconds = 0 })
        hub:Publish("announcements", { text = "after", seconds = 0 })
    "#,
    );
    output(&mut lobby, &mut lobby_world);
    assert_eq!(
        output(&mut arena, &mut arena_world),
        [
            "heard double xp 600 from lobby number",
            "heard last 0 from lobby number"
        ]
    );
}

#[test]
fn presence_is_seen_by_every_server_and_goes_with_the_one_that_set_it() {
    let hub = axcenity_hub::Hub::new();
    let (mut lobby, mut lobby_world) = server(&hub, "lobby");
    run(
        &mut lobby,
        &mut lobby_world,
        ClassName::Script,
        r#"
        local hub = game:GetService("HubService")
        hub.PresenceChanged:Connect(function(key, data)
            print("changed", key, data and data.room or "gone")
        end)
        game:GetService("RunService").Update:Connect(function()
            if workspace:GetAttribute("Look") then
                workspace:SetAttribute("Look", nil)
                local data, info = hub:GetPresence("player:101")
                print("look", data and data.room, info and info.Server)
                local all = hub:GetAllPresence()
                print("all", all["player:101"] and all["player:101"].room)
            end
        end)
    "#,
    );
    output(&mut lobby, &mut lobby_world);
    let (mut arena, mut arena_world) = server(&hub, "arena");
    run(
        &mut arena,
        &mut arena_world,
        ClassName::Script,
        r#"
        local hub = game:GetService("HubService")
        hub:SetPresence("player:101", { room = "arena" })
        print(pcall(hub.SetPresence, hub, "player:102", nil))
        print(pcall(hub.SetPresence, hub, string.rep("k", 200), 1))
        print(pcall(hub.Publish, hub, "t", function() end))
        print(pcall(function() return hub.Teleport end))
    "#,
    );
    let lines = output(&mut arena, &mut arena_world);
    assert!(
        lines[0].starts_with("false") && lines[0].contains("RemovePresence"),
        "{lines:?}"
    );
    assert!(lines[1].contains("1 to 100 bytes"), "{lines:?}");
    assert!(lines[2].contains("JSONEncode"), "{lines:?}");
    assert!(lines[3].contains("has no Teleport"), "{lines:?}");
    assert_eq!(
        output(&mut lobby, &mut lobby_world),
        ["changed player:101 arena"]
    );
    let workspace = lobby_world.workspace();
    lobby_world
        .set_attribute(workspace, "Look", Some(axcenity_core::Value::Bool(true)))
        .unwrap();
    lobby.heartbeat(&mut lobby_world, 1.0 / 60.0);
    let lines = output(&mut lobby, &mut lobby_world);
    assert!(lines.contains(&"look arena arena".to_owned()), "{lines:?}");
    assert!(lines.contains(&"all arena".to_owned()), "{lines:?}");
    // The arena's server stops: its presence goes.
    drop(arena);
    assert_eq!(
        output(&mut lobby, &mut lobby_world),
        ["changed player:101 gone"]
    );
}

#[test]
fn client_scripts_cannot_reach_it() {
    let mut client = ScriptRuntime::new();
    let mut world = World::new();
    run(
        &mut client,
        &mut world,
        ClassName::LocalScript,
        r#"
        print(pcall(function() return game:GetService("HubService") end))
    "#,
    );
    let lines = output(&mut client, &mut world);
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("false") && line.contains("HubService")),
        "{lines:?}"
    );
}
