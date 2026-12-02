//! Shield Phase 8 through a hosted game, written before the code: a
//! server Script's `ShieldService` grants a jetpack, warns, restricts and
//! bans through the enforcement safeguards, reads a player's standing,
//! asks Shield to judge a hit, and hears `PlayerFlagged` and
//! `ActionTaken`. A game that never asks for the service behaves as
//! before.

use std::time::Duration;

use axcenity_core::Vector3;
use axcenity_shield::{ACTION, BanTarget, Category, EvidenceValue, SCRIPT};

use crate::character_tests::{Device, frames, game_in, spawn_arena};
use crate::movement_tests::cheat;
use crate::multiplayer_tests::{COUNTING_SERVER, SPAM_CLIENT, game, saw};
use crate::replication_tests::{SECONDS, frames as game_frames};

/// Runs `source` as a command on the server's Scripts' side, and what
/// it printed.
fn on_server(server: &mut Device, source: &str) -> Vec<String> {
    server
        .scripts
        .run_command(&mut server.world, source)
        .unwrap_or_else(|error| panic!("{error}"));
    server
        .scripts
        .take_output()
        .into_iter()
        .map(|line| line.text)
        .collect()
}

#[test]
fn a_server_script_grants_a_jetpack_and_the_character_flies_unflagged() {
    let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    let start = server.character_at(me).unwrap();
    on_server(
        &mut server,
        r#"local mallory = game:GetService("Players"):GetPlayers()[1]
        game:GetService("ShieldService"):AllowMovement(mallory, { Speed = 40, Fly = true }, 3)"#,
    );
    // Up at 24 units a second, across at 30: inside the exception.
    let top = start.y + 30.0;
    let (up, across) = ((24.0 * SECONDS) as f32, (30.0 * SECONDS) as f32);
    cheat(&mut server, &mut players, 120, |at| {
        Vector3::new(at.x + across, (at.y + up).min(top), at.z)
    });
    let high = server.character_at(me).unwrap();
    assert!(high.y > start.y + 25.0, "the server let it fly: {high:?}");
    assert_eq!(players[0].network.corrections(), 0, "{:?}", players[0].log);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
    assert!(
        server
            .network
            .shield()
            .evidence()
            .recent()
            .any(|event| event.rule.name == axcenity_shield::ALLOW_MOVEMENT),
        "kept as evidence"
    );
    // It runs out: hovering is refused again.
    cheat(&mut server, &mut players, 240, |at| at);
    assert!(players[0].network.corrections() > 0);
}

#[test]
fn a_server_script_warns_then_bans_and_hears_each_action() {
    let watcher = format!(
        "{COUNTING_SERVER}\n{}",
        r#"game:GetService("ShieldService").ActionTaken:Connect(function(player, action, reason, by)
            print("action", player.Name, action, by, reason)
        end)"#
    );
    let (mut server, mut players) = game(&watcher, "", &[31.0], None);
    server
        .scripts
        .run_command(
            &mut server.world,
            r#"local Shield = game:GetService("ShieldService")
            local mallory = game:GetService("Players"):GetPlayers()[1]
            Shield:Warn(mallory, "Stay inside the arena.")"#,
        )
        .unwrap();
    game_frames(&mut server, &mut players, 5);
    let chat = players[0].scripts.chat_lines();
    assert!(
        chat.iter()
            .any(|line| line.text == "Stay inside the arena."),
        "in their chat: {chat:?}"
    );
    assert!(
        saw(&server, "action Player warn script Stay inside the arena."),
        "{:?}",
        server.output
    );
    server
        .scripts
        .run_command(
            &mut server.world,
            r#"local Shield = game:GetService("ShieldService")
            local mallory = game:GetService("Players"):GetPlayers()[1]
            Shield:Ban(mallory, "used a known duplication exploit", 2)"#,
        )
        .unwrap();
    game_frames(&mut server, &mut players, 30);
    // A player in this process is proved: banned, told why, and kept.
    assert!(saw(&players[0], "banned"), "{:?}", players[0].output);
    assert!(
        saw(&players[0], "used a known duplication exploit"),
        "{:?}",
        players[0].output
    );
    let bans = server.network.shield().bans();
    assert_eq!(bans.all().len(), 1);
    assert_eq!(bans.all()[0].decided_by, SCRIPT);
    assert!(matches!(
        bans.all()[0].target,
        BanTarget::Player { user_id: 31, .. }
    ));
    assert!(
        saw(&server, "action Player ban script"),
        "{:?}",
        server.output
    );
    assert!(saw(&server, "Shield banned Player"), "{:?}", server.output);
}

#[test]
fn a_script_order_shield_refuses_is_a_warning_and_does_nothing() {
    let (mut server, mut players) = game(COUNTING_SERVER, "", &[32.0], None);
    // Two days is past a restriction's longest (one).
    server
        .scripts
        .run_command(
            &mut server.world,
            r#"local mallory = game:GetService("Players"):GetPlayers()[1]
            game:GetService("ShieldService"):Restrict(mallory, "Network", 172800, "spam")"#,
        )
        .unwrap();
    game_frames(&mut server, &mut players, 3);
    assert!(
        saw(
            &server,
            "warning: ShieldService:Restrict: a restriction lasts 1 to"
        ),
        "{:?}",
        server.output
    );
    let restricted = server
        .network
        .shield()
        .restricted(1, Category::Network, 0.0)
        || server
            .network
            .shield()
            .evidence()
            .recent()
            .any(|event| event.rule.name == ACTION);
    assert!(!restricted);
    assert!(players[0].network.is_joined());
}

#[test]
fn a_script_reads_a_flagged_players_risk_score_and_evidence() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[33.0], None);
    // Asked for once, so the host shares standings from now on.
    server
        .scripts
        .run_command(&mut server.world, r#"game:GetService("ShieldService")"#)
        .unwrap();
    for _ in 0..600 {
        if saw(&server, "flagged") {
            break;
        }
        game_frames(&mut server, &mut players, 1);
    }
    game_frames(&mut server, &mut players, 2);
    server
        .scripts
        .run_command(
            &mut server.world,
            r#"local Shield = game:GetService("ShieldService")
            local mallory = game:GetService("Players"):GetPlayers()[1]
            local events = Shield:GetEvidence(mallory)
            print("standing", Shield:GetRiskScore(mallory) > 0, #events > 0, events[1].Category,
                Shield:IsRestricted(mallory, "Network"))"#,
        )
        .unwrap();
    let output = server.scripts.take_output();
    let said = output
        .last()
        .map(|line| line.text.clone())
        .unwrap_or_default();
    assert_eq!(said, "standing\ttrue\ttrue\tNetwork\tfalse", "{output:?}");
}

#[test]
fn shield_service_player_flagged_names_the_rule() {
    let watcher = format!(
        "{COUNTING_SERVER}\n{}",
        r#"game:GetService("ShieldService").PlayerFlagged:Connect(function(player, reason, rule)
            print("shield flagged", player.Name, rule)
        end)"#
    );
    let (mut server, mut players) = game(&watcher, SPAM_CLIENT, &[34.0], None);
    for _ in 0..600 {
        if saw(&server, "shield flagged") {
            break;
        }
        game_frames(&mut server, &mut players, 1);
    }
    assert!(
        saw(&server, "shield flagged Player net.rate.remote"),
        "{:?}",
        server.output
    );
}

#[test]
fn a_script_asks_shield_to_judge_a_hit_and_a_wild_one_is_refused() {
    let (mut server, mut players) = game_in(spawn_arena, 2, Duration::ZERO);
    frames(&mut server, &mut players, 30, &[]);
    let shooter = players[0].scripts.local_player().unwrap();
    on_server(
        &mut server,
        r#"local Shield = game:GetService("ShieldService")
        local players = game:GetService("Players"):GetPlayers()
        local target = players[2].Character:FindFirstChildWhichIsA("BasePart", true)
        task.spawn(function()
            local near = Shield:ValidateHit(players[1], target, target.Position, 500)
            local far = Shield:ValidateHit(players[1], target, target.Position + Vector3.new(0, 0, 80), 500)
            print("judged", near, far)
        end)"#,
    );
    frames(&mut server, &mut players, 2, &[]);
    let said: Vec<String> = server
        .scripts
        .take_output()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert!(
        said.iter().any(|line| line == "judged\ttrue\tfalse"),
        "{said:?}"
    );
    // The refused one flagged the shooter and is evidence.
    let refused = server
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == "net.hit.position")
        .expect("kept as evidence");
    assert_eq!(refused.reason, axcenity_shield::HIT_REFUSED);
    assert_eq!(
        Some(refused.player.name.as_str()),
        server.world.get(shooter).map(|p| p.name())
    );
}

#[test]
fn a_game_that_never_asks_for_the_service_shares_nothing_and_acts_as_before() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[35.0], None);
    game_frames(&mut server, &mut players, 6 * 60);
    assert!(!server.scripts.uses_shield());
    assert_eq!(server.network.standings_shared(), 0);
    // MP3's kick at the fifth flag, as always.
    assert!(
        saw(&server, "flagged 5 times in a minute"),
        "{:?}",
        server.output
    );
    // No order came from a Script.
    assert!(!server.network.shield().evidence().recent().any(|event| {
        event.context.get("decided_by") == Some(&EvidenceValue::Text(SCRIPT.to_owned()))
    }));
}
