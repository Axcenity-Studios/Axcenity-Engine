//! The console's commands: what `obey` does with a line typed on the
//! server's input or sent over RCON, and the helpers it shares with the
//! rest of the server.

use std::path::PathBuf;

use anyhow::{Result, bail};
use axcenity_core::{ClassName, World};
use axcenity_net::Network;

use crate::arguments::Arguments;
use crate::output::{self, Level};
use crate::{Server, console, exchange};

/// Does what was typed on the console.
///
/// Its answer goes in `out`: printed for a command typed on the server's
/// input, sent back for one over RCON. `status_json` is `status`'s answer
/// as JSON, for RCON; typed, it's a line of text.
pub(crate) fn obey(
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
pub(crate) fn take_in_imports(server: &mut Server) {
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
pub(crate) fn export_saves(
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
pub(crate) fn player_count(world: &World) -> usize {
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
pub(crate) fn player_names(world: &World) -> Vec<String> {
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
