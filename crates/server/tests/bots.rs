//! Multiplayer readiness MP1: the real `axcenity-server` with `--stats`,
//! and `axcenity-bots` joining it over UDP as separate processes.

mod common;

use std::path::PathBuf;
use std::process::{Command, Stdio};

use common::{Running, example, json_lines, scratch, server};

#[test]
fn twelve_bots_in_two_processes_join_over_udp_walk_about_and_leave() {
    let folder = scratch("join");
    let game = example("spawn");
    let stats = folder.join("server.jsonl");
    let (_server, port, _lines) = server(
        &game,
        &[
            "--max-players",
            "12",
            "--stats",
            "1",
            "--stats-file",
            stats.to_str().unwrap(),
        ],
    );
    let address = format!("127.0.0.1:{port}");
    let bots: Vec<(Running, PathBuf)> = (0..2)
        .map(|n| {
            let report = folder.join(format!("bots-{n}.jsonl"));
            let child = Command::new(env!("CARGO_BIN_EXE_axcenity-bots"))
                .args([
                    &game,
                    "--join",
                    &address,
                    "--count",
                    "6",
                    "--seconds",
                    "10",
                    "--report",
                    "1",
                    "--stagger",
                    "50",
                    "--threads",
                    "2",
                    "--user-id",
                    &format!("{}", 7000 + n * 100),
                    "--report-file",
                    report.to_str().unwrap(),
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("the bots start");
            (Running(child), report)
        })
        .collect();
    for (mut bot, report) in bots {
        let status = bot.0.wait().unwrap();
        let lines = json_lines(&report);
        assert!(status.success(), "the bots failed: {lines:?}");
        let summary = lines
            .iter()
            .rev()
            .find(|line| line["summary"] == true)
            .unwrap_or_else(|| panic!("no summary: {lines:?}"));
        assert_eq!(summary["joined"], 6, "{summary}");
        assert_eq!(summary["connected"], 6, "{summary}");
        assert_eq!(
            summary["ended"].as_object().map(|e| e.len()),
            Some(0),
            "{summary}"
        );
        assert!(
            summary["received_bytes_per_s"].as_f64().unwrap() > 0.0,
            "{summary}"
        );
    }
    // The server saw all twelve at once.
    let peak = json_lines(&stats)
        .iter()
        .filter_map(|line| line["players"].as_u64())
        .max();
    assert_eq!(peak, Some(12));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn bots_past_max_players_are_refused_with_the_reason() {
    let folder = scratch("full");
    let game = example("spawn");
    let (_server, port, _lines) = server(&game, &["--max-players", "2"]);
    let report = folder.join("bots.jsonl");
    let status = Command::new(env!("CARGO_BIN_EXE_axcenity-bots"))
        .args([
            &game,
            "--join",
            &format!("127.0.0.1:{port}"),
            "--count",
            "3",
            "--seconds",
            "4",
            "--report",
            "1",
            "--idle",
            "--report-file",
            report.to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    // One bot never joined, so the run fails.
    assert!(!status.success());
    let lines = json_lines(&report);
    let summary = lines
        .iter()
        .rev()
        .find(|line| line["summary"] == true)
        .unwrap();
    assert_eq!(summary["joined"], 2, "{summary}");
    let ended = summary["ended"].as_object().unwrap();
    assert!(
        ended.keys().any(|reason| reason.contains("full")),
        "{summary}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Engineering audit EA07-10: `--emulate` holds every packet the server
/// sends and receives, so bots in other processes measure the round trip
/// a real network would give.
#[test]
fn bots_measure_the_round_trip_the_server_emulates() {
    let folder = scratch("emulate");
    let game = example("spawn");
    // 60 ms each way, in and out at the server: a 120 ms round trip.
    let run = common::server_with(&game, 0, &["--emulate", "60,5,0"], &[]);
    let port = run.port;
    let report = folder.join("bots.jsonl");
    let running = common::bots(&game, port, &report, &["--count", "2", "--seconds", "6"]);
    let (ok, summary) = common::finish(running, &report);
    assert!(ok, "{summary}");
    assert_eq!(summary["connected"], 2, "{summary}");
    let rtt = summary["rtt_p50_ms"].as_f64().unwrap();
    assert!(
        (100.0..400.0).contains(&rtt),
        "round trip {rtt} ms: {summary}"
    );
    run.wait_for(
        "emulating a worse network: 60 ms each way, give or take 5 ms, 0% lost",
        5,
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Production readiness B1 and B2: two bots on a built-from-template
/// Arena, each its own device drawing 240 frames a second and clicking
/// with the Sword in hand. The dedicated server's Script hears every
/// bot's swings, and Shield flags and kicks no one (it kicked players on
/// 240 Hz screens within 20 seconds, and only the host could swing).
#[test]
fn bots_drawing_240_frames_a_second_swing_their_swords_on_a_dedicated_server_and_stay() {
    let folder = scratch("arena-clicks");
    let project = axcenity_project::create_project_from_sample(
        &folder,
        "Arena",
        &axcenity_samples::project("arena"),
    )
    .unwrap();
    // The Arena's rules, saying each swing.
    let rules = project.join("scripts/Arena.server.lua");
    let source = std::fs::read_to_string(&rules).unwrap();
    let swing = "\tsword.Activated:Connect(function()\n";
    assert!(source.contains(swing), "the Arena's swing handler moved");
    let said = swing.to_owned() + "\t\tprint(\"swing by \" .. player.Name)\n";
    std::fs::write(&rules, source.replace(swing, &said)).unwrap();
    let game = project.to_str().unwrap().to_owned();

    let run = common::server_with(&game, 0, &[], &[]);
    let report = folder.join("bots.jsonl");
    let running = common::bots(
        &game,
        run.port,
        &report,
        &[
            "--count",
            "2",
            "--seconds",
            "25",
            "--idle",
            "--fps",
            "240",
            "--click",
            "0.5",
        ],
    );
    let lines = run.wait_for_all(&["swing by Bot1", "swing by Bot2"], 30);
    let (ok, summary) = common::finish(running, &report);
    assert!(ok, "{summary}");
    assert_eq!(summary["connected"], 2, "{summary}");
    assert_eq!(
        summary["ended"].as_object().map(|e| e.len()),
        Some(0),
        "{summary}"
    );
    assert!(summary["clicks"].as_u64().unwrap() >= 40, "{summary}");
    // Whatever else it said while they played.
    let mut lines = lines;
    while let Ok(line) = run.lines.try_recv() {
        lines.push(line);
    }
    let flagged: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("flagged") || line.contains("Kicked"))
        .collect();
    assert!(flagged.is_empty(), "{flagged:#?}");
    let _ = std::fs::remove_dir_all(&folder);
}
