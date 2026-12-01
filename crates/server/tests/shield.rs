//! Axcenity Shield Phase 1 (ADR-0057): the dedicated server reads the
//! game's `shield.json`, and one that doesn't read stops it rather than
//! quietly running with the Standard profile.

mod common;

use std::process::Command;

use common::{copy_folder, example, fresh_saves, scratch, server_with};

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
