//! Roblox parity RP-06: a NetworkEvent with `Unreliable` on sends each
//! firing as one datagram, which may be lost but never holds up the
//! reliable messages behind it.

use std::time::Duration;

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_script::ScriptRuntime;

use super::*;
use crate::replication_tests::{Device, frames, info};
use crate::transport::Conditions;
use crate::wire::{WireArg, WireKind, WireMessage};

const SERVER: &str = r#"
local storage = game.ReplicatedStorage
storage.Ping.OnServerEvent:Connect(function(player, n)
    print("ping", player.Name, n)
end)
storage.Order.OnServerEvent:Connect(function(player, n)
    print("order", player.Name, n)
end)
storage.Go.OnServerEvent:Connect(function(player)
    for i = 1, 20 do
        storage.Ping:FireAllClients(i)
    end
end)
"#;

const CLIENT: &str = r#"
local storage = game.ReplicatedStorage
local me = game.Players.LocalPlayer
storage.Ping.OnClientEvent:Connect(function(n)
    print(me.Name, "pinged", n)
end)
local ok, problem = pcall(function()
    storage.Ping:FireServer(string.rep("x", 2000))
end)
print("too big", ok, problem)
storage.Start.OnClientEvent:Connect(function(count)
    for i = 1, count do
        storage.Ping:FireServer(i)
        storage.Order:FireServer(i)
        task.wait()
    end
end)
storage.Go:FireServer()
"#;

struct Game {
    world: World,
    server_script: InstanceId,
    client_script: InstanceId,
}

/// The same on every device: Ping is `Unreliable`, Order and the rest
/// aren't.
fn game() -> Game {
    let mut world = World::new();
    let add = |world: &mut World, class, name: &str, parent| {
        let id = world.create(class).unwrap();
        world.set_name(id, name).unwrap();
        world.set_parent(id, Some(parent)).unwrap();
        id
    };
    let storage = world.replicated_storage();
    let ping = add(&mut world, ClassName::RemoteEvent, "Ping", storage);
    world
        .set_property(ping, "Unreliable", Value::Bool(true))
        .unwrap();
    for name in ["Order", "Go", "Start"] {
        add(&mut world, ClassName::RemoteEvent, name, storage);
    }
    let service = world.server_script_service();
    let server_script = add(&mut world, ClassName::Script, "Main", service);
    let scripts = world.starter_player_scripts();
    let client_script = add(&mut world, ClassName::LocalScript, "Check", scripts);
    Game {
        world,
        server_script,
        client_script,
    }
}

fn remote(world: &World, name: &str) -> InstanceId {
    world
        .find_first_child(world.replicated_storage(), name)
        .unwrap()
}

fn server() -> (Device, Client) {
    let Game {
        mut world,
        server_script,
        ..
    } = game();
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

fn player(client: Client, user_id: f64) -> Device {
    let Game {
        mut world,
        client_script,
        ..
    } = game();
    let mut scripts = ScriptRuntime::new();
    scripts.set_user_id(user_id);
    let mut network = Network::new(info());
    network.set_client_scripts(vec![ScriptCode {
        instance: client_script,
        path: "scripts/check.client.lua".to_owned(),
        source: CLIENT.to_owned(),
    }]);
    network.join_through(&mut world, &mut scripts, client, None);
    Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    }
}

fn two_players() -> (Device, Vec<Device>) {
    let (mut server, first) = server();
    let mut players = vec![player(first, 101.0)];
    frames(&mut server, &mut players, 5);
    let second = server.network.connect_loopback().unwrap();
    players.push(player(second, 102.0));
    frames(&mut server, &mut players, 10);
    (server, players)
}

fn count(device: &Device, prefix: &str) -> usize {
    device
        .output
        .iter()
        .filter(|line| line.starts_with(prefix))
        .count()
}

/// The server's Start: each player fires Ping and Order `count` times,
/// one of each a frame.
fn start(server: &mut Device, count: f64) {
    let mut lua = String::from("game.ReplicatedStorage.Start:FireAllClients(");
    lua.push_str(&count.to_string());
    lua.push(')');
    let script = server.world.create(ClassName::Script).unwrap();
    let service = server.world.server_script_service();
    server.world.set_parent(script, Some(service)).unwrap();
    server
        .scripts
        .start_script(&mut server.world, script, "scripts/start.server.lua", &lua);
}

#[test]
fn unreliable_firings_arrive_both_ways_over_a_good_connection() {
    let (mut server, mut players) = two_players();
    // Each player's Go has the server fire Ping 20 times to everyone in:
    // the first heard both, the second only its own.
    assert_eq!(
        count(&players[0], "Player pinged "),
        40,
        "{:?}",
        players[0].output
    );
    assert_eq!(
        count(&players[1], "Player2 pinged "),
        20,
        "{:?}",
        players[1].output
    );
    start(&mut server, 30.0);
    frames(&mut server, &mut players, 60);
    for name in ["Player", "Player2"] {
        assert_eq!(
            count(&server, &format!("ping {name} ")),
            30,
            "{:?}",
            server.output
        );
        assert!(server.said(&format!("ping {name} 30")));
        assert!(server.said(&format!("order {name} 30")));
    }
}

#[test]
fn a_firing_too_big_for_a_datagram_is_an_error_in_the_script() {
    let (_server, players) = two_players();
    let line = players[0]
        .output
        .iter()
        .find(|line| line.starts_with("too big"))
        .unwrap_or_else(|| panic!("{:?}", players[0].output));
    assert!(line.starts_with("too big false"), "{line}");
    assert!(
        line.contains("Unreliable NetworkEvent sends at most 900 bytes"),
        "{line}"
    );
}

#[test]
fn losing_half_the_packets_loses_unreliable_firings_but_every_reliable_one_arrives_in_order() {
    let (mut server, mut players) = two_players();
    server.network.emulate(Conditions {
        latency: Duration::ZERO,
        jitter: Duration::ZERO,
        loss: 0.5,
    });
    start(&mut server, 60.0);
    // Reliable messages are sent again until they're acknowledged.
    for _ in 0..600 {
        frames(&mut server, &mut players, 1);
        std::thread::sleep(Duration::from_millis(1));
        if server.said("order Player 60") && server.said("order Player2 60") {
            break;
        }
    }
    server.network.emulate(Conditions::default());
    for name in ["Player", "Player2"] {
        let orders: Vec<&String> = server
            .output
            .iter()
            .filter(|line| line.starts_with(&format!("order {name} ")))
            .collect();
        let expected: Vec<String> = (1..=60).map(|i| format!("order {name} {i}")).collect();
        assert_eq!(
            orders.iter().map(|line| line.as_str()).collect::<Vec<_>>(),
            expected
                .iter()
                .map(|line| line.as_str())
                .collect::<Vec<_>>(),
            "every Order firing, in order"
        );
        let pings = count(&server, &format!("ping {name} "));
        assert!(
            pings > 5 && pings < 60,
            "about half of {name}'s 60 pings arrive, and none twice: {pings}"
        );
    }
}

#[test]
fn a_datagram_naming_a_reliable_remote_or_a_function_is_dropped() {
    let (mut server, mut players) = two_players();
    let order = remote(&server.world, "Order");
    let player = server
        .scripts
        .local_player()
        .or_else(|| players[0].scripts.local_player())
        .unwrap();
    let forged = WireMessage {
        remote: order.to_bits(),
        player: player.to_bits(),
        kind: WireKind::Event,
        args: vec![WireArg::Integer(99)],
    };
    players[0]
        .network
        .send_raw(forged.to_datagram().expect("small"));
    let invoke = WireMessage {
        kind: WireKind::Invoke { call: 1 },
        ..forged.clone()
    };
    let mut bytes = vec![crate::wire::REMOTE_TAG];
    bytes.extend(postcard::to_allocvec(&invoke).unwrap());
    players[0].network.send_raw(bytes);
    // A real one gets through, so the forged ones had their chance.
    let ping = remote(&server.world, "Ping");
    let real = WireMessage {
        remote: ping.to_bits(),
        args: vec![WireArg::Integer(77)],
        ..forged
    };
    players[0].network.send_raw(real.to_datagram().unwrap());
    frames(&mut server, &mut players, 5);
    assert!(server.said("ping Player 77"), "{:?}", server.output);
    assert!(!server.said("order Player 99"), "{:?}", server.output);
}

#[test]
fn turning_unreliable_off_on_one_device_only_drops_that_remotes_datagrams() {
    let (mut server, mut players) = two_players();
    let ping = remote(&server.world, "Ping");
    // The server stops trusting Ping as unreliable: a player's datagram
    // for it is dropped, and its own firings go reliably again.
    server
        .world
        .set_property(ping, "Unreliable", Value::Bool(false))
        .unwrap();
    let before = count(&server, "ping ");
    let message = WireMessage {
        remote: ping.to_bits(),
        player: 0,
        kind: WireKind::Event,
        args: vec![WireArg::Integer(5)],
    };
    players[0].network.send_raw(message.to_datagram().unwrap());
    frames(&mut server, &mut players, 5);
    assert_eq!(count(&server, "ping "), before, "{:?}", server.output);
}

#[test]
fn the_datagram_of_a_firing_reads_back_and_rejects_other_tags_and_kinds() {
    let message = WireMessage {
        remote: 7,
        player: 0,
        kind: WireKind::Event,
        args: vec![WireArg::String(b"hi".to_vec()), WireArg::Number(1.5)],
    };
    let bytes = message.to_datagram().unwrap();
    assert_eq!(bytes[0], b'R');
    let back = WireMessage::from_datagram(&bytes).unwrap();
    assert_eq!(back.remote, 7);
    assert_eq!(back.args.len(), 2);

    let mut motion = bytes.clone();
    motion[0] = b'M';
    assert!(WireMessage::from_datagram(&motion).is_none());
    assert!(WireMessage::from_datagram(&bytes[..bytes.len() - 1]).is_none());

    let huge = WireMessage {
        args: vec![WireArg::String(vec![b'x'; 2000])],
        ..message
    };
    assert!(huge.to_datagram().is_none(), "too big for one datagram");
}

#[test]
fn an_unreliable_firing_is_charged_to_the_remote_budget_not_the_motion_one() {
    let (mut server, mut players) = two_players();
    server
        .network
        .set_shield_policy(crate::multiplayer_tests::policy(
            r#"{ "format_version": 1, "network": { "budgets": { "remote": { "per_second": 10, "burst": 10 }, "datagram": { "per_second": 100000, "burst": 100000 } } } }"#,
        ));
    let before = count(&server, "ping ");
    let ping = remote(&server.world, "Ping");
    for i in 0..50 {
        let message = WireMessage {
            remote: ping.to_bits(),
            player: 0,
            kind: WireKind::Event,
            args: vec![WireArg::Integer(1000 + i)],
        };
        players[0].network.send_raw(message.to_datagram().unwrap());
    }
    frames(&mut server, &mut players, 3);
    let heard = count(&server, "ping ") - before;
    assert!(heard <= 12, "the remote budget held them: {heard}");
    assert!(heard > 0);
    assert!(server.network.flag_count() > 0);
    let rule = server
        .network
        .shield()
        .evidence()
        .recent()
        .next()
        .unwrap()
        .rule
        .name
        .clone();
    assert_eq!(rule, "net.rate.remote");
}
