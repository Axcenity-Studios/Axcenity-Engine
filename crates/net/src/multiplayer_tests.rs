//! Phase 67: players' saves on the server, chat and kicking, with a
//! dedicated server and players' devices in this process.

use std::path::PathBuf;

use axcenity_script::ScriptRuntime;

use super::*;
use crate::replication_tests::{Device, castle, frames, info};

fn temp_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-net-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// `axcenity-server` with the castle running `server`, saving in `saves`,
/// hosting in memory.
fn server_running(server: &str, saves: Option<PathBuf>) -> (Device, Client) {
    let castle = castle();
    let mut world = castle.world;
    let mut scripts = ScriptRuntime::new();
    scripts.set_dedicated();
    scripts.set_save_folder(saves);
    scripts.start_script(
        &mut world,
        castle.server_script,
        "scripts/main.server.lua",
        server,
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

/// A player's device running `client` as its LocalScript.
pub(crate) fn player_running(link: Client, user_id: f64, client: &str) -> Device {
    let castle = castle();
    let mut world = castle.world;
    let mut scripts = ScriptRuntime::new();
    scripts.set_user_id(user_id);
    let mut network = Network::new(info());
    network.set_client_scripts(vec![ScriptCode {
        instance: castle.client_script,
        path: "scripts/hud.client.lua".to_owned(),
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

/// A server and a player for each of `users`, joined one after another.
pub(crate) fn game(
    server: &str,
    client: &str,
    users: &[f64],
    saves: Option<PathBuf>,
) -> (Device, Vec<Device>) {
    let (mut server, first) = server_running(server, saves);
    let mut first = Some(first);
    let mut players = Vec::new();
    for &user in users {
        let link = match first.take() {
            Some(link) => link,
            None => server.network.connect_loopback().unwrap(),
        };
        players.push(player_running(link, user, client));
        frames(&mut server, &mut players, 10);
    }
    (server, players)
}

const COINS_SERVER: &str = r#"
local SaveService = game:GetService("SaveService")
game.Players.PlayerAdded:Connect(function(player)
    print("joined", player.UserId, SaveService:GetPlayerData(player, "Coins") or 0)
end)
game.ReplicatedStorage.Shout.OnServerEvent:Connect(function(player, coins)
    local had = SaveService:GetPlayerData(player, "Coins") or 0
    SaveService:SetPlayerData(player, "Coins", had + coins)
end)
"#;

const COINS_CLIENT: &str = r#"
local me = game.Players.LocalPlayer
task.wait(0.1)
game.ReplicatedStorage.Shout:FireServer(me.UserId == 101 and 5 or 7)
"#;

#[test]
fn two_players_coins_are_saved_separately_on_the_server_and_come_back_when_each_rejoins() {
    let saves = temp_folder("coins");
    {
        let (mut server, mut players) = game(
            COINS_SERVER,
            COINS_CLIENT,
            &[101.0, 102.0],
            Some(saves.clone()),
        );
        frames(&mut server, &mut players, 30);
        assert!(server.said("joined 101 0"), "{:?}", server.output);
        assert!(server.said("joined 102 0"), "{:?}", server.output);
        // Both leave; what's kept for each is written as they go.
        for player in &mut players {
            player
                .network
                .disconnect(&mut player.world, &mut player.scripts);
        }
        frames(&mut server, &mut players, 10);
        assert!(saves.join("players/101.json").exists());
        assert!(saves.join("players/102.json").exists());
    }
    // Another server, from the same data, and they come back the other
    // way round.
    let (server, _players) = game(COINS_SERVER, "", &[102.0, 101.0], Some(saves.clone()));
    assert!(server.said("joined 102 7"), "{:?}", server.output);
    assert!(server.said("joined 101 5"), "{:?}", server.output);
    let _ = std::fs::remove_dir_all(&saves);
}

const CHAT_SERVER: &str = r#"
local TextChatService = game:GetService("TextChatService")
TextChatService.OnIncomingMessage = function(message)
    if message.Text:find("darn") then
        return nil
    end
    return (message.Text:gsub("hi", "hello"))
end
task.wait(0.5)
TextChatService:DisplaySystemMessage("Welcome to the castle")
"#;

const CHAT_CLIENT: &str = r#"
local TextChatService = game:GetService("TextChatService")
local me = game.Players.LocalPlayer
TextChatService.MessageReceived:Connect(function(message)
    local from = message.Player and message.Player.Name or "system"
    print(me.Name, "got", from, message.Text)
end)
if me.Name == "Player2" then
    task.wait(0.2)
    TextChatService:SendMessage("hi all")
    TextChatService:SendMessage("darn it")
end
"#;

#[test]
fn a_chat_message_from_one_client_reaches_the_others_and_on_incoming_message_can_change_or_drop_it()
{
    let (mut server, mut players) = game(CHAT_SERVER, CHAT_CLIENT, &[1.0, 2.0, 3.0], None);
    frames(&mut server, &mut players, 60);
    for (player, name) in players.iter().zip(["Player", "Player2", "Player3"]) {
        assert!(
            player.said(&format!("{name} got Player2 hello all")),
            "{name}: {:?}",
            player.output
        );
        assert!(
            player.said(&format!("{name} got system Welcome to the castle")),
            "{name}: {:?}",
            player.output
        );
        assert!(
            !player.output.iter().any(|line| line.contains("darn")),
            "dropped: {:?}",
            player.output
        );
        // The chat window shows the same.
        let lines = player.scripts.chat_lines();
        assert!(
            lines
                .iter()
                .any(|line| line.from.as_deref() == Some("Player2") && line.text == "hello all"),
            "{lines:?}"
        );
    }
}

#[test]
fn a_kicked_player_is_told_why_and_leaves_the_game() {
    let client = r#"
game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
    print("failed", reason)
end)
"#;
    let (mut server, mut players) = game("", client, &[1.0, 2.0], None);
    server
        .scripts
        .run_command(&mut server.world, "game.Players.Player2:Kick('Cheating')")
        .unwrap();
    frames(&mut server, &mut players, 90);
    assert!(
        players[1].said("failed Cheating"),
        "{:?}",
        players[1].output
    );
    assert!(
        server.said("Kicked Player2: Cheating"),
        "{:?}",
        server.output
    );
    let names: Vec<String> = server
        .world
        .get(server.world.players())
        .unwrap()
        .children()
        .iter()
        .map(|&id| server.world.get(id).unwrap().name().to_owned())
        .collect();
    assert_eq!(names, ["Player"]);
    assert!(!players[0].said("failed Cheating"));
}

#[test]
fn a_joined_players_console_command_runs_on_the_server_only_when_their_user_id_is_allowed() {
    let server_code = r#"
local ConsoleService = game:GetService("ConsoleService")
ConsoleService.AllowedUserIds = {1}
ConsoleService:RegisterCommand("give", "Gives coins", function(player, amount)
    print("gave", player.Name, amount)
end)
"#;
    let (mut server, mut players) = game(server_code, "", &[1.0, 2.0], None);
    assert!(players[0].network.send_console_command("give 5"));
    assert!(players[1].network.send_console_command("give 9"));
    frames(&mut server, &mut players, 30);
    assert!(server.said("gave Player 5"), "{:?}", server.output);
    assert!(
        !server
            .output
            .iter()
            .any(|line| line.contains("gave Player2")),
        "{:?}",
        server.output
    );
    assert!(
        server.said(
            "warning: Player2 may not run `give 9`: their UserId isn't in ConsoleService.AllowedUserIds"
        ),
        "{:?}",
        server.output
    );
    // Offline, nothing is sent.
    let mut offline = Network::new(GameInfo {
        name: String::new(),
        version: String::new(),
    });
    assert!(!offline.send_console_command("give 1"));
}

/// A modified client (MP3): fires a RemoteEvent ten times a frame, 600 a
/// second, where the server takes 240.
pub(crate) const SPAM_CLIENT: &str = r#"
game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
    print("failed", reason)
end)
while true do
    for _ = 1, 10 do
        game.ReplicatedStorage.Shout:FireServer("spam")
    end
    task.wait()
end
"#;

pub(crate) const COUNTING_SERVER: &str = r#"
local heard = 0
game.ReplicatedStorage.Shout.OnServerEvent:Connect(function()
    heard += 1
    workspace:SetAttribute("Heard", heard)
end)
game.Players.PlayerFlagged:Connect(function(player, reason)
    print("flagged", player.Name, reason)
end)
"#;

pub(crate) fn saw(device: &Device, text: &str) -> bool {
    device.output.iter().any(|line| line.contains(text))
}

/// How many messages the server's script heard.
fn heard(server: &mut Device) -> f64 {
    server
        .scripts
        .run_command(&mut server.world, "print(workspace:GetAttribute('Heard'))")
        .unwrap();
    let output = server.scripts.take_output();
    let text = &output.last().unwrap().text;
    text.parse().unwrap_or_else(|_| panic!("{output:?}"))
}

#[test]
fn a_player_firing_remote_events_too_fast_is_held_to_the_budget_flagged_and_kicked() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    // Two seconds (and the frames joining took): the burst and that long's
    // worth get through.
    frames(&mut server, &mut players, 120);
    let budget = crate::limits::budget(crate::limits::Kind::Remote);
    let got = heard(&mut server);
    assert!(
        got <= budget.burst + 2.25 * budget.per_second,
        "{got} got through"
    );
    assert!(got >= budget.burst, "{got}");
    assert!(
        saw(
            &server,
            "flagged Player fired remote events faster than a game client does"
        ),
        "{:?}",
        server.output
    );
    // Flagged once a second; the fifth in a minute kicks.
    frames(&mut server, &mut players, 360);
    assert!(
        saw(
            &players[0],
            "failed Your device fired remote events faster than a game client does."
        ),
        "{:?}",
        players[0].output
    );
    assert!(
        saw(&server, "Kicked Player: flagged 5 times in a minute"),
        "{:?}",
        server.output
    );
    assert_eq!(server.network.flag_count(), 5);
    // Readiness P1.5: the evidence and the host's log say how fast the
    // device sent (600 a second) against the budget, and the player's
    // chat window says why they're out.
    let event = server
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == "net.rate.remote")
        .expect("kept as evidence");
    let seen = event.observed.as_ref().expect("what it measured");
    assert_eq!(seen.expected, budget.per_second, "{seen:?}");
    assert!((500.0..=700.0).contains(&seen.observed), "{seen:?}");
    assert!(saw(&server, "(measured messages "), "{:?}", server.output);
    assert!(
        players[0].scripts.chat_lines().iter().any(|line| line.from.is_none()
            && line.text
                == "Disconnected: Your device fired remote events faster than a game client does."),
        "{:?}",
        players[0].scripts.chat_lines()
    );
}

#[test]
fn with_kicking_off_a_flagged_player_stays_and_scripts_decide() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    server.network.set_kick_flags(0);
    frames(&mut server, &mut players, 480);
    assert!(server.network.flag_count() >= 5);
    assert!(!saw(&players[0], "failed"), "{:?}", players[0].output);
    assert_eq!(server.network.stats().len(), 1);
}

/// Asks a RemoteFunction the server never answers 40 times at once (EA07-5).
const ASKING_CLIENT: &str = r#"
local ask = game.ReplicatedStorage:WaitForChild("Ask")
for n = 1, 40 do
    task.spawn(function()
        local ok, why = pcall(ask.InvokeServer, ask, n)
        if not ok then
            print("refused", n, why)
        end
    end)
end
"#;

#[test]
fn a_player_whose_questions_pile_up_is_answered_with_errors_and_flagged() {
    let (mut server, mut players) = {
        let (mut server, link) = server_running(COUNTING_SERVER, None);
        let ask = server
            .world
            .create(axcenity_core::ClassName::RemoteFunction)
            .unwrap();
        server.world.set_name(ask, "Ask").unwrap();
        let storage = server.world.replicated_storage();
        server.world.set_parent(ask, Some(storage)).unwrap();
        let mut players = vec![player_running(link, 101.0, ASKING_CLIENT)];
        frames(&mut server, &mut players, 10);
        (server, players)
    };
    frames(&mut server, &mut players, 30);
    assert!(
        saw(
            &server,
            "flagged Player asked a RemoteFunction more questions than a game client does"
        ),
        "{:?}",
        server.output
    );
    assert_eq!(server.network.flag_count(), 1);
    // The 8 oldest get an error back, so the player's scripts stop waiting.
    let refused: Vec<&String> = players[0]
        .output
        .iter()
        .filter(|line| line.contains("refused"))
        .collect();
    assert_eq!(refused.len(), 8, "{:?}", players[0].output);
    assert!(
        refused[0].contains("Ask has no OnServerInvoke, and 32 questions"),
        "{refused:?}"
    );
}

/// Axcenity Shield Phase 1: the same spam under a game's `shield.json`.
pub(crate) fn policy(text: &str) -> axcenity_shield::Policy {
    axcenity_shield::Policy::parse(text).unwrap()
}

#[test]
fn a_games_shield_policy_sets_the_remote_budget_and_when_flags_kick() {
    // A game that fires many NetworkEvents on purpose raises the budget:
    // the same client is never flagged.
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    server.network.set_shield_policy(policy(
        r#"{ "format_version": 1, "network": { "budgets": { "remote": { "per_second": 5000, "burst": 10000 } } } }"#,
    ));
    frames(&mut server, &mut players, 240);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.output);
    assert!(
        heard(&mut server) > 600.0 + 2.25 * 240.0,
        "more than Standard lets through"
    );

    // A strict game kicks at the second flag.
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    server.network.set_shield_policy(policy(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 2 } }"#,
    ));
    frames(&mut server, &mut players, 240);
    assert!(
        saw(&server, "Kicked Player: flagged 2 times in a minute"),
        "{:?}",
        server.output
    );
    assert_eq!(server.network.flag_count(), 2);
}

#[test]
fn every_flag_is_kept_as_shield_evidence_with_its_rule_and_player() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    frames(&mut server, &mut players, 200);
    let shield = server.network.shield();
    assert!(!shield.session().id.is_empty());
    assert_eq!(
        shield.session().transport,
        axcenity_shield::Transport::Loopback
    );
    let events: Vec<_> = shield.evidence().recent().collect();
    assert_eq!(events.len() as u64, server.network.flag_count());
    let event = events[0];
    assert_eq!(event.rule.name, "net.rate.remote");
    assert_eq!(event.category, axcenity_shield::Category::Network);
    assert_eq!(event.player.name, "Player");
    assert_eq!(event.player.user_id, 1);
    // In the same process as the server: what it says is the host's word.
    assert_eq!(event.player.identity, axcenity_shield::Identity::Host);
    assert_eq!(event.session, shield.session().id);
    assert_eq!(
        event.reason,
        "fired remote events faster than a game client does"
    );
}

#[test]
fn a_strict_profile_says_what_it_does_and_in_process_players_stay() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    server
        .network
        .set_shield_policy(policy(r#"{ "format_version": 1, "profile": "Strict" }"#));
    frames(&mut server, &mut players, 1);
    assert!(
        saw(
            &server,
            "Shield's Strict profile: refusing unsecured joins from outside the local network, refusing players whose identity nothing proved"
        ),
        "{:?}",
        server.output
    );
    // Players in the host's process are the host's word: never refused.
    let late = server.network.connect_loopback().unwrap();
    let mut joined = vec![crate::multiplayer_tests::player_running(late, 2.0, "")];
    frames(&mut server, &mut joined, 10);
    assert!(joined[0].network.is_joined(), "{:?}", server.output);
}

// ---- Shield Phase 2b: NetworkEvent and NetworkFunction schemas ----------

const MIXED_CLIENT: &str = r#"
while true do
    game.ReplicatedStorage.Shout:FireServer("ok")
    game.ReplicatedStorage.Shout:FireServer(12345)
    task.wait()
end
"#;

/// The newest Shield event under `rule` on the server.
pub(crate) fn shield_event(server: &Device, rule: &str) -> Option<axcenity_shield::SecurityEvent> {
    server
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == rule)
        .cloned()
}

#[test]
fn a_network_event_its_schema_refuses_never_reaches_scripts_and_flags_the_player() {
    let (mut server, mut players) = game(COUNTING_SERVER, MIXED_CLIENT, &[1.0], None);
    server.network.set_shield_policy(policy(
        r#"{ "format_version": 1, "events": { "SharedStorage.Shout": { "args": [{ "type": "string", "max_length": 8 }] } } }"#,
    ));
    let before = heard(&mut server);
    frames(&mut server, &mut players, 60);
    // One good fire a frame got through; none of the numbers did.
    let got = heard(&mut server) - before;
    assert!((50.0..=62.0).contains(&got), "{got}");
    let event = shield_event(&server, "net.event.schema").expect("kept as evidence");
    assert_eq!(event.reason, axcenity_shield::EVENT_REFUSED);
    assert_eq!(
        event.context.get("event"),
        Some(&axcenity_shield::EvidenceValue::Text(
            "SharedStorage.Shout".to_owned()
        ))
    );
    let Some(axcenity_shield::EvidenceValue::Text(detail)) = event.context.get("detail") else {
        panic!("{event:?}");
    };
    assert!(detail.contains("argument 1"), "{detail}");
    // Scripts hear it as a flag, at most once a second for each reason.
    assert!(
        saw(&server, "flagged Player sent a network event"),
        "{:?}",
        server.output
    );
    assert!(
        (1..=2).contains(&server.network.flag_count()),
        "{}",
        server.network.flag_count()
    );
}

#[test]
fn a_network_event_fired_faster_than_its_cooldown_is_dropped_and_flagged_once_a_second() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    // A budget that lets the spam through, so only the cooldown holds it.
    server.network.set_shield_policy(policy(
        r#"{ "format_version": 1,
             "network": { "budgets": { "remote": { "per_second": 5000, "burst": 10000 } } },
             "events": { "SharedStorage.Shout": { "args": [{ "type": "string" }], "cooldown_seconds": 0.5 } } }"#,
    ));
    let before = heard(&mut server);
    frames(&mut server, &mut players, 120);
    // Two at once, then one each half second: about 6 in two seconds of
    // 1,200 fires.
    let got = heard(&mut server) - before;
    assert!((4.0..=7.0).contains(&got), "{got}");
    let event = shield_event(&server, "net.event.cooldown").expect("flagged");
    assert_eq!(event.reason, axcenity_shield::EVENT_TOO_FAST);
    assert!(
        (2..=3).contains(&server.network.flag_count()),
        "{}",
        server.network.flag_count()
    );
}

const DOUBLING_SERVER: &str = r#"
game.ReplicatedStorage.Ask.OnServerInvoke = function(player, n)
    return n * 2
end
"#;

const DOUBLING_CLIENT: &str = r#"
local Ask = game.ReplicatedStorage.Ask
print("doubled", Ask:InvokeServer(2))
local ok, err = pcall(function()
    return Ask:InvokeServer("two")
end)
print("asked", ok, err)
"#;

#[test]
fn a_network_function_call_its_schema_refuses_errors_on_the_device_instead_of_hanging() {
    // The policy is the server's from the start: the client asks at once.
    let (mut server, mut players) = {
        let (mut server, first) = server_running(DOUBLING_SERVER, None);
        server.network.set_shield_policy(policy(
            r#"{ "format_version": 1, "events": { "SharedStorage.Ask": { "args": [{ "type": "number", "min": 0, "max": 100 }] } } }"#,
        ));
        let players = vec![player_running(first, 1.0, DOUBLING_CLIENT)];
        (server, players)
    };
    frames(&mut server, &mut players, 60);
    assert!(saw(&players[0], "doubled 4"), "{:?}", players[0].output);
    assert!(
        players[0]
            .output
            .iter()
            .any(|line| line.contains("asked false") && line.contains("refused")),
        "{:?}",
        players[0].output
    );
    assert!(shield_event(&server, "net.event.schema").is_some());
}

#[test]
fn a_schema_naming_no_event_in_the_game_is_a_warning() {
    let (mut server, mut players) = game(COUNTING_SERVER, MIXED_CLIENT, &[1.0], None);
    server.network.set_shield_policy(policy(
        r#"{ "format_version": 1, "events": {
              "SharedStorage.Shuot": { "args": [] },
              "SharedStorage.Shout": { "args": [{ "type": "string" }] } } }"#,
    ));
    frames(&mut server, &mut players, 2);
    let warned: Vec<&String> = server
        .output
        .iter()
        .filter(|line| line.contains("its schema checks nothing"))
        .collect();
    assert_eq!(warned.len(), 1, "{:?}", server.output);
    assert!(warned[0].contains("SharedStorage.Shuot"));
}
