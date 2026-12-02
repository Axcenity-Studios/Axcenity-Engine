//! Item records in multiplayer (AE-01.2, PR 3): each player's device gets
//! their own containers' records and the `Public` ones, nothing else, and
//! a player's requests change only what they may use.

use axcenity_assets::{Assets, Cell, ColumnType, DataTable, data_table_path};
use axcenity_core::items::ItemId;
use axcenity_core::{InstanceId, World};
use axcenity_script::ScriptRuntime;

use super::*;
use crate::handshake::Message;
use crate::replication_tests::{Device, castle, frames, info};
use crate::wire::{WireArg, WireKind, WireMessage};

const SERVER: &str = r#"
local Items = game:GetService("ItemService")
local vault = Instance.new("ItemContainer")
vault.Name = "Vault"
vault.Parent = workspace
Items:Give(vault, "loot:heal", 2)
local hidden = Instance.new("ItemContainer")
hidden.Name = "Hidden"
hidden.Parent = game:GetService("ServerStorage")
Items:Give(hidden, "loot:heal", 4)
local chest = Instance.new("ItemContainer")
chest.Name = "Chest"
chest.Public = true
chest.Parent = workspace
Items:Give(chest, "loot:sword")
game.Players.PlayerAdded:Connect(function(player)
    for _, name in { "Backpack", "Pouch" } do
        local bag = Instance.new("ItemContainer")
        bag.Name = name
        bag.Parent = player
    end
    Items:Give(player.Backpack, "loot:heal", player.UserId == 101 and 3 or 5)
end)
Items.RequestRefused:Connect(function(player, why)
    print("refused", player.UserId, why)
end)
"#;

/// Waits for its Backpack's records, then moves 2 of them into its Pouch.
const CLIENT: &str = r#"
local Items = game:GetService("ItemService")
local me = game.Players.LocalPlayer
local bag = me:WaitForChild("Backpack")
local pouch = me:WaitForChild("Pouch")
Items.Changed:Connect(function(container)
    print("changed", container.Name, #Items:GetItems(container))
end)
while #Items:GetItems(bag) == 0 do
    task.wait()
end
local first = Items:GetItems(bag)[1]
print("asked", Items:RequestMove(bag, pouch, first.Id, 2))
"#;

fn assets() -> Assets {
    let mut table = DataTable {
        kind: Some("items".into()),
        ..DataTable::default()
    };
    table.add_column("MaxStack", ColumnType::Integer).unwrap();
    let heal = table.add_row("heal", None);
    table
        .set_cell(&heal, "MaxStack", Cell::Integer(10))
        .unwrap();
    table.add_row("sword", None);
    let assets = Assets::new(std::env::temp_dir().join("axcenity-net-item-sync-tests"));
    assets.put_data_table(&data_table_path("loot"), table);
    assets
}

fn server() -> (Device, Client) {
    let castle = castle();
    let mut world = castle.world;
    let mut scripts = axcenity_gameplay::script_runtime();
    scripts.set_assets(assets());
    scripts.set_dedicated();
    scripts.start_script(
        &mut world,
        castle.server_script,
        "scripts/main.server.lua",
        SERVER,
    );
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

fn player(link: Client, user_id: f64, client: &str) -> Device {
    let castle = castle();
    let mut world = castle.world;
    let mut scripts: ScriptRuntime = axcenity_gameplay::script_runtime();
    scripts.set_assets(assets());
    scripts.set_user_id(user_id);
    let mut network = Network::new(info());
    network.set_client_scripts(vec![ScriptCode {
        instance: castle.client_script,
        path: "scripts/items.client.lua".to_owned(),
        source: client.to_owned(),
    }]);
    network.join_through(&mut world, &mut scripts, link, None);
    Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    }
}

/// The server and two players: 101 runs [`CLIENT`], 102 runs nothing.
fn game() -> (Device, Vec<Device>) {
    let (mut server, first) = server();
    let mut players = vec![player(first, 101.0, CLIENT)];
    frames(&mut server, &mut players, 10);
    let link = server.network.connect_loopback().unwrap();
    players.push(player(link, 102.0, ""));
    frames(&mut server, &mut players, 40);
    (server, players)
}

fn player_with(world: &World, user_id: f64) -> InstanceId {
    world
        .get(world.players())
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| {
            world
                .get(id)
                .and_then(|player| player.property("UserId"))
                .and_then(axcenity_core::Value::as_number)
                == Some(user_id)
        })
        .unwrap()
}

fn container(world: &World, parent: InstanceId, name: &str) -> InstanceId {
    world.find_first_child(parent, name).unwrap()
}

fn counts(world: &World, container: InstanceId) -> Vec<u32> {
    world
        .items()
        .records(container)
        .iter()
        .map(|record| record.count)
        .collect()
}

#[test]
fn a_player_gets_their_own_and_public_containers_records_and_their_moves_reach_everyone() {
    let (mut server, mut players) = game();
    let world = &server.world;
    let one = player_with(world, 101.0);
    let two = player_with(world, 102.0);
    let vault = container(world, world.workspace(), "Vault");
    let chest = container(world, world.workspace(), "Chest");
    let hidden = container(world, world.server_storage(), "Hidden");
    let (bag_one, pouch_one) = (
        container(world, one, "Backpack"),
        container(world, one, "Pouch"),
    );
    let bag_two = container(world, two, "Backpack");

    // Player 101 moved 2 of their 3 into their Pouch, on the server too.
    assert!(players[0].said("asked true"), "{:?}", players[0].output);
    assert_eq!(
        counts(&server.world, bag_one),
        vec![1],
        "{:?}",
        server.output
    );
    assert_eq!(counts(&server.world, pouch_one), vec![2]);

    // Each device has its own containers and the Chest, as the server has
    // them; the Vault (no one's) and another player's Backpack it has as
    // Instances, empty; the Hidden one not at all.
    for (device, own, other) in [(&players[0], one, bag_two), (&players[1], two, bag_one)] {
        let world = &device.world;
        let bag = container(world, own, "Backpack");
        assert_eq!(
            world.items().records(bag),
            server.world.items().records(bag)
        );
        assert_eq!(counts(world, chest), vec![1]);
        assert!(world.contains(vault) && world.items().records(vault).is_empty());
        assert!(world.contains(other) && world.items().records(other).is_empty());
        assert!(!world.contains(hidden) && world.items().records(hidden).is_empty());
    }
    assert_eq!(counts(&players[0].world, pouch_one), vec![2]);
    // `Changed` fired on the device as the records arrived.
    assert!(
        players[0].said("changed Pouch 1"),
        "{:?}",
        players[0].output
    );

    // A modified device asks to take 102's items, and the Vault's, and to
    // move the Hidden ones: nothing changes, and the server says why.
    let before = server.world.items().clone();
    let forged = |from: InstanceId, id: u64| Message::Remote {
        message: WireMessage {
            remote: from.to_bits(),
            player: two.to_bits(),
            kind: WireKind::Request {
                name: "ItemService.Move".to_owned(),
            },
            args: vec![
                WireArg::Instance(bag_one.to_bits()),
                WireArg::Integer(id as i64),
            ],
        },
    };
    let theirs = server.world.items().records(bag_two)[0].id;
    let vaults = server.world.items().records(vault)[0].id;
    let hiddens = server.world.items().records(hidden)[0].id;
    for (from, id) in [(bag_two, theirs), (vault, vaults), (hidden, hiddens)] {
        players[0]
            .network
            .send_raw_reliable(forged(from, id.0).to_bytes());
    }
    // And a split of its own with no count, and a name no system knows.
    let bad = Message::Remote {
        message: WireMessage {
            remote: bag_one.to_bits(),
            player: 0,
            kind: WireKind::Request {
                name: "ItemService.Split".to_owned(),
            },
            args: vec![WireArg::Integer(ItemId(1).0 as i64)],
        },
    };
    players[0].network.send_raw_reliable(bad.to_bytes());
    frames(&mut server, &mut players, 10);
    assert_eq!(
        server.world.items().totals(),
        before.totals(),
        "{:?}",
        server.output
    );
    assert_eq!(
        server.world.items().records(bag_two),
        before.records(bag_two)
    );
    assert!(
        server.said("refused 101 Backpack isn't yours"),
        "{:?}",
        server.output
    );
    assert!(
        server.said("refused 101 Vault isn't yours"),
        "{:?}",
        server.output
    );
    assert_eq!(server.world.items().records(hidden), before.records(hidden));
    assert_eq!(
        server.world.items().records(bag_one),
        before.records(bag_one)
    );
}

#[test]
fn a_container_that_stops_being_public_empties_on_players_devices() {
    let (mut server, mut players) = game();
    let chest = container(&server.world, server.world.workspace(), "Chest");
    assert_eq!(
        counts(&players[1].world, chest),
        vec![1],
        "{:?}",
        server.output
    );
    server
        .world
        .set_property(chest, "Public", axcenity_core::Value::Bool(false))
        .unwrap();
    frames(&mut server, &mut players, 10);
    assert!(players[1].world.items().records(chest).is_empty());
    assert_eq!(counts(&server.world, chest), vec![1]);
}
