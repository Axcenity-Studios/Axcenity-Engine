//! Shield Phase 5 through a hosted game: a rule's `flag_every_seconds`
//! spaces its flags, each player's risk score climbs with them, and a
//! host writes the session's evidence to a JSON Lines file.

use crate::multiplayer_tests::{COUNTING_SERVER, SPAM_CLIENT, game, policy};
use crate::replication_tests::frames;

fn spam_for(seconds: usize, shield_json: &str) -> crate::replication_tests::Device {
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    server.network.set_shield_policy(policy(shield_json));
    frames(&mut server, &mut players, seconds * 60);
    server
}

#[test]
fn a_rules_flag_every_seconds_spaces_its_flags() {
    // The spammer runs the remote budget dry every frame for 8 seconds.
    let standard = spam_for(
        8,
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0 } }"#,
    );
    let spaced = spam_for(
        8,
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0 },
            "rules": { "net.rate.remote": { "flag_every_seconds": 3 } } }"#,
    );
    let (each_second, every_three) = (standard.network.flag_count(), spaced.network.flag_count());
    assert!((6..=8).contains(&each_second), "{each_second}");
    assert!((2..=3).contains(&every_three), "{every_three}");
    // Shorter than a second flags more often: the session no longer holds
    // flags back by itself.
    let quick = spam_for(
        4,
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0 },
            "rules": { "net.rate.remote": { "flag_every_seconds": 0.25 } } }"#,
    );
    assert!(
        quick.network.flag_count() >= 10,
        "{}",
        quick.network.flag_count()
    );
}

#[test]
fn a_flagged_players_score_climbs_and_their_evidence_carries_it() {
    let server = spam_for(
        4,
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0 } }"#,
    );
    let scores = server.network.player_scores(&server.world);
    assert_eq!(scores.len(), 1, "{scores:?}");
    let (name, score) = &scores[0];
    assert_eq!(name, "Player");
    assert!(*score > 0.0);
    // Every flag added to it: the newest event's score is the highest.
    let mut seen: Vec<f64> = server
        .network
        .shield()
        .evidence()
        .recent()
        .filter_map(|event| event.score)
        .collect();
    assert_eq!(seen.len() as u64, server.network.flag_count());
    seen.reverse();
    assert!(seen.windows(2).all(|pair| pair[1] > pair[0]), "{seen:?}");
    // Phase 5 doesn't kick on a score: with kicking off they stay.
    assert!(server.network.flag_count() >= 3);
}

#[test]
fn a_host_writes_the_sessions_evidence_to_a_file_and_removes_expired_ones() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-evidence-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let expired = folder.join("shield-0000000000000001.jsonl");
    std::fs::write(&expired, "{}\n").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&expired)
        .unwrap()
        .set_modified(axcenity_platform::system_now() - std::time::Duration::from_secs(30 * 86_400))
        .unwrap();
    let (mut server, mut players) = game(COUNTING_SERVER, SPAM_CLIENT, &[1.0], None);
    let path = server.network.write_evidence(&folder).unwrap();
    assert!(!expired.exists(), "older than the 14 days kept");
    let session = server.network.shield().session().id.clone();
    assert_eq!(
        path,
        folder.join(format!("shield-{session}.jsonl")),
        "one file a session"
    );
    frames(&mut server, &mut players, 180);
    let flags = server.network.flag_count();
    assert!(flags >= 2);
    drop(server);
    let text = std::fs::read_to_string(&path).unwrap();
    let events: Vec<axcenity_shield::SecurityEvent> = text
        .lines()
        .map(|line| axcenity_shield::SecurityEvent::from_json(line).unwrap())
        .collect();
    assert_eq!(events.len() as u64, flags, "{text}");
    assert!(events.iter().all(|event| event.session == session));
    assert_eq!(events[0].rule.name, "net.rate.remote");
    assert_eq!(events[0].rule.version, 1);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_host_that_isnt_hosting_has_no_evidence_file_to_write() {
    let mut network = crate::Network::new(crate::GameInfo {
        name: "Game".to_owned(),
        version: "1.0".to_owned(),
    });
    let folder = std::env::temp_dir().join(format!(
        "axcenity-no-evidence-{}",
        axcenity_platform::process_id()
    ));
    assert!(network.write_evidence(&folder).is_err());
    assert!(!folder.exists());
}
