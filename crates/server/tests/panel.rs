//! The dedicated server as a panel (Pelican, Docker) runs it: its game,
//! port and RCON from `AXC_*` variables, a `[READY]` line once players
//! can join, and RCON answering the console's commands, `stop` among them.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::*;

#[test]
fn a_panel_starts_it_from_the_environment_and_stops_it_over_rcon() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axcenity-server"));
    command
        .arg("--no-port-map")
        .env("AXC_WORLD_PATH", example("part"))
        .env("AXC_PORT", "0")
        .env("AXC_TICK_RATE", "30")
        .env("AXC_RCON_PORT", "0")
        .env("AXC_RCON_PASSWORD", "moat-and-walls")
        .env("AXCENITY_SAVE_DIR", fresh_saves())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut server = Running(command.spawn().expect("the server starts"));
    let (sender, lines) = mpsc::channel();
    for stream in [
        Box::new(server.0.stderr.take().unwrap()) as Box<dyn std::io::Read + Send>,
        Box::new(server.0.stdout.take().unwrap()),
    ] {
        let sender = sender.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
    }
    let mut said = Vec::new();
    let mut wait_for = |text: &str| -> String {
        let start = Instant::now();
        loop {
            if let Some(line) = said.iter().find(|line: &&String| line.contains(text)) {
                return line.clone();
            }
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "the server never said {text:?}: {said:?}"
            );
            if let Ok(line) = lines.recv_timeout(Duration::from_millis(50)) {
                said.push(line);
            }
        }
    };
    let rcon_line = wait_for("RCON on ");
    let ready = wait_for("[READY]");
    assert!(ready.starts_with("[READY] Serving \""), "{ready}");
    assert!(wait_for("frames a second").contains("30 frames a second"));
    let address = rcon_line
        .split("RCON on ")
        .nth(1)
        .unwrap()
        .trim()
        .to_owned();
    assert!(address.starts_with("127.0.0.1:"), "{address}");

    let stream = TcpStream::connect(&address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut writer = stream;
    let mut ask = |line: &str| -> Vec<String> {
        writer.write_all(format!("{line}\n").as_bytes()).unwrap();
        let mut answer = Vec::new();
        loop {
            let mut text = String::new();
            reader.read_line(&mut text).unwrap();
            if text == "\n" || text.is_empty() {
                return answer;
            }
            answer.push(text.trim_end().to_owned());
            // `auth`'s answer is one line, with no empty line after.
            if line.starts_with("auth ") {
                return answer;
            }
        }
    };
    assert_eq!(ask("auth moat-and-walls"), ["ok"]);
    let status = ask("status");
    let status: serde_json::Value = serde_json::from_str(&status[0]).unwrap();
    assert_eq!(status["server_mode"], "single");
    assert_eq!(status["players"], 0);
    assert_eq!(status["rooms_active"], 1);
    assert_eq!(status["rooms"][0]["id"], "main");
    assert!(status["tick_ms"]["p99"].is_number(), "{status}");
    assert_eq!(ask("players"), ["Nobody is connected."]);
    assert_eq!(ask("kick 12345"), ["Nobody called `12345` is connected."]);
    assert_eq!(ask("stop"), ["ok"]);

    let start = Instant::now();
    let status = loop {
        if let Some(status) = server.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "the server is still running"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{status}");
    wait_for("Stopped.");
}
