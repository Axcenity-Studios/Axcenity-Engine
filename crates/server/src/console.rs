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

pub const HELP: &str = "Commands: status (players, time up, frame rate), players (their names), kick <name> [reason], say <text> (a system message to everyone), shield (flags, evidence and each flagged player's risk score), quit (tell everyone, save and stop), help.";

/// A command typed on the console.
#[derive(Debug, PartialEq, Eq)]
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
            "quit" | "stop" | "exit" if rest.is_empty() => Self::Quit,
            "help" | "?" => Self::Help,
            _ => Self::Unknown(line.to_owned()),
        })
    }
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
    fn uptime_reads_in_the_largest_units() {
        assert_eq!(uptime(42), "42 s");
        assert_eq!(uptime(61), "1 min 1 s");
        assert_eq!(uptime(3 * 3600 + 5 * 60 + 9), "3 h 5 min");
    }
}
