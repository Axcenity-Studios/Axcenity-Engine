//! Roblox parity RP-04 on a server without rooms: `TravelService` sends a
//! player to another server by its join link; a move between rooms, or a
//! link that isn't one, fires `MoveFailed` and the player stays. (Moves
//! between rooms are in `rooms/rooms_tests.rs`.)

use axcenity_core::Value;
use axcenity_script::ScriptRuntime;

use super::*;
use crate::replication_tests::{Castle, Device, castle, frames, info, player};

const SERVER: &str = r#"
local travel = game:GetService("TravelService")
local players = game:GetService("Players")
travel.MoveFailed:Connect(function(player, reason)
    print("failed " .. player.Name .. ": " .. reason)
end)
workspace:GetAttributeChangedSignal("Room"):Connect(function()
    travel:MoveToRoom(players:GetPlayers()[1], workspace:GetAttribute("Room"), { gold = 1 })
end)
workspace:GetAttributeChangedSignal("Link"):Connect(function()
    travel:SendToServer(players:GetPlayers()[1], workspace:GetAttribute("Link"))
end)
"#;

fn server() -> (Device, crate::Client) {
    let Castle {
        mut world,
        server_script,
        ..
    } = castle();
    let mut scripts = ScriptRuntime::new();
    scripts.set_dedicated();
    scripts.start_script(&mut world, server_script, "scripts/main.server.lua", SERVER);
    let mut network = Network::new(info()).with_discovery_port(0);
    let client = network.host_in_memory(&mut world, &mut scripts, false);
    let device = Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    };
    (device, client)
}

fn set(server: &mut Device, name: &str, value: &str) {
    let workspace = server.world.workspace();
    server
        .world
        .set_attribute(workspace, name, Some(Value::String(value.to_owned())))
        .unwrap();
}

#[test]
fn a_server_without_rooms_sends_players_by_link_and_says_why_a_room_move_fails() {
    let (mut server, client) = server();
    let mut players = vec![player(client, 101.0)];
    frames(&mut server, &mut players, 30);
    set(&mut server, "Room", "new");
    frames(&mut server, &mut players, 4);
    assert!(
        server.said(&format!(
            "failed Player: {}",
            game::script_travel_no_rooms()
        )),
        "{:?}",
        server.output
    );
    set(&mut server, "Link", "not a link at all");
    frames(&mut server, &mut players, 4);
    assert!(
        server
            .output
            .iter()
            .any(|line| line.starts_with("failed Player: ") && !line.contains("rooms")),
        "{:?}",
        server.output
    );
    assert!(
        !players[0]
            .output
            .iter()
            .any(|line| line.starts_with("The server sent this device")),
        "the device stayed"
    );
    set(&mut server, "Link", "127.0.0.1:47999");
    frames(&mut server, &mut players, 6);
    assert!(
        players[0].said("The server sent this device to 127.0.0.1:47999."),
        "{:?}",
        players[0].output
    );
}
