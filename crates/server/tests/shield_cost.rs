//! Axcenity Shield Phase 11 on a dedicated server, written before the
//! code: honest players are never flagged under any profile, Strict under
//! a signed rule bundle included, and `--stats` says what Shield's checks
//! cost a frame (`shield_ms`), which `scripts/shield-cost.py` measures at
//! 8, 32 and 64 players.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{bots, copy_folder, example, finish, json_lines, scratch, server_with};

/// A bundle for the run: every network rule flags at most every half
/// second (the default is a second), 200 known-bad builds and 50 revoked
/// keys none of the bots run, signed by a fresh key. Its path and its
/// public key's.
fn tightening_bundle(folder: &Path) -> (PathBuf, PathBuf) {
    let rules: serde_json::Map<String, serde_json::Value> = axcenity_net::shield::ENGINE_RULES
        .iter()
        .filter(|rule| rule.name.starts_with("net."))
        .map(|rule| {
            (
                rule.name.to_owned(),
                serde_json::json!({ "flag_every_seconds": 0.5 }),
            )
        })
        .collect();
    let blocked: serde_json::Map<String, serde_json::Value> = (0..200u32)
        .map(|n| (format!("{n:064x}"), "a known-bad build".into()))
        .collect();
    let revoked: serde_json::Map<String, serde_json::Value> = (0..50u32)
        .map(|n| (format!("{:032x}", n + 1), "a leaked key".into()))
        .collect();
    let json = serde_json::json!({
        "format_version": 1,
        "name": "Cost run",
        "version": 1,
        "rules": rules,
        "blocked_content": blocked,
        "revoked_keys": revoked,
    })
    .to_string();
    let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let bundle = folder.join("cost.shield-rules.json");
    std::fs::write(&bundle, &json).unwrap();
    let signature = minisign::sign(
        Some(&keys.pk),
        &keys.sk,
        std::io::Cursor::new(json.as_bytes()),
        Some("axcenity shield rules"),
        None,
    )
    .unwrap();
    std::fs::write(
        folder.join("cost.shield-rules.json.minisig"),
        signature.to_string(),
    )
    .unwrap();
    let key = folder.join("cost.pub");
    std::fs::write(&key, keys.pk.to_box().unwrap().to_string()).unwrap();
    (bundle, key)
}

/// Four honest bots play `game` under `profile` (and `arguments`) for 8
/// seconds; the server's stats lines, and everything it said.
fn honest_run(
    folder: &Path,
    profile: &str,
    arguments: &[&str],
    user_id: u32,
) -> (Vec<serde_json::Value>, Vec<String>) {
    let label = format!(
        "{profile}{}",
        if arguments.is_empty() { "" } else { "-bundle" }
    );
    let game = folder.join(format!("spawn-{label}"));
    copy_folder(Path::new(&example("spawn")), &game);
    std::fs::write(
        game.join("shield.json"),
        format!(r#"{{ "format_version": 1, "profile": "{profile}" }}"#),
    )
    .unwrap();
    let game = game.to_str().unwrap();
    let stats = folder.join(format!("{label}-server.jsonl"));
    let mut server_arguments = vec!["--stats", "1", "--stats-file", stats.to_str().unwrap()];
    server_arguments.extend_from_slice(arguments);
    let server = server_with(game, 0, &server_arguments, &[]);
    let report = folder.join(format!("{label}-bots.jsonl"));
    let user_id = user_id.to_string();
    let players = bots(
        game,
        server.port,
        &report,
        &["--count", "4", "--seconds", "8", "--user-id", &user_id],
    );
    let (ok, summary) = finish(players, &report);
    assert!(ok, "{label}: {summary}");
    assert_eq!(summary["joined"], 4, "{label}: {summary}");
    assert_eq!(summary["connected"], 4, "{label}: {summary}");
    // One more stats line after the bots leave.
    std::thread::sleep(Duration::from_millis(1500));
    let mut said = server.early.clone();
    said.extend(server.lines.try_iter());
    drop(server);
    (json_lines(&stats), said)
}

#[test]
fn honest_players_are_never_flagged_under_any_profile_and_stats_say_what_shield_costs() {
    let folder = scratch("shield-cost");
    let (bundle, key) = tightening_bundle(&folder);
    let (bundle, key) = (bundle.to_str().unwrap(), key.to_str().unwrap());
    let runs: [(&str, &[&str]); 5] = [
        ("Basic", &[]),
        ("Standard", &[]),
        ("Enhanced", &[]),
        ("Strict", &[]),
        (
            "Strict",
            &["--shield-rules", bundle, "--shield-rules-key", key],
        ),
    ];
    for (n, (profile, arguments)) in runs.into_iter().enumerate() {
        let label = format!(
            "{profile}{}",
            if arguments.is_empty() {
                ""
            } else {
                " with a bundle"
            }
        );
        let (stats, said) = honest_run(&folder, profile, arguments, 9700 + n as u32 * 10);
        if !arguments.is_empty() {
            assert!(
                said.iter().any(|line| line.contains("Cost run")),
                "{label}: the bundle was taken: {said:?}"
            );
        }
        let flagged: Vec<&String> = said
            .iter()
            .filter(|line| line.contains("was flagged"))
            .collect();
        assert!(flagged.is_empty(), "{label}: {flagged:?}");
        assert!(!stats.is_empty(), "{label}: no stats lines");
        for line in &stats {
            assert_eq!(line["flags"], 0, "{label}: {line}");
            let shield = line["shield_ms"].as_f64();
            assert!(
                shield.is_some_and(|ms| (0.0..16.7).contains(&ms)),
                "{label}: Shield's time a frame: {line}"
            );
        }
        assert!(
            stats
                .iter()
                .any(|line| line["players"] == 4 && line["shield_ms"].as_f64() > Some(0.0)),
            "{label}: four players' checks were timed: {stats:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}
