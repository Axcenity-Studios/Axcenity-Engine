//! Stopping the dedicated server cleanly (EA07-12): a signal or `quit`
//! tells every player why, saves their data and exits with 0.

mod common;

use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use common::*;

/// Counts visits, and notes in each player's data that they left, which
/// only a clean stop writes: `PlayerRemoving` runs as the server stops.
const VISITS: &str = r#"local Players = game:GetService("Players")
local SaveService = game:GetService("SaveService")
Players.PlayerAdded:Connect(function(player)
    local visits = (SaveService:GetPlayerData(player, "Visits") or 0) + 1
    SaveService:SetPlayerData(player, "Visits", visits)
    print(player.Name .. " visit " .. visits)
end)
Players.PlayerRemoving:Connect(function(player)
    SaveService:SetPlayerData(player, "SawGoodbye", "yes")
end)
"#;

/// Every file under `folder`, read as text. (Only the Unix signal test uses
/// it.)
#[cfg(unix)]
fn texts(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                found.extend(texts(&path));
            } else if let Ok(text) = std::fs::read(&path) {
                found.push(String::from_utf8_lossy(&text).into_owned());
            }
        }
    }
    found
}

/// Waits up to `seconds` for the process to exit; its exit status.
fn exits(run: &mut ServerRun, seconds: u64) -> std::process::ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(status) = run.process.0.try_wait().unwrap() {
            return status;
        }
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "the server is still running"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The game with [`VISITS`], in a folder of its own, and where it saves.
fn visits_game(name: &str) -> (std::path::PathBuf, String, std::path::PathBuf) {
    let folder = scratch(name);
    let game = folder.join("game");
    copy_folder(Path::new(&example("spawn")), &game);
    std::fs::write(game.join("scripts/visits.server.lua"), VISITS).unwrap();
    let saves = folder.join("saves");
    (folder, game.to_str().unwrap().to_owned(), saves)
}

#[cfg(unix)]
#[test]
fn sigterm_tells_every_player_saves_their_data_and_exits_cleanly() {
    let (folder, game, saves) = visits_game("sigterm");
    let mut server = server_with(&game, 0, &[], &[("AXCENITY_SAVE_DIR", saves.as_path())]);
    let report = folder.join("bots.jsonl");
    let _bots = bots(
        &game,
        server.port,
        &report,
        &[
            "--count",
            "2",
            "--seconds",
            "40",
            "--idle",
            "--user-id",
            "9200",
        ],
    );
    server.wait_for_all(&["Bot1 visit 1", "Bot2 visit 1"], 30);

    // As systemd, Docker and Kubernetes stop a process.
    let asked = Instant::now();
    let killed = std::process::Command::new("kill")
        .args(["-TERM", &server.process.0.id().to_string()])
        .status()
        .unwrap();
    assert!(killed.success());
    let status = exits(&mut server, 10);
    assert!(status.success(), "{status}");
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "{:?}",
        asked.elapsed()
    );
    server.wait_for_all(&["Shutting down: telling 2 players", "Stopped."], 5);

    // Both players were told why, rather than left to time out.
    let start = Instant::now();
    loop {
        let told = json_lines(&report)
            .last()
            .and_then(|line| line["ended"]["The server is shutting down."].as_u64());
        if told == Some(2) {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            json_lines(&report).last()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    // What their PlayerRemoving handlers kept was written as they left.
    let written = texts(&saves);
    assert_eq!(
        written
            .iter()
            .filter(|text| text.contains("SawGoodbye"))
            .count(),
        2,
        "{written:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn quit_typed_on_the_console_stops_the_server_cleanly() {
    let (folder, game, saves) = visits_game("quit");
    let mut server = server_with(&game, 0, &[], &[("AXCENITY_SAVE_DIR", saves.as_path())]);
    let mut input = server.process.0.stdin.take().expect("the server's input");
    writeln!(input, "status").unwrap();
    server.wait_for("0 players connected, up", 10);
    writeln!(input, "players").unwrap();
    server.wait_for("Nobody is connected.", 10);
    writeln!(input, "dance").unwrap();
    server.wait_for("Unknown command `dance`", 10);
    writeln!(input, "quit").unwrap();
    let status = exits(&mut server, 10);
    assert!(status.success(), "{status}");
    server.wait_for("Stopped.", 5);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_health_check_answers_with_json_while_the_server_runs() {
    use std::io::Read;
    let (folder, game, saves) = visits_game("health");
    let mut server = server_with(
        &game,
        0,
        &["--health", "0"],
        &[("AXCENITY_SAVE_DIR", saves.as_path())],
    );
    let said = server.wait_for("Health check on http://", 10);
    let address = said
        .iter()
        .find_map(|line| line.split("http://").nth(1))
        .and_then(|rest| rest.strip_suffix("/health"))
        .unwrap()
        .to_owned();
    let get = |path: &str| {
        let mut stream = std::net::TcpStream::connect(&address).unwrap();
        write!(stream, "GET {path} HTTP/1.1\r\nHost: test\r\n\r\n").unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    };
    let answer = get("/health");
    assert!(answer.starts_with("HTTP/1.1 200 OK"), "{answer}");
    let body: serde_json::Value =
        serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["status"], "ok", "{body}");
    assert_eq!(body["players"], 0, "{body}");
    assert_eq!(body["tick_rate"], 60, "{body}");
    assert!(body["frame_p99_ms"].as_f64().unwrap() >= 0.0, "{body}");
    assert!(get("/").starts_with("HTTP/1.1 404"));

    let mut input = server.process.0.stdin.take().unwrap();
    writeln!(input, "quit").unwrap();
    assert!(exits(&mut server, 10).success());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn log_format_json_prints_one_object_a_line_with_joins_by_player() {
    let (folder, game, saves) = visits_game("json-log");
    let mut server = server_with(
        &game,
        0,
        &["--log-format", "json"],
        &[("AXCENITY_SAVE_DIR", saves.as_path())],
    );
    let report = folder.join("bots.jsonl");
    let _bots = bots(
        &game,
        server.port,
        &report,
        &[
            "--count",
            "1",
            "--seconds",
            "30",
            "--idle",
            "--user-id",
            "9300",
        ],
    );
    let mut said = server.wait_for_all(&["Bot1 visit 1", "Bot1 joined."], 30);
    let mut input = server.process.0.stdin.take().unwrap();
    writeln!(input, "quit").unwrap();
    assert!(exits(&mut server, 10).success());
    said.extend(server.wait_for("Stopped.", 5));
    said.extend(server.lines.try_iter());
    let lines: Vec<serde_json::Value> = said
        .iter()
        .map(|line| {
            serde_json::from_str(line).unwrap_or_else(|err| panic!("not JSON ({err}): {line}"))
        })
        .collect();
    for line in &lines {
        for field in ["time", "level", "source", "message"] {
            assert!(line[field].is_string(), "no {field}: {line}");
        }
    }
    let join = lines
        .iter()
        .find(|line| line["event"] == "join")
        .unwrap_or_else(|| panic!("no join: {lines:?}"));
    assert_eq!(join["player"], "Bot1", "{join}");
    assert!(
        lines
            .iter()
            .any(|line| line["source"] == "script" && line["message"] == "Bot1 visit 1"),
        "{lines:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn kick_typed_on_the_console_ends_that_players_game_with_the_reason() {
    let (folder, game, saves) = visits_game("kick");
    let mut server = server_with(&game, 0, &[], &[("AXCENITY_SAVE_DIR", saves.as_path())]);
    let report = folder.join("bots.jsonl");
    let _bots = bots(
        &game,
        server.port,
        &report,
        &[
            "--count",
            "1",
            "--seconds",
            "30",
            "--idle",
            "--user-id",
            "9400",
        ],
    );
    server.wait_for("Bot1 visit 1", 30);
    let mut input = server.process.0.stdin.take().unwrap();
    writeln!(input, "kick nobody").unwrap();
    server.wait_for("Nobody called `nobody` is connected.", 10);
    writeln!(input, "say Restarting soon").unwrap();
    server.wait_for("Said: Restarting soon", 10);
    writeln!(input, "kick bot1 testing the console").unwrap();
    server.wait_for_all(&["Kicking bot1", "Kicked Bot1: testing the console"], 10);
    let start = Instant::now();
    loop {
        let ended = json_lines(&report)
            .last()
            .and_then(|line| line["ended"]["testing the console"].as_u64());
        if ended == Some(1) {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "{:?}",
            json_lines(&report).last()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    writeln!(input, "quit").unwrap();
    assert!(exits(&mut server, 10).success());
    let _ = std::fs::remove_dir_all(&folder);
}
