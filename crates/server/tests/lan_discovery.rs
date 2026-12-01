//! `axcenity-server` answers LAN searches only with `--lan-discovery`
//! (EA07-9): on a public address it would otherwise answer anyone.

mod common;

use std::io::{BufRead, BufReader};
use std::net::{Ipv4Addr, UdpSocket};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use axcenity_net::DISCOVERY_PORT;
use common::{Running, example, scratch};

/// What the server prints up to the line naming its port.
fn start_lines(arguments: &[&str], saves: &std::path::Path) -> Vec<String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axcenity-server"));
    command
        .arg(example("part"))
        .args(["--port", "0", "--no-port-map"])
        .args(arguments)
        .env("AXCENITY_SAVE_DIR", saves)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = Running(command.spawn().expect("the server starts"));
    let (sender, lines) = mpsc::channel();
    for stream in [
        Box::new(child.0.stderr.take().unwrap()) as Box<dyn std::io::Read + Send>,
        Box::new(child.0.stdout.take().unwrap()),
    ] {
        let sender = sender.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
    }
    let start = Instant::now();
    let mut said: Vec<String> = Vec::new();
    while !said.iter().any(|line| line.contains("on UDP port ")) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the server never said its port: {said:?}"
        );
        if let Ok(line) = lines.recv_timeout(Duration::from_millis(50)) {
            said.push(line);
        }
    }
    said
}

#[test]
fn the_server_takes_the_discovery_port_only_when_asked() {
    // Hold the discovery port (or find it held already): a server that
    // tries to answer LAN searches then says it can't.
    let _held = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT));
    let warning = "LAN searches won't find this game";

    let without = start_lines(&[], &scratch("lan-off"));
    assert!(
        !without.iter().any(|line| line.contains(warning)),
        "never tried: {without:?}"
    );

    let with = start_lines(&["--lan-discovery"], &scratch("lan-on"));
    assert!(
        with.iter().any(|line| line.contains(warning)),
        "tried and found it held: {with:?}"
    );
}
