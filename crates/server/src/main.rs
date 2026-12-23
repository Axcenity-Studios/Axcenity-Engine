//! `axcenity-server <game> [--port <port>] [--password <text>] [--max-players <n>] [--stats <s>]
//! [--bench <frames> [--bench-clients <n>]]`: a
//! dedicated server (Phase 63). It loads a project folder or a `.axgame`,
//! runs the game's Scripts (never its LocalScripts: it has no player of
//! its own) and physics at 60 frames a second with no window, audio or
//! GPU, and hosts the game on UDP for players to `--join`.
//!
//! Players who join appear in the server's `Players` and fire `PlayerAdded`
//! in its Scripts; their devices follow its world and run their
//! LocalScripts there, and RemoteEvents and RemoteFunctions cross between
//! them (Phase 64). Nothing in ServerStorage or ServerScriptService leaves
//! the server.
//!
//! `--bench <frames>` runs frames back to back at a fixed 1/60 s, without
//! waiting, prints each step's times after a warm-up and quits (roadmap
//! I1, `docs/benchmarks.md`). `--bench-clients <n>` hosts in memory
//! instead and joins `n` loopback players that read everything sent to
//! them, so the bench measures replication to `n` players (roadmap M7);
//! measuring starts once they all have their snapshot.
//!
//! `--max-players <n>` takes up to n players whatever the game's
//! `Players.MaxPlayers` says (scale tests, multiplayer readiness MP1).
//! `--kick-flags <n>` kicks a player whose device is flagged n times in a
//! minute for sending what a game client doesn't (MP3; 5 unless told, 0
//! never).
//! `--shield-evidence <folder|off>` is where Shield writes each session's
//! evidence (Phase 5); `--shield-replay <file.replay>` checks a recorded
//! game against the game's Shield policy (or `--shield-policy`'s) and
//! quits. `--shield-dry-run` records what Shield's enforcement would do
//! and does none of it (Phase 6). Shield's bans are kept in
//! `shield-bans.json` beside the saves, and the console's `ban`, `unban`,
//! `bans` and `history` manage them. At start it hashes the game's
//! scripts and data and checks their developer signature (Phase 7);
//! `--require-signed-by <key>` won't serve a game that key didn't sign.
//! `--stats <seconds>` prints a line that often while serving: frame times,
//! players, and their round trips, loss and bandwidth; `--stats-file
//! <path>` also writes each as a JSON line.

use std::ffi::OsString;
use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use axcenity_assets::Assets;
use axcenity_character::MoveInput;
use axcenity_core::bench::{BenchRun, Laps};
use axcenity_core::{ClassName, World};
use axcenity_net::{Client, GameInfo, Join, Network, SessionEvent};
use axcenity_script::{OutputKind, ScriptRuntime};
use axcenity_sim::{FrameCtx, HostIo, Hosts, Schedule, Sim};
use output::Level;

mod console;
mod exchange;
mod health;
mod heartbeat;
mod http_out;
mod output;
mod rate;
mod rcon;
mod rooms;
mod stats;
mod status;
mod template;

const USAGE: &str = "usage: axcenity-server <project-folder | game.axgame | --world-path <game>> [--port <port>] [--password <text>] [--max-players <n>] [--kick-flags <n>] [--insecure] [--data <folder>] [--store <file>] [--hub <[address:]port> | --hub-join <address:port>] [--hub-secret <text>] [--hub-name <name>] [--relay <address:port>] [--no-port-map] [--health <[address:]port>] [--log-format text|json] [--emulate <ms>[,<jitter ms>[,<loss %>]]] [--lan-discovery] [--character-authority client|server] [--tick-rate <hz>] [--idle-tick-rate <hz>] [--script-memory <MiB>] [--shield-evidence <folder|off>] [--shield-dry-run] [--require-signed-by <key>] [--shield-rules <file.shield-rules.json> --shield-rules-key <key|file.pub>] [--stats <seconds> [--stats-file <path>]] [--rcon-port <[address:]port>] [--rcon-password <text>] [--master-url <url>] [--server-mode single|lobby|instanced|persistent] [--max-rooms <n>] [--players-per-room <n>] [--idle-room-timeout <seconds>] [--players-change-rooms] [--bench <frames> [--bench-clients <n>] [--bench-report <folder>]]  (or --shield-replay <file.replay> [--shield-policy <shield.json>], or --shield-export <file.shield-export.json>, or --version [--json])\n\
                     example: cargo run -p axcenity-server -- crates/samples/projects/part --port 47800\n\
                     The server is secured: players get a connect token from TCP on the same port, \
                     and every packet is encrypted. --insecure turns that off (LAN only); \
                     --data is where it keeps its certificate, saves and replays (the engine's data folder unless given); \
                     one server at a time per folder. \
                     --store is the file DatabaseService keeps lasting data in (store.sqlite3 in the saves folder unless given); servers of one game may share it. \
                     --relay also takes players through an axcenity-relay, which gives the game a join code. \
                     The server asks the router to forward its port (UPnP, PCP or NAT-PMP); --no-port-map doesn't. \
                     --character-authority sets Players.CharacterAuthority for this run: server moves players' characters from their input. \
                     --tick-rate is frames a second (10 to 240, 60 unless given; physics keeps its 1/60 s step); \
                     --idle-tick-rate is a slower rate while nobody is connected or connecting. \
                     --script-memory is how many MiB each side's scripts may hold (1024 unless given, 0 for no limit). \
                     --bench-report also saves a --bench run as a performance report (JSON, CSV, Markdown) in that folder. \
                     --health answers GET /health with JSON (players, frame_p99_ms, tick_rate, uptime_s); a bare port is this machine only, 0.0.0.0:<port> for a container's probe. \
                     --log-format json prints one JSON object a line (time, level, source, event, player, reason, message). \
                     --emulate makes the network worse for testing: every packet in and out waits that many ms (give or take the jitter) and that share is lost, so --emulate 75,10,2 is about a 150 ms round trip with 2% loss each way. \
                     --lan-discovery answers LAN searches (FindLanGames) from local networks; off unless given. \
                     --shield-evidence is where the session's Shield evidence is written as JSON lines (shield-evidence beside its saves unless given; off writes none); files older than shield.json's retention_days are removed at start. \
                     --shield-dry-run records what Shield's enforcement (shield.json's kicks, steps and bans) would do, and does none of it; bans are kept in shield-bans.json beside the saves. \
                     --require-signed-by won't serve a game unless the developer key it names (its hex, or at least its first 16 digits) signed it with Build Game, and its scripts and data haven't changed since. \
                     --shield-rules takes a signed Shield rule bundle over the game's shield.json (its signature is the file with .minisig added), believed only when --shield-rules-key (a minisign public key, or its .pub file) signed it, and refused if it would loosen anything: it can turn rules on, make them flag sooner, refuse known-bad builds, revoke developer keys and bring bans of Steam players. \
                     --shield-export writes the saves' Shield evidence and bans to an export file another server can take the bans from (`bans import` on its console), and quits. \
                     --shield-replay checks a recorded game (ReplayService) against the game's shield.json, or --shield-policy's, prints what it would refuse, flag and kick, and quits. \
                     SIGTERM, Ctrl+C or `quit` typed on its input stop it cleanly: players are told and their data saved. \
                     --rcon-password turns on the console over TCP on --rcon-port (27025 unless given; a bare port is this machine only, 0.0.0.0:<port> for others): send `auth <password>` first, then commands; each reply ends with an empty line. \
                     --master-url gets a JSON POST every 10 s (players, rooms, capacity) for a server list. \
                     A panel can set AXC_WORLD_PATH, AXC_PORT, AXC_TICK_RATE, AXC_RCON_PORT, AXC_RCON_PASSWORD and AXC_MASTER_URL instead of those flags; a flag given wins. \
                     Lifecycle lines start with [READY], [PLAYER_JOIN] or [PLAYER_LEAVE] for a panel's console rules. \
                     Type `help` for the other commands.";

/// `--emulate`'s `<ms>[,<jitter ms>[,<loss %>]]`, or `None` when it isn't
/// that: whole or fractional milliseconds, and a loss from 0 to 100.
fn parse_conditions(text: &str) -> Option<axcenity_net::Conditions> {
    let numbers: Vec<f64> = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.0)
        })
        .collect::<Option<_>>()?;
    let (latency, jitter, loss) = match numbers[..] {
        [latency] => (latency, 0.0, 0.0),
        [latency, jitter] => (latency, jitter, 0.0),
        [latency, jitter, loss] if loss <= 100.0 => (latency, jitter, loss),
        _ => return None,
    };
    Some(axcenity_net::Conditions {
        latency: std::time::Duration::from_secs_f64(latency / 1000.0),
        jitter: std::time::Duration::from_secs_f64(jitter / 1000.0),
        loss: loss / 100.0,
    })
}

/// What the server was started with.
#[derive(Debug, Default, PartialEq)]
struct Arguments {
    game: Option<PathBuf>,
    port: Option<u16>,
    password: Option<String>,
    /// `--bench <frames>`: measure that many frames, print them and quit.
    bench: Option<usize>,
    /// `--bench-clients <n>`: loopback players to replicate to while
    /// measuring.
    bench_clients: usize,
    /// `--bench-report <folder>`: also save the run as a performance report.
    bench_report: Option<PathBuf>,
    /// `--max-players <n>`: instead of the game's `Players.MaxPlayers`.
    max_players: Option<u32>,
    /// `--kick-flags <n>`: instead of the game's Shield policy's
    /// `kick_after_flags` (5 unless its `shield.json` says otherwise).
    kick_flags: Option<usize>,
    /// `--stats <seconds>`: how often to print the server's numbers.
    stats: Option<f64>,
    /// `--stats-file <path>`: where to write them as JSON lines too.
    stats_file: Option<PathBuf>,
    /// `--insecure`: no connect tokens or encryption (MP4), for a LAN.
    insecure: bool,
    /// `--data <folder>`: where the server keeps its certificate, saves
    /// (`saves/<game>`) and replays.
    data: Option<PathBuf>,
    /// `--store <file>`: the `DatabaseService` file, which servers of one
    /// game may share (RP-02); `store.sqlite3` in the save folder unless
    /// given.
    store: Option<PathBuf>,
    /// `--hub <[address:]port>`: run the game's hub (HubService, RP-03)
    /// here for other servers to join.
    hub: Option<std::net::SocketAddr>,
    /// `--hub-join <address:port>`: use another server's hub.
    hub_join: Option<String>,
    /// `--hub-secret`: what servers prove to the hub.
    hub_secret: Option<String>,
    /// `--hub-name`: this server's name to the others.
    hub_name: Option<String>,
    /// `--relay <address:port>`: an `axcenity-relay` for a join code (MP5).
    relay: Option<String>,
    /// `--no-port-map`: don't ask the router to forward the port (MP5b).
    no_port_map: bool,
    /// `--emulate <ms>[,<jitter ms>[,<loss %>]]`: a worse network on the
    /// UDP socket, for tests (engineering audit EA07-10).
    emulate: Option<axcenity_net::Conditions>,
    /// `--character-authority client|server`: instead of the game's
    /// `Players.CharacterAuthority` (MP6a).
    character_authority: Option<String>,
    /// `--tick-rate <hz>`: frames a second (PI-1).
    tick_rate: Option<u32>,
    /// `--idle-tick-rate <hz>`: frames a second while nobody is connected.
    idle_tick_rate: Option<u32>,
    /// `--health <[address:]port>`: answer `GET /health` there (EA07-12).
    health: Option<std::net::SocketAddr>,
    /// `--log-format json`: one JSON object a line (EA07-12).
    json_log: bool,
    /// `--lan-discovery`: answer LAN searches (EA07-9: off by default, so
    /// a server on a public address answers no one).
    lan_discovery: bool,
    /// `--script-memory <MiB>`: instead of `script::MEMORY_LIMIT` (0: none).
    script_memory: Option<usize>,
    /// `--shield-evidence <folder|off>`: where Shield's evidence files go
    /// (`Some(None)` writes none); unless given, `shield-evidence` beside
    /// the server's saves (Shield Phase 5).
    shield_evidence: Option<Option<PathBuf>>,
    /// `--shield-replay <file.replay>`: check a recorded game against the
    /// game's Shield policy, print what it would flag, and quit.
    shield_replay: Option<PathBuf>,
    /// `--shield-policy <shield.json>`: the policy `--shield-replay`
    /// checks with, instead of the game's.
    shield_policy: Option<PathBuf>,
    /// `--shield-dry-run`: Shield records what it would do, and does
    /// none of it (Phase 6).
    shield_dry_run: bool,
    /// `--require-signed-by <key>`: serve the game only when that
    /// developer key signed it (Phase 7).
    require_signed_by: Option<String>,
    /// `--shield-export <file>`: write the saves' Shield evidence and bans
    /// to an export file and quit (Phase 10).
    shield_export: Option<PathBuf>,
    /// `--shield-rules <file>`: a signed rule bundle over the game's
    /// policy, checked with `--shield-rules-key` (Phase 10).
    shield_rules: Option<PathBuf>,
    /// `--shield-rules-key <key|file>`: the minisign public key the rule
    /// bundle must be signed by.
    shield_rules_key: Option<String>,
    /// `--rcon-port <[address:]port>`: the console over TCP (a bare port
    /// is this machine's only).
    rcon: Option<std::net::SocketAddr>,
    /// `--rcon-password <text>`: what RCON connections must send first.
    rcon_password: Option<String>,
    /// `--master-url <url>`: where the heartbeat goes every 10 s.
    master_url: Option<String>,
    /// `--server-mode lobby|instanced|persistent`: rooms (`rooms.rs`)
    /// instead of one world; any room flag turns them on (instanced).
    server_mode: Option<axcenity_net::rooms::ServerMode>,
    /// `--server-mode single`: one world, whatever room flags say (a
    /// panel's defaults set them all).
    one_world: bool,
    /// `--max-rooms <n>`: rooms open at once at most (8).
    max_rooms: Option<usize>,
    /// `--players-per-room <n>`: each room's `Players.MaxPlayers` (16).
    players_per_room: Option<usize>,
    /// `--idle-room-timeout <seconds>`: how long a room stays open empty
    /// (30).
    idle_room_timeout: Option<u64>,
    /// `--players-change-rooms`: a player's device may ask to change room
    /// by itself; otherwise only the game's Scripts move players
    /// (`TravelService`, RP-04).
    players_change_rooms: bool,
}

/// Each environment variable a panel (Pelican, Docker) can set instead of
/// a flag, and its flag. A flag given on the command line wins.
const ENVIRONMENT: &[(&str, &str)] = &[
    ("AXC_WORLD_PATH", "--world-path"),
    ("AXC_PORT", "--port"),
    ("AXC_TICK_RATE", "--tick-rate"),
    ("AXC_RCON_PORT", "--rcon-port"),
    ("AXC_RCON_PASSWORD", "--rcon-password"),
    ("AXC_MASTER_URL", "--master-url"),
    ("AXC_SERVER_MODE", "--server-mode"),
    ("AXC_MAX_ROOMS", "--max-rooms"),
    ("AXC_PLAYERS_PER_ROOM", "--players-per-room"),
    ("AXC_IDLE_ROOM_TIMEOUT", "--idle-room-timeout"),
    ("AXC_STORE_PATH", "--store"),
    ("AXC_HUB_PORT", "--hub"),
    ("AXC_HUB_JOIN", "--hub-join"),
    ("AXC_HUB_SECRET", "--hub-secret"),
    ("AXC_HUB_NAME", "--hub-name"),
];

/// The default RCON port, when only `--rcon-password` is given.
const RCON_PORT: u16 = 27025;

impl Arguments {
    fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Arguments> {
        let mut parsed = Arguments::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let text = argument.to_string_lossy().into_owned();
            match text.as_str() {
                "--port" => {
                    let port = arguments
                        .next()
                        .map(|port| port.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let Ok(port) = port.parse::<u16>() else {
                        bail!("--port takes a number from 0 to 65535, not `{port}`\n\n{USAGE}");
                    };
                    parsed.port = Some(port);
                }
                "--password" => {
                    let Some(password) = arguments.next() else {
                        bail!("--password takes the password players join with\n\n{USAGE}");
                    };
                    parsed.password = Some(password.to_string_lossy().into_owned());
                }
                "--bench" => {
                    let frames = arguments
                        .next()
                        .and_then(|frames| frames.to_str()?.parse::<usize>().ok())
                        .filter(|&frames| frames > 0);
                    let Some(frames) = frames else {
                        bail!("--bench takes how many frames to measure, such as 600\n\n{USAGE}");
                    };
                    parsed.bench = Some(frames);
                }
                "--bench-clients" => {
                    let clients = arguments
                        .next()
                        .and_then(|clients| clients.to_str()?.parse::<usize>().ok());
                    let Some(clients) = clients else {
                        bail!(
                            "--bench-clients takes how many players to join, such as 8\n\n{USAGE}"
                        );
                    };
                    parsed.bench_clients = clients;
                }
                "--bench-report" => {
                    let Some(folder) = arguments.next() else {
                        bail!("--bench-report takes the folder to save the report in\n\n{USAGE}");
                    };
                    parsed.bench_report = Some(PathBuf::from(folder));
                }
                "--max-players" => {
                    let max = arguments
                        .next()
                        .and_then(|max| max.to_str()?.parse::<u32>().ok())
                        .filter(|&max| max > 0);
                    let Some(max) = max else {
                        bail!(
                            "--max-players takes how many players at most, such as 32\n\n{USAGE}"
                        );
                    };
                    parsed.max_players = Some(max);
                }
                "--kick-flags" => {
                    let flags = arguments
                        .next()
                        .and_then(|flags| flags.to_str()?.parse::<usize>().ok());
                    let Some(flags) = flags else {
                        bail!(
                            "--kick-flags takes how many flags in a minute kick a player, such as 5 (0 never)\n\n{USAGE}"
                        );
                    };
                    parsed.kick_flags = Some(flags);
                }
                "--stats" => {
                    let seconds = arguments
                        .next()
                        .and_then(|seconds| seconds.to_str()?.parse::<f64>().ok())
                        .filter(|&seconds| seconds > 0.0);
                    let Some(seconds) = seconds else {
                        bail!("--stats takes how often to print, in seconds, such as 5\n\n{USAGE}");
                    };
                    parsed.stats = Some(seconds);
                }
                "--stats-file" => {
                    let Some(path) = arguments.next() else {
                        bail!("--stats-file takes a path\n\n{USAGE}");
                    };
                    parsed.stats_file = Some(PathBuf::from(path));
                }
                "--tick-rate" | "--idle-tick-rate" => {
                    let rate = arguments
                        .next()
                        .and_then(|rate| rate.to_str()?.parse().ok());
                    let Some(rate) = rate else {
                        bail!("{text} takes frames a second, such as 30\n\n{USAGE}");
                    };
                    if text == "--tick-rate" {
                        parsed.tick_rate = Some(rate);
                    } else {
                        parsed.idle_tick_rate = Some(rate);
                    }
                }
                "--insecure" => parsed.insecure = true,
                "--no-port-map" => parsed.no_port_map = true,
                "--emulate" => {
                    let text = arguments
                        .next()
                        .map(|text| text.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let Some(conditions) = parse_conditions(&text) else {
                        bail!(
                            "--emulate takes the delay in ms, then optionally the jitter in ms and the loss in percent, such as 75,10,2\n\n{USAGE}"
                        );
                    };
                    parsed.emulate = Some(conditions);
                }
                "--log-format" => {
                    let format = arguments
                        .next()
                        .map(|a| a.to_string_lossy().to_ascii_lowercase())
                        .unwrap_or_default();
                    parsed.json_log = match format.as_str() {
                        "json" => true,
                        "text" => false,
                        _ => bail!("--log-format takes text or json\n\n{USAGE}"),
                    };
                }
                "--health" => {
                    let given = arguments
                        .next()
                        .map(|a| a.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let Some(address) = health::parse_address(&given) else {
                        bail!(
                            "--health takes a port, such as 8080 (this machine only), or an address and port, such as 0.0.0.0:8080\n\n{USAGE}"
                        );
                    };
                    parsed.health = Some(address);
                }
                "--lan-discovery" => parsed.lan_discovery = true,
                "--players-change-rooms" => parsed.players_change_rooms = true,
                "--character-authority" => {
                    let authority = arguments
                        .next()
                        .map(|a| a.to_string_lossy().to_ascii_lowercase())
                        .filter(|a| a == "client" || a == "server");
                    let Some(authority) = authority else {
                        bail!(
                            "--character-authority takes client (players' devices move their characters) or server\n\n{USAGE}"
                        );
                    };
                    parsed.character_authority = Some(if authority == "server" {
                        "Server".to_owned()
                    } else {
                        "Client".to_owned()
                    });
                }
                "--relay" => {
                    let Some(relay) = arguments.next() else {
                        bail!(
                            "--relay takes the relay's address and port, such as relay.example.com:47810\n\n{USAGE}"
                        );
                    };
                    parsed.relay = Some(relay.to_string_lossy().into_owned());
                }
                "--store" => {
                    let Some(file) = arguments.next() else {
                        bail!(
                            "--store takes the database file DatabaseService keeps games' lasting data in, such as /srv/axcenity/castle.sqlite3\n\n{USAGE}"
                        );
                    };
                    parsed.store = Some(PathBuf::from(file));
                }
                "--hub" => {
                    let given = arguments
                        .next()
                        .map(|a| a.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let Some(address) = health::parse_address(&given) else {
                        bail!(
                            "--hub takes a port, such as 47830 (this machine only), or an address and port, such as 0.0.0.0:47830\n\n{USAGE}"
                        );
                    };
                    parsed.hub = Some(address);
                }
                "--hub-join" | "--hub-secret" | "--hub-name" => {
                    let Some(value) = arguments
                        .next()
                        .map(|a| a.to_string_lossy().trim().to_owned())
                        .filter(|value| !value.is_empty())
                    else {
                        bail!(
                            "{} takes {}\n\n{USAGE}",
                            text,
                            match text.as_str() {
                                "--hub-join" =>
                                    "the address and port of the server running the hub, such as 192.168.1.20:47830",
                                "--hub-secret" =>
                                    "the hub's secret, at least 12 characters, the same on every server of the game",
                                _ => "this server's name to the game's other servers, such as eu-1",
                            }
                        );
                    };
                    match text.as_str() {
                        "--hub-join" => parsed.hub_join = Some(value),
                        "--hub-secret" => parsed.hub_secret = Some(value),
                        _ => parsed.hub_name = Some(value),
                    }
                }
                "--data" => {
                    let Some(folder) = arguments.next() else {
                        bail!(
                            "--data takes the folder the server keeps its certificate, saves and replays in\n\n{USAGE}"
                        );
                    };
                    parsed.data = Some(PathBuf::from(folder));
                }
                "--script-memory" => {
                    let mebibytes = arguments
                        .next()
                        .and_then(|value| value.to_str()?.parse::<usize>().ok())
                        .filter(|&mebibytes| mebibytes <= 1 << 24);
                    let Some(mebibytes) = mebibytes else {
                        bail!(
                            "--script-memory takes how many MiB scripts may hold, such as 2048 (0 no limit)\n\n{USAGE}"
                        );
                    };
                    parsed.script_memory = Some(mebibytes);
                }
                "--shield-evidence" => {
                    let Some(folder) = arguments.next() else {
                        bail!(
                            "--shield-evidence takes the folder Shield's evidence files go in, or off\n\n{USAGE}"
                        );
                    };
                    parsed.shield_evidence = Some(if folder.eq_ignore_ascii_case("off") {
                        None
                    } else {
                        Some(PathBuf::from(folder))
                    });
                }
                "--shield-dry-run" => parsed.shield_dry_run = true,
                "--require-signed-by" => {
                    let Some(key) = arguments.next().and_then(|key| key.into_string().ok()) else {
                        bail!("--require-signed-by takes a developer key (its hex)\n\n{USAGE}");
                    };
                    let key = key.trim().to_ascii_lowercase();
                    if key.len() < axcenity_net::FINGERPRINT_DIGITS
                        || !key.bytes().all(|byte| byte.is_ascii_hexdigit())
                    {
                        bail!(
                            "--require-signed-by takes a developer key's hex, at least its first {} digits\n\n{USAGE}",
                            axcenity_net::FINGERPRINT_DIGITS
                        );
                    }
                    parsed.require_signed_by = Some(key);
                }
                "--shield-export" | "--shield-rules" => {
                    let Some(file) = arguments.next() else {
                        bail!(
                            "{text} takes a file: --shield-export the export to write, --shield-rules a signed .shield-rules.json\n\n{USAGE}"
                        );
                    };
                    if text == "--shield-export" {
                        parsed.shield_export = Some(PathBuf::from(file));
                    } else {
                        parsed.shield_rules = Some(PathBuf::from(file));
                    }
                }
                "--shield-rules-key" => {
                    let Some(key) = arguments.next().and_then(|key| key.into_string().ok()) else {
                        bail!(
                            "--shield-rules-key takes the minisign public key the rule bundle is signed by, or its .pub file\n\n{USAGE}"
                        );
                    };
                    parsed.shield_rules_key = Some(key);
                }
                "--shield-replay" | "--shield-policy" => {
                    let Some(file) = arguments.next() else {
                        bail!(
                            "{text} takes a file: --shield-replay a recorded .replay, --shield-policy a shield.json\n\n{USAGE}"
                        );
                    };
                    if text == "--shield-replay" {
                        parsed.shield_replay = Some(PathBuf::from(file));
                    } else {
                        parsed.shield_policy = Some(PathBuf::from(file));
                    }
                }
                "--world-path" => {
                    let Some(path) = arguments.next() else {
                        bail!(
                            "--world-path takes the game to serve: a project folder or a .axgame\n\n{USAGE}"
                        );
                    };
                    if parsed.game.is_some() {
                        bail!("only one game can be served at a time\n\n{USAGE}");
                    }
                    parsed.game = Some(PathBuf::from(path));
                }
                "--rcon-port" => {
                    let given = arguments
                        .next()
                        .map(|a| a.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let Some(address) = health::parse_address(&given) else {
                        bail!(
                            "--rcon-port takes a port, such as 27025 (this machine only), or an address and port, such as 0.0.0.0:27025\n\n{USAGE}"
                        );
                    };
                    parsed.rcon = Some(address);
                }
                "--rcon-password" => {
                    let password = arguments
                        .next()
                        .map(|a| a.to_string_lossy().into_owned())
                        .filter(|password| !password.trim().is_empty());
                    let Some(password) = password else {
                        bail!(
                            "--rcon-password takes the password RCON connections send first\n\n{USAGE}"
                        );
                    };
                    parsed.rcon_password = Some(password);
                }
                "--master-url" => {
                    let url = arguments
                        .next()
                        .map(|a| a.to_string_lossy().into_owned())
                        .filter(|url| heartbeat::valid_url(url));
                    let Some(url) = url else {
                        bail!(
                            "--master-url takes an http:// or https:// address for the heartbeat\n\n{USAGE}"
                        );
                    };
                    parsed.master_url = Some(url);
                }
                "--server-mode" => {
                    let text = arguments
                        .next()
                        .map(|mode| mode.to_string_lossy().trim().to_ascii_lowercase())
                        .unwrap_or_default();
                    if text == "single" {
                        parsed.one_world = true;
                        parsed.server_mode = None;
                    } else {
                        let Some(mode) = axcenity_net::rooms::ServerMode::parse(&text) else {
                            bail!(
                                "--server-mode takes single (one world, no rooms), lobby, instanced (rooms open as players come) or persistent\n\n{USAGE}"
                            );
                        };
                        parsed.server_mode = Some(mode);
                        parsed.one_world = false;
                    }
                }
                "--max-rooms" | "--players-per-room" => {
                    let n = arguments
                        .next()
                        .and_then(|n| n.to_str()?.parse::<usize>().ok())
                        .filter(|&n| (1..=1024).contains(&n));
                    let Some(n) = n else {
                        bail!("{text} takes a number from 1 to 1024, such as 8\n\n{USAGE}");
                    };
                    if text == "--max-rooms" {
                        parsed.max_rooms = Some(n);
                    } else {
                        parsed.players_per_room = Some(n);
                    }
                }
                "--idle-room-timeout" => {
                    let seconds = arguments
                        .next()
                        .and_then(|seconds| seconds.to_str()?.parse::<u64>().ok())
                        .filter(|&seconds| seconds <= 86_400);
                    let Some(seconds) = seconds else {
                        bail!(
                            "--idle-room-timeout takes how many seconds an empty room stays open, such as 30\n\n{USAGE}"
                        );
                    };
                    parsed.idle_room_timeout = Some(seconds);
                }
                "--help" | "-h" => bail!("{USAGE}"),
                _ if text.starts_with("--") => bail!("unknown option `{text}`\n\n{USAGE}"),
                _ if parsed.game.is_none() => parsed.game = Some(PathBuf::from(argument)),
                _ => bail!("only one game can be served at a time\n\n{USAGE}"),
            }
        }
        if parsed.stats_file.is_some() && parsed.stats.is_none() {
            bail!("--stats-file only goes with --stats\n\n{USAGE}");
        }
        if parsed.bench_clients > 0 && parsed.bench.is_none() {
            bail!("--bench-clients only goes with --bench\n\n{USAGE}");
        }
        if parsed.bench_report.is_some() && parsed.bench.is_none() {
            bail!("--bench-report only goes with --bench\n\n{USAGE}");
        }
        if parsed.shield_rules.is_some() != parsed.shield_rules_key.is_some() {
            bail!(
                "--shield-rules and --shield-rules-key go together: a bundle is taken only when the key you name signed it\n\n{USAGE}"
            );
        }
        if parsed.shield_policy.is_some() && parsed.shield_replay.is_none() {
            bail!("--shield-policy only goes with --shield-replay\n\n{USAGE}");
        }
        if let Err(reason) = parsed.rates() {
            bail!("{reason}\n\n{USAGE}");
        }
        Ok(parsed)
    }

    /// The command line, with the environment's `AXC_*` variables
    /// ([`ENVIRONMENT`]) for the flags it doesn't give, and RCON's port
    /// when only its password is given (RCON is on only with a password).
    fn parse_with_env(
        arguments: impl IntoIterator<Item = OsString>,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Arguments> {
        let mut parsed = Arguments::parse(arguments)?;
        for &(variable, flag) in ENVIRONMENT {
            let Some(value) = env(variable).filter(|value| !value.trim().is_empty()) else {
                continue;
            };
            let from_env = Arguments::parse([OsString::from(flag), OsString::from(value.trim())])
                .map_err(|err| anyhow::anyhow!("{variable}: {err}"))?;
            match flag {
                "--world-path" => parsed.game = parsed.game.take().or(from_env.game),
                "--port" => parsed.port = parsed.port.or(from_env.port),
                "--tick-rate" => parsed.tick_rate = parsed.tick_rate.or(from_env.tick_rate),
                "--rcon-port" => parsed.rcon = parsed.rcon.or(from_env.rcon),
                "--rcon-password" => {
                    parsed.rcon_password = parsed.rcon_password.take().or(from_env.rcon_password);
                }
                "--master-url" => {
                    parsed.master_url = parsed.master_url.take().or(from_env.master_url);
                }
                "--server-mode" => {
                    if parsed.server_mode.is_none() && !parsed.one_world {
                        parsed.server_mode = from_env.server_mode;
                        parsed.one_world = from_env.one_world;
                    }
                }
                "--max-rooms" => parsed.max_rooms = parsed.max_rooms.or(from_env.max_rooms),
                "--players-per-room" => {
                    parsed.players_per_room = parsed.players_per_room.or(from_env.players_per_room);
                }
                "--idle-room-timeout" => {
                    parsed.idle_room_timeout =
                        parsed.idle_room_timeout.or(from_env.idle_room_timeout);
                }
                "--store" => parsed.store = parsed.store.take().or(from_env.store),
                "--hub" => parsed.hub = parsed.hub.or(from_env.hub),
                "--hub-join" => parsed.hub_join = parsed.hub_join.take().or(from_env.hub_join),
                "--hub-secret" => {
                    parsed.hub_secret = parsed.hub_secret.take().or(from_env.hub_secret);
                }
                "--hub-name" => parsed.hub_name = parsed.hub_name.take().or(from_env.hub_name),
                _ => unreachable!("every variable has its flag"),
            }
        }
        if parsed.hub.is_some() && parsed.hub_join.is_some() {
            bail!(
                "give --hub (run the game's hub here) or --hub-join (use another server's), not both\n\n{USAGE}"
            );
        }
        if (parsed.hub.is_some() || parsed.hub_join.is_some())
            && parsed
                .hub_secret
                .as_ref()
                .is_none_or(|secret| secret.chars().count() < axcenity_hub::MIN_SECRET)
        {
            bail!(
                "--hub and --hub-join need --hub-secret (or AXC_HUB_SECRET), at least {} characters, the same on every server of the game\n\n{USAGE}",
                axcenity_hub::MIN_SECRET
            );
        }
        if parsed.rcon.is_some() && parsed.rcon_password.is_none() {
            bail!(
                "RCON needs a password: give --rcon-password (or AXC_RCON_PASSWORD) with --rcon-port\n\n{USAGE}"
            );
        }
        if parsed.rcon_password.is_some() && parsed.rcon.is_none() {
            parsed.rcon = Some(std::net::SocketAddr::from((
                std::net::Ipv4Addr::LOCALHOST,
                RCON_PORT,
            )));
        }
        if let Err(reason) = parsed.rates() {
            bail!("{reason}\n\n{USAGE}");
        }
        if parsed.rooms().is_some() {
            let not_with_rooms = [
                ("--bench", parsed.bench.is_some()),
                ("--stats", parsed.stats.is_some()),
                ("--relay", parsed.relay.is_some()),
                ("--lan-discovery", parsed.lan_discovery),
                ("--emulate", parsed.emulate.is_some()),
                ("--max-players", parsed.max_players.is_some()),
            ];
            if let Some((flag, _)) = not_with_rooms.iter().find(|(_, given)| *given) {
                bail!(
                    "{flag} doesn't go with rooms (--server-mode, --max-rooms, --players-per-room, --idle-room-timeout, --players-change-rooms){}\n\n{USAGE}",
                    if *flag == "--max-players" {
                        ": give --players-per-room"
                    } else {
                        ""
                    }
                );
            }
        }
        Ok(parsed)
    }
}

impl Arguments {
    /// The rooms' rules when any room flag is given (a multi-room server),
    /// else `None` (one world).
    fn rooms(&self) -> Option<axcenity_net::rooms::RoomRules> {
        if self.one_world {
            return None;
        }
        if self.server_mode.is_none()
            && self.max_rooms.is_none()
            && self.players_per_room.is_none()
            && self.idle_room_timeout.is_none()
            && !self.players_change_rooms
        {
            return None;
        }
        let defaults = axcenity_net::rooms::RoomRules::default();
        Some(axcenity_net::rooms::RoomRules {
            mode: self.server_mode.unwrap_or_default(),
            max_rooms: self.max_rooms.unwrap_or(defaults.max_rooms),
            players_per_room: self.players_per_room.unwrap_or(defaults.players_per_room),
            idle_timeout: self
                .idle_room_timeout
                .map_or(defaults.idle_timeout, Duration::from_secs),
            players_change_rooms: self.players_change_rooms,
        })
    }

    fn rates(&self) -> Result<rate::Rates, String> {
        rate::Rates::new(self.tick_rate, self.idle_tick_rate)
    }
}

/// `--shield-replay`: runs `replay` through the movement checks under the
/// game's Shield policy (or `policy_file`'s) and prints what it would have
/// refused, flagged and kicked (Shield Phase 5).
fn check_replay(
    replay: &std::path::Path,
    policy_file: Option<&std::path::Path>,
    game_folder: &std::path::Path,
    game_name: &str,
    world: &World,
    assets: &Assets,
) -> Result<()> {
    let policy = match policy_file {
        Some(file) => {
            let text = fs::read_to_string(file)
                .with_context(|| format!("could not read `{}`", file.display()))?;
            axcenity_net::shield::Policy::parse(&text)
                .map_err(|err| anyhow::anyhow!("`{}`: {err}", file.display()))?
        }
        None => axcenity_net::shield::Policy::load(game_folder)
            .map_err(|err| anyhow::anyhow!("{err}"))?,
    };
    let bytes =
        fs::read(replay).with_context(|| format!("could not read `{}`", replay.display()))?;
    let replay_data = axcenity_net::Replay::from_bytes(&bytes)
        .map_err(|err| anyhow::anyhow!("`{}`: {err}", replay.display()))?;
    if replay_data.game != game_name {
        output::server(
            Level::Warning,
            &format!(
                "`{}` is a replay of \"{}\", not \"{game_name}\": the checks use this game's world",
                replay.display(),
                replay_data.game
            ),
        );
    }
    let check = axcenity_net::check_replay(replay_data, world, assets, &policy)
        .map_err(|err| anyhow::anyhow!("`{}`: {err}", replay.display()))?;
    for line in check.lines() {
        println!("{line}");
    }
    Ok(())
}

/// A `.axgame` unpacked for the run, removed afterwards.
struct Unpacked(PathBuf);

impl Drop for Unpacked {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The game a path names: a folder that holds only a built game (Build
/// Game's server folder `game/`, with `game.axgame` and no project file)
/// serves that file, so the egg's, the systemd unit's and the Dockerfile's
/// `game` folder takes a built game as it is. Anything else is served as
/// given.
fn game_file_in(path: PathBuf) -> PathBuf {
    let built = path.join("game.axgame");
    if path.is_dir() && !path.join(axcenity_project::MANIFEST_FILE).exists() && built.is_file() {
        built
    } else {
        path
    }
}

fn main() -> Result<()> {
    if answered_version_or_help() {
        return Ok(());
    }
    // Nothing is drawn here: characters' bodies, clothes and hair load
    // without their images (readiness P5: the Arena's server went from
    // 60 MB to 577 MB at its first join).
    axcenity_assets::leave_out_model_images();
    // A panic writes a crash report with a backtrace (EA08-7).
    axcenity_release::crash::install(
        "axcenity-server",
        axcenity_platform::data_folder()
            .map(|data| data.join(axcenity_platform::folder_name("Crashes"))),
    );
    let arguments =
        Arguments::parse_with_env(std::env::args_os().skip(1), |name| std::env::var(name).ok())?;
    start_logging(arguments.json_log);
    // Checked when parsed.
    let rates = arguments.rates().map_err(anyhow::Error::msg)?;
    let Some(game) = arguments.game.clone() else {
        bail!("no game to serve\n\n{USAGE}");
    };
    // `_unpacked` deletes a `.axgame`'s unpacked copy when the server stops.
    let (folder, _unpacked) = unpack_game_file(game_file_in(game))?;
    let project = axcenity_project::load(&folder)
        .with_context(|| format!("could not open the project in `{}`", folder.display()))?;
    let start_level = project.manifest.start_level.clone();
    let levels = load_levels(
        &project.folder,
        project.problems,
        &start_level,
        &project.world,
    );
    let mut world = project.world;
    // Switched-off data layers start set aside (R16.4).
    axcenity_core::data_layers::start(&mut world);
    let assets = Assets::new(&project.folder);
    // `--shield-replay`: a policy tried on a recorded game, no hosting.
    if let Some(replay) = &arguments.shield_replay {
        return check_replay(
            replay,
            arguments.shield_policy.as_deref(),
            &project.folder,
            &project.manifest.name,
            &world,
            &assets,
        );
    }
    // `--shield-export`: the saves' Shield evidence and bans, no hosting.
    if let Some(path) = &arguments.shield_export {
        return export_saves(path, &arguments, &project.folder, &project.manifest.name);
    }
    // Saves and replays live in `--data` when given, else in the user's
    // data folder; one server at a time per folder (EA07-3).
    let save_folder = match &arguments.data {
        Some(data) => Some(axcenity_save::game_folder_in(data, &project.manifest.name)),
        None => axcenity_save::game_folder(&project.manifest.name),
    };
    // Held until the server stops.
    let _save_lock = match &save_folder {
        Some(folder) => lock_save_folder(folder, arguments.port)?,
        None => None,
    };
    let game_info = GameInfo {
        name: project.manifest.name.clone(),
        version: project.manifest.version.clone(),
    };
    // The game as loaded, once: the one world runs on it, or every room
    // starts from it (`--server-mode`).
    let mut template = template::from_project(
        &project.folder,
        &project.scripts,
        project.input_map.clone(),
        world,
        levels,
        start_level,
        assets.clone(),
    );
    template.script_memory = arguments.script_memory;
    template.save_folder = save_folder.clone();
    template.store = arguments.store.clone();
    template.http_allow = http_allowlist(&project.manifest.multiplayer.http_allow)?;
    // `_hub_listener` is kept open while the server runs.
    let (hub, _hub_listener) = hub_link(&arguments)?;
    template.hub = hub;
    template.hub_name = arguments.hub_name.clone().unwrap_or_else(|| {
        format!(
            "server-{}",
            arguments.port.unwrap_or(axcenity_net::DEFAULT_PORT)
        )
    });
    template.character_authority = arguments.character_authority.clone();
    template.max_players = arguments.max_players;
    // Loaded now, not in the first player's join frame.
    let _ = template.load_character_models();

    let mut network = Network::new(game_info.clone());
    network.set_hosting_kind(axcenity_net::shield::Hosting::Dedicated);
    let bundle = set_up_shield(&mut network, &arguments, &project.folder)?;
    let (content, signature) =
        check_game_content(&mut network, &arguments, &project.folder, bundle.as_ref())?;
    load_bans(&mut network, save_folder.as_deref(), bundle.as_ref())?;
    set_network_options(
        &mut network,
        &arguments,
        &project.manifest,
        save_folder.as_deref(),
    );
    let evidence_folder = evidence_folder(&arguments, save_folder.as_deref());
    let hosting = Hosting {
        game: game_info,
        rates,
        content,
        signature,
        bundle,
        save_folder,
        evidence_folder,
    };
    // Rooms (`--server-mode` and the other room flags): every room starts
    // from the template on a thread of its own, behind one socket.
    if let Some(rules) = arguments.rooms() {
        return serve_rooms(template, network, rules, &arguments, &hosting);
    }

    // One world: the template's own.
    let mut sim = template.into_sim();
    let mut bench_clients = host_one_world(&mut network, &mut sim, &arguments, &hosting)?;
    // Kept as evidence now the session has its name.
    network.record_content_signature(
        &hosting.signature.describe(),
        !matches!(hosting.signature, axcenity_net::Signature::Broken(_)),
    );
    let evidence = match hosting.evidence_folder.clone() {
        Some(folder) if arguments.bench.is_none() => start_evidence(&mut network, &folder),
        _ => None,
    };
    print_log(&mut network, None);

    // The physics, and the characters, agents and animators the server
    // leaves to players' devices, are made here with nothing to do yet.
    let about = exchange::About {
        source: exchange::source(&project.manifest.name, network.fingerprint().as_deref()),
        game: project.manifest.name.clone(),
        content: Some(hosting.content.clone()),
        signature: Some(hosting.signature.describe()),
    };
    let mut server = Server {
        sim,
        network,
        evidence,
        about,
        imports: std::sync::mpsc::channel(),
        room: None,
    };
    let schedule = Schedule::for_host(Hosts::SERVER);
    let mut bench = arguments
        .bench
        .map(|frames| BenchRun::new(BenchRun::DEFAULT_WARM_UP, frames));
    let mut stats = match arguments.stats {
        Some(seconds) => Some(stats::ServerStats::new(
            seconds,
            arguments.stats_file.as_deref(),
        )?),
        None => None,
    };
    print_rates(rates);
    let mut services = Services::start(&arguments, &server, &hosting.game, rates, bench.is_some())?;
    let server_port = server.network.port().unwrap_or_default();
    if bench.is_none() {
        output::lifecycle(
            output::Marker::Ready,
            &format!(
                "Serving \"{}\" on UDP port {server_port}",
                hosting.game.name
            ),
            serde_json::Map::from_iter([
                ("port".to_owned(), serde_json::json!(server_port)),
                ("game".to_owned(), serde_json::json!(hosting.game.name)),
            ]),
        );
    }

    // The frame loop.
    let up = Instant::now();
    let mut last = Instant::now();
    loop {
        let started = Instant::now();
        // A bench always runs at the tick rate: its players are connected.
        let rate = rates.current(bench.is_none() && server.network.is_hosting_nobody());
        let frame = rate::Rates::frame(rate);
        let seconds = match bench {
            Some(_) => frame.as_secs_f64(),
            None => started.duration_since(last).as_secs_f64().min(0.1),
        };
        last = started;
        let mut laps = Laps::start();
        {
            profiling::scope!("frame");
            schedule.run(
                &mut FrameCtx::new(seconds, Hosts::SERVER, &mut server),
                &mut laps,
            );
        }
        profiling::finish_frame!();
        for error in server.sim.assets.take_errors() {
            output::server(Level::Error, &error.to_string());
        }
        if let Some(bench) = &mut bench {
            let ready = bench_clients.frame(&server.network);
            if ready && bench.record(&laps) {
                finish_bench(
                    bench,
                    &bench_clients,
                    &mut server,
                    &arguments,
                    &project.folder,
                );
                return Ok(());
            }
            continue;
        }
        if let Some(stats) = &mut stats {
            let shield = server.network.take_shield_time();
            stats.frame(
                started.elapsed(),
                &laps,
                rate,
                shield,
                &server.network,
                &server.sim,
            );
        }
        services.frame_done(&server, &hosting.game, server_port, started, rate);
        if services.answer_commands(&mut server, &hosting.game, up.elapsed().as_secs(), rate) {
            shut_down(&mut server, console::SHUTTING_DOWN);
            return Ok(());
        }
        rest_until_next_frame(&mut server, rates, started, rate, stats.as_mut())?;
    }
}

/// `--version` (and `--version --json`) prints this build's version,
/// channel, commit and toolchain; `--help` or `-h` prints the usage
/// (QA-003). True when one of them was given, so the server exits.
fn answered_version_or_help() -> bool {
    let all: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if let Some(text) = axcenity_release::version_flag("axcenity-server", &all) {
        println!("{text}");
        return true;
    }
    if axcenity_release::help_flag(&all) {
        println!("{USAGE}");
        return true;
    }
    false
}

/// Logs go to the console as text, or one JSON object a line with
/// `--log-format json`.
fn start_logging(json: bool) {
    output::set_json(json);
    let mut logger = env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or(axcenity_net::LOG_FILTER),
    );
    if json {
        logger.format(|buf, record| {
            use std::io::Write;
            writeln!(buf, "{}", output::record_json(record))
        });
    }
    logger.init();
}

/// A built game file is unpacked into a temporary folder, which the
/// returned [`Unpacked`] deletes when dropped; a project folder is served
/// as it is.
fn unpack_game_file(game: PathBuf) -> Result<(PathBuf, Option<Unpacked>)> {
    if !game.is_file() {
        return Ok((game, None));
    }
    let folder = std::env::temp_dir().join(format!("axcenity-server-{}", std::process::id()));
    let bytes = fs::read(&game)
        .with_context(|| format!("could not read game file `{}`", game.display()))?;
    axcenity_project::unpack_game(&bytes, &folder)
        .with_context(|| format!("could not unpack game file `{}`", game.display()))?;
    let unpacked = Unpacked(folder.clone());
    Ok((folder, Some(unpacked)))
}

/// Every level of the game by name, the start level being `world`. The
/// problems found loading the project and its levels are logged as errors.
fn load_levels(
    folder: &std::path::Path,
    mut problems: Vec<axcenity_project::LoadError>,
    start_level: &str,
    world: &World,
) -> std::collections::BTreeMap<String, World> {
    let mut levels: std::collections::BTreeMap<String, World> =
        axcenity_project::load_levels(folder, &mut problems)
            .into_iter()
            .collect();
    levels.insert(start_level.to_owned(), world.clone());
    for problem in problems {
        output::server(Level::Error, &format!("{:#}", anyhow::Error::new(problem)));
    }
    levels
}

/// The hosts the game's server scripts may send HTTP requests to
/// (`multiplayer.http_allow`), logged when there are any.
fn http_allowlist(allow: &[String]) -> Result<axcenity_fetch::Rules> {
    let rules = axcenity_fetch::Rules::parse(allow).map_err(|err| {
        anyhow::anyhow!("the game's HTTP allowlist (multiplayer.http_allow): {err}")
    })?;
    if !rules.is_empty() {
        output::server(
            Level::Info,
            &format!("Scripts may send HTTP requests to: {}", allow.join(", ")),
        );
    }
    Ok(rules)
}

/// The game's hub (HubService, RP-03): here for other servers with
/// `--hub`, another server's with `--hub-join`, else this process's own
/// (its rooms talk to each other). The listener, when there is one, must
/// be kept open while the server runs.
fn hub_link(arguments: &Arguments) -> Result<(template::HubLink, Option<axcenity_hub::Listener>)> {
    Ok(
        match (&arguments.hub, &arguments.hub_join, &arguments.hub_secret) {
            (Some(address), _, Some(secret)) => {
                let hub = axcenity_hub::Hub::new();
                let listener = hub
                    .listen(*address, secret)
                    .map_err(|err| anyhow::anyhow!("can't run the hub on {address}: {err}"))?;
                output::server(
                    Level::Info,
                    &format!("The game's hub is on {} (--hub)", listener.address()),
                );
                (template::HubLink::Own(hub), Some(listener))
            }
            (None, Some(address), Some(secret)) => (
                template::HubLink::Join {
                    address: address.clone(),
                    secret: secret.clone(),
                },
                None,
            ),
            _ => (template::HubLink::default(), None),
        },
    )
}

/// Gives the network the game's Shield policy (`shield.json`, ADR-0057),
/// with a signed rule bundle over it when `--shield-rules` names one
/// (Phase 10), and `--kick-flags` and `--shield-dry-run`. Returns the
/// bundle, which later steps check the game and bans against.
///
/// A policy file that doesn't read stops the server, since running with
/// the Standard profile instead could quietly weaken a game. So does a
/// bundle the named key didn't sign, or one that would loosen the policy.
fn set_up_shield(
    network: &mut Network,
    arguments: &Arguments,
    folder: &std::path::Path,
) -> Result<Option<axcenity_net::shield::RuleBundle>> {
    let mut policy =
        axcenity_net::shield::Policy::load(folder).map_err(|err| anyhow::anyhow!("{err}"))?;
    if policy != axcenity_net::shield::Policy::standard() {
        output::server(
            Level::Info,
            &format!(
                "Shield: the game's {} profile (shield.json)",
                policy.profile
            ),
        );
    }
    let bundle = match (&arguments.shield_rules, &arguments.shield_rules_key) {
        (Some(path), Some(key)) => {
            Some(exchange::load_bundle(path, key).map_err(anyhow::Error::msg)?)
        }
        _ => None,
    };
    if let Some(bundle) = &bundle {
        let changes = bundle.changes(&policy);
        policy = bundle
            .apply(&policy)
            .map_err(|err| anyhow::anyhow!("{err}"))?;
        output::server(
            Level::Info,
            &format!(
                "Shield: rule bundle {} version {}{}",
                bundle.name,
                bundle.version,
                if changes.is_empty() {
                    ", which changes nothing here"
                } else {
                    ""
                }
            ),
        );
        for change in changes {
            output::server(Level::Info, &format!("Shield: the rule bundle {change}"));
        }
    }
    network.set_shield_policy(policy);
    if let Some(flags) = arguments.kick_flags {
        network.set_kick_flags(flags);
    }
    if arguments.shield_dry_run {
        network.shield_mut().policy_mut().enforcement.dry_run = true;
    }
    if network.shield().policy().enforcement.dry_run {
        output::server(
            Level::Warning,
            "Shield is in a dry run: it records what it would warn, restrict, kick and ban for, and does none of it",
        );
    }
    Ok(bundle)
}

/// The game's content hash and its developer signature (Shield Phase 7):
/// players' devices are compared with the hash as shield.json says. Stops
/// the server when `--require-signed-by`'s key didn't sign the game, or
/// the rule bundle revokes its key or lists it as a known-bad build.
fn check_game_content(
    network: &mut Network,
    arguments: &Arguments,
    folder: &std::path::Path,
    bundle: Option<&axcenity_net::shield::RuleBundle>,
) -> Result<(String, axcenity_net::Signature)> {
    let content = axcenity_project::content_hash(folder)
        .with_context(|| format!("could not hash the game in `{}`", folder.display()))?;
    let signature = axcenity_net::check_signature(folder, &content);
    if let Some(expected) = &arguments.require_signed_by
        && !signature.is_by(expected)
    {
        bail!(
            "the game isn't signed by developer key {expected} (--require-signed-by): it's {}",
            signature.describe()
        );
    }
    output::server(
        match signature {
            axcenity_net::Signature::Broken(_) => Level::Warning,
            _ => Level::Info,
        },
        &format!(
            "Shield: game content {}, {}",
            &content[..axcenity_net::FINGERPRINT_DIGITS],
            signature.describe()
        ),
    );
    if let Some(bundle) = bundle {
        if let axcenity_net::Signature::Signed { key } = &signature
            && let Some(why) = bundle.revokes_key(key)
        {
            bail!(
                "the game is signed by developer key {}, which the rule bundle {} revokes: {why}",
                &key[..key.len().min(axcenity_net::FINGERPRINT_DIGITS)],
                bundle.name
            );
        }
        if let Some(why) = bundle.blocked_content.get(&content) {
            bail!(
                "the game itself is a known-bad build in the rule bundle {}: {why}",
                bundle.name
            );
        }
        network.set_blocked_content(bundle.blocked_content.clone());
    }
    network.set_content(Some(content.clone()));
    Ok((content, signature))
}

/// Shield's bans, beside the saves (Phase 6), and the rule bundle's
/// (Steam players' only), saved with the server's. A ban file that
/// doesn't read stops the server, since an empty list would let banned
/// players in.
fn load_bans(
    network: &mut Network,
    save_folder: Option<&std::path::Path>,
    bundle: Option<&axcenity_net::shield::RuleBundle>,
) -> Result<()> {
    let ban_file = save_folder.map(|data| data.join(axcenity_net::shield::BAN_FILE));
    let in_force = network
        .set_ban_file(ban_file.as_deref())
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    output::server(
        Level::Info,
        &match (&ban_file, in_force) {
            (None, _) => {
                "Shield: no bans in force (kept in memory only: no data folder)".to_owned()
            }
            (Some(path), 0) => format!("Shield: no bans in force ({})", path.display()),
            (Some(path), 1) => format!("Shield: 1 ban in force ({})", path.display()),
            (Some(path), n) => format!("Shield: {n} bans in force ({})", path.display()),
        },
    );
    if let Some(bundle) = bundle.filter(|bundle| !bundle.bans.is_empty()) {
        let report = network.import_bans(&bundle.source(), &bundle.bans);
        for why in report.skipped {
            output::server(
                Level::Info,
                &format!("Shield: left out of the rule bundle's bans: {why}"),
            );
        }
    }
    Ok(())
}

/// How the server is reached and where it keeps its files: LAN
/// discovery, security, the relay, port mapping, and the data and replay
/// folders.
fn set_network_options(
    network: &mut Network,
    arguments: &Arguments,
    manifest: &axcenity_project::Manifest,
    save_folder: Option<&std::path::Path>,
) {
    network.set_lan_discovery(arguments.lan_discovery);
    // Secured unless `--insecure` (MP4); the certificate stays in the
    // engine's data folder (or `--data`), never in the game.
    network.set_secure(!arguments.insecure);
    // Shield's cool-off spares this computer's own addresses, so bots and
    // tools on it always get in; tests that check it from here turn that
    // off (Phase 4).
    if std::env::var_os("AXCENITY_SHIELD_SPARE_THIS_COMPUTER").is_some_and(|value| value == "0") {
        network.spare_this_computer(false);
    }
    network.set_data_folder(arguments.data.clone().or_else(axcenity_save::saves_folder));
    // `--relay`, else the relay the game carries (SH1).
    network.set_relay(
        arguments
            .relay
            .clone()
            .or_else(|| manifest.multiplayer.relay.clone()),
    );
    // A secured server asks the router to forward its port (MP5b), unless
    // told not to or only measuring.
    network.set_port_mapping(!arguments.no_port_map && arguments.bench.is_none());
    // `ReplayService:StopRecording` saves beside the server's saves (Phase 81).
    network.set_replay_folder(save_folder.map(|data| data.join("replays")));
}

/// Where Shield's evidence for each session goes, as JSON lines (Phase
/// 5): beside the saves unless `--shield-evidence` says where, or off.
fn evidence_folder(
    arguments: &Arguments,
    save_folder: Option<&std::path::Path>,
) -> Option<PathBuf> {
    match &arguments.shield_evidence {
        Some(folder) => folder.clone(),
        None => save_folder.map(|data| data.join(axcenity_net::shield::EVIDENCE_FOLDER)),
    }
}

/// What `main` settled before hosting, which one world and rooms both
/// serve with.
struct Hosting {
    game: GameInfo,
    rates: rate::Rates,
    /// The game's content hash (Shield Phase 7).
    content: String,
    /// Who signed the game, if anyone.
    signature: axcenity_net::Signature,
    /// The `--shield-rules` bundle, if one was given.
    bundle: Option<axcenity_net::shield::RuleBundle>,
    save_folder: Option<PathBuf>,
    evidence_folder: Option<PathBuf>,
}

/// Serves the game as rooms, each started from `template` on a thread of
/// its own behind one socket, until the server stops.
fn serve_rooms(
    mut template: template::WorldTemplate,
    mut network: Network,
    rules: axcenity_net::rooms::RoomRules,
    arguments: &Arguments,
    hosting: &Hosting,
) -> Result<()> {
    template.max_players = u32::try_from(rules.players_per_room).ok();
    let certificate = (!arguments.insecure).then(|| network.server_certificate());
    let fingerprint = certificate.as_ref().map(|cert| cert.fingerprint());
    let setup = rooms::RoomSetup {
        game: hosting.game.clone(),
        policy: network.shield().policy().clone(),
        kick_flags: arguments.kick_flags,
        content: Some(hosting.content.clone()),
        blocked_content: hosting
            .bundle
            .as_ref()
            .map(|bundle| bundle.blocked_content.clone())
            .unwrap_or_default(),
        signature: (
            hosting.signature.describe(),
            !matches!(hosting.signature, axcenity_net::Signature::Broken(_)),
        ),
        spare_this_computer: std::env::var_os("AXCENITY_SHIELD_SPARE_THIS_COMPUTER")
            .is_none_or(|value| value != "0"),
        data_folder: arguments.data.clone().or_else(axcenity_save::saves_folder),
        replay_folder: hosting
            .save_folder
            .as_ref()
            .map(|data| data.join("replays")),
        evidence_folder: hosting.evidence_folder.clone(),
        password: arguments.password.clone(),
        about: exchange::About {
            source: exchange::source(&hosting.game.name, fingerprint.as_deref()),
            game: hosting.game.name.clone(),
            content: Some(hosting.content.clone()),
            signature: Some(hosting.signature.describe()),
        },
        rates: hosting.rates,
    };
    rooms::serve(
        template,
        setup,
        network,
        rooms::Serve {
            mode: rules.mode,
            rules,
            port: arguments.port.unwrap_or(axcenity_net::DEFAULT_PORT),
            certificate,
            health: arguments.health,
            rcon: arguments.rcon.zip(arguments.rcon_password.clone()),
            master_url: arguments.master_url.clone(),
        },
    )
}

/// Hosts the one world: on UDP (with `--emulate`'s worse network), or in
/// memory with `--bench-clients`' loopback players joined.
fn host_one_world(
    network: &mut Network,
    sim: &mut Sim,
    arguments: &Arguments,
    hosting: &Hosting,
) -> Result<BenchClients> {
    if arguments.bench_clients > 0 {
        let first = network.host_in_memory(&mut sim.world, &mut sim.scripts, false);
        return Ok(BenchClients::join(
            network,
            first,
            &hosting.game,
            arguments.bench_clients,
            rate::Rates::frame(hosting.rates.tick),
        ));
    }
    if let Err(reason) = network.host(
        &mut sim.world,
        &mut sim.scripts,
        arguments.port,
        arguments.password.clone(),
        false,
    ) {
        bail!("{reason}");
    }
    if let Some(conditions) = arguments.emulate {
        network.emulate_udp(conditions);
        log::warn!(
            "emulating a worse network: {} ms each way, give or take {} ms, {}% lost",
            conditions.latency.as_millis(),
            conditions.jitter.as_millis(),
            conditions.loss * 100.0
        );
    }
    Ok(BenchClients::default())
}

/// Starts writing the session's Shield evidence into `folder`. Where it
/// can't, the evidence is kept in memory only.
fn start_evidence(network: &mut Network, folder: &std::path::Path) -> Option<PathBuf> {
    match network.write_evidence(folder) {
        Ok(path) => {
            output::server(
                Level::Info,
                &format!("Shield evidence goes to {}", path.display()),
            );
            Some(path)
        }
        Err(err) => {
            output::server(
                Level::Warning,
                &format!(
                    "Shield can't write evidence to {}: {err}; it's kept in memory only",
                    folder.display()
                ),
            );
            None
        }
    }
}

/// Says the frame rates when they aren't the defaults.
fn print_rates(rates: rate::Rates) {
    if rates != rate::Rates::default() {
        output::server(
            Level::Info,
            &format!(
                "{} frames a second{}",
                rates.tick,
                rates
                    .idle
                    .map(|idle| format!(", {idle} while nobody is connected"))
                    .unwrap_or_default()
            ),
        );
    }
}

/// What runs beside the one world while it is served: the console
/// (signals and typed commands, EA07-12), RCON (`--rcon-password`), the
/// health check (`--health`) and the master server heartbeat
/// (`--master-url`). A bench starts none of them; it stops itself.
struct Services {
    console: Option<console::Console>,
    rcon: Option<rcon::Rcon>,
    health: Option<health::Health>,
    heartbeat: Option<heartbeat::Heartbeat>,
    last_beat: Instant,
    /// Recent frame times and CPU use, for the `status` command.
    frames: status::FrameTimes,
    cpu: status::Cpu,
}

impl Services {
    fn start(
        arguments: &Arguments,
        server: &Server,
        game: &GameInfo,
        rates: rate::Rates,
        bench: bool,
    ) -> Result<Services> {
        let console = match bench {
            false => {
                Some(console::Console::start().context("couldn't listen for the stop signals")?)
            }
            true => None,
        };
        if console.is_some() {
            output::server(Level::Info, "Type `help` for the console's commands.");
        }
        let health = match arguments.health {
            Some(address) if !bench => {
                let health = health::Health::start(address, rates.tick)
                    .with_context(|| format!("couldn't answer health checks on {address}"))?;
                output::server(
                    Level::Info,
                    &format!("Health check on http://{}/health", health.address()),
                );
                Some(health)
            }
            _ => None,
        };
        let rcon = match (&arguments.rcon, &arguments.rcon_password) {
            (Some(address), Some(password)) if !bench => {
                let rcon = rcon::Rcon::start(*address, password.clone())
                    .with_context(|| format!("couldn't listen for RCON on {address}"))?;
                output::server(Level::Info, &format!("RCON on {}", rcon.address()));
                Some(rcon)
            }
            _ => None,
        };
        let server_port = server.network.port().unwrap_or_default();
        let heartbeat = match &arguments.master_url {
            Some(url) if !bench => {
                let heartbeat =
                    heartbeat::Heartbeat::start(url.clone(), beat(server, game, server_port))
                        .context("couldn't start the heartbeat")?;
                output::server(
                    Level::Info,
                    &format!("Heartbeat to {url} every {} s", heartbeat::EVERY.as_secs()),
                );
                Some(heartbeat)
            }
            _ => None,
        };
        Ok(Services {
            console,
            rcon,
            health,
            heartbeat,
            last_beat: Instant::now(),
            frames: status::FrameTimes::default(),
            cpu: status::Cpu::new(),
        })
    }

    /// After each frame: the health check and `status` learn how long it
    /// took, and the heartbeat is brought up to date once a second.
    fn frame_done(
        &mut self,
        server: &Server,
        game: &GameInfo,
        server_port: u16,
        started: Instant,
        rate: u32,
    ) {
        if let Some(health) = &mut self.health {
            let players = player_count(&server.sim.world);
            health.frame(started.elapsed(), players, rate);
        }
        self.frames.note(started.elapsed());
        if let Some(heartbeat) = &self.heartbeat
            && self.last_beat.elapsed() >= Duration::from_secs(1)
        {
            self.last_beat = Instant::now();
            heartbeat.update(beat(server, game, server_port));
        }
    }

    /// Obeys the commands typed on the console and sent over RCON, and
    /// takes in bans that `bans import` read. True when the server should
    /// stop.
    fn answer_commands(
        &mut self,
        server: &mut Server,
        game: &GameInfo,
        seconds_up: u64,
        rate: u32,
    ) -> bool {
        let Some(console) = &self.console else {
            return false;
        };
        for command in console.commands() {
            let mut out = String::new();
            obey(
                &command,
                Some(console),
                server,
                seconds_up,
                rate,
                None,
                &mut out,
            );
            print!("{out}");
        }
        for request in self.rcon.iter().flat_map(rcon::Rcon::requests) {
            let mut out = String::new();
            match console::Command::parse(&request.line) {
                Some(command) => {
                    let status =
                        status_json(server, game, seconds_up, rate, &self.frames, &mut self.cpu);
                    obey(
                        &command,
                        Some(console),
                        server,
                        seconds_up,
                        rate,
                        Some(&status),
                        &mut out,
                    );
                }
                None => out.push_str("Nothing to do."),
            }
            if out.trim().is_empty() {
                out.push_str("ok");
            }
            request.answer(out);
        }
        take_in_imports(server);
        console.stopping()
    }
}

/// A `--bench` run is over: prints each step's times, saves the report
/// (`--bench-report`) and the frame timeline (`AXCENITY_BENCH_TIMELINE`),
/// reports the loopback players and disconnects.
fn finish_bench(
    bench: &BenchRun,
    bench_clients: &BenchClients,
    server: &mut Server,
    arguments: &Arguments,
    folder: &std::path::Path,
) {
    let scene = axcenity_core::bench::scene_name(folder);
    print!("{}", bench.finish_text("server", &scene));
    if let Some(folder) = &arguments.bench_report {
        let mut context = axcenity_perf_report::bench_context("server", &scene);
        if arguments.bench_clients > 0 {
            context.notes.push(format!(
                "{} loopback players joined",
                arguments.bench_clients
            ));
        }
        match axcenity_perf_report::save_bench(bench, folder, context) {
            Ok(path) => println!("report saved as {}", path.display()),
            Err(err) => eprintln!("error: couldn't save the report: {err}"),
        }
    }
    // Every frame's steps, for a spreadsheet (as the player's).
    if let Some(path) = std::env::var_os("AXCENITY_BENCH_TIMELINE") {
        let _ = std::fs::write(path, bench.samples.csv());
    }
    bench_clients.report(&server.network);
    server
        .network
        .disconnect(&mut server.sim.world, &mut server.sim.scripts);
}

/// Waits for the next frame. Resting at the idle rate, a packet or the
/// next timed task wakes the server early (`rate::Rates::rest`). The
/// scripts' clock stood at this frame's start, so the task is due that
/// long after it.
fn rest_until_next_frame(
    server: &mut Server,
    rates: rate::Rates,
    started: Instant,
    rate: u32,
    stats: Option<&mut stats::ServerStats>,
) -> Result<()> {
    let next_task = server
        .sim
        .scripts
        .seconds_to_next_task()
        .map(Duration::from_secs_f64);
    let rest = rates.rest(started.elapsed(), rate, next_task);
    std::thread::sleep(rest.sleep);
    let woken = server
        .network
        .rest(rest.wait)
        .context("the game socket couldn't be made non-blocking again")?;
    if woken && let Some(stats) = stats {
        stats.woken();
    }
    Ok(())
}

/// What the server does differently from the shared frame: it has the
/// network and prints to the console. Each player's device moves their
/// character (Phase 66), which physics holds still here, as it does what
/// they own. The server moves NPCs, Humanoids and agents (EA05-01);
/// animation and everything drawn belong to players' devices.
struct Server {
    sim: Sim,
    network: Network,
    /// Where Shield's evidence for this session is written, if anywhere.
    evidence: Option<PathBuf>,
    /// What its Shield exports say about it (Phase 10).
    about: exchange::About,
    /// Exports `bans import` read on a thread, for the frame to take in.
    imports: (
        std::sync::mpsc::Sender<exchange::ReadImport>,
        std::sync::mpsc::Receiver<exchange::ReadImport>,
    ),
    /// The room it is, on a multi-room server (`rooms.rs`), for the log.
    room: Option<String>,
}

impl HostIo for Server {
    fn sim(&mut self) -> &mut Sim {
        &mut self.sim
    }

    fn net_receive(&mut self, seconds: f64) -> ControlFlow<()> {
        let Sim {
            world,
            scripts,
            assets,
            characters,
            ..
        } = &mut self.sim;
        self.network.receive(world, scripts, seconds);
        // Players' moves, when the server moves their characters (MP6a).
        self.network.step_characters(world, assets, characters);
        // With no screen, a player here has nothing to load (Phase 80).
        for (request, _) in self.network.take_viewer_requests() {
            scripts.finish_stream_around(world, request);
        }
        print_log(&mut self.network, self.room.as_deref());
        ControlFlow::Continue(())
    }

    /// No character takes input here: NPCs walk their `MoveDirection`, and
    /// players' characters are left to their devices (or to `net`, under
    /// server authority) (EA05-01).
    fn character_motion(&mut self, _seconds: f32) -> MoveInput {
        let others = self
            .network
            .other_characters(&self.sim.world, &self.sim.scripts);
        self.sim.characters.set_headless(others);
        MoveInput::default()
    }

    fn flush_output(&mut self) {
        print_output(&mut self.sim.scripts, self.room.as_deref());
    }

    fn agent_warning(&mut self, warning: String) {
        output::server(Level::Warning, &warning);
    }

    fn prepare_physics(&mut self) {
        let Sim {
            world,
            scripts,
            physics,
            ..
        } = &mut self.sim;
        physics.set_held(self.network.held_parts(world, scripts));
        physics.add_riders(self.network.riders(world));
        // Far from every player, physics sleeps (Phase 80).
        physics.set_far_sleep(
            axcenity_core::streaming::Settings::of(world)
                .map(|settings| (self.network.player_focuses(world), settings.unload_radius())),
        );
    }

    fn net_send(&mut self) {
        self.network
            .send(&mut self.sim.world, &mut self.sim.scripts);
    }
}

/// The single-game server's one room, for `status` and the heartbeat.
fn the_room(server: &Server, game: &GameInfo) -> status::Room {
    status::Room {
        id: "main".to_owned(),
        name: game.name.clone(),
        players: player_count(&server.sim.world),
        max_players: max_players(&server.sim.world),
    }
}

/// `Players.MaxPlayers`.
fn max_players(world: &World) -> usize {
    world
        .get(world.players())
        .and_then(|players| players.property("MaxPlayers")?.as_number())
        .map_or(0, |max| max.max(0.0) as usize)
}

/// RCON's `status`, as JSON.
fn status_json(
    server: &Server,
    game: &GameInfo,
    seconds_up: u64,
    rate: u32,
    frames: &status::FrameTimes,
    cpu: &mut status::Cpu,
) -> serde_json::Value {
    status::Status {
        server_mode: "single",
        uptime_s: seconds_up,
        tick_rate: rate,
        frames,
        cpu_percent: cpu.percent(),
        memory_mb: status::memory_mb(),
        max_rooms: 1,
        rooms: vec![the_room(server, game)],
    }
    .json()
}

/// What the heartbeat says now.
fn beat(server: &Server, game: &GameInfo, port: u16) -> heartbeat::Beat {
    let room = the_room(server, game);
    heartbeat::Beat {
        name: game.name.clone(),
        version: game.version.clone(),
        server_mode: "single".to_owned(),
        port,
        rooms_active: 1,
        room_slots_available: 0,
        players: room.players,
        max_players: room.max_players,
    }
}

/// `--bench-clients`: loopback players, each reading everything the
/// server sends them as a player's device would, so the bench pays for
/// replicating to them. The bench's warm-up starts once every client has
/// its snapshot. Their own reading isn't in the frame's steps; it's
/// reported on its own.
#[derive(Default)]
struct BenchClients {
    joins: Vec<Join>,
    /// Which clients have their snapshot, or gave up.
    done: Vec<bool>,
    /// Frames until every client had its snapshot.
    joining_frames: Option<usize>,
    /// Frames since then.
    frames: usize,
    /// Bytes sent to every client by the end of the warm-up.
    warm_up_bytes: Option<u64>,
    /// The biggest snapshot message a client got, in bytes.
    snapshot_bytes: usize,
    /// Time spent receiving and decoding on the clients' side, after the
    /// warm-up.
    reading: Duration,
    /// Server frames so far.
    seen: usize,
    /// How long each server frame is (the tick rate's).
    frame: Duration,
}

impl BenchClients {
    fn join(
        network: &mut Network,
        first: Client,
        game: &GameInfo,
        count: usize,
        frame: Duration,
    ) -> BenchClients {
        let mut clients = vec![first];
        clients.extend((1..count).filter_map(|_| network.connect_loopback()));
        let joins: Vec<Join> = clients
            .into_iter()
            .enumerate()
            .map(|(index, client)| {
                Join::start(
                    client,
                    game,
                    &format!("Bench{}", index + 1),
                    None,
                    index as u64 + 1,
                )
            })
            .collect();
        BenchClients {
            done: vec![false; joins.len()],
            joins,
            frame,
            ..BenchClients::default()
        }
    }

    /// After each server frame: the clients take in what arrived. True once
    /// every client has its snapshot (always, with no clients).
    fn frame(&mut self, network: &Network) -> bool {
        if self.joins.is_empty() {
            return true;
        }
        self.seen += 1;
        let started = Instant::now();
        for (join, done) in self.joins.iter_mut().zip(&mut self.done) {
            for event in join.update(self.frame) {
                match event {
                    SessionEvent::Snapshot { update, .. } => {
                        self.snapshot_bytes = self.snapshot_bytes.max(update.encoded_len());
                        *done = true;
                    }
                    SessionEvent::Failed(reason) => {
                        eprintln!("bench client: {reason}");
                        *done = true;
                    }
                    _ => {}
                }
            }
            join.flush();
        }
        if self.joining_frames.is_none() {
            if !self.done.iter().all(|&done| done) {
                return false;
            }
            self.joining_frames = Some(self.seen);
        }
        self.frames += 1;
        if self.frames > BenchRun::DEFAULT_WARM_UP {
            self.reading += started.elapsed();
        } else if self.frames == BenchRun::DEFAULT_WARM_UP {
            self.warm_up_bytes = Some(bytes_sent(network));
        }
        true
    }

    fn report(&self, network: &Network) {
        if self.joins.is_empty() {
            return;
        }
        let measured = self.frames.saturating_sub(BenchRun::DEFAULT_WARM_UP).max(1);
        let warm_up = self.warm_up_bytes.unwrap_or(0);
        let after = bytes_sent(network).saturating_sub(warm_up);
        let joined = self
            .joins
            .iter()
            .filter(|join| join.you().is_some() && !join.is_over())
            .count();
        println!(
            "bench clients: {joined} of {} still in; snapshot {} bytes, all in after {} frames; \
             {} bytes sent by the end of the warm-up, then {:.0} bytes a frame to all; \
             clients read for {:.3} ms a frame",
            self.joins.len(),
            self.snapshot_bytes,
            self.joining_frames.unwrap_or(0),
            warm_up,
            after as f64 / measured as f64,
            self.reading.as_secs_f64() * 1000.0 / measured as f64,
        );
    }
}

/// Every byte the server has sent its loopback players.
fn bytes_sent(network: &Network) -> u64 {
    network
        .stats()
        .iter()
        .filter_map(|stats| stats.loopback_bytes_sent)
        .sum()
}

/// Does what was typed on the console.
///
/// Its answer goes in `out`: printed for a command typed on the server's
/// input, sent back for one over RCON. `status_json` is `status`'s answer
/// as JSON, for RCON; typed, it's a line of text.
fn obey(
    command: &console::Command,
    console: Option<&console::Console>,
    server: &mut Server,
    seconds_up: u64,
    rate: u32,
    status_json: Option<&serde_json::Value>,
    out: &mut String,
) {
    use console::Command;
    use std::fmt::Write;
    match command {
        Command::Status if let Some(json) = status_json => {
            let _ = writeln!(out, "{json}");
        }
        Command::Status => {
            let players = player_count(&server.sim.world);
            let _ = writeln!(
                out,
                "{players} player{} connected, up {}, {rate} frames a second",
                if players == 1 { "" } else { "s" },
                console::uptime(seconds_up),
            );
        }
        Command::Players => {
            let names = player_names(&server.sim.world);
            if names.is_empty() {
                let _ = writeln!(out, "Nobody is connected.");
            } else {
                let _ = writeln!(out, "{}", names.join(", "));
            }
        }
        Command::Kick { name, reason } => match player_named_or_numbered(&server.sim.world, name) {
            Some(player) => {
                let reason = reason
                    .clone()
                    .unwrap_or_else(|| "You were kicked from the game.".to_owned());
                // The network kicks them at the end of this frame, as it
                // does for `player:Kick`.
                server.sim.scripts.kick(player, &reason);
                let _ = writeln!(out, "Kicking {name}: {reason}");
            }
            None => {
                let _ = writeln!(out, "Nobody called `{name}` is connected.");
            }
        },
        Command::Say(text) => {
            server.sim.scripts.show_system_message(text);
            let _ = writeln!(out, "Said: {text}");
        }
        Command::Shield => {
            for line in shield_lines(server) {
                let _ = writeln!(out, "{line}");
            }
        }
        Command::Ban { who, days, reason } => {
            let banned = server
                .network
                .ban_target(&server.sim.world, who)
                .and_then(|target| server.network.ban(target, *days, reason, "console"));
            match banned {
                Ok(id) => {
                    let ban = server
                        .network
                        .shield()
                        .bans()
                        .get(id)
                        .map(|ban| ban.describe());
                    let _ = writeln!(out, "Banned: {}", ban.unwrap_or_default());
                }
                Err(why) => {
                    let _ = writeln!(out, "Can't ban {who}: {why}.");
                }
            }
        }
        Command::Unban { ban, reason } => match server.network.lift_ban(*ban, reason, "console") {
            Ok(()) => {
                let _ = writeln!(out, "Lifted ban {ban}: {reason}");
            }
            Err(why) => {
                let _ = writeln!(out, "Can't lift ban {ban}: {why}.");
            }
        },
        Command::Bans => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as u64);
            let bans: Vec<String> = server
                .network
                .shield()
                .bans()
                .in_force(now)
                .map(|ban| ban.describe())
                .collect();
            if bans.is_empty() {
                let _ = writeln!(out, "No bans in force.");
            }
            for line in bans {
                let _ = writeln!(out, "{line}");
            }
        }
        Command::History(who) => history(server, who),
        Command::Export(file) => {
            let shield = server.network.shield();
            let policy = shield.policy();
            let about = server.about.for_export(policy.profile, policy.revision);
            let evidence = server
                .evidence
                .as_ref()
                .and_then(|file| file.parent())
                .map(std::path::Path::to_path_buf);
            // No evidence files: what this session kept, oldest first.
            let mut in_memory = Vec::new();
            if evidence.is_none() {
                in_memory = shield.evidence().recent().cloned().collect();
                in_memory.reverse();
            }
            let bans = shield.bans().all().to_vec();
            exchange::export_in_background(PathBuf::from(file), about, evidence, in_memory, bans);
        }
        Command::ImportBans(file) => {
            let _ = writeln!(out, "Reading {file}…");
            exchange::read_import_in_background(PathBuf::from(file), server.imports.0.clone());
        }
        Command::Usage(usage) => {
            let _ = writeln!(out, "Usage: {usage}");
        }
        Command::Quit => {
            if let Some(console) = console {
                console.ask_to_stop();
            }
        }
        Command::Rooms | Command::CreateRoom(_) | Command::CloseRoom(_) => {
            let _ = writeln!(
                out,
                "This server runs one world: start it with --server-mode for rooms."
            );
        }
        Command::Redirect { who, link } => match player_named_or_numbered(&server.sim.world, who) {
            Some(player) if server.network.redirect(player, link) => {
                let _ = writeln!(out, "Sending {who} to {link}");
            }
            _ => {
                let _ = writeln!(out, "Nobody called `{who}` is connected.");
            }
        },
        Command::Help => {
            let _ = writeln!(out, "{}", console::HELP);
        }
        Command::Unknown(text) => {
            let _ = writeln!(out, "Unknown command `{text}`. {}", console::HELP);
        }
    }
}

/// The `history` command: `who`'s Shield record across the sessions in
/// the evidence files, read on a thread of its own so the frame never
/// waits for the disk, and printed when it's done.
fn history(server: &Server, who: &str) {
    use axcenity_net::shield::{PlayerHistory, player_history};
    let user_id = player_named(&server.sim.world, who)
        .and_then(|player| {
            server
                .sim
                .world
                .get(player)?
                .property("UserId")?
                .as_number()
        })
        .map(|id| id as u64)
        .or_else(|| who.parse().ok());
    let Some(user_id) = user_id.filter(|&id| id != 0) else {
        println!("Nobody called `{who}` is connected, and it isn't a UserId.");
        return;
    };
    let Some(folder) = server
        .evidence
        .as_ref()
        .and_then(|file| file.parent())
        .map(std::path::Path::to_path_buf)
    else {
        // No evidence files: what this session kept in memory.
        let mut history = PlayerHistory::new(user_id);
        for event in server.network.shield().evidence().recent() {
            history.add(event);
        }
        for line in history.lines() {
            println!("{line}");
        }
        println!("(this session only: no evidence files are written)");
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("shield history".to_owned())
        .spawn(move || match player_history(&folder, user_id) {
            Ok(history) => {
                for line in history.lines() {
                    println!("{line}");
                }
            }
            Err(err) => println!("Can't read the evidence in {}: {err}", folder.display()),
        });
    if let Err(err) = spawned {
        println!("Can't read the history now: {err}");
    }
}

/// Takes in the bans of the exports `bans import` read (Shield Phase 10).
fn take_in_imports(server: &mut Server) {
    let read: Vec<exchange::ReadImport> = server.imports.1.try_iter().collect();
    for read in read {
        match read {
            Ok((source, bans)) => {
                let report = server.network.import_bans(&source, &bans);
                println!(
                    "Imported {} ban(s) from {source}; {} left out.",
                    report.added.len(),
                    report.skipped.len()
                );
                for why in report.skipped {
                    println!("  Left out: {why}");
                }
            }
            Err(why) => println!("Can't import bans: {why}."),
        }
    }
}

/// `--shield-export`: the Shield evidence and bans in the game's saves (or
/// `--data`'s), as an export file at `path` (Phase 10). Reads only: a
/// running server's saves can be exported too.
fn export_saves(
    path: &std::path::Path,
    arguments: &Arguments,
    game_folder: &std::path::Path,
    name: &str,
) -> Result<()> {
    use axcenity_net::shield::{BAN_FILE, BanList, EVIDENCE_FOLDER, Policy};
    let save_folder = match &arguments.data {
        Some(data) => Some(axcenity_save::game_folder_in(data, name)),
        None => axcenity_save::game_folder(name),
    };
    let Some(saves) = save_folder else {
        bail!("there's no data folder to export Shield's evidence and bans from: give --data");
    };
    let evidence = match &arguments.shield_evidence {
        Some(folder) => folder.clone(),
        None => Some(saves.join(EVIDENCE_FOLDER)),
    };
    let bans = BanList::load(&saves.join(BAN_FILE)).map_err(|err| anyhow::anyhow!("{err}"))?;
    let policy = Policy::load(game_folder).map_err(|err| anyhow::anyhow!("{err}"))?;
    let content = axcenity_project::content_hash(game_folder).ok();
    let signature = content
        .as_ref()
        .map(|content| axcenity_net::check_signature(game_folder, content).describe());
    let certificates = arguments.data.clone().or_else(axcenity_save::saves_folder);
    let fingerprint = certificates.as_deref().and_then(Network::saved_fingerprint);
    let about = exchange::About {
        source: exchange::source(name, fingerprint.as_deref()),
        game: name.to_owned(),
        content,
        signature,
    };
    let lines = exchange::write_export(
        path,
        about.for_export(policy.profile, policy.revision),
        evidence.as_deref(),
        Vec::new(),
        bans.all().to_vec(),
    )
    .map_err(anyhow::Error::msg)?;
    output::server(
        Level::Info,
        &format!("Shield export written to {}", path.display()),
    );
    for line in lines {
        output::server(Level::Info, &line);
    }
    Ok(())
}

/// The `shield` command's answer: the policy, flags and evidence, and
/// each flagged player's risk score (Shield Phase 5).
fn shield_lines(server: &Server) -> Vec<String> {
    let shield = server.network.shield();
    let policy = shield.policy();
    let evidence = shield.evidence();
    let mut lines = vec![format!(
        "Shield: {} profile (revision {}), {} flag(s) this session, {} event(s) kept{}, evidence file: {}",
        policy.profile,
        policy.revision,
        server.network.flag_count(),
        evidence.len(),
        if evidence.evicted() > 0 {
            format!(" ({} older dropped)", evidence.evicted())
        } else {
            String::new()
        },
        server
            .evidence
            .as_ref()
            .map_or_else(|| "none".to_owned(), |path| path.display().to_string()),
    )];
    let scores = server.network.player_scores(&server.sim.world);
    if scores.is_empty() {
        lines.push("No connected player has a risk score (none was flagged).".to_owned());
    } else {
        let each: Vec<String> = scores
            .iter()
            .map(|(name, score)| format!("{name} {score:.1}"))
            .collect();
        lines.push(format!("Risk scores: {}", each.join(", ")));
    }
    lines
}

/// How many players are connected.
fn player_count(world: &World) -> usize {
    world.get(world.players()).map_or(0, |players| {
        players
            .children()
            .iter()
            .filter(|&&id| {
                world
                    .get(id)
                    .is_some_and(|p| p.class() == ClassName::Player)
            })
            .count()
    })
}

/// The connected player called `name`; case doesn't matter.
fn player_named(world: &World, name: &str) -> Option<axcenity_core::InstanceId> {
    let players = world.get(world.players())?;
    players.children().iter().copied().find(|&id| {
        world.get(id).is_some_and(|player| {
            player.class() == ClassName::Player && player.name().eq_ignore_ascii_case(name)
        })
    })
}

/// The connected player called `who`, or whose UserId it is.
fn player_named_or_numbered(world: &World, who: &str) -> Option<axcenity_core::InstanceId> {
    player_named(world, who).or_else(|| {
        let user_id: f64 = who.parse::<u64>().ok().filter(|&id| id != 0)? as f64;
        let players = world.get(world.players())?;
        players.children().iter().copied().find(|&id| {
            world.get(id).is_some_and(|player| {
                player.class() == ClassName::Player
                    && player.property("UserId").and_then(|v| v.as_number()) == Some(user_id)
            })
        })
    })
}

/// The connected players' names, in `Players` order.
fn player_names(world: &World) -> Vec<String> {
    world
        .get(world.players())
        .map(|players| {
            players
                .children()
                .iter()
                .filter_map(|&id| world.get(id))
                .filter(|player| player.class() == ClassName::Player)
                .map(|player| player.name().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Stops when asked (EA07-12): tells every player why, writes their data
/// as each leaves (`PlayerRemoving`, then SaveService), and removes the
/// router's port mapping. The unpacked game's folder goes as `main`
/// returns.
fn shut_down(server: &mut Server, reason: &str) {
    let players = player_count(&server.sim.world);
    output::server(
        Level::Info,
        &format!(
            "Shutting down: telling {players} player{} and saving.",
            if players == 1 { "" } else { "s" }
        ),
    );
    let Sim { world, scripts, .. } = &mut server.sim;
    server.network.shut_down(world, scripts, reason);
    print_output(scripts, server.room.as_deref());
    print_log(&mut server.network, server.room.as_deref());
    if server.room.is_none() {
        output::server(Level::Info, "Stopped.");
    }
}

fn print_log(network: &mut Network, room: Option<&str>) {
    for line in network.take_log() {
        output::network_in(room, &line);
    }
}

/// Takes the save folder's lock (`axcenity_save::lock_game_folder`): an
/// error when another server holds it, a warning and no lock when the
/// folder can't be locked.
fn lock_save_folder(
    folder: &std::path::Path,
    port: Option<u16>,
) -> Result<Option<axcenity_save::FolderLock>> {
    let port = port.map_or_else(
        || "the default port".to_owned(),
        |port| format!("port {port}"),
    );
    let note = format!("axcenity-server, process {}, {port}", std::process::id());
    match axcenity_save::lock_game_folder(folder, &note) {
        Ok(lock) => Ok(Some(lock)),
        Err(axcenity_save::LockError::Held { note }) => {
            let other = note.map_or_else(
                || "another server".to_owned(),
                |note| format!("another server ({note})"),
            );
            bail!(
                "{other} already keeps this game's saves in `{}`. Two servers sharing one folder would overwrite each other's player data: give this one its own folder with --data <folder>",
                folder.display()
            )
        }
        Err(axcenity_save::LockError::Unavailable(err)) => {
            eprintln!(
                "warning: could not lock `{}` ({err}); don't run a second server of this game with the same saves",
                folder.display()
            );
            Ok(None)
        }
    }
}

/// Scripts' output: prints on stdout, warnings and errors on stderr, each
/// named with its room on a multi-room server.
fn print_output(scripts: &mut ScriptRuntime, room: Option<&str>) {
    for line in scripts.take_output() {
        let level = match line.kind {
            OutputKind::Print => Level::Info,
            OutputKind::Warning => Level::Warning,
            OutputKind::Error => Level::Error,
        };
        output::script_in(room, level, &line.text, &line.trace);
    }
}

#[cfg(test)]
mod character_models_tests;

#[cfg(test)]
mod npc_tests;

#[cfg(test)]
mod rooms_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Arguments> {
        Arguments::parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn the_game_port_and_password_can_come_in_any_order() {
        let parsed = parse(&["--port", "4000", "games/castle", "--password", "moat"]).unwrap();
        assert_eq!(
            parsed,
            Arguments {
                game: Some(PathBuf::from("games/castle")),
                port: Some(4000),
                password: Some("moat".to_owned()),
                bench: None,
                bench_clients: 0,
                bench_report: None,
                max_players: None,
                kick_flags: None,
                stats: None,
                stats_file: None,
                insecure: false,
                data: None,
                store: None,
                hub: None,
                hub_join: None,
                hub_secret: None,
                hub_name: None,
                relay: None,
                no_port_map: false,
                emulate: None,
                character_authority: None,
                tick_rate: None,
                idle_tick_rate: None,
                health: None,
                json_log: false,
                lan_discovery: false,
                script_memory: None,
                shield_evidence: None,
                shield_replay: None,
                shield_policy: None,
                shield_dry_run: false,
                require_signed_by: None,
                shield_export: None,
                shield_rules: None,
                shield_rules_key: None,
                rcon: None,
                rcon_password: None,
                master_url: None,
                server_mode: None,
                one_world: false,
                max_rooms: None,
                players_per_room: None,
                idle_room_timeout: None,
                players_change_rooms: false,
            }
        );
        assert_eq!(
            parse(&["castle", "--require-signed-by", "0123456789ABCDEF"])
                .unwrap()
                .require_signed_by
                .as_deref(),
            Some("0123456789abcdef")
        );
        assert!(parse(&["castle", "--require-signed-by", "0123"]).is_err());
        assert!(parse(&["castle", "--require-signed-by", "not-hex-not-hex-not"]).is_err());
        // Shield Phase 10: a bundle needs the key it's checked with.
        let both = parse(&[
            "castle",
            "--shield-rules",
            "castle.shield-rules.json",
            "--shield-rules-key",
            "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3",
        ])
        .unwrap();
        assert_eq!(
            both.shield_rules.as_deref(),
            Some(std::path::Path::new("castle.shield-rules.json"))
        );
        assert!(both.shield_rules_key.is_some());
        assert!(parse(&["castle", "--shield-rules", "castle.shield-rules.json"]).is_err());
        assert!(parse(&["castle", "--shield-rules-key", "key.pub"]).is_err());
        assert!(parse(&["castle", "--shield-export"]).is_err());
        assert_eq!(
            parse(&["castle", "--shield-export", "out.shield-export.json"])
                .unwrap()
                .shield_export
                .as_deref(),
            Some(std::path::Path::new("out.shield-export.json"))
        );
        assert!(
            parse(&["castle", "--shield-dry-run"])
                .unwrap()
                .shield_dry_run
        );
        assert_eq!(
            parse(&["castle", "--script-memory", "2048"])
                .unwrap()
                .script_memory,
            Some(2048)
        );
        assert!(parse(&["castle", "--script-memory", "lots"]).is_err());
        // Shield Phase 5.
        assert_eq!(
            parse(&["castle", "--shield-evidence", "OFF"])
                .unwrap()
                .shield_evidence,
            Some(None)
        );
        assert_eq!(
            parse(&["castle", "--shield-evidence", "logs/shield"])
                .unwrap()
                .shield_evidence,
            Some(Some(PathBuf::from("logs/shield")))
        );
        assert!(parse(&["castle", "--shield-evidence"]).is_err());
        let replay = parse(&[
            "castle",
            "--shield-replay",
            "match.replay",
            "--shield-policy",
            "strict.json",
        ])
        .unwrap();
        assert_eq!(replay.shield_replay, Some(PathBuf::from("match.replay")));
        assert_eq!(replay.shield_policy, Some(PathBuf::from("strict.json")));
        let err = parse(&["castle", "--shield-policy", "strict.json"]).unwrap_err();
        assert!(
            err.to_string().contains("only goes with --shield-replay"),
            "{err}"
        );
        assert!(parse(&["castle", "--lan-discovery"]).unwrap().lan_discovery);
        let insecure = parse(&["castle", "--insecure", "--data", "keys"]).unwrap();
        assert!(insecure.insecure);
        assert!(parse(&["castle", "--no-port-map"]).unwrap().no_port_map);
        assert_eq!(
            parse(&["castle", "--store", "shared.sqlite3"])
                .unwrap()
                .store,
            Some(PathBuf::from("shared.sqlite3"))
        );
        assert!(parse(&["castle", "--store"]).is_err());
        // The panel's variable fills it in; a flag still wins.
        let store_env =
            |name: &str| (name == "AXC_STORE_PATH").then(|| "data/store.sqlite3".to_owned());
        let from_env =
            Arguments::parse_with_env(["castle"].iter().map(OsString::from), store_env).unwrap();
        assert_eq!(from_env.store, Some(PathBuf::from("data/store.sqlite3")));
        let flag_wins = Arguments::parse_with_env(
            ["castle", "--store", "mine.sqlite3"]
                .iter()
                .map(OsString::from),
            store_env,
        )
        .unwrap();
        assert_eq!(flag_wins.store, Some(PathBuf::from("mine.sqlite3")));
        // The game's hub (RP-03): one server runs it, the others join it,
        // all with the same secret.
        let no_env = |_: &str| None;
        let with =
            |words: &[&str]| Arguments::parse_with_env(words.iter().map(OsString::from), no_env);
        let host = with(&[
            "castle",
            "--hub",
            "0.0.0.0:47830",
            "--hub-secret",
            "twelve-chars!",
        ])
        .unwrap();
        assert_eq!(host.hub, "0.0.0.0:47830".parse().ok());
        assert_eq!(
            with(&["castle", "--hub", "47830", "--hub-secret", "twelve-chars!"])
                .unwrap()
                .hub,
            "127.0.0.1:47830".parse().ok()
        );
        let joiner = with(&[
            "castle",
            "--hub-join",
            "192.168.1.20:47830",
            "--hub-secret",
            "twelve-chars!",
            "--hub-name",
            "eu-1",
        ])
        .unwrap();
        assert_eq!(joiner.hub_join.as_deref(), Some("192.168.1.20:47830"));
        assert_eq!(joiner.hub_name.as_deref(), Some("eu-1"));
        let both = with(&[
            "castle",
            "--hub",
            "47830",
            "--hub-join",
            "192.168.1.20:47830",
            "--hub-secret",
            "twelve-chars!",
        ])
        .unwrap_err();
        assert!(both.to_string().contains("not both"), "{both}");
        let short = with(&["castle", "--hub", "47830", "--hub-secret", "short"]).unwrap_err();
        assert!(short.to_string().contains("--hub-secret"), "{short}");
        assert!(with(&["castle", "--hub-join", "192.168.1.20:47830"]).is_err());
        assert!(
            with(&[
                "castle",
                "--hub",
                "nowhere",
                "--hub-secret",
                "twelve-chars!"
            ])
            .is_err()
        );
        let hub_env = |name: &str| match name {
            "AXC_HUB_JOIN" => Some("10.0.0.5:47830".to_owned()),
            "AXC_HUB_SECRET" => Some("from-the-panel".to_owned()),
            "AXC_HUB_NAME" => Some("panel-1".to_owned()),
            _ => None,
        };
        let from_panel =
            Arguments::parse_with_env(["castle"].iter().map(OsString::from), hub_env).unwrap();
        assert_eq!(from_panel.hub_join.as_deref(), Some("10.0.0.5:47830"));
        assert_eq!(from_panel.hub_secret.as_deref(), Some("from-the-panel"));
        assert_eq!(from_panel.hub_name.as_deref(), Some("panel-1"));
        assert_eq!(
            parse(&["castle", "--health", "8080"]).unwrap().health,
            "127.0.0.1:8080".parse().ok()
        );
        assert!(parse(&["castle", "--health", "0.0.0.0"]).is_err());
        assert!(parse(&["castle", "--log-format", "JSON"]).unwrap().json_log);
        assert!(!parse(&["castle", "--log-format", "text"]).unwrap().json_log);
        assert!(parse(&["castle", "--log-format", "xml"]).is_err());
        let emulate = |text: &str| parse(&["castle", "--emulate", text]).map(|a| a.emulate);
        assert_eq!(
            emulate("75,10,2").unwrap(),
            Some(axcenity_net::Conditions {
                latency: std::time::Duration::from_millis(75),
                jitter: std::time::Duration::from_millis(10),
                loss: 0.02,
            })
        );
        assert_eq!(
            emulate("100").unwrap().unwrap().latency,
            std::time::Duration::from_millis(100)
        );
        for bad in ["", "fast", "75,10,150", "-5", "75,,2", "1,2,3,4"] {
            assert!(emulate(bad).is_err(), "{bad}");
        }

        assert_eq!(
            parse(&["castle", "--character-authority", "SERVER"])
                .unwrap()
                .character_authority
                .as_deref(),
            Some("Server")
        );
        assert!(parse(&["castle", "--character-authority", "both"]).is_err());
        assert_eq!(insecure.data, Some(PathBuf::from("keys")));
        assert!(parse(&["castle", "--data"]).is_err());
    }

    /// `packaging/server`'s systemd unit and Dockerfile (EA07-12) pass
    /// only flags the server takes, so a rename can't break them unseen.
    #[test]
    fn the_service_samples_use_only_flags_the_server_takes() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/server/");
        for file in ["axcenity-server.service", "Dockerfile"] {
            let text = std::fs::read_to_string(format!("{folder}{file}")).unwrap();
            let line = text
                .lines()
                .find(|line| line.starts_with("ExecStart=") || line.starts_with("ENTRYPOINT"))
                .unwrap_or_else(|| panic!("{file} starts no server"));
            let words: Vec<String> = line
                .split(|c: char| c.is_whitespace() || c == '"' || c == ',' || c == '[' || c == ']')
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect();
            let flags: Vec<&String> = words.iter().filter(|w| w.starts_with("--")).collect();
            assert!(flags.len() >= 4, "{file}: {flags:?}");
            for flag in &flags {
                assert!(
                    USAGE.contains(flag.as_str()),
                    "{file}: `{flag}` isn't in the usage"
                );
            }
            // The arguments after the program parse as the server's.
            let program = words
                .iter()
                .position(|w| w.ends_with("axcenity-server"))
                .unwrap();
            let parsed = Arguments::parse(words[program + 1..].iter().map(OsString::from))
                .unwrap_or_else(|err| panic!("{file}: {err}"));
            assert!(parsed.json_log && parsed.health.is_some(), "{file}");
        }
    }

    #[test]
    fn the_pelican_egg_starts_the_server_with_flags_and_variables_it_takes() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packaging/server/egg-axcenity-server.json"
        );
        let egg: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let startup = egg["startup"]
            .as_str()
            .unwrap()
            .replace("{{SERVER_PORT}}", "27015");
        let words: Vec<&str> = startup.split_whitespace().collect();
        assert_eq!(words[0], "./axcenity-server");
        let env = |name: &str| (name == "AXC_WORLD_PATH").then(|| "game".to_owned());
        let parsed = Arguments::parse_with_env(words[1..].iter().map(OsString::from), env).unwrap();
        assert_eq!(parsed.port, Some(27015));
        assert_eq!(parsed.game, Some(PathBuf::from("game")));
        // The panel waits for this before it shows the server as running.
        let done: serde_json::Value =
            serde_json::from_str(egg["config"]["startup"].as_str().unwrap()).unwrap();
        assert_eq!(done["done"], "[READY]");
        let variables = egg["variables"].as_array().unwrap();
        for variable in variables {
            let name = variable["env_variable"].as_str().unwrap();
            assert!(
                ENVIRONMENT.iter().any(|(known, _)| *known == name),
                "the egg sets {name}, which the server doesn't read"
            );
        }
        // Its defaults start the server, with rooms (instanced).
        let defaults = |name: &str| {
            variables
                .iter()
                .find(|variable| variable["env_variable"] == name)
                .and_then(|variable| variable["default_value"].as_str())
                .map(str::to_owned)
        };
        let parsed =
            Arguments::parse_with_env(words[1..].iter().map(OsString::from), defaults).unwrap();
        let rules = parsed.rooms().expect("the egg's servers have rooms");
        assert_eq!(rules, axcenity_net::rooms::RoomRules::default());
        // `single` is one world, whatever the room variables say.
        let single = |name: &str| match name {
            "AXC_SERVER_MODE" => Some("single".to_owned()),
            _ => defaults(name),
        };
        let parsed =
            Arguments::parse_with_env(words[1..].iter().map(OsString::from), single).unwrap();
        assert_eq!(parsed.rooms(), None);
    }

    #[test]
    fn the_egg_imports_into_pelican_and_pterodactyl() {
        // Pterodactyl's importer stores every key a variable has, so a Pelican-only one
        // (`sort`, `field_type`) fails its import; Pelican doesn't need them. Each
        // variable keeps to the keys both panels read.
        const SHARED: [&str; 7] = [
            "name",
            "description",
            "env_variable",
            "default_value",
            "user_viewable",
            "user_editable",
            "rules",
        ];
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packaging/server/egg-axcenity-server.json"
        );
        let egg: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(
            egg["meta"]["version"], "PTDL_v2",
            "the format both panels import"
        );
        for variable in egg["variables"].as_array().unwrap() {
            for key in variable.as_object().unwrap().keys() {
                assert!(
                    SHARED.contains(&key.as_str()),
                    "{}: `{key}` isn't a key both panels import",
                    variable["env_variable"]
                );
            }
        }
    }

    #[test]
    fn the_environment_fills_in_flags_the_command_line_leaves_out() {
        let env = |name: &str| {
            match name {
                "AXC_WORLD_PATH" => Some("/home/container/game"),
                "AXC_PORT" => Some("27015"),
                "AXC_TICK_RATE" => Some("30"),
                "AXC_RCON_PASSWORD" => Some("moat-and-walls"),
                "AXC_MASTER_URL" => Some("https://hub.example.com/beat"),
                _ => None,
            }
            .map(str::to_owned)
        };
        let parsed = Arguments::parse_with_env(Vec::<OsString>::new(), env).unwrap();
        assert_eq!(parsed.game, Some(PathBuf::from("/home/container/game")));
        assert_eq!((parsed.port, parsed.tick_rate), (Some(27015), Some(30)));
        // A password alone turns RCON on, on this machine's port 27025.
        assert_eq!(parsed.rcon, "127.0.0.1:27025".parse().ok());
        assert_eq!(parsed.rcon_password.as_deref(), Some("moat-and-walls"));
        assert_eq!(
            parsed.master_url.as_deref(),
            Some("https://hub.example.com/beat")
        );
        // The command line wins.
        let parsed = Arguments::parse_with_env(
            ["castle", "--port", "4000", "--rcon-port", "0.0.0.0:9000"]
                .iter()
                .map(OsString::from),
            env,
        )
        .unwrap();
        assert_eq!(parsed.game, Some(PathBuf::from("castle")));
        assert_eq!(parsed.port, Some(4000));
        assert_eq!(parsed.rcon, "0.0.0.0:9000".parse().ok());
        // A bad value names its variable.
        let err = Arguments::parse_with_env(Vec::<OsString>::new(), |name| {
            (name == "AXC_PORT").then(|| "lots".to_owned())
        })
        .unwrap_err();
        assert!(err.to_string().contains("AXC_PORT"), "{err}");
        // An RCON port needs a password.
        let err = Arguments::parse_with_env(
            ["castle", "--rcon-port", "27025"]
                .iter()
                .map(OsString::from),
            |_| None,
        )
        .unwrap_err();
        assert!(err.to_string().contains("RCON needs a password"), "{err}");
        let err = parse(&["castle", "--master-url", "hub.example.com"]).unwrap_err();
        assert!(err.to_string().contains("--master-url takes"), "{err}");
    }

    #[test]
    fn room_flags_and_their_variables_turn_rooms_on() {
        use axcenity_net::rooms::ServerMode;
        let none = |_: &str| None;
        let one_world = Arguments::parse_with_env(["castle"].iter().map(OsString::from), none);
        assert_eq!(one_world.unwrap().rooms(), None);
        let env = |name: &str| {
            match name {
                "AXC_SERVER_MODE" => Some("lobby"),
                "AXC_MAX_ROOMS" => Some("4"),
                "AXC_PLAYERS_PER_ROOM" => Some("10"),
                "AXC_IDLE_ROOM_TIMEOUT" => Some("5"),
                _ => None,
            }
            .map(str::to_owned)
        };
        let rules = Arguments::parse_with_env(["castle"].iter().map(OsString::from), env)
            .unwrap()
            .rooms()
            .unwrap();
        assert_eq!(rules.mode, ServerMode::Lobby);
        assert_eq!((rules.max_rooms, rules.players_per_room), (4, 10));
        assert_eq!(rules.idle_timeout, Duration::from_secs(5));
        // Any room flag turns rooms on, instanced unless the mode is given;
        // the command line wins.
        let rules = Arguments::parse_with_env(
            ["castle", "--max-rooms", "2"].iter().map(OsString::from),
            none,
        )
        .unwrap()
        .rooms()
        .unwrap();
        assert_eq!(rules.mode, ServerMode::Instanced);
        assert_eq!((rules.max_rooms, rules.players_per_room), (2, 16));
        assert!(!rules.players_change_rooms, "only Scripts move players");
        let rules = Arguments::parse_with_env(
            ["castle", "--players-change-rooms"]
                .iter()
                .map(OsString::from),
            none,
        )
        .unwrap()
        .rooms()
        .unwrap();
        assert!(rules.players_change_rooms);
        let rules = Arguments::parse_with_env(
            ["castle", "--server-mode", "persistent"]
                .iter()
                .map(OsString::from),
            env,
        )
        .unwrap()
        .rooms()
        .unwrap();
        assert_eq!(rules.mode, ServerMode::Persistent);
        // What rooms don't do yet.
        for flag in [
            &["--bench", "60"][..],
            &["--max-players", "8"],
            &["--lan-discovery"],
        ] {
            let mut line = vec!["castle", "--server-mode", "instanced"];
            line.extend_from_slice(flag);
            let err = Arguments::parse_with_env(line.iter().map(OsString::from), none).unwrap_err();
            assert!(err.to_string().contains("doesn't go with rooms"), "{err}");
        }
        let err = parse(&["castle", "--server-mode", "match"]).unwrap_err();
        assert!(err.to_string().contains("--server-mode takes"), "{err}");
        let err = parse(&["castle", "--max-rooms", "0"]).unwrap_err();
        assert!(err.to_string().contains("--max-rooms takes"), "{err}");
    }

    #[test]
    fn a_bad_port_says_what_it_takes() {
        let err = parse(&["castle", "--port", "lots"]).unwrap_err();
        assert!(err.to_string().contains("--port takes a number"), "{err}");
    }

    #[test]
    fn tick_rates_take_frames_a_second_in_range() {
        let parsed = parse(&["castle", "--tick-rate", "30", "--idle-tick-rate", "10"]).unwrap();
        assert_eq!(
            parsed.rates().unwrap(),
            rate::Rates {
                tick: 30,
                idle: Some(10)
            }
        );
        assert_eq!(
            parse(&["castle"]).unwrap().rates().unwrap(),
            rate::Rates::default()
        );
        let err = parse(&["castle", "--tick-rate", "fast"]).unwrap_err();
        assert!(
            err.to_string()
                .contains("--tick-rate takes frames a second"),
            "{err}"
        );
        let err = parse(&["castle", "--tick-rate", "500"]).unwrap_err();
        assert!(err.to_string().contains("from 10 to 240"), "{err}");
        let err = parse(&["castle", "--idle-tick-rate", "90"]).unwrap_err();
        assert!(err.to_string().contains("to the tick rate (60)"), "{err}");
    }

    #[test]
    fn bench_takes_a_frame_count() {
        assert_eq!(
            parse(&["castle", "--bench", "600"]).unwrap().bench,
            Some(600)
        );
        let err = parse(&["castle", "--bench", "0"]).unwrap_err();
        assert!(err.to_string().contains("--bench takes"), "{err}");
    }

    #[test]
    fn bench_clients_go_with_bench() {
        let parsed = parse(&["castle", "--bench", "600", "--bench-clients", "8"]).unwrap();
        assert_eq!(parsed.bench_clients, 8);
        let err = parse(&["castle", "--bench-clients", "8"]).unwrap_err();
        assert!(err.to_string().contains("only goes with --bench"), "{err}");
        let parsed = parse(&["castle", "--bench", "600", "--bench-report", "reports"]).unwrap();
        assert_eq!(parsed.bench_report, Some(PathBuf::from("reports")));
        let err = parse(&["castle", "--bench-report", "reports"]).unwrap_err();
        assert!(err.to_string().contains("only goes with --bench"), "{err}");
    }

    #[test]
    fn max_players_and_stats_take_numbers() {
        let parsed = parse(&["castle", "--max-players", "32", "--stats", "5"]).unwrap();
        assert_eq!((parsed.max_players, parsed.stats), (Some(32), Some(5.0)));
        let parsed = parse(&["castle", "--kick-flags", "0"]).unwrap();
        assert_eq!(parsed.kick_flags, Some(0));
        let err = parse(&["castle", "--kick-flags", "often"]).unwrap_err();
        assert!(err.to_string().contains("--kick-flags takes"), "{err}");
        let err = parse(&["castle", "--max-players", "0"]).unwrap_err();
        assert!(err.to_string().contains("--max-players takes"), "{err}");
        let err = parse(&["castle", "--stats-file", "s.jsonl"]).unwrap_err();
        assert!(err.to_string().contains("only goes with --stats"), "{err}");
    }

    #[test]
    fn a_folder_holding_only_a_built_game_serves_that_game() {
        let root = std::env::temp_dir().join(format!("axc-game-file-in-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Build Game's server folder: `game/game.axgame`, no project file.
        let built = root.join("built/game");
        std::fs::create_dir_all(&built).unwrap();
        std::fs::write(built.join("game.axgame"), b"packed").unwrap();
        assert_eq!(game_file_in(built.clone()), built.join("game.axgame"));
        // A project folder is served as a project, even with a packed game
        // left in it.
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(axcenity_project::MANIFEST_FILE), b"{}").unwrap();
        std::fs::write(project.join("game.axgame"), b"packed").unwrap();
        assert_eq!(game_file_in(project.clone()), project);
        // A file, or a folder without one, is as given.
        let file = built.join("game.axgame");
        assert_eq!(game_file_in(file.clone()), file);
        assert_eq!(game_file_in(root.join("missing")), root.join("missing"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
