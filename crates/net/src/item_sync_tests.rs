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
    table.add_column("EquipSlot", ColumnType::String).unwrap();
    let sword = table.add_row("sword", None);
    table
        .set_cell(&sword, "EquipSlot", Cell::Text("MainHand".into()))
        .unwrap();
    let assets = Assets::new(std::env::temp_dir().join("axcenity-net-item-sync-tests"));
    assets.put_data_table(&data_table_path("loot"), table);
    assets
}

fn server() -> (Device, Client) {
    server_with(SERVER, |_| {}, None)
}

fn server_with(
    source: &str,
    setup: impl FnOnce(&mut World),
    saves: Option<std::path::PathBuf>,
) -> (Device, Client) {
    let castle = castle();
    let mut world = castle.world;
    setup(&mut world);
    let mut scripts = axcenity_gameplay::script_runtime();
    scripts.set_assets(assets());
    scripts.set_dedicated();
    scripts.set_save_folder(saves);
    scripts.start_script(
        &mut world,
        castle.server_script,
        "scripts/main.server.lua",
        source,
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

/// Gives each player who joins with an empty Backpack their starting
/// potions: 3 for 101, 5 for anyone else.
const KEPT: &str = r#"
local Items = game:GetService("ItemService")
game.Players.PlayerAdded:Connect(function(player)
    local had = Items:Count(player.Backpack, "loot:heal")
    print("joined", player.UserId, had)
    if had == 0 then
        Items:Give(player.Backpack, "loot:heal", player.UserId == 101 and 3 or 5)
    end
end)
"#;

/// The server, saving in `saves`, and players 101 and 102.
fn kept_game(saves: &std::path::Path) -> (Device, Vec<Device>) {
    let setup = |world: &mut World| {
        let backpack = world
            .create(axcenity_core::ClassName::ItemContainer)
            .unwrap();
        world.set_name(backpack, "Backpack").unwrap();
        world
            .set_property(backpack, "SaveWithPlayer", axcenity_core::Value::Bool(true))
            .unwrap();
        world
            .set_parent(backpack, Some(world.starter_player()))
            .unwrap();
    };
    let (mut server, first) = server_with(KEPT, setup, Some(saves.to_path_buf()));
    let mut players = vec![player(first, 101.0, "")];
    frames(&mut server, &mut players, 10);
    let link = server.network.connect_loopback().unwrap();
    players.push(player(link, 102.0, ""));
    frames(&mut server, &mut players, 40);
    (server, players)
}

#[test]
fn two_players_items_come_back_after_the_server_restarts() {
    let saves = std::env::temp_dir().join(format!(
        "axcenity-net-kept-items-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&saves);
    {
        let (mut server, mut players) = kept_game(&saves);
        assert!(server.said("joined 101 0"), "{:?}", server.output);
        assert!(server.said("joined 102 0"), "{:?}", server.output);
        // 101 moves 2 of their 3 into nothing they keep: a Take, as a
        // Script would after a sale.
        server
            .scripts
            .run_console_lua(
                &mut server.world,
                r#"local p = game.Players:GetPlayers()[1]
                game:GetService("ItemService"):Take(p.Backpack, "loot:heal", 2)"#,
            )
            .unwrap();
        frames(&mut server, &mut players, 70);
        let one = player_with(&server.world, 101.0);
        let bag = container(&server.world, one, "Backpack");
        assert_eq!(counts(&server.world, bag), vec![1], "{:?}", server.output);
        // Their device has their own.
        assert_eq!(counts(&players[0].world, bag), vec![1]);
    }
    // A new run of the server: each gets back what they had.
    let (server, players) = kept_game(&saves);
    assert!(server.said("joined 101 1"), "{:?}", server.output);
    assert!(server.said("joined 102 5"), "{:?}", server.output);
    for (device, user, count) in [(&players[0], 101.0, 1), (&players[1], 102.0, 5)] {
        let me = player_with(&device.world, user);
        let bag = container(&device.world, me, "Backpack");
        assert_eq!(counts(&device.world, bag), vec![count]);
    }
    let _ = std::fs::remove_dir_all(&saves);
}

#[test]
fn a_dropped_item_reaches_every_device_and_a_pickup_from_out_of_reach_is_refused() {
    let (mut server, mut players) = game();
    server
        .scripts
        .run_console_lua(
            &mut server.world,
            r#"local Items = game:GetService("ItemService")
            Items:Drop(workspace.Vault, Items:GetItems(workspace.Vault)[1].Id, 1, Vector3.new(0, 5, 0))"#,
        )
        .unwrap();
    frames(&mut server, &mut players, 10);
    let model = server
        .world
        .find_first_child(server.world.workspace(), "heal")
        .expect("dropped");
    let item = container(&server.world, model, "WorldItem");
    for device in &players {
        assert_eq!(counts(&device.world, item), vec![1]);
    }
    // 102's device asks to pick it up; their Player has no character to
    // reach it with.
    let me = player_with(&players[1].world, 102.0);
    let ask = Message::Remote {
        message: WireMessage {
            remote: model.to_bits(),
            player: me.to_bits(),
            kind: WireKind::Request {
                name: "ItemService.Pickup".to_owned(),
            },
            args: Vec::new(),
        },
    };
    players[1].network.send_raw_reliable(ask.to_bytes());
    frames(&mut server, &mut players, 10);
    assert!(
        server.said("refused 102 WorldItem is out of reach"),
        "{:?}",
        server.output
    );
    assert!(server.world.contains(model));
    assert_eq!(counts(&server.world, item), vec![1]);
}

const EQUIPPING: &str = r#"
local Items = game:GetService("ItemService")
game.Players.PlayerAdded:Connect(function(player)
    for _, name in { "Backpack", "Equipment" } do
        local bag = Instance.new("ItemContainer")
        bag.Name = name
        if name == "Equipment" then
            bag.EquipmentSlots = "MainHand"
        end
        bag.Parent = player
    end
    Items:Give(player.Backpack, "loot:sword")
end)
Items.RequestRefused:Connect(function(player, why)
    print("refused", player.UserId, why)
end)
"#;

/// Waits for its sword, then asks to equip it.
const EQUIP: &str = r#"
local Items = game:GetService("ItemService")
local me = game.Players.LocalPlayer
local bag = me:WaitForChild("Backpack")
local gear = me:WaitForChild("Equipment")
while #Items:GetItems(bag) == 0 do
    task.wait()
end
print("asked", Items:RequestEquip(bag, gear, Items:GetItems(bag)[1].Id))
"#;

#[test]
fn a_player_equips_their_own_items_and_a_forged_equip_or_move_is_refused() {
    let (mut server, first) = server_with(EQUIPPING, |_| {}, None);
    let mut players = vec![player(first, 101.0, EQUIP)];
    frames(&mut server, &mut players, 10);
    let link = server.network.connect_loopback().unwrap();
    players.push(player(link, 102.0, ""));
    frames(&mut server, &mut players, 40);
    let one = player_with(&server.world, 101.0);
    let two = player_with(&server.world, 102.0);
    let gear_one = container(&server.world, one, "Equipment");
    let bag_two = container(&server.world, two, "Backpack");
    let gear_two = container(&server.world, two, "Equipment");
    assert_eq!(
        counts(&server.world, gear_one),
        vec![1],
        "{:?}",
        server.output
    );
    // 101's device sees its sword equipped.
    let mine = player_with(&players[0].world, 101.0);
    let mine = container(&players[0].world, mine, "Equipment");
    assert_eq!(counts(&players[0].world, mine), vec![1]);

    // 102's device asks to equip its sword into 101's Equipment, and to
    // move it into its own Equipment past RequestEquip.
    let sword = server.world.items().records(bag_two)[0].id;
    let forged = |name: &str, from: InstanceId, args: Vec<WireArg>| Message::Remote {
        message: WireMessage {
            remote: from.to_bits(),
            player: two.to_bits(),
            kind: WireKind::Request {
                name: name.to_owned(),
            },
            args,
        },
    };
    let before = server.world.items().clone();
    for ask in [
        forged(
            "ItemService.Equip",
            bag_two,
            vec![
                WireArg::Instance(gear_one.to_bits()),
                WireArg::Integer(sword.0 as i64),
            ],
        ),
        forged(
            "ItemService.Move",
            bag_two,
            vec![
                WireArg::Instance(gear_two.to_bits()),
                WireArg::Integer(sword.0 as i64),
            ],
        ),
    ] {
        players[1].network.send_raw_reliable(ask.to_bytes());
    }
    frames(&mut server, &mut players, 10);
    assert_eq!(*server.world.items(), before, "{:?}", server.output);
    assert!(
        server.said("refused 102 Equipment isn't yours"),
        "{:?}",
        server.output
    );
    assert!(
        server.said("refused 102 Equipment is equipment: put items in it with RequestEquip"),
        "{:?}",
        server.output
    );
}

#[test]
fn a_container_a_script_opens_for_a_player_reaches_only_their_device_until_closed() {
    let (mut server, mut players) = game();
    let vault = container(&server.world, server.world.workspace(), "Vault");
    let vault_on = |device: &Device| counts(&device.world, vault);
    assert!(vault_on(&players[0]).is_empty());
    server
        .scripts
        .run_console_lua(
            &mut server.world,
            r#"local Items = game:GetService("ItemService")
            for _, player in game.Players:GetPlayers() do
                if player.UserId == 101 then Items:OpenFor(player, workspace.Vault) end
            end"#,
        )
        .unwrap();
    frames(&mut server, &mut players, 10);
    assert_eq!(vault_on(&players[0]), vec![2]);
    assert!(vault_on(&players[1]).is_empty());
    server
        .scripts
        .run_console_lua(
            &mut server.world,
            r#"local Items = game:GetService("ItemService")
            for _, player in game.Players:GetPlayers() do
                Items:CloseFor(player, workspace.Vault)
            end"#,
        )
        .unwrap();
    frames(&mut server, &mut players, 10);
    assert!(vault_on(&players[0]).is_empty());
}
