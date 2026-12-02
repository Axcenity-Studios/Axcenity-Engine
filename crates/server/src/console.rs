//! Stopping the server cleanly, and its console (EA07-12).
//!
//! SIGTERM (how systemd, Docker and Kubernetes stop a process), SIGINT and
//! Ctrl+C, or `quit` typed on its standard input, stop it at the end of a
//! frame: every player is told "The server is shutting down.", their data
//! is written, the router's port mapping is removed, and it exits with 0.
//! A second signal while it stops exits at once. Commands are read on a
//! thread of their own; with no terminal (a service) none come, and the
//! server runs on.

use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

/// What players see when the server stops.
pub const SHUTTING_DOWN: &str = "The server is shutting down.";

pub const HELP: &str = "Commands: status (players, time up, frame rate), players (their names), kick <name> [reason], say <text> (a system message to everyone), shield (flags, evidence and each flagged player's risk score), ban <name|UserId|address[/bits]> <30m|12h|7d|forever> <reason>, unban <ban> <reason>, bans (those in force), bans import <export file> (take in another server's bans of Steam players), export <file> (this server's Shield evidence and bans, to hand on), history <name|UserId> (a player's Shield record across sessions), rooms [list|create [template]|close <room>] (a multi-room server's rooms), redirect <name|UserId> <join link> (send a player to another server), quit (tell everyone, save and stop), help.";

/// A command typed on the console.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Status,
    Players,
    /// Kick the player with this name, with a reason or the default one.
    Kick {
        name: String,
        reason: Option<String>,
    },
    /// A system message to every player.
    Say(String),
    /// Shield's flags, evidence and risk scores (Phase 5).
    Shield,
    /// Ban a player or an address range (Shield Phase 6).
    Ban {
        who: String,
        /// `None` for good.
        days: Option<f64>,
        reason: String,
    },
    /// Lift a ban, with why.
    Unban {
        ban: u64,
        reason: String,
    },
    /// The bans in force.
    Bans,
    /// Take in the bans of another server's Shield export (Phase 10).
    ImportBans(String),
    /// Write a Shield export of the evidence and bans (Phase 10).
    Export(String),
    /// A player's Shield history across sessions.
    History(String),
    /// A command missing what it needs, and how it goes.
    Usage(&'static str),
    /// A multi-room server's rooms, one a line.
    Rooms,
    /// Open a room, with the game's template override for it.
    CreateRoom(Option<String>),
    /// Close a room, sending its players away.
    CloseRoom(String),
    /// Send a player to another server's join link.
    Redirect {
        who: String,
        link: String,
    },
    Quit,
    Help,
    Unknown(String),
}

impl Command {
    /// The command on `line`, if it isn't blank. The command's case and
    /// spaces round it don't matter; a name and a message keep theirs.
    pub fn parse(line: &str) -> Option<Self> {
        let line = line.trim();
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        Some(match word.to_ascii_lowercase().as_str() {
            "" => return None,
            "status" => Self::Status,
            "players" => Self::Players,
            "shield" if rest.is_empty() => Self::Shield,
            "kick" if !rest.is_empty() => {
                let (name, reason) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                let reason = reason.trim();
                Self::Kick {
                    name: name.to_owned(),
                    reason: (!reason.is_empty()).then(|| reason.to_owned()),
                }
            }
            "say" if !rest.is_empty() => Self::Say(rest.to_owned()),
            "ban" => {
                let mut words = rest.splitn(3, char::is_whitespace);
                let who = words.next().unwrap_or_default();
                let length = words.next().and_then(length_in_days);
                let reason = words.next().unwrap_or_default().trim();
                match length {
                    Some(days) if !who.is_empty() && !reason.is_empty() => Self::Ban {
                        who: who.to_owned(),
                        days,
                        reason: reason.to_owned(),
                    },
                    _ => Self::Usage(BAN_USAGE),
                }
            }
            "unban" => {
                let (ban, reason) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                match ban.trim_start_matches('#').parse() {
                    Ok(ban) => Self::Unban {
                        ban,
                        reason: reason.trim().to_owned(),
                    },
                    Err(_) => Self::Usage(UNBAN_USAGE),
                }
            }
            "bans" if rest.is_empty() => Self::Bans,
            "bans" => match rest.split_once(char::is_whitespace) {
                Some((word, file)) if word.eq_ignore_ascii_case("import") => {
                    Self::ImportBans(file.trim().to_owned())
                }
                _ => Self::Usage(IMPORT_USAGE),
            },
            "export" if !rest.is_empty() => Self::Export(rest.to_owned()),
            "export" => Self::Usage(
                "export <file>: this server's Shield evidence and bans, as a .shield-export.json",
            ),
            "history" if !rest.is_empty() => Self::History(rest.to_owned()),
            "history" => {
                Self::Usage("history <name|UserId>: a player's Shield record across sessions")
            }
            "rooms" | "room" => {
                let (word, more) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                let more = more.trim();
                match word.to_ascii_lowercase().as_str() {
                    "" | "list" if more.is_empty() => Self::Rooms,
                    "create" | "new" | "open" if !more.contains(char::is_whitespace) => {
                        Self::CreateRoom((!more.is_empty()).then(|| more.to_owned()))
                    }
                    "close" if !more.is_empty() && !more.contains(char::is_whitespace) => {
                        Self::CloseRoom(more.to_owned())
                    }
                    _ => Self::Usage(ROOMS_USAGE),
                }
            }
            "redirect" => match rest.split_once(char::is_whitespace) {
                Some((who, link)) if !link.trim().is_empty() => Self::Redirect {
                    who: who.to_owned(),
                    link: link.trim().to_owned(),
                },
                _ => Self::Usage(REDIRECT_USAGE),
            },
            "quit" | "stop" | "exit" if rest.is_empty() => Self::Quit,
            "help" | "?" => Self::Help,
            _ => Self::Unknown(line.to_owned()),
        })
    }
}

const BAN_USAGE: &str = "ban <name|UserId|address[/bits]> <30m|12h|7d|forever> <reason>: a connected player is banned by the UserId their key or Steam proved";
const IMPORT_USAGE: &str = "bans import <export file>: takes in another server's bans of players Steam proved, from its .shield-export.json";
const ROOMS_USAGE: &str = "rooms [list] | rooms create [template] | rooms close <room>: a multi-room server's rooms (--server-mode)";
const REDIRECT_USAGE: &str = "redirect <name|UserId> <join link>: sends a player's device to another server (axcenity://join/host:port#fingerprint)";
const UNBAN_USAGE: &str = "unban <ban> <reason>: `bans` lists them by number";

/// A ban's length, `30m`, `12h`, `7d` or `forever`, in days (`Some(None)`
/// for good); `None` for something else.
fn length_in_days(text: &str) -> Option<Option<f64>> {
    let text = text.trim().to_ascii_lowercase();
    if matches!(text.as_str(), "forever" | "permanent" | "perm") {
        return Some(None);
    }
    let (number, unit) = text.split_at(text.len().checked_sub(1)?);
    let number: f64 = number
        .parse()
        .ok()
        .filter(|n: &f64| n.is_finite() && *n > 0.0)?;
    let days = match unit {
        "m" => number / (24.0 * 60.0),
        "h" => number / 24.0,
        "d" => number,
        _ => return None,
    };
    Some(Some(days))
}

/// Whether the server has been asked to stop, and the console's commands.
pub struct Console {
    stop: Arc<AtomicBool>,
    lines: mpsc::Receiver<String>,
}

impl Console {
    /// Listens for the stop signals and starts reading standard input.
    pub fn start() -> anyhow::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let asked = stop.clone();
        ctrlc::set_handler(move || {
            if asked.swap(true, Ordering::SeqCst) {
                // Asked twice: stop now, without the goodbyes.
                std::process::exit(130);
            }
        })?;
        let (lines_in, lines) = mpsc::channel();
        std::thread::Builder::new()
            .name("console".to_owned())
            .spawn(move || {
                for line in std::io::stdin().lock().lines() {
                    let Ok(line) = line else { break };
                    if lines_in.send(line).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { stop, lines })
    }

    /// The commands typed since the last call.
    pub fn commands(&self) -> Vec<Command> {
        self.lines
            .try_iter()
            .filter_map(|line| Command::parse(&line))
            .collect()
    }

    /// Asks the server to stop at the end of this frame.
    pub fn ask_to_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    /// True once a signal or `quit` asked the server to stop.
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

/// `seconds` as the console says how long the server has been up.
pub fn uptime(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours} h {minutes} min")
    } else if minutes > 0 {
        format!("{minutes} min {seconds} s")
    } else {
        format!("{seconds} s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_read_whatever_their_case_and_blank_lines_are_skipped() {
        assert_eq!(Command::parse("  QUIT \n"), Some(Command::Quit));
        assert_eq!(Command::parse("stop"), Some(Command::Quit));
        assert_eq!(Command::parse("Status"), Some(Command::Status));
        assert_eq!(Command::parse("players"), Some(Command::Players));
        assert_eq!(Command::parse("Shield"), Some(Command::Shield));
        assert_eq!(Command::parse("?"), Some(Command::Help));
        assert_eq!(Command::parse("   "), None);
        assert_eq!(
            Command::parse("kick Bot2 spamming the chat"),
            Some(Command::Kick {
                name: "Bot2".to_owned(),
                reason: Some("spamming the chat".to_owned())
            })
        );
        assert_eq!(
            Command::parse("KICK Ada"),
            Some(Command::Kick {
                name: "Ada".to_owned(),
                reason: None
            })
        );
        assert_eq!(
            Command::parse("say  Restarting in 5 minutes "),
            Some(Command::Say("Restarting in 5 minutes".to_owned()))
        );
        // A command missing what it needs, or with more than it takes.
        assert_eq!(
            Command::parse("kick"),
            Some(Command::Unknown("kick".to_owned()))
        );
        assert_eq!(
            Command::parse("say"),
            Some(Command::Unknown("say".to_owned()))
        );
        assert_eq!(
            Command::parse("quit now"),
            Some(Command::Unknown("quit now".to_owned()))
        );
        assert_eq!(
            Command::parse(" dance "),
            Some(Command::Unknown("dance".to_owned()))
        );
    }

    #[test]
    fn room_commands_read_what_to_open_close_and_where_to_send_a_player() {
        assert_eq!(Command::parse("rooms"), Some(Command::Rooms));
        assert_eq!(Command::parse("Rooms List"), Some(Command::Rooms));
        assert_eq!(
            Command::parse("rooms create"),
            Some(Command::CreateRoom(None))
        );
        assert_eq!(
            Command::parse("rooms create Dungeon"),
            Some(Command::CreateRoom(Some("Dungeon".to_owned())))
        );
        assert_eq!(
            Command::parse("rooms close 3f0c-11"),
            Some(Command::CloseRoom("3f0c-11".to_owned()))
        );
        assert_eq!(
            Command::parse("rooms close"),
            Some(Command::Usage(ROOMS_USAGE))
        );
        assert_eq!(
            Command::parse("rooms dance"),
            Some(Command::Usage(ROOMS_USAGE))
        );
        assert_eq!(
            Command::parse("redirect Ada axcenity://join/192.0.2.7:27015#ab12"),
            Some(Command::Redirect {
                who: "Ada".to_owned(),
                link: "axcenity://join/192.0.2.7:27015#ab12".to_owned()
            })
        );
        assert_eq!(
            Command::parse("redirect Ada"),
            Some(Command::Usage(REDIRECT_USAGE))
        );
    }

    #[test]
    fn ban_commands_read_who_how_long_and_why() {
        assert_eq!(
            Command::parse("ban Mallory 7d  aimbot, two reports"),
            Some(Command::Ban {
                who: "Mallory".to_owned(),
                days: Some(7.0),
                reason: "aimbot, two reports".to_owned()
            })
        );
        assert_eq!(
            Command::parse("BAN 203.0.113.0/24 forever bot farm"),
            Some(Command::Ban {
                who: "203.0.113.0/24".to_owned(),
                days: None,
                reason: "bot farm".to_owned()
            })
        );
        assert_eq!(
            Command::parse("ban 9800 12h spam"),
            Some(Command::Ban {
                who: "9800".to_owned(),
                days: Some(0.5),
                reason: "spam".to_owned()
            })
        );
        // Who, how long and why are all needed.
        for missing in [
            "ban",
            "ban Mallory",
            "ban Mallory 7d",
            "ban Mallory soon why",
            "ban Mallory -1d why",
        ] {
            assert_eq!(
                Command::parse(missing),
                Some(Command::Usage(BAN_USAGE)),
                "{missing}"
            );
        }
        assert_eq!(
            Command::parse("unban 3 appealed"),
            Some(Command::Unban {
                ban: 3,
                reason: "appealed".to_owned()
            })
        );
        assert_eq!(
            Command::parse("unban 3"),
            Some(Command::Unban {
                ban: 3,
                reason: String::new()
            })
        );
        assert_eq!(Command::parse("unban x"), Some(Command::Usage(UNBAN_USAGE)));
        assert_eq!(Command::parse("Bans"), Some(Command::Bans));
        // Shield Phase 10.
        assert_eq!(
            Command::parse("bans import /srv/their castle.shield-export.json"),
            Some(Command::ImportBans(
                "/srv/their castle.shield-export.json".to_owned()
            ))
        );
        assert!(matches!(
            Command::parse("bans import"),
            Some(Command::Usage(_))
        ));
        assert!(matches!(
            Command::parse("bans lift 3"),
            Some(Command::Usage(_))
        ));
        assert_eq!(
            Command::parse("export castle.shield-export.json"),
            Some(Command::Export("castle.shield-export.json".to_owned()))
        );
        assert!(matches!(Command::parse("export"), Some(Command::Usage(_))));
        assert_eq!(
            Command::parse("history 9800"),
            Some(Command::History("9800".to_owned()))
        );
    }

    #[test]
    fn uptime_reads_in_the_largest_units() {
        assert_eq!(uptime(42), "42 s");
        assert_eq!(uptime(61), "1 min 1 s");
        assert_eq!(uptime(3 * 3600 + 5 * 60 + 9), "3 h 5 min");
    }
}
