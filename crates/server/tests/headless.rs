//! Runs the real `axcenity-server` binary, as on a machine with no display,
//! and joins it as a player would.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use axcenity_core::{ClassName, World};
use axcenity_net::{GameInfo, Network};

/// Kills the server when the test ends, passing or not.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// An empty save folder for one test's server.
fn own_saves(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-headless-saves-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_server_runs_headless_and_a_player_joins_it() {
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../samples/projects/part");
    let mut command = Command::new(env!("CARGO_BIN_EXE_axcenity-server"));
    command
        .args([example, "--port", "0", "--no-port-map"])
        // Saves of its own: one server at a time per save folder.
        .env("AXCENITY_SAVE_DIR", own_saves("joins"))
        // No display, as on a headless Linux server.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut server = Running(command.spawn().expect("the server starts"));
    let (lines, heard) = mpsc::channel();
    let stderr = server.0.stderr.take().unwrap();
    let stdout = server.0.stdout.take().unwrap();
    for stream in [
        Box::new(stderr) as Box<dyn std::io::Read + Send>,
        Box::new(stdout),
    ] {
        let lines = lines.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let _ = lines.send(line);
            }
        });
    }
    let mut said = Vec::new();
    let wait_for = |said: &mut Vec<String>, text: &str| -> String {
        let start = Instant::now();
        loop {
            if let Some(line) = said.iter().find(|line| line.contains(text)) {
                return line.clone();
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "the server never said \"{text}\": {said:?}"
            );
            if let Ok(line) = heard.recv_timeout(Duration::from_millis(50)) {
                said.push(line);
            }
        }
    };
    // The example's Script runs on the server.
    wait_for(&mut said, "Hello world!");
    let hosting = wait_for(&mut said, "on UDP port");
    let port: u16 = hosting
        .split("on UDP port ")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("no port in {hosting:?}"));

    let mut world = World::new();
    let mut scripts = axcenity_sim::script_runtime();
    let script = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(script, Some(world.starter_player_scripts()))
        .unwrap();
    scripts.start_script(&mut world, script, "scripts/start.client.lua", "");
    let mut network = Network::new(GameInfo {
        name: "Hello Part".to_owned(),
        version: "1.0".to_owned(),
    })
    .with_discovery_port(47931);
    network
        .join(&mut world, &mut scripts, &format!("127.0.0.1:{port}"), None)
        .unwrap();
    let start = Instant::now();
    // Joined, this device follows the server's world (Phase 64).
    while !(network.is_joined() && scripts.is_client_only()) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "never joined: {:?}",
            network.take_log()
        );
        network.receive(&mut world, &mut scripts, 1.0 / 60.0);
        network.send(&mut world, &mut scripts);
        std::thread::sleep(Duration::from_millis(10));
    }
    // A dedicated server has no player of its own.
    let players = world.get(world.players()).unwrap().children().to_vec();
    assert_eq!(
        players,
        [scripts.local_player().unwrap()],
        "only this player"
    );
    assert!(
        !world.get(world.workspace()).unwrap().children().is_empty(),
        "the server's Workspace arrived"
    );
    wait_for(&mut said, "Player joined.");
}

/// `--tick-rate` and `--idle-tick-rate` (performance initiative PI-1): the
/// server runs at its idle rate until a player connects, then at its tick
/// rate, and `--stats-file` says which.
#[test]
fn the_server_runs_slower_while_nobody_is_connected() {
    let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../samples/projects/part");
    let folder = std::env::temp_dir().join(format!("axcenity-tick-rate-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let stats = folder.join("stats.jsonl");
    let mut command = Command::new(env!("CARGO_BIN_EXE_axcenity-server"));
    command
        .args([example, "--port", "0", "--no-port-map", "--insecure"])
        .env("AXCENITY_SAVE_DIR", own_saves("idle"))
        .args([
            "--tick-rate",
            "30",
            "--idle-tick-rate",
            "10",
            "--stats",
            "1",
        ])
        .arg("--stats-file")
        .arg(&stats)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut server = Running(command.spawn().expect("the server starts"));
    // The network's log, which says the port, is on standard error.
    let stdout = BufReader::new(server.0.stderr.take().unwrap());
    let (lines, heard) = mpsc::channel();
    std::thread::spawn(move || {
        for line in stdout.lines().map_while(Result::ok) {
            let _ = lines.send(line);
        }
    });
    let started = Instant::now();
    let port: u16 = loop {
        assert!(started.elapsed() < Duration::from_secs(20), "never hosted");
        if let Ok(line) = heard.recv_timeout(Duration::from_millis(50))
            && let Some(rest) = line.split("on UDP port ").nth(1)
        {
            break rest.split(',').next().unwrap().parse().unwrap();
        }
    };
    let lines_of = |wanted: &dyn Fn(&serde_json::Value) -> bool| -> serde_json::Value {
        let start = Instant::now();
        loop {
            let text = std::fs::read_to_string(&stats).unwrap_or_default();
            if let Some(line) = text
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .find(|line| wanted(line))
            {
                return line;
            }
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "no such stats line in {text}"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // A whole second with nobody connected, after the start's.
    let idle = lines_of(&|line| line["t"].as_f64().unwrap_or(0.0) > 1.5);
    assert_eq!(idle["players"], 0);
    assert_eq!(idle["lowest_rate"], 10);
    assert_eq!(idle["idle_share"], 1.0);
    let fps = idle["fps"].as_f64().unwrap();
    assert!((7.0..=11.0).contains(&fps), "idle at {fps} frames a second");
    if cfg!(target_os = "linux") {
        assert!(idle["cpu_cores"].as_f64().is_some(), "{idle}");
    }
    assert!(idle["memory_bytes"].as_u64().unwrap() > 0, "{idle}");

    let mut world = World::new();
    let mut scripts = axcenity_sim::script_runtime();
    let mut network = Network::new(GameInfo {
        name: "Hello Part".to_owned(),
        version: "1.0".to_owned(),
    })
    .with_discovery_port(47932);
    network
        .join(&mut world, &mut scripts, &format!("127.0.0.1:{port}"), None)
        .unwrap();
    let joined = Instant::now();
    let mut player_line = None;
    while player_line.is_none() {
        assert!(joined.elapsed() < Duration::from_secs(20), "never joined");
        network.receive(&mut world, &mut scripts, 1.0 / 60.0);
        network.send(&mut world, &mut scripts);
        std::thread::sleep(Duration::from_millis(10));
        let text = std::fs::read_to_string(&stats).unwrap_or_default();
        // A whole interval with the player in.
        player_line = text
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .find(|line| line["players"] == 1 && line["idle_share"] == 0.0);
    }
    let playing = player_line.unwrap();
    let fps = playing["fps"].as_f64().unwrap();
    assert!(
        (24.0..=31.0).contains(&fps),
        "playing at {fps} frames a second"
    );
    assert_eq!(playing["lowest_rate"], 30);
    let _ = std::fs::remove_dir_all(&folder);
}
