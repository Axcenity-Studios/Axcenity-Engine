//! The multi-room server over real UDP: rooms open as players come, each
//! player's device gets only their own room's world, a full server turns
//! the next player away, an empty room closes, and RCON lists and opens
//! rooms and stops the server.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::{Duration, Instant};

use axcenity_core::{Value, World};
use axcenity_net::{GameInfo, Network};
use axcenity_script::ScriptRuntime;
use common::*;

/// Each room's first player names its Workspace: a device in another
/// room that saw it would have been sent that room's world.
const FIRST_PLAYER: &str = r#"
game.Players.PlayerAdded:Connect(function(player)
    if game.Workspace:FindFirstChild("FirstPlayer") == nil then
        local first = Instance.new("StringValue")
        first.Name = "FirstPlayer"
        first.Value = player.Name
        first.Parent = game.Workspace
    end
    print("room " .. tostring(game.Workspace:GetAttribute("RoomId")) .. " has " .. player.Name)
end)
"#;

/// A player's device in this process, joined over UDP.
struct Device {
    world: World,
    scripts: ScriptRuntime,
    network: Network,
    log: Vec<String>,
}

impl Device {
    fn join(game: &Path, port: u16, name: &str, user_id: f64) -> Device {
        let project = axcenity_project::load(game).unwrap();
        let mut world = project.world;
        let mut scripts = axcenity_sim::script_runtime();
        scripts.set_user_id(user_id);
        let mut network = Network::new(GameInfo {
            name: project.manifest.name.clone(),
            version: project.manifest.version.clone(),
        });
        network.set_join_name(name);
        network
            .join(&mut world, &mut scripts, &format!("127.0.0.1:{port}"), None)
            .unwrap();
        Device {
            world,
            scripts,
            network,
            log: Vec::new(),
        }
    }

    fn frame(&mut self) {
        let seconds = 1.0 / 60.0;
        self.network
            .receive(&mut self.world, &mut self.scripts, seconds);
        self.scripts.step(&mut self.world, seconds);
        self.network.send(&mut self.world, &mut self.scripts);
        self.log.extend(self.network.take_log());
    }

    /// The name of the first player in this device's room, as its server
    /// wrote it.
    fn first_player(&self) -> Option<String> {
        let first = self
            .world
            .find_first_child(self.world.workspace(), "FirstPlayer")?;
        match self.world.get(first)?.property("Value")? {
            Value::String(name) => Some(name.clone()),
            _ => None,
        }
    }

    fn players(&self) -> Vec<String> {
        let players = self.world.players();
        let mut names: Vec<String> = self
            .world
            .get(players)
            .map(|players| players.children().to_vec())
            .unwrap_or_default()
            .iter()
            .filter_map(|id| self.world.get(*id))
            .map(|player| player.name().to_owned())
            .collect();
        names.sort();
        names
    }
}

/// Runs every device's frames for `seconds`, or until `done`.
fn frames_until(devices: &mut [&mut Device], seconds: u64, done: impl Fn(&[&mut Device]) -> bool) {
    let until = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < until {
        for device in devices.iter_mut() {
            device.frame();
        }
        if done(devices) {
            return;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    let logs: Vec<&Vec<String>> = devices.iter().map(|device| &device.log).collect();
    panic!("never happened in {seconds} s: {logs:?}");
}

/// An RCON connection that has logged in.
struct Rcon {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
}

impl Rcon {
    fn connect(port: u16, password: &str) -> Rcon {
        let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let reader = BufReader::new(stream.try_clone().unwrap());
        let mut rcon = Rcon { stream, reader };
        // `auth`'s answer is one line, with no empty line after.
        writeln!(rcon.stream, "auth {password}").unwrap();
        let mut welcome = String::new();
        rcon.reader.read_line(&mut welcome).unwrap();
        assert_eq!(welcome.trim(), "ok");
        rcon
    }

    /// Sends `line`; its answer, up to the empty line that ends it.
    fn ask(&mut self, line: &str) -> String {
        writeln!(self.stream, "{line}").unwrap();
        let mut answer = String::new();
        loop {
            let mut next = String::new();
            if self.reader.read_line(&mut next).unwrap() == 0 || next.trim().is_empty() {
                return answer;
            }
            answer.push_str(&next);
        }
    }
}

#[test]
fn rooms_open_as_players_come_and_no_room_sees_another() {
    let folder = scratch("rooms");
    let game = folder.join("game");
    copy_folder(Path::new(&example("part")), &game);
    std::fs::write(game.join("scripts/first-player.server.lua"), FIRST_PLAYER).unwrap();
    let rcon_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let server = server_with(
        game.to_str().unwrap(),
        0,
        &[
            "--insecure",
            "--tick-rate",
            "30",
            "--server-mode",
            "instanced",
            "--max-rooms",
            "2",
            "--players-per-room",
            "1",
            "--idle-room-timeout",
            "1",
            "--rcon-port",
            &rcon_port.to_string(),
            "--rcon-password",
            "two-towers",
        ],
        &[],
    );
    server.wait_for("[READY] Serving", 30);
    let mut rcon = Rcon::connect(rcon_port, "two-towers");
    assert!(rcon.ask("rooms").contains("No room is open."));

    // Two players, one room each.
    let mut alpha = Device::join(&game, server.port, "Alpha", 501.0);
    frames_until(&mut [&mut alpha], 30, |d| d[0].first_player().is_some());
    let mut bravo = Device::join(&game, server.port, "Bravo", 502.0);
    frames_until(&mut [&mut alpha, &mut bravo], 30, |d| {
        d[1].first_player().is_some()
    });
    // Some time for anything stray to arrive.
    let settle = Instant::now();
    while settle.elapsed() < Duration::from_secs(2) {
        alpha.frame();
        bravo.frame();
        std::thread::sleep(Duration::from_millis(16));
    }
    let said = server.wait_for_all(&["[ROOM_SPAWNED]", "has Alpha", "has Bravo"], 10);
    assert_eq!(
        said.iter()
            .filter(|line| line.starts_with("[ROOM_SPAWNED]"))
            .count(),
        2,
        "{said:?}"
    );
    assert_eq!(alpha.first_player().as_deref(), Some("Alpha"));
    assert_eq!(bravo.first_player().as_deref(), Some("Bravo"));
    assert_ne!(alpha.network.room(), bravo.network.room());
    assert_eq!(alpha.players(), ["Alpha"]);
    assert_eq!(bravo.players(), ["Bravo"]);
    let alpha_room = match alpha.network.room() {
        Some((id, _)) => id.to_owned(),
        None => panic!("Alpha is in no room: {:?}", alpha.log),
    };
    // The room's Scripts know which room they run in.
    let has_alpha = format!("room {alpha_room} has Alpha");
    assert!(
        said.iter().any(|line| line.contains(&has_alpha)),
        "{said:?}"
    );

    // Both rooms are full and no third may open.
    let mut charlie = Device::join(&game, server.port, "Charlie", 503.0);
    frames_until(&mut [&mut alpha, &mut bravo, &mut charlie], 30, |d| {
        d[2].log
            .iter()
            .any(|line| line.contains("The server is full."))
    });
    let status: serde_json::Value = serde_json::from_str(rcon.ask("status").trim()).unwrap();
    assert_eq!(status["server_mode"], "instanced");
    assert_eq!(status["rooms_active"], 2);
    assert_eq!(status["players"], 2);
    assert_eq!(status["max_rooms"], 2);
    let rooms = rcon.ask("rooms list");
    assert!(
        rooms.contains("Alpha") && rooms.contains("Bravo"),
        "{rooms}"
    );
    assert!(rcon.ask("rooms create").contains("Can't open a room"));

    // Alpha leaves: their room closes a second later.
    alpha
        .network
        .disconnect(&mut alpha.world, &mut alpha.scripts);
    let closed = server.wait_for(&format!("[ROOM_DESTROYED] Room {alpha_room} closed"), 20);
    assert!(
        closed.iter().any(|line| line.contains("[PLAYER_LEAVE]")),
        "{closed:?}"
    );
    // A room opened by hand, and closed by hand.
    let opened = rcon.ask("rooms create");
    assert!(opened.starts_with("Opened room "), "{opened}");
    let id = opened
        .trim()
        .trim_start_matches("Opened room ")
        .trim_end_matches('.')
        .to_owned();
    assert!(
        rcon.ask(&format!("rooms close {id}"))
            .contains("Closing room")
    );
    server.wait_for(&format!("[ROOM_DESTROYED] Room {id} closed"), 20);

    // Stop: Bravo is told, and the server exits cleanly.
    assert_eq!(rcon.ask("stop").trim(), "ok");
    frames_until(&mut [&mut bravo], 20, |d| {
        d[0].log.iter().any(|line| line.contains("shutting down"))
    });
    server.wait_for("Stopped.", 20);
    let mut process = server.process;
    let until = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = process.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < until, "the server never exited");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(status.success(), "{status}");
}
