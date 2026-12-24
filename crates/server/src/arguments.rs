//! The server's command line: the usage text, every flag and the
//! environment variables a panel can set instead, parsed into
//! [`Arguments`].

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, bail};

use crate::{health, heartbeat, rate};

pub(crate) const USAGE: &str = "usage: axcenity-server <project-folder | game.axgame | --world-path <game>> [--port <port>] [--password <text>] [--max-players <n>] [--kick-flags <n>] [--insecure] [--data <folder>] [--store <file>] [--hub <[address:]port> | --hub-join <address:port>] [--hub-secret <text>] [--hub-name <name>] [--relay <address:port>] [--no-port-map] [--websocket <port>] [--health <[address:]port>] [--log-format text|json] [--emulate <ms>[,<jitter ms>[,<loss %>]]] [--lan-discovery] [--character-authority client|server] [--tick-rate <hz>] [--idle-tick-rate <hz>] [--script-memory <MiB>] [--shield-evidence <folder|off>] [--shield-dry-run] [--require-signed-by <key>] [--shield-rules <file.shield-rules.json> --shield-rules-key <key|file.pub>] [--stats <seconds> [--stats-file <path>]] [--rcon-port <[address:]port>] [--rcon-password <text>] [--master-url <url>] [--server-mode single|lobby|instanced|persistent] [--max-rooms <n>] [--players-per-room <n>] [--idle-room-timeout <seconds>] [--players-change-rooms] [--bench <frames> [--bench-clients <n>] [--bench-report <folder>]]  (or --shield-replay <file.replay> [--shield-policy <shield.json>], or --shield-export <file.shield-export.json>, or --version [--json])\n\
                     example: cargo run -p axcenity-server -- crates/samples/projects/part --port 47800\n\
                     The server is secured: players get a connect token from TCP on the same port, \
                     and every packet is encrypted. --insecure turns that off (LAN only); \
                     --data is where it keeps its certificate, saves and replays (the engine's data folder unless given); \
                     one server at a time per folder. \
                     --store is the file DatabaseService keeps lasting data in (store.sqlite3 in the saves folder unless given); servers of one game may share it. \
                     --relay also takes players through an axcenity-relay, which gives the game a join code. \
                     The server asks the router to forward its port (UPnP, PCP or NAT-PMP); --no-port-map doesn't. \
                     --websocket also takes players in web pages, on that TCP port (ws://; not encrypted, so on the internet put a web server with a certificate in front for wss://). \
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
pub(crate) struct Arguments {
    pub(crate) game: Option<PathBuf>,
    pub(crate) port: Option<u16>,
    pub(crate) password: Option<String>,
    /// `--bench <frames>`: measure that many frames, print them and quit.
    pub(crate) bench: Option<usize>,
    /// `--bench-clients <n>`: loopback players to replicate to while
    /// measuring.
    pub(crate) bench_clients: usize,
    /// `--bench-report <folder>`: also save the run as a performance report.
    pub(crate) bench_report: Option<PathBuf>,
    /// `--max-players <n>`: instead of the game's `Players.MaxPlayers`.
    pub(crate) max_players: Option<u32>,
    /// `--kick-flags <n>`: instead of the game's Shield policy's
    /// `kick_after_flags` (5 unless its `shield.json` says otherwise).
    pub(crate) kick_flags: Option<usize>,
    /// `--stats <seconds>`: how often to print the server's numbers.
    pub(crate) stats: Option<f64>,
    /// `--stats-file <path>`: where to write them as JSON lines too.
    pub(crate) stats_file: Option<PathBuf>,
    /// `--insecure`: no connect tokens or encryption (MP4), for a LAN.
    pub(crate) insecure: bool,
    /// `--data <folder>`: where the server keeps its certificate, saves
    /// (`saves/<game>`) and replays.
    pub(crate) data: Option<PathBuf>,
    /// `--store <file>`: the `DatabaseService` file, which servers of one
    /// game may share (RP-02); `store.sqlite3` in the save folder unless
    /// given.
    pub(crate) store: Option<PathBuf>,
    /// `--hub <[address:]port>`: run the game's hub (HubService, RP-03)
    /// here for other servers to join.
    pub(crate) hub: Option<std::net::SocketAddr>,
    /// `--hub-join <address:port>`: use another server's hub.
    pub(crate) hub_join: Option<String>,
    /// `--hub-secret`: what servers prove to the hub.
    pub(crate) hub_secret: Option<String>,
    /// `--hub-name`: this server's name to the others.
    pub(crate) hub_name: Option<String>,
    /// `--relay <address:port>`: an `axcenity-relay` for a join code (MP5).
    pub(crate) relay: Option<String>,
    /// `--no-port-map`: don't ask the router to forward the port (MP5b).
    pub(crate) no_port_map: bool,
    /// `--websocket <port>`: also take players in web pages, over
    /// WebSockets on that TCP port (browser plan W6).
    pub(crate) websocket: Option<u16>,
    /// `--emulate <ms>[,<jitter ms>[,<loss %>]]`: a worse network on the
    /// UDP socket, for tests (engineering audit EA07-10).
    pub(crate) emulate: Option<axcenity_net::Conditions>,
    /// `--character-authority client|server`: instead of the game's
    /// `Players.CharacterAuthority` (MP6a).
    pub(crate) character_authority: Option<String>,
    /// `--tick-rate <hz>`: frames a second (PI-1).
    pub(crate) tick_rate: Option<u32>,
    /// `--idle-tick-rate <hz>`: frames a second while nobody is connected.
    pub(crate) idle_tick_rate: Option<u32>,
    /// `--health <[address:]port>`: answer `GET /health` there (EA07-12).
    pub(crate) health: Option<std::net::SocketAddr>,
    /// `--log-format json`: one JSON object a line (EA07-12).
    pub(crate) json_log: bool,
    /// `--lan-discovery`: answer LAN searches (EA07-9: off by default, so
    /// a server on a public address answers no one).
    pub(crate) lan_discovery: bool,
    /// `--script-memory <MiB>`: instead of `script::MEMORY_LIMIT` (0: none).
    pub(crate) script_memory: Option<usize>,
    /// `--shield-evidence <folder|off>`: where Shield's evidence files go
    /// (`Some(None)` writes none); unless given, `shield-evidence` beside
    /// the server's saves (Shield Phase 5).
    pub(crate) shield_evidence: Option<Option<PathBuf>>,
    /// `--shield-replay <file.replay>`: check a recorded game against the
    /// game's Shield policy, print what it would flag, and quit.
    pub(crate) shield_replay: Option<PathBuf>,
    /// `--shield-policy <shield.json>`: the policy `--shield-replay`
    /// checks with, instead of the game's.
    pub(crate) shield_policy: Option<PathBuf>,
    /// `--shield-dry-run`: Shield records what it would do, and does
    /// none of it (Phase 6).
    pub(crate) shield_dry_run: bool,
    /// `--require-signed-by <key>`: serve the game only when that
    /// developer key signed it (Phase 7).
    pub(crate) require_signed_by: Option<String>,
    /// `--shield-export <file>`: write the saves' Shield evidence and bans
    /// to an export file and quit (Phase 10).
    pub(crate) shield_export: Option<PathBuf>,
    /// `--shield-rules <file>`: a signed rule bundle over the game's
    /// policy, checked with `--shield-rules-key` (Phase 10).
    pub(crate) shield_rules: Option<PathBuf>,
    /// `--shield-rules-key <key|file>`: the minisign public key the rule
    /// bundle must be signed by.
    pub(crate) shield_rules_key: Option<String>,
    /// `--rcon-port <[address:]port>`: the console over TCP (a bare port
    /// is this machine's only).
    pub(crate) rcon: Option<std::net::SocketAddr>,
    /// `--rcon-password <text>`: what RCON connections must send first.
    pub(crate) rcon_password: Option<String>,
    /// `--master-url <url>`: where the heartbeat goes every 10 s.
    pub(crate) master_url: Option<String>,
    /// `--server-mode lobby|instanced|persistent`: rooms (`rooms.rs`)
    /// instead of one world; any room flag turns them on (instanced).
    pub(crate) server_mode: Option<axcenity_net::rooms::ServerMode>,
    /// `--server-mode single`: one world, whatever room flags say (a
    /// panel's defaults set them all).
    pub(crate) one_world: bool,
    /// `--max-rooms <n>`: rooms open at once at most (8).
    pub(crate) max_rooms: Option<usize>,
    /// `--players-per-room <n>`: each room's `Players.MaxPlayers` (16).
    pub(crate) players_per_room: Option<usize>,
    /// `--idle-room-timeout <seconds>`: how long a room stays open empty
    /// (30).
    pub(crate) idle_room_timeout: Option<u64>,
    /// `--players-change-rooms`: a player's device may ask to change room
    /// by itself; otherwise only the game's Scripts move players
    /// (`TravelService`, RP-04).
    pub(crate) players_change_rooms: bool,
}

/// Each environment variable a panel (Pelican, Docker) can set instead of
/// a flag, and its flag. A flag given on the command line wins.
pub(crate) const ENVIRONMENT: &[(&str, &str)] = &[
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
    pub(crate) fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Arguments> {
        let mut parsed = Arguments::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let text = argument.to_string_lossy().into_owned();
            match text.as_str() {
                "--websocket" => {
                    let port = arguments
                        .next()
                        .map(|port| port.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let Ok(port) = port.parse::<u16>() else {
                        bail!(
                            "--websocket takes the TCP port players in web pages join on, such as 47801, not `{port}`\n\n{USAGE}"
                        );
                    };
                    parsed.websocket = Some(port);
                }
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
    pub(crate) fn parse_with_env(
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
    pub(crate) fn rooms(&self) -> Option<axcenity_net::rooms::RoomRules> {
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

    pub(crate) fn rates(&self) -> Result<rate::Rates, String> {
        rate::Rates::new(self.tick_rate, self.idle_tick_rate)
    }
}
