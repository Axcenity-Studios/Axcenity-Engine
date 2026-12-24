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

use std::fs;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use arguments::{Arguments, USAGE};
use axcenity_assets::Assets;
use axcenity_character::MoveInput;
use axcenity_core::World;
use axcenity_core::bench::{BenchRun, Laps};
use axcenity_net::{Client, GameInfo, Join, Network, SessionEvent};
use axcenity_script::{OutputKind, ScriptRuntime};
use axcenity_sim::{FrameCtx, HostIo, Hosts, Schedule, Sim};
use commands::{export_saves, obey, player_count, take_in_imports};
use output::Level;

mod arguments;
mod commands;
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
    // Players in web pages join over WebSockets (browser plan W6).
    network.set_websocket_port(arguments.websocket);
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
mod tests;
