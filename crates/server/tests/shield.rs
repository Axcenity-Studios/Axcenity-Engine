//! Axcenity Shield Phase 1 (ADR-0057): the dedicated server reads the
//! game's `shield.json`, and one that doesn't read stops it rather than
//! quietly running with the Standard profile.

mod common;

use std::io::Write;
use std::process::Command;

use common::{bots, copy_folder, example, finish, fresh_saves, scratch, server_with};

/// Every file under `folder` whose name `wanted` takes.
fn files_in(folder: &std::path::Path, wanted: &dyn Fn(&str) -> bool) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_in(&path, wanted));
        } else if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(wanted)
        {
            found.push(path);
        }
    }
    found
}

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
/// players play on unflagged. Every flag is in the session's evidence
/// file with the forger's climbing risk score, which the console's
/// `shield` shows (Phase 5).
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
    let saves = fresh_saves();
    let mut server = server_with(game, 0, &[], &[("AXCENITY_SAVE_DIR", saves.as_path())]);
    server.wait_for("Shield evidence goes to", 10);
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
    // The console shows the session's flags and the forger's score.
    let mut input = server.process.0.stdin.take().unwrap();
    writeln!(input, "shield").unwrap();
    server.wait_for_all(&["Shield: Standard profile", "flag(s) this session"], 10);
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
    // The session's evidence file has every flag, the forger's score
    // climbing with them, and nothing about the honest players.
    let files = files_in(&saves, &|name| {
        name.starts_with("shield-") && name.ends_with(".jsonl")
    });
    assert_eq!(files.len(), 1, "{files:?}");
    let events: Vec<axcenity_net::shield::SecurityEvent> = std::fs::read_to_string(&files[0])
        .unwrap()
        .lines()
        .map(|line| axcenity_net::shield::SecurityEvent::from_json(line).unwrap())
        .collect();
    let flags: Vec<_> = events
        .iter()
        .filter(|event| event.score.is_some())
        .collect();
    assert!(flags.len() >= 5, "{events:?}");
    assert!(flags.iter().all(|event| event.player.user_id == 9800));
    assert!(
        flags
            .iter()
            .any(|event| event.rule.name.starts_with("net.ledger.")),
        "{flags:?}"
    );
    let scores: Vec<f64> = flags.iter().filter_map(|event| event.score).collect();
    assert!(
        scores.windows(2).all(|pair| pair[1] > pair[0]),
        "{scores:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&saves);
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
            "Shield's Strict profile: refusing unsecured joins from outside the local network, refusing players whose identity nothing proved, moving players' characters on the server, refusing players whose game content isn't the server's",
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

/// Records a match with ReplayService, then stops.
const RECORDER: &str = r#"
local ReplayService = game:GetService("ReplayService")
ReplayService:StartRecording()
task.wait(9)
ReplayService:StopRecording("match")
print("recorded the match")
"#;

/// The line `--shield-replay` printed for UserId `user`.
fn line_for(said: &str, user: u64) -> String {
    said.lines()
        .find(|line| line.contains(&format!("(UserId {user})")))
        .unwrap_or_else(|| panic!("no line for {user}: {said}"))
        .to_owned()
}

/// How many of UserId `user`'s moves `--shield-replay` refused, and its
/// line.
fn refused_for(said: &str, user: u64) -> (usize, String) {
    let line = line_for(said, user);
    let refused = line
        .split(" moves checked, ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{line}"));
    (refused, line)
}

/// Shield Phase 5's replay harness: a match recorded on a server whose
/// game lets characters go 4 times as far as they may, with a flying
/// modified client and an honest bot, checked again under the Standard
/// profile with `--shield-replay`: Standard would have flagged and kicked
/// the cheat, and refused none of the honest player's moves.
#[test]
fn a_recorded_match_shows_what_a_stricter_shield_json_would_have_refused() {
    let folder = scratch("shield-replay");
    let game = folder.join("spawn");
    copy_folder(std::path::Path::new(&example("spawn")), &game);
    std::fs::write(game.join("scripts/record.server.lua"), RECORDER).unwrap();
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "movement": { "speed_tolerance": 4, "strikes": 10000 } }"#,
    )
    .unwrap();
    let standard = folder.join("standard.json");
    std::fs::write(&standard, r#"{ "format_version": 1 }"#).unwrap();
    let game = game.to_str().unwrap();
    let saves = fresh_saves();
    let server = server_with(game, 0, &[], &[("AXCENITY_SAVE_DIR", saves.as_path())]);
    let honest_report = folder.join("honest.jsonl");
    let honest = bots(
        game,
        server.port,
        &honest_report,
        &["--count", "1", "--seconds", "8", "--user-id", "9700"],
    );
    let cheat_report = folder.join("flyer.jsonl");
    let flyer = bots(
        game,
        server.port,
        &cheat_report,
        &[
            "--cheat",
            "fly",
            "--count",
            "1",
            "--seconds",
            "8",
            "--user-id",
            "9800",
        ],
    );
    let said = server.wait_for("recorded the match", 40);
    let _ = finish(flyer, &cheat_report);
    let _ = finish(honest, &honest_report);
    // Saved at the end of the frame that stopped it.
    let start = std::time::Instant::now();
    let replays = loop {
        let replays = files_in(&saves, &|name| name == "match.replay");
        if !replays.is_empty() || start.elapsed() > std::time::Duration::from_secs(10) {
            break replays;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    assert_eq!(replays.len(), 1, "{said:?}");
    drop(server);
    let check = |policy: Option<&std::path::Path>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_axcenity-server"));
        command
            .arg(game)
            .arg("--shield-replay")
            .arg(&replays[0])
            .env("AXCENITY_SAVE_DIR", fresh_saves());
        if let Some(policy) = policy {
            command.arg("--shield-policy").arg(policy);
        }
        let output = command.output().expect("the server runs");
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(
            output.status.success(),
            "{said}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        said
    };
    let under_standard = check(Some(&standard));
    assert!(
        under_standard.contains("Shield replay check:")
            && under_standard.contains("under the Standard profile"),
        "{under_standard}"
    );
    let (flyer_refused, line) = refused_for(&under_standard, 9800);
    assert!(flyer_refused > 20, "{line}");
    let line = line_for(&under_standard, 9800);
    assert!(line.contains("kept its character in the air"), "{line}");
    let (honest_refused, line) = refused_for(&under_standard, 9700);
    assert_eq!(honest_refused, 0, "{line}");
    // Standard would have flagged it five times and kicked it.
    assert!(
        line_for(&under_standard, 9800).contains("5 flag(s), kicked at"),
        "{under_standard}"
    );
    // The game's own policy refused its flight too (the server held it
    // where it last allowed), but with 10,000 strikes never flagged it.
    let as_recorded = check(None);
    let (refused, _) = refused_for(&as_recorded, 9800);
    assert!(refused > 20, "{as_recorded}");
    let line = line_for(&as_recorded, 9800);
    assert!(
        line.contains(" 0 flag(s)") && !line.contains("kicked"),
        "{line}"
    );
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&saves);
}

/// Shield Phase 6: a game's enforcement ladder warns a bot that forges
/// gains and copies, then bans it; its rejoin is refused with why, the
/// ban is on file across a restart, the console lists it, shows the
/// player's history and lifts it with a reason, and two honest players
/// play on untouched.
#[test]
fn a_forger_is_warned_then_banned_its_rejoin_refused_and_the_ban_kept_across_a_restart() {
    let folder = scratch("shield-bans");
    let game = folder.join("spawn");
    copy_folder(std::path::Path::new(&example("spawn")), &game);
    std::fs::write(game.join("scripts/shop.server.lua"), TRUSTING_SHOP).unwrap();
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1,
            "ledger": {
                "currencies": { "Coins": { "max_gain_per_minute": 120 } },
                "item_id_attribute": "Serial"
            },
            "enforcement": { "kick_after_flags": 0, "steps": [
                { "flags": 2, "action": "warn", "message": "Stop forging coins." },
                { "flags": 4, "action": "ban", "days": 1 }
            ] } }"#,
    )
    .unwrap();
    let game = game.to_str().unwrap();
    let saves = fresh_saves();
    let env = [("AXCENITY_SAVE_DIR", saves.as_path())];
    let mut server = server_with(game, 0, &[], &env);
    server.wait_for("Shield: no bans in force", 10);
    let honest_report = folder.join("honest.jsonl");
    let honest = bots(
        game,
        server.port,
        &honest_report,
        &["--count", "2", "--seconds", "20", "--user-id", "9700"],
    );
    // Its key is kept, so a later run is the same player.
    let keys = folder.join("keys");
    let keys = keys.to_str().unwrap();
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
            "--key-folder",
            keys,
        ],
    );
    server.wait_for_all(&["Shield warned Bot1", "Shield banned Bot1"], 40);
    let (_, summary) = finish(rejoiner, &cheat_report);
    let ended = summary["ended"].as_object().unwrap();
    assert!(ended.keys().any(|why| why.contains("banned")), "{summary}");
    // Back with the same key: refused at the door, with why.
    let again_report = folder.join("again.jsonl");
    let again = bots(
        game,
        server.port,
        &again_report,
        &[
            "--count",
            "1",
            "--seconds",
            "5",
            "--user-id",
            "9800",
            "--key-folder",
            keys,
        ],
    );
    server.wait_for_all(&["Refused Bot1", "banned (ban 1)"], 20);
    let (_, summary) = finish(again, &again_report);
    assert_eq!(summary["joined"], 0, "{summary}");
    let ended = summary["ended"].as_object().unwrap();
    assert!(
        ended.keys().any(|why| why.contains("You're banned")),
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
    let mut input = server.process.0.stdin.take().unwrap();
    writeln!(input, "bans").unwrap();
    writeln!(input, "history 9800").unwrap();
    server.wait_for_all(&["Ban 1:", "UserId 9800", "1 ban(s)"], 10);
    writeln!(input, "quit").unwrap();
    let _ = server.process.0.wait();
    // The ban file is beside the saves, and a restarted server reads it.
    let files = files_in(&saves, &|name| name == axcenity_net::shield::BAN_FILE);
    assert_eq!(files.len(), 1, "{files:?}");
    let mut server = server_with(game, 0, &[], &env);
    server.wait_for("Shield: 1 ban in force", 10);
    let mut input = server.process.0.stdin.take().unwrap();
    writeln!(input, "unban 1").unwrap();
    server.wait_for("needs a reason", 10);
    writeln!(input, "unban 1 checked the evidence: a test bot").unwrap();
    server.wait_for("Lifted ban 1", 10);
    writeln!(input, "bans").unwrap();
    server.wait_for("No bans in force", 10);
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&saves);
}

/// Shield Phase 7: under Strict, a bot whose device runs an edited copy
/// of the game (it sends another content hash) is refused at the door with
/// why, while bots running the game as it is join; the server says which
/// build it serves.
#[test]
fn under_strict_a_bot_running_an_edited_game_is_refused_and_the_game_as_built_joins() {
    let folder = scratch("shield-content");
    let game = folder.join("spawn");
    copy_folder(std::path::Path::new(&example("spawn")), &game);
    std::fs::write(
        game.join("shield.json"),
        r#"{ "format_version": 1, "profile": "Strict" }"#,
    )
    .unwrap();
    let content = axcenity_project::content_hash(&game).unwrap();
    let game = game.to_str().unwrap();
    let run = server_with(game, 0, &[], &[]);
    let honest_report = folder.join("honest.jsonl");
    let honest = bots(
        game,
        run.port,
        &honest_report,
        &["--count", "1", "--seconds", "5", "--user-id", "9700"],
    );
    let edited_report = folder.join("edited.jsonl");
    let edited = bots(
        game,
        run.port,
        &edited_report,
        &[
            "--count",
            "1",
            "--seconds",
            "4",
            "--idle",
            "--user-id",
            "9750",
            "--cheat",
            "content",
        ],
    );
    let said = run.wait_for_all(
        &[
            &format!("Shield: game content {}, not signed", &content[..16]),
            "refusing players whose game content isn't the server's",
            "Refused Bot1",
            "their game's files aren't the server's (an edited copy or another build) (Shield's matching_content)",
        ],
        30,
    );
    let (ok, summary) = finish(honest, &honest_report);
    assert!(ok, "{summary}");
    assert_eq!(summary["joined"], 1, "{summary}");
    let (ok, summary) = finish(edited, &edited_report);
    assert!(!ok, "a refused bot fails its run: {summary}");
    assert_eq!(summary["joined"], 0, "{summary}");
    assert!(
        summary["ended"]
            .as_object()
            .unwrap()
            .keys()
            .any(|why| why.contains("Download the game again")),
        "its device says why: {summary}"
    );
    assert_eq!(
        said.iter()
            .filter(|line| line.contains("Refused Bot1"))
            .count(),
        1,
        "only the edited copy: {said:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// What the server says when it won't start, within 30 seconds.
fn refuses_to_start(game: &std::path::Path, arguments: &[&str]) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_axcenity-server"))
        .arg(game)
        .args(["--port", "0", "--no-port-map"])
        .args(arguments)
        .env("AXCENITY_SAVE_DIR", fresh_saves())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the server runs");
    let start = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > std::time::Duration::from_secs(30) {
            let _ = child.kill();
            panic!("the server started when it shouldn't have");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Shield Phase 7: a game signed with a developer key (as Build Game
/// does) is served under `--require-signed-by` that key; the same game
/// with a script edited after signing, an unsigned one, and one signed by
/// another key are not, each with why.
#[test]
fn a_server_requiring_a_developer_signature_serves_only_the_game_that_key_signed() {
    let folder = scratch("shield-signed");
    let project = folder.join("part");
    copy_folder(std::path::Path::new(&example("part")), &project);
    let key = axcenity_net::DeveloperKey::load_or_create(&folder.join("keys")).unwrap();
    let other = axcenity_net::DeveloperKey::load_or_create(&folder.join("other-keys")).unwrap();
    let pack = |project: &std::path::Path, key: Option<&axcenity_net::DeveloperKey>, name: &str| {
        let mut game = axcenity_project::pack_game(project).unwrap();
        if let Some(key) = key {
            let content = axcenity_project::content_hash(project).unwrap();
            axcenity_project::add_to_game(
                &mut game,
                axcenity_net::SIGNATURE_FILE,
                &key.sign(&content),
            )
            .unwrap();
        }
        let path = folder.join(name);
        std::fs::write(&path, game).unwrap();
        path
    };
    let signed = pack(&project, Some(&key), "signed.axgame");
    let unsigned = pack(&project, None, "unsigned.axgame");
    let by_other = pack(&project, Some(&other), "other.axgame");
    let fingerprint = key.fingerprint();

    let run = server_with(
        signed.to_str().unwrap(),
        0,
        &["--require-signed-by", &fingerprint],
        &[],
    );
    assert!(
        run.early
            .iter()
            .any(|line| line.contains(&format!("signed by developer key {fingerprint}"))),
        "{:?}",
        run.early
    );
    drop(run);

    // Signed, then a script edited: the signature no longer holds.
    let unpacked = folder.join("tampered");
    axcenity_project::unpack_game(&std::fs::read(&signed).unwrap(), &unpacked).unwrap();
    let script = std::fs::read_dir(unpacked.join("scripts"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|e| e == "lua"))
        .unwrap();
    let mut text = std::fs::read_to_string(&script).unwrap();
    text.push_str("\nprint('edited')\n");
    std::fs::write(&script, text).unwrap();
    let said = refuses_to_start(&unpacked, &["--require-signed-by", &fingerprint]);
    assert!(said.contains("changed since it was signed"), "{said}");
    let said = refuses_to_start(&unsigned, &["--require-signed-by", &fingerprint]);
    assert!(said.contains("not signed"), "{said}");
    let said = refuses_to_start(&by_other, &["--require-signed-by", &fingerprint]);
    assert!(
        said.contains(&other.fingerprint()),
        "names whose it is: {said}"
    );
    // Without the flag, an edited signed game still runs, and says so.
    let run = server_with(unpacked.to_str().unwrap(), 0, &[], &[]);
    assert!(
        run.early
            .iter()
            .any(|line| line.contains("its signature doesn't hold")),
        "{:?}",
        run.early
    );
    drop(run);
    let _ = std::fs::remove_dir_all(&folder);
}
