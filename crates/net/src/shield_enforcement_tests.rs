//! Shield Phase 6 through a hosted game, written before the code: a
//! game's enforcement ladder warns a player who keeps cheating, restricts
//! what they send, then bans them; their rejoin is refused with why; bans
//! outlive the host in its ban file and a lifted ban lets them back; a
//! dry run touches no one; and a restriction holds a character where the
//! server has it.

use std::time::Duration;

use axcenity_shield::{BanTarget, Category, Policy};

use crate::character_tests::{forward, frames as move_frames, game_in, spawn_arena};
use crate::multiplayer_tests::{COUNTING_SERVER, SPAM_CLIENT, game, player_running, policy, saw};
use crate::replication_tests::{Device, frames};

/// The spammer floods the remote budget every frame, so it's flagged for
/// it once a second.
const LADDER: &str = r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0, "steps": [
    { "flags": 2, "action": "warn", "message": "Your game is sending too much: slow down." },
    { "flags": 3, "category": "network", "action": "restrict", "seconds": 30 },
    { "flags": 5, "action": "ban", "days": 1 }
] } }"#;

fn heard(server: &mut Device) -> f64 {
    server
        .scripts
        .run_command(
            &mut server.world,
            "print(workspace:GetAttribute('Heard') or 0)",
        )
        .unwrap();
    let output = server.scripts.take_output();
    output.last().unwrap().text.parse().unwrap()
}

/// Frames until the server says `text`, at most `most`.
fn until_said(server: &mut Device, players: &mut [Device], text: &str, most: usize) {
    for _ in 0..most {
        if saw(server, text) {
            return;
        }
        frames(server, players, 1);
    }
    panic!("the server never said {text:?}: {:?}", server.output);
}

fn scratch(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-bans-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_ladder_warns_a_spammer_restricts_their_remotes_then_bans_them_and_refuses_their_rejoin() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[31.0], None);
    server.network.set_shield_policy(policy(LADDER));
    // Two flags: warned, in their chat as a system line.
    until_said(&mut server, &mut players, "Shield warned Player", 300);
    assert!(!saw(&server, "Shield restricted"));
    // Three: their remotes stop reaching the game's scripts.
    until_said(
        &mut server,
        &mut players,
        "Shield restricted Player's network",
        90,
    );
    frames(&mut server, &mut players, 2);
    let before = heard(&mut server);
    frames(&mut server, &mut players, 60);
    assert_eq!(heard(&mut server), before, "nothing gets through");
    // Five: banned for a day, and told so.
    until_said(&mut server, &mut players, "Shield banned Player", 180);
    frames(&mut server, &mut players, 30);
    assert!(
        saw(&players[0], "banned"),
        "their device says why: {:?}",
        players[0].output
    );
    let bans = server.network.shield().bans();
    assert_eq!(bans.all().len(), 1);
    assert!(matches!(
        bans.all()[0].target,
        BanTarget::Player { user_id: 31, .. }
    ));
    // Back with the same UserId: refused at the door, with why.
    let link = server.network.connect_loopback().unwrap();
    let mut again = vec![player_running(link, 31.0, SPAM_CLIENT)];
    frames(&mut server, &mut again, 60);
    assert!(saw(&again[0], "banned"), "{:?}", again[0].output);
    assert!(
        server
            .output
            .iter()
            .any(|line| line.contains("Refused") && line.contains("banned")),
        "{:?}",
        server.output
    );
    // Someone else still gets in.
    let link = server.network.connect_loopback().unwrap();
    let mut honest = vec![player_running(link, 77.0, "")];
    frames(&mut server, &mut honest, 60);
    assert!(honest[0].network.is_joined(), "{:?}", honest[0].output);
}

#[test]
fn bans_outlive_the_host_in_its_ban_file_and_a_lifted_ban_lets_the_player_back() {
    let folder = scratch("file");
    let file = folder.join(axcenity_shield::BAN_FILE);
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[42.0], None);
    assert_eq!(server.network.set_ban_file(Some(&file)).unwrap(), 0);
    server.network.set_shield_policy(policy(LADDER));
    until_said(&mut server, &mut players, "Shield banned Player", 600);
    drop(server);
    // A new host with the same ban file.
    let (mut server, _) = game(COUNTING_SERVER, "", &[], None);
    assert_eq!(server.network.set_ban_file(Some(&file)).unwrap(), 1);
    let link = server.network.connect_loopback().unwrap();
    let mut back = vec![player_running(link, 42.0, "")];
    frames(&mut server, &mut back, 60);
    assert!(saw(&back[0], "banned"), "{:?}", back[0].output);
    // Lifted, with a reason: they join, and the file says so.
    let id = server.network.shield().bans().all()[0].id;
    assert!(server.network.lift_ban(id, "", "console").is_err());
    server
        .network
        .lift_ban(id, "appealed: a broken mod, now removed", "console")
        .unwrap();
    let saved = axcenity_shield::BanList::load(&file).unwrap();
    assert!(saved.all()[0].lifted.is_some());
    let link = server.network.connect_loopback().unwrap();
    let mut back = vec![player_running(link, 42.0, "")];
    frames(&mut server, &mut back, 60);
    assert!(back[0].network.is_joined(), "{:?}", back[0].output);
    // A ban file that doesn't read is an error, not an empty list.
    std::fs::write(&file, "{ damaged").unwrap();
    let (mut server, _) = game(COUNTING_SERVER, "", &[], None);
    assert!(server.network.set_ban_file(Some(&file)).is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_host_bans_a_connected_player_by_hand_and_they_are_taken_out() {
    let (mut server, mut players) = game(COUNTING_SERVER, "", &[55.0, 56.0], None);
    let target = server
        .network
        .ban_target(&server.world, "Player")
        .expect("a player in this process is proved");
    let id = server
        .network
        .ban(target, Some(0.5), "griefing", "console")
        .unwrap();
    frames(&mut server, &mut players, 60);
    assert!(saw(&players[0], "banned"), "{:?}", players[0].output);
    assert!(players[1].network.is_joined());
    assert!(server.network.shield().bans().get(id).is_some());
    // An address range can be banned too, and its players taken out.
    let range = "127.0.0.0/24".parse().unwrap();
    server
        .network
        .ban(
            BanTarget::Addresses { range },
            Some(1.0),
            "test range",
            "console",
        )
        .unwrap();
    assert!(server.network.ban_target(&server.world, "nobody").is_err());
}

#[test]
fn a_dry_run_bans_no_one_and_says_what_it_would_have_done() {
    let dry = LADDER.replace(
        r#""kick_after_flags": 0,"#,
        r#""kick_after_flags": 0, "dry_run": true,"#,
    );
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[61.0], None);
    server.network.set_shield_policy(policy(&dry));
    until_said(
        &mut server,
        &mut players,
        "Shield (dry run) would have banned Player",
        600,
    );
    assert!(server.network.shield().bans().is_empty());
    assert!(players[0].network.is_joined());
    // Their remotes still reach the game.
    let before = heard(&mut server);
    frames(&mut server, &mut players, 30);
    assert!(heard(&mut server) > before);
}

#[test]
fn a_movement_restriction_holds_a_character_where_the_server_has_it() {
    let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    let start = server.character_at(me).unwrap();
    server
        .network
        .restrict_player(&server.world, me, Category::Movement, 2.0, "console")
        .unwrap();
    move_frames(&mut server, &mut players, 60, &[forward()]);
    let held = server.character_at(me).unwrap();
    assert!(
        (held.z - start.z).abs() < 0.01 && (held.x - start.x).abs() < 0.01,
        "{start:?} -> {held:?}"
    );
    // Their own device is told where it is.
    let seen = players[0].character_at(me).unwrap();
    assert!((seen.z - start.z).abs() < 1.0, "{seen:?}");
    // Two seconds on, they walk again.
    move_frames(&mut server, &mut players, 120, &[forward()]);
    move_frames(&mut server, &mut players, 60, &[forward()]);
    let walked = server.character_at(me).unwrap();
    let moved = ((walked.x - held.x).powi(2) + (walked.z - held.z).powi(2)).sqrt();
    assert!(moved > 5.0, "{held:?} -> {walked:?}");
    // Something that isn't a player can't be restricted.
    assert!(
        server
            .network
            .restrict_player(
                &server.world,
                server.world.workspace(),
                Category::Movement,
                1.0,
                "console"
            )
            .is_err()
    );
}

#[test]
fn standard_still_kicks_a_spammer_at_its_fifth_flag_and_bans_no_one() {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[71.0], None);
    frames(&mut server, &mut players, 6 * 60);
    assert!(
        saw(&server, "flagged 5 times in a minute"),
        "{:?}",
        server.output
    );
    assert!(server.network.shield().bans().is_empty());
    assert!(!saw(&server, "Shield warned"));
    let _ = Policy::standard();
}

/// Shield Phase 10: bans taken in from another server's export (or a rule
/// bundle) take out their player if connected, turn them away after, and
/// are saved with the host's own.
#[test]
fn imported_bans_take_their_player_out_turn_them_away_and_are_saved() {
    let folder = scratch("import");
    let file = folder.join(axcenity_shield::BAN_FILE);
    let (mut server, mut players) = game(COUNTING_SERVER, "", &[42.0], None);
    assert!(players[0].network.is_joined());
    server.network.set_ban_file(Some(&file)).unwrap();
    let now = axcenity_platform::system_now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let theirs = |id, user_id, identity| axcenity_shield::Ban {
        id,
        target: BanTarget::Player {
            user_id,
            name: "Mallory".to_owned(),
            identity,
        },
        reason: "speed hacking".to_owned(),
        decided_by: "enforcement.steps[2]".to_owned(),
        issued_unix_ms: now - 60_000,
        until_unix_ms: None,
        session: "theirs".to_owned(),
        evidence: Vec::new(),
        lifted: None,
    };
    let report = server.network.import_bans(
        "Castle (server 0123-4567)",
        &[
            theirs(7, 42, axcenity_shield::Identity::Steam),
            theirs(8, 43, axcenity_shield::Identity::Key),
        ],
    );
    assert_eq!(report.added.len(), 1, "{report:?}");
    assert_eq!(report.skipped.len(), 1, "{report:?}");
    frames(&mut server, &mut players, 30);
    assert!(!players[0].network.is_joined(), "{:?}", players[0].output);
    assert!(saw(&players[0], "speed hacking"), "{:?}", players[0].output);
    assert!(
        saw(&server, "imported 1 ban(s) from Castle (server 0123-4567)"),
        "{:?}",
        server.output
    );
    let saved = axcenity_shield::BanList::load(&file).unwrap();
    assert_eq!(saved.in_force(now).count(), 1);
    let link = server.network.connect_loopback().unwrap();
    let mut back = vec![player_running(link, 42.0, "")];
    frames(&mut server, &mut back, 60);
    assert!(!back[0].network.is_joined(), "{:?}", back[0].output);
    let _ = std::fs::remove_dir_all(&folder);
}
