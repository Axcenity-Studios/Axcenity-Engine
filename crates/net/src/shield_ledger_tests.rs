//! Shield Phase 2c, written before the code: a game whose Script trusts
//! what a device says ("collect 1000000", "copy my sword") has its
//! currencies held to the limits in `shield.json` and its copied items
//! removed, and the player who gained is flagged with evidence.

use axcenity_core::{InstanceId, Value, World};

use crate::multiplayer_tests::{game, policy, saw, shield_event};
use crate::replication_tests::{Device, frames};

/// A game that believes its players: `Shout("collect", n)` adds n Coins
/// (a Value in the scoreboard), `Shout("gems", n)` n Gems (a Player
/// attribute), `Shout("copy")` copies the player's sword, and
/// `Shout("give")`/`Shout("remake")` hand it to the other player, moved
/// or remade.
const TRUSTING_SERVER: &str = r#"
local Players = game.Players
Players.PlayerAdded:Connect(function(player)
    local board = Instance.new("Folder")
    board.Name = "scoreboard"
    local coins = Instance.new("IntValue")
    coins.Name = "Coins"
    coins.Parent = board
    board.Parent = player
    player:SetAttribute("Gems", 0)
    local bag = Instance.new("Folder")
    bag.Name = "Bag"
    bag.Parent = player
    local sword = Instance.new("Tool")
    sword.Name = "Sword"
    sword:SetAttribute("Serial", "sword-" .. player.UserId)
    sword.Parent = bag
end)
local function other(player)
    for _, someone in Players:GetPlayers() do
        if someone ~= player then
            return someone
        end
    end
end
game.ReplicatedStorage.Shout.OnServerEvent:Connect(function(player, what, amount)
    if what == "collect" then
        player.scoreboard.Coins.Value += amount
    elseif what == "gems" then
        player:SetAttribute("Gems", player:GetAttribute("Gems") + amount)
    elseif what == "copy" then
        player.Bag.Sword:Clone().Parent = player.Bag
    elseif what == "give" then
        player.Bag.Sword.Parent = other(player).Bag
    elseif what == "remake" then
        local sword = player.Bag.Sword
        local made = sword:Clone()
        sword:Destroy()
        made.Parent = other(player).Bag
    end
end)
Players.PlayerFlagged:Connect(function(player, reason)
    print("flagged", player.Name, reason)
end)
"#;

/// Player (user 1) collects a coin every half second; Player2 (user 2)
/// says it collected a million, and then its gems and sword the same way.
const COLLECTING_CLIENT: &str = r#"
local Shout = game.ReplicatedStorage.Shout
local me = game.Players.LocalPlayer
task.wait(0.5)
if me.UserId == 1 then
    while true do
        Shout:FireServer("collect", 1)
        task.wait(0.5)
    end
else
    while true do
        Shout:FireServer("collect", 1000000)
        Shout:FireServer("gems", 1000)
        task.wait(0.25)
    end
end
"#;

/// The ledger the tests run under: Coins grow by 60 a minute, Gems are
/// at most 50, swords are told apart by `Serial`, and balances settle a
/// fifth of a second after they show.
const LEDGER: &str = r#"{ "format_version": 1, "ledger": {
    "currencies": { "Coins": { "max_gain_per_minute": 60 }, "Gems": { "max": 50 } },
    "item_id_attribute": "Serial",
    "starting_seconds": 0.2
} }"#;

fn player(world: &World, name: &str) -> InstanceId {
    world
        .find_first_child(world.players(), name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn coins(device: &Device, name: &str) -> f64 {
    let world = &device.world;
    let board = world
        .find_first_child(player(world, name), "scoreboard")
        .unwrap();
    let coins = world.find_first_child(board, "Coins").unwrap();
    world
        .get(coins)
        .and_then(|c| c.property("Value"))
        .and_then(Value::as_number)
        .unwrap()
}

fn gems(device: &Device, name: &str) -> f64 {
    let world = &device.world;
    world
        .get(player(world, name))
        .and_then(|p| p.attribute("Gems"))
        .and_then(Value::as_number)
        .unwrap()
}

fn swords(device: &Device, name: &str) -> Vec<InstanceId> {
    let world = &device.world;
    let bag = world.find_first_child(player(world, name), "Bag").unwrap();
    world.get(bag).unwrap().children().to_vec()
}

/// A trusting game with two players running `client`, under [`LEDGER`].
fn trusting_game(client: &str) -> (Device, Vec<Device>) {
    let (mut server, mut players) = game(TRUSTING_SERVER, client, &[1.0, 2.0], None);
    server.network.set_shield_policy(policy(LEDGER));
    frames(&mut server, &mut players, 1);
    (server, players)
}

#[test]
fn a_forged_gain_is_held_to_the_games_rate_and_flagged_while_honest_gains_pass() {
    let (mut server, mut players) = trusting_game(COLLECTING_CLIENT);
    frames(&mut server, &mut players, 150);
    // About 2 seconds of collecting: a coin each half second is kept.
    let honest = coins(&server, "Player");
    assert!((3.0..=5.0).contains(&honest), "{honest}");
    // The million is held to a minute's 60 and what came back since.
    let forged = coins(&server, "Player2");
    assert!((60.0..64.0).contains(&forged), "{forged}");
    // Gems past the most are held to it.
    assert_eq!(gems(&server, "Player2"), 50.0);
    // The player's device never kept the forged balance either.
    assert_eq!(coins(&players[1], "Player2"), forged);
    assert!(
        saw(
            &server,
            "flagged Player2 gained currency faster than the game allows"
        ),
        "{:?}",
        server.output
    );
    assert!(!saw(&server, "flagged Player "), "{:?}", server.output);
    let event = shield_event(&server, "net.ledger.gain").expect("kept as evidence");
    assert_eq!(event.player.name, "Player2");
    assert_eq!(event.category, axcenity_shield::Category::Economy);
    let seen = event.observed.as_ref().unwrap();
    assert!(seen.observed >= 999_000.0, "{seen:?}");
    // Flags come at most once a second for each reason, about two by now.
    let gains = server
        .network
        .shield()
        .evidence()
        .recent()
        .filter(|event| event.rule.name == "net.ledger.gain")
        .count();
    assert!((1..=3).contains(&gains), "{gains}");
}

#[test]
fn without_a_ledger_a_games_balances_are_its_own() {
    // Standard: what the engine did before Shield.
    let (mut server, mut players) = game(TRUSTING_SERVER, COLLECTING_CLIENT, &[1.0, 2.0], None);
    frames(&mut server, &mut players, 60);
    assert!(coins(&server, "Player2") >= 1_000_000.0);
    assert_eq!(server.network.flag_count(), 0);
}

#[test]
fn a_gain_the_game_allows_passes_once() {
    const BUYING_CLIENT: &str = r#"
local me = game.Players.LocalPlayer
if me.UserId == 2 then
    task.wait(0.5)
    game.ReplicatedStorage.Shout:FireServer("collect", 500)
end
"#;
    let (mut server, mut players) = trusting_game(BUYING_CLIENT);
    frames(&mut server, &mut players, 15);
    // The game sold Player2 500 coins.
    let buyer = player(&server.world, "Player2");
    server
        .network
        .allow_gain(&server.world, buyer, "Coins", 500.0, 5.0)
        .unwrap();
    frames(&mut server, &mut players, 45);
    assert_eq!(coins(&server, "Player2"), 500.0);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.output);
    assert!(shield_event(&server, axcenity_shield::ALLOW_GAIN).is_some());
    // Checked like any exception: only Players, only named currencies.
    let workspace = server.world.workspace();
    assert!(
        server
            .network
            .allow_gain(&server.world, workspace, "Coins", 1.0, 1.0)
            .is_err()
    );
    assert!(
        server
            .network
            .allow_gain(&server.world, buyer, "Gold", 1.0, 1.0)
            .is_err()
    );
}

#[test]
fn a_copied_item_is_removed_and_its_holder_flagged() {
    const COPYING_CLIENT: &str = r#"
local me = game.Players.LocalPlayer
if me.UserId == 2 then
    task.wait(0.5)
    game.ReplicatedStorage.Shout:FireServer("copy")
end
"#;
    let (mut server, mut players) = trusting_game(COPYING_CLIENT);
    let sword = swords(&server, "Player2");
    assert_eq!(sword.len(), 1);
    frames(&mut server, &mut players, 60);
    // The copy is gone; the sword held before stays.
    assert_eq!(swords(&server, "Player2"), sword);
    assert!(
        saw(
            &server,
            "flagged Player2 held a copy of an item that already exists"
        ),
        "{:?}",
        server.output
    );
    let event = shield_event(&server, "net.ledger.duplicate").expect("kept as evidence");
    assert_eq!(event.category, axcenity_shield::Category::Inventory);
    assert_eq!(
        event.context.get("item"),
        Some(&axcenity_shield::EvidenceValue::Text("sword-2".to_owned()))
    );
    assert_eq!(server.network.flag_count(), 1);
}

#[test]
fn an_item_handed_on_or_remade_isnt_a_copy() {
    const TRADING_CLIENT: &str = r#"
local me = game.Players.LocalPlayer
task.wait(0.5)
if me.UserId == 1 then
    game.ReplicatedStorage.Shout:FireServer("give")
else
    game.ReplicatedStorage.Shout:FireServer("remake")
end
"#;
    let (mut server, mut players) = trusting_game(TRADING_CLIENT);
    frames(&mut server, &mut players, 60);
    // Each now holds the other's sword, and nobody was flagged.
    assert_eq!(swords(&server, "Player").len(), 1);
    assert_eq!(swords(&server, "Player2").len(), 1);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.output);
}
