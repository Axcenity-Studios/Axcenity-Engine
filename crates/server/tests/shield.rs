//! Axcenity Shield Phase 1 (ADR-0057): the dedicated server reads the
//! game's `shield.json`, and one that doesn't read stops it rather than
//! quietly running with the Standard profile.

mod common;

use std::process::Command;

use common::{bots, copy_folder, example, finish, fresh_saves, scratch, server_with};

#[test]
fn the_server_hosts_under_the_games_shield_profile() {
    let game = scratch("shield-profile").join("part");
    copy_folder(std::path::Path::new(&example("part")), &game);
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "profile": "Basic" }"#,
    )
    .unwrap();
    let run = server_with(game.to_str().unwrap(), 0, &[], &[]);
    assert!(
        run.early
            .iter()
            .any(|line| line.contains("Shield: the game's Basic profile (shield.json)")),
        "{:?}",
        run.early
    );
    // Same names as the engine's: the project packs the file Shield reads.
    assert_eq!(
        axcenity_project::SHIELD_FILE,
        axcenity_net::shield::POLICY_FILE
    );
}

#[test]
fn a_shield_json_that_doesnt_read_stops_the_server_with_why() {
    let game = scratch("shield-typo").join("part");
    copy_folder(std::path::Path::new(&example("part")), &game);
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "enforcment": { "kick_after_flags": 2 } }"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_axcenity-server"))
        .arg(&game)
        .args(["--port", "0", "--no-port-map"])
        .env("AXCENITY_SAVE_DIR", fresh_saves())
        .output()
        .expect("the server runs");
    assert!(!output.status.success());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("enforcment"), "{said}");
}

/// A game whose Scripts believe its players (Shield Phase 2c): `Collect`
/// adds what it's told to Coins, and `Gift` copies the Tool it's given.
const TRUSTING_SHOP: &str = r#"
local Players = game:GetService("Players")
local storage = game:GetService("SharedStorage")
local collect = Instance.new("NetworkEvent")
collect.Name = "Collect"
collect.Parent = storage
local gift = Instance.new("NetworkEvent")
gift.Name = "Gift"
gift.Parent = storage
Players.PlayerAdded:Connect(function(player)
    local bag = Instance.new("Folder")
    bag.Name = "Bag"
    bag.Parent = player
    local sword = Instance.new("Tool")
    sword.Name = "Sword"
    sword:SetAttribute("Serial", "sword-" .. player.UserId)
    sword.Parent = bag
end)
collect.OnServerEvent:Connect(function(player, amount)
    local stats = player:FindFirstChild("scoreboard")
    if stats and type(amount) == "number" then
        stats.Coins.Value += amount
    end
end)
gift.OnServerEvent:Connect(function(player, _, item)
    if typeof(item) == "Instance" and item:IsA("Tool") then
        item:Clone().Parent = item.Parent
    end
end)
"#;

/// A modified client (`--cheat forge`) firing "collect a million" and
/// "copy my sword" at a game that believes it: Shield's ledger holds its
/// Coins to the rate, removes the copies and kicks it, while two honest
/// players play on unflagged.
#[test]
fn a_client_forging_gains_and_copies_is_held_back_and_kicked_while_players_play_on() {
    let folder = scratch("shield-ledger");
    let game = folder.join("spawn");
    copy_folder(std::path::Path::new(&example("spawn")), &game);
    std::fs::write(game.join("scripts/shop.server.lua"), TRUSTING_SHOP).unwrap();
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "ledger": {
            "currencies": { "Coins": { "max_gain_per_minute": 120 } },
            "item_id_attribute": "Serial"
        } }"#,
    )
    .unwrap();
    let game = game.to_str().unwrap();
    let server = server_with(game, 0, &[], &[]);
    let honest_report = folder.join("honest.jsonl");
    let honest = bots(
        game,
        server.port,
        &honest_report,
        &["--count", "2", "--seconds", "20", "--user-id", "9700"],
    );
    let forger_report = folder.join("forger.jsonl");
    let forger = bots(
        game,
        server.port,
        &forger_report,
        &[
            "--cheat",
            "forge",
            "--count",
            "1",
            "--seconds",
            "15",
            "--user-id",
            "9800",
        ],
    );
    server.wait_for_all(
        &[
            "was flagged: their device gained currency faster than the game allows",
            "was flagged: their device held a copy of an item that already exists",
            "flagged 5 times in a minute",
        ],
        40,
    );
    let (_, summary) = finish(forger, &forger_report);
    assert_eq!(summary["joined"], 1, "{summary}");
    let ended = summary["ended"].as_object().unwrap();
    assert!(
        ended
            .keys()
            .any(|why| why.contains("currency") || why.contains("copy")),
        "{summary}"
    );
    let (ok, summary) = finish(honest, &honest_report);
    assert!(ok, "{summary}");
    assert_eq!(summary["connected"], 2, "{summary}");
    assert_eq!(summary["corrections"], 0, "{summary}");
    assert_eq!(
        summary["ended"].as_object().map(|e| e.len()),
        Some(0),
        "{summary}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Shield Phase 3: under the Strict profile a secured server takes bots
/// whose keys prove them and moves their characters itself, while an
/// unsecured one, where nothing can prove a player, refuses a bot with
/// why on both sides and keeps the refusal as evidence that never counts
/// towards a kick.
#[test]
fn under_strict_secured_bots_join_and_an_unsecured_servers_bot_is_refused_with_why() {
    let folder = scratch("shield-strict");
    let game = folder.join("spawn");
    copy_folder(std::path::Path::new(&example("spawn")), &game);
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "profile": "Strict" }"#,
    )
    .unwrap();
    let game = game.to_str().unwrap();

    let secured = server_with(game, 0, &[], &[]);
    let report = folder.join("secured.jsonl");
    let players = bots(
        game,
        secured.port,
        &report,
        &["--count", "2", "--seconds", "6", "--user-id", "9900"],
    );
    secured.wait_for_all(
        &[
            "Shield's Strict profile: refusing unsecured joins from outside the local network, refusing players whose identity nothing proved, moving players' characters on the server",
            "Shield's Strict profile moves players' characters on the server: Players.CharacterAuthority is \"Server\"",
        ],
        30,
    );
    let (ok, summary) = finish(players, &report);
    assert!(ok, "{summary}");
    assert_eq!(summary["joined"], 2, "{summary}");
    assert_eq!(summary["connected"], 2, "{summary}");

    let unsecured = server_with(game, 0, &["--insecure"], &[]);
    let report = folder.join("unsecured.jsonl");
    let refused = bots(
        game,
        unsecured.port,
        &report,
        &[
            "--count",
            "1",
            "--seconds",
            "4",
            "--idle",
            "--user-id",
            "9950",
        ],
    );
    let said = unsecured.wait_for_all(
        &[
            "this server isn't secured, so nothing proves who players are and Shield's Strict profile refuses everyone who joins over the network",
            "Refused Bot1",
            "nothing proved who they are (Shield's verified_identity)",
        ],
        30,
    );
    assert!(
        !said.iter().any(|line| line.contains("Bot1 joined.")),
        "{said:?}"
    );
    let (ok, summary) = finish(refused, &report);
    assert!(!ok, "a refused bot fails its run: {summary}");
    assert_eq!(summary["joined"], 0, "{summary}");
    let ended = summary["ended"].as_object().unwrap();
    assert!(
        ended
            .keys()
            .any(|why| why.contains("only takes players whose identity is proved")),
        "{summary}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Shield Phase 4: a modified client that leaves and joins again every 2
/// seconds, before 5 flags add up, keeps its flags (its key proves it's
/// the same player) and is kicked anyway, while two honest players play
/// on.
#[test]
fn a_client_that_rejoins_to_start_its_count_again_is_kicked_anyway() {
    let folder = scratch("shield-rejoin");
    let game = folder.join("spawn");
    copy_folder(std::path::Path::new(&example("spawn")), &game);
    std::fs::write(game.join("scripts/shop.server.lua"), TRUSTING_SHOP).unwrap();
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "ledger": {
            "currencies": { "Coins": { "max_gain_per_minute": 120 } },
            "item_id_attribute": "Serial"
        } }"#,
    )
    .unwrap();
    let game = game.to_str().unwrap();
    let server = server_with(game, 0, &[], &[]);
    let honest_report = folder.join("honest.jsonl");
    let honest = bots(
        game,
        server.port,
        &honest_report,
        &["--count", "2", "--seconds", "20", "--user-id", "9700"],
    );
    let cheat_report = folder.join("rejoiner.jsonl");
    let rejoiner = bots(
        game,
        server.port,
        &cheat_report,
        &[
            "--cheat",
            "rejoin",
            "--count",
            "1",
            "--seconds",
            "18",
            "--user-id",
            "9800",
        ],
    );
    server.wait_for_all(
        &[
            "flags from their last connection still count",
            "flagged 5 times in a minute",
        ],
        40,
    );
    let (_, summary) = finish(rejoiner, &cheat_report);
    assert!(summary["rejoins"].as_u64() >= Some(1), "{summary}");
    let ended = summary["ended"].as_object().unwrap();
    // Kicked with the last flag's reason.
    assert!(
        ended
            .keys()
            .any(|why| why.contains("currency") || why.contains("copy")),
        "{summary}"
    );
    let (ok, summary) = finish(honest, &honest_report);
    assert!(ok, "{summary}");
    assert_eq!(summary["connected"], 2, "{summary}");
    assert_eq!(
        summary["ended"].as_object().map(|e| e.len()),
        Some(0),
        "{summary}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Shield Phase 4: under Enhanced, an address whose join requests keep
/// being refused (`--flood junk`) is turned away for five minutes, and
/// every refusal is kept as evidence, while players who were already in
/// play on. (This computer is spared unless the test says not to.)
#[test]
fn under_enhanced_a_flood_of_junk_joins_cools_its_address_off_while_players_play_on() {
    let folder = scratch("shield-cool-off");
    let game = folder.join("spawn");
    copy_folder(std::path::Path::new(&example("spawn")), &game);
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "profile": "Enhanced" }"#,
    )
    .unwrap();
    let game = game.to_str().unwrap();
    let server = server_with(
        game,
        0,
        &[],
        &[(
            "AXCENITY_SHIELD_SPARE_THIS_COMPUTER",
            std::path::Path::new("0"),
        )],
    );
    let honest_report = folder.join("honest.jsonl");
    let honest = bots(
        game,
        server.port,
        &honest_report,
        &["--count", "2", "--seconds", "14", "--user-id", "9700"],
    );
    server.wait_for_all(&["Bot1 joined", "Bot2 joined"], 30);
    let flood_report = folder.join("flood.jsonl");
    let flood = bots(
        game,
        server.port,
        &flood_report,
        &["--flood", "junk", "--count", "12", "--seconds", "5"],
    );
    let said = server.wait_for_all(
        &[
            "wasn't a join request",
            "turned 127.0.0.1 away for 300 seconds: 10 join requests from it were refused within 60 seconds",
        ],
        30,
    );
    assert!(
        !said.iter().any(|line| line.contains("Spam1 joined")),
        "{said:?}"
    );
    let _ = finish(flood, &flood_report);
    let (ok, summary) = finish(honest, &honest_report);
    assert!(ok, "{summary}");
    assert_eq!(summary["connected"], 2, "{summary}");
    let _ = std::fs::remove_dir_all(&folder);
}
