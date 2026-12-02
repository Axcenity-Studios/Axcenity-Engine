//! Axcenity Shield Phase 10 on a dedicated server, written before the
//! code: a rule bundle signed by the key the operator names refuses a
//! known-bad build and brings its bans; one signed by another key, edited
//! after signing, or loosening the game's policy stops the server with
//! why; an export carries the server's evidence and bans to another server,
//! whose console takes the bans in.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use axcenity_net::shield::{
    Ban, BanList, BanTarget, Identity, JOIN_CONTENT, NewBan, read_export_file,
};
use common::{bots, copy_folder, example, finish, fresh_saves, scratch, server_with};

const STEAM_PLAYER: u64 = 76_561_001;

/// What a bot running an edited copy of `content`'s game sends (as the
/// bots' `--cheat content`).
fn edited(content: &str) -> String {
    content
        .chars()
        .map(|digit| if digit == '0' { '1' } else { '0' })
        .collect()
}

/// A Steam player's ban, as another server's ban file holds it.
fn steam_ban() -> Ban {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let mut bans = BanList::default();
    bans.add(NewBan {
        target: BanTarget::Player {
            user_id: STEAM_PLAYER,
            name: "Mallory".to_owned(),
            identity: Identity::Steam,
        },
        reason: "speed hacking on another server".to_owned(),
        decided_by: "enforcement.steps[2]".to_owned(),
        at: axcenity_net::shield::Moment {
            game_seconds: 0.0,
            unix_ms: now - 60_000,
        },
        days: Some(30.0),
        session: "elsewhere".to_owned(),
        evidence: Vec::new(),
    })
    .unwrap();
    bans.all()[0].clone()
}

/// Writes `json` as a bundle in `folder`, signed by `keys`, and the
/// public key's file beside it: their paths.
fn signed_bundle(
    folder: &Path,
    name: &str,
    json: &str,
    keys: &minisign::KeyPair,
) -> (PathBuf, PathBuf) {
    let bundle = folder.join(format!("{name}.shield-rules.json"));
    std::fs::write(&bundle, json).unwrap();
    let signature = minisign::sign(
        Some(&keys.pk),
        &keys.sk,
        std::io::Cursor::new(json.as_bytes()),
        Some("axcenity shield rules"),
        None,
    )
    .unwrap();
    std::fs::write(
        folder.join(format!("{name}.shield-rules.json.minisig")),
        signature.to_string(),
    )
    .unwrap();
    let key = folder.join(format!("{name}.pub"));
    std::fs::write(&key, keys.pk.to_box().unwrap().to_string()).unwrap();
    (bundle, key)
}

fn bundle_json(rules: &str, blocked: &str, bans: &[Ban]) -> String {
    format!(
        r#"{{ "format_version": 1, "name": "Castle community rules", "version": 3,
            "rules": {rules},
            "blocked_content": {{ "{blocked}": "a known speed-hack build" }},
            "bans": {} }}"#,
        serde_json::to_string(bans).unwrap()
    )
}

/// Runs the server with `arguments` until it exits: whether it succeeded,
/// and all it said.
fn run_to_end(game: &Path, arguments: &[&str], saves: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_axcenity-server"))
        .arg(game)
        .args(["--port", "0", "--no-port-map"])
        .args(arguments)
        .env("AXCENITY_SAVE_DIR", saves)
        .output()
        .expect("the server runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), said)
}

#[test]
fn a_signed_bundle_refuses_a_known_bad_build_and_its_bans_travel_by_export() {
    let folder = scratch("shield-bundle");
    let game = folder.join("spawn");
    copy_folder(Path::new(&example("spawn")), &game);
    let content = axcenity_project::content_hash(&game).unwrap();
    let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let (bundle, key) = signed_bundle(
        &folder,
        "castle",
        &bundle_json(
            r#"{ "net.movement.speed": { "flag_every_seconds": 0.5 } }"#,
            &edited(&content),
            &[steam_ban()],
        ),
        &keys,
    );
    let saves = fresh_saves();
    let env = [("AXCENITY_SAVE_DIR", saves.as_path())];
    let game_text = game.to_str().unwrap();
    let mut run = server_with(
        game_text,
        0,
        &[
            "--shield-rules",
            bundle.to_str().unwrap(),
            "--shield-rules-key",
            key.to_str().unwrap(),
        ],
        &env,
    );
    run.wait_for_all(
        &[
            "Shield: rule bundle Castle community rules version 3",
            "makes net.movement.speed flag at most every 0.5 s",
            "refuses 1 known-bad build",
            "Shield imported 1 ban(s) from rule bundle Castle community rules",
        ],
        20,
    );
    let honest_report = folder.join("honest.jsonl");
    let honest = bots(
        game_text,
        run.port,
        &honest_report,
        &["--count", "1", "--seconds", "5", "--user-id", "9700"],
    );
    let edited_report = folder.join("edited.jsonl");
    let cheat = bots(
        game_text,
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
    run.wait_for_all(
        &[
            "Refused Bot1",
            "their game is a known-bad build: a known speed-hack build",
        ],
        30,
    );
    let (ok, summary) = finish(honest, &honest_report);
    assert!(ok, "{summary}");
    assert_eq!(summary["joined"], 1, "{summary}");
    let (_, summary) = finish(cheat, &edited_report);
    assert_eq!(summary["joined"], 0, "{summary}");
    assert!(
        summary["ended"]
            .as_object()
            .unwrap()
            .keys()
            .any(|why| why.contains("known-bad build")),
        "its device says why: {summary}"
    );

    // The console writes an export of the evidence and bans.
    let export = folder.join("castle.shield-export.json");
    let mut input = run.process.0.stdin.take().unwrap();
    writeln!(input, "export {}", export.display()).unwrap();
    run.wait_for("Shield export written", 20);
    let read = read_export_file(&export).unwrap();
    assert!(
        read.events
            .iter()
            .any(|event| event.rule.name == JOIN_CONTENT),
        "the refusal is in it"
    );
    assert_eq!(read.bans.len(), 1, "{:?}", read.bans);
    assert!(
        read.manifest.source.starts_with("Hello Spawn (server "),
        "{}",
        read.manifest.source
    );
    writeln!(input, "quit").unwrap();
    let _ = run.process.0.wait();

    // `--shield-export` writes one with the server stopped, from its saves.
    let offline = folder.join("offline.shield-export.json");
    let (ok, said) = run_to_end(
        &game,
        &["--shield-export", offline.to_str().unwrap()],
        &saves,
    );
    assert!(ok, "{said}");
    assert!(said.contains("1 ban(s)"), "{said}");
    let read = read_export_file(&offline).unwrap();
    assert_eq!(read.bans.len(), 1);
    assert!(!read.events.is_empty());

    // Another server takes the export's bans in on its console.
    let other_saves = fresh_saves();
    let other_env = [("AXCENITY_SAVE_DIR", other_saves.as_path())];
    let mut other = server_with(game_text, 0, &[], &other_env);
    other.wait_for("Shield: no bans in force", 10);
    let mut input = other.process.0.stdin.take().unwrap();
    writeln!(input, "bans import {}", offline.display()).unwrap();
    other.wait_for("Shield imported 1 ban(s) from Hello Spawn (server ", 20);
    writeln!(input, "bans").unwrap();
    other.wait_for("speed hacking on another server", 10);
    writeln!(
        input,
        "bans import {}",
        folder.join("missing.json").display()
    )
    .unwrap();
    other.wait_for("Can't import bans", 10);
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&saves);
    let _ = std::fs::remove_dir_all(&other_saves);
}

#[test]
fn a_bundle_the_server_cant_believe_or_that_loosens_stops_it_with_why() {
    let folder = scratch("shield-bundle-refused");
    let game = folder.join("spawn");
    copy_folder(Path::new(&example("spawn")), &game);
    let content = axcenity_project::content_hash(&game).unwrap();
    let saves = fresh_saves();
    let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let other = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let json = bundle_json("{}", &edited(&content), &[]);
    let refused = |bundle: &Path, key: &Path| {
        let (ok, said) = run_to_end(
            &game,
            &[
                "--shield-rules",
                bundle.to_str().unwrap(),
                "--shield-rules-key",
                key.to_str().unwrap(),
            ],
            &saves,
        );
        assert!(!ok, "it started: {said}");
        said
    };

    // Signed by another key than the one named.
    let (bundle, _) = signed_bundle(&folder, "theirs", &json, &other);
    let (_, ours) = signed_bundle(&folder, "ours", &json, &keys);
    let said = refused(&bundle, &ours);
    assert!(said.contains("signature doesn't hold"), "{said}");

    // Edited after it was signed.
    let (bundle, key) = signed_bundle(&folder, "edited", &json, &keys);
    std::fs::write(&bundle, json.replace("a known speed-hack build", "fine")).unwrap();
    let said = refused(&bundle, &key);
    assert!(said.contains("changed after it was signed"), "{said}");

    // No signature beside it.
    let (bundle, key) = signed_bundle(&folder, "unsigned", &json, &keys);
    std::fs::remove_file(folder.join("unsigned.shield-rules.json.minisig")).unwrap();
    let said = refused(&bundle, &key);
    assert!(said.contains(".minisig"), "{said}");

    // Turning a rule off loosens the game's policy.
    let loose = bundle_json(
        r#"{ "net.movement.speed": { "enabled": false } }"#,
        &edited(&content),
        &[],
    );
    let (bundle, key) = signed_bundle(&folder, "loose", &loose, &keys);
    let said = refused(&bundle, &key);
    assert!(said.contains("may only tighten"), "{said}");
    assert!(said.contains("net.movement.speed"), "{said}");

    // A bundle naming the server's own game as a known-bad build.
    let own = bundle_json("{}", &content, &[]);
    let (bundle, key) = signed_bundle(&folder, "own", &own, &keys);
    let said = refused(&bundle, &key);
    assert!(said.contains("known-bad build"), "{said}");

    // One flag without the other.
    let (ok, said) = run_to_end(&game, &["--shield-rules", bundle.to_str().unwrap()], &saves);
    assert!(!ok);
    assert!(said.contains("--shield-rules-key"), "{said}");
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&saves);
}
