//! What the server prints, as text or (`--log-format json`, EA07-12) as one
//! JSON object a line on standard output, for a log collector:
//!
//! ```json
//! {"time":"2026-12-01T12:00:00.000Z","level":"info","source":"network","event":"join","player":"Ada","message":"Ada joined."}
//! ```
//!
//! `level` is `info`, `warning` or `error`; `source` is `server`,
//! `network`, `script` or `log` (libraries' logging, with its `target`). Network lines that are a join, leave, kick, flag
//! or refusal carry `event`, and `player` and `reason` where they have
//! them. Console replies stay plain text: someone typed for them.
//!
//! Lifecycle lines start with a marker a panel's console rules can match
//! (Pelican's "done" string, a log alert): `[READY]` once players can
//! join, `[PLAYER_JOIN]` and `[PLAYER_LEAVE]`, and on a multi-room server
//! `[ROOM_SPAWNED]` and `[ROOM_DESTROYED]` (a room's network lines also
//! name it: `room <id>: ` in text, `room` in JSON). They go to standard
//! output in both formats; as JSON the marker is also the line's `marker`
//! field.

use std::sync::OnceLock;

use serde_json::{Map, Value, json};

static JSON: OnceLock<bool> = OnceLock::new();

/// Sets the format once, before anything is printed.
pub fn set_json(json: bool) {
    let _ = JSON.set(json);
}

fn is_json() -> bool {
    JSON.get().copied().unwrap_or(false)
}

/// The levels a line can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    fn as_str(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warning => "warning",
            Level::Error => "error",
        }
    }
}

/// What a lifecycle line marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    /// Players can join: the game is loaded and its port is open.
    Ready,
    PlayerJoin,
    PlayerLeave,
    /// A room of a multi-room server opened.
    RoomSpawned,
    /// A room closed (its server stopped).
    RoomDestroyed,
}

impl Marker {
    pub fn as_str(self) -> &'static str {
        match self {
            Marker::Ready => "READY",
            Marker::PlayerJoin => "PLAYER_JOIN",
            Marker::PlayerLeave => "PLAYER_LEAVE",
            Marker::RoomSpawned => "ROOM_SPAWNED",
            Marker::RoomDestroyed => "ROOM_DESTROYED",
        }
    }
}

/// A lifecycle line: `[READY] Serving "Castle" on UDP port 47800`, on
/// standard output; as JSON with the marker in `marker`, and `fields`.
pub fn lifecycle(marker: Marker, message: &str, fields: Map<String, Value>) {
    println!("{}", lifecycle_line(marker, message, fields, is_json()));
}

/// A lifecycle line as it's printed.
pub fn lifecycle_line(
    marker: Marker,
    message: &str,
    mut fields: Map<String, Value>,
    json: bool,
) -> String {
    let text = format!("[{}] {message}", marker.as_str());
    if json {
        fields.insert("marker".to_owned(), json!(marker.as_str()));
        line(Level::Info, "server", &text, fields).to_string()
    } else {
        text
    }
}

/// One of the server's own lines.
pub fn server(level: Level, message: &str) {
    if is_json() {
        println!("{}", line(level, "server", message, Map::new()));
    } else {
        match level {
            Level::Info => println!("{message}"),
            Level::Warning => eprintln!("warning: {message}"),
            Level::Error => eprintln!("error: {message}"),
        }
    }
}

/// A script's `print`, warning or error, with its traceback, from `room` (a
/// multi-room server's, where every room runs the same scripts) or the one
/// world's.
pub fn script_in(room: Option<&str>, level: Level, message: &str, trace: &[String]) {
    if is_json() {
        println!("{}", script_json(room, level, message, trace));
        return;
    }
    let message = in_room(room, message);
    match level {
        Level::Info => println!("{message}"),
        Level::Warning => eprintln!("warning: {message}"),
        Level::Error => {
            eprintln!("error: {message}");
            for frame in trace {
                eprintln!("    {frame}");
            }
        }
    }
}

/// A script's line as JSON, with its room and traceback when it has them.
fn script_json(room: Option<&str>, level: Level, message: &str, trace: &[String]) -> Value {
    let mut fields = Map::new();
    if let Some(room) = room {
        fields.insert("room".to_owned(), json!(room));
    }
    if !trace.is_empty() {
        fields.insert("trace".to_owned(), json!(trace));
    }
    line(level, "script", message, fields)
}

/// `room <id>: <text>` for a room's line; the text as it is otherwise.
fn in_room(room: Option<&str>, text: &str) -> String {
    match room {
        Some(room) => format!("room {room}: {text}"),
        None => text.to_owned(),
    }
}

/// A line of the network's log (`Network::take_log`). Joins and leaves
/// carry their lifecycle marker and go to standard output.
pub fn network(text: &str) {
    network_in(None, text);
}

/// A network log line from `room` (a multi-room server's), or the one
/// world's.
pub fn network_in(room: Option<&str>, text: &str) {
    if is_json() {
        let mut line = network_json(text);
        if let (Some(room), Some(fields)) = (room, line.as_object_mut()) {
            fields.insert("room".to_owned(), json!(room));
        }
        println!("{line}");
        return;
    }
    let marker = join_or_leave(text);
    let text = in_room(room, text);
    match marker {
        Some(marker) => println!("[{}] {text}", marker.as_str()),
        None => eprintln!("{text}"),
    }
}

/// `[PLAYER_JOIN]` or `[PLAYER_LEAVE]` for a network line that's a join or
/// a leave.
fn join_or_leave(text: &str) -> Option<Marker> {
    if text.starts_with("warning: ") || text.starts_with("error: ") {
        None
    } else if text.ends_with(" joined.") {
        Some(Marker::PlayerJoin)
    } else if text.ends_with(" left.") {
        Some(Marker::PlayerLeave)
    } else {
        None
    }
}

/// A network log line as JSON: its level from a `warning: ` or `error: `
/// start, and what happened in it.
pub fn network_json(text: &str) -> Value {
    let (level, message) = if let Some(rest) = text.strip_prefix("warning: ") {
        (Level::Warning, rest)
    } else if let Some(rest) = text.strip_prefix("error: ") {
        (Level::Error, rest)
    } else {
        (Level::Info, text)
    };
    let mut fields = Map::new();
    let mut put = |event: &str, player: Option<&str>, reason: Option<&str>| {
        fields.insert("event".to_owned(), json!(event));
        if let Some(player) = player {
            fields.insert("player".to_owned(), json!(player));
        }
        if let Some(reason) = reason {
            fields.insert("reason".to_owned(), json!(reason));
        }
    };
    let marker = join_or_leave(text);
    if let Some(player) = message.strip_suffix(" joined.") {
        put("join", Some(player), None);
    } else if let Some(player) = message.strip_suffix(" left.") {
        put("leave", Some(player), None);
    } else if let Some((player, reason)) = message
        .strip_prefix("Kicked ")
        .and_then(|rest| rest.split_once(": "))
    {
        put("kick", Some(player), Some(reason));
    } else if let Some((player, reason)) = message.split_once(" was flagged: ") {
        put("flag", Some(player), Some(reason));
    } else if let Some(reason) = message.strip_prefix("refused ") {
        put("refusal", None, Some(reason));
    }
    match marker {
        Some(marker) => {
            fields.insert("marker".to_owned(), json!(marker.as_str()));
            let text = format!("[{}] {message}", marker.as_str());
            line(level, "network", &text, fields)
        }
        None => line(level, "network", message, fields),
    }
}

/// A `log` record (the network crate's and its libraries' logging) as
/// JSON, with its target.
pub fn record_json(record: &log::Record) -> Value {
    let level = match record.level() {
        log::Level::Error => Level::Error,
        log::Level::Warn => Level::Warning,
        _ => Level::Info,
    };
    let mut fields = Map::new();
    fields.insert("target".to_owned(), json!(record.target()));
    line(level, "log", &record.args().to_string(), fields)
}

fn line(level: Level, source: &str, message: &str, fields: Map<String, Value>) -> Value {
    let mut object = Map::new();
    object.insert("time".to_owned(), json!(now()));
    object.insert("level".to_owned(), json!(level.as_str()));
    object.insert("source".to_owned(), json!(source));
    object.extend(fields);
    object.insert("message".to_owned(), json!(message));
    Value::Object(object)
}

/// The time now, in UTC, to the millisecond (RFC 3339).
fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_leaves_kicks_flags_and_refusals_carry_what_happened() {
        let join = network_json("Ada joined.");
        assert_eq!(
            (&join["level"], &join["event"], &join["player"]),
            (&json!("info"), &json!("join"), &json!("Ada"))
        );
        assert_eq!(network_json("Ada Lovelace left.")["player"], "Ada Lovelace");
        let kick = network_json("Kicked Bot2: flagged 5 times in a minute (junk)");
        assert_eq!(kick["event"], "kick");
        assert_eq!(kick["player"], "Bot2");
        assert_eq!(kick["reason"], "flagged 5 times in a minute (junk)");
        let flag = network_json("warning: Bot1 was flagged: their device sent too much");
        assert_eq!(flag["level"], "warning");
        assert_eq!(flag["event"], "flag");
        assert_eq!(flag["reason"], "their device sent too much");
        let refusal = network_json("warning: refused a player with the wrong password");
        assert_eq!(refusal["event"], "refusal");
        assert_eq!(refusal["reason"], "a player with the wrong password");
        let other = network_json("Stopped hosting.");
        assert_eq!(other["event"], Value::Null);
        assert_eq!(other["message"], "Stopped hosting.");
        assert_eq!(other["source"], "network");
    }

    #[test]
    fn lifecycle_lines_start_with_their_marker_in_both_formats() {
        let ready = lifecycle_line(
            Marker::Ready,
            "Serving \"Castle\" on UDP port 27015",
            Map::new(),
            false,
        );
        assert_eq!(ready, "[READY] Serving \"Castle\" on UDP port 27015");
        let json: Value = serde_json::from_str(&lifecycle_line(
            Marker::Ready,
            "Serving",
            Map::from_iter([("port".to_owned(), json!(27015))]),
            true,
        ))
        .unwrap();
        assert_eq!(json["marker"], "READY");
        assert_eq!(json["port"], 27015);
        assert_eq!(json["message"], "[READY] Serving");
        let join = network_json("Ada joined.");
        assert_eq!(join["marker"], "PLAYER_JOIN");
        assert_eq!(join["message"], "[PLAYER_JOIN] Ada joined.");
        assert_eq!(network_json("Ada left.")["marker"], "PLAYER_LEAVE");
        // A warning that ends the same way isn't a leave.
        assert_eq!(join_or_leave("warning: the bridge left."), None);
        assert_eq!(join_or_leave("Stopped hosting."), None);
    }

    #[test]
    fn a_rooms_script_lines_name_the_room() {
        // Every room runs the same scripts, so a line must say whose it is.
        assert_eq!(
            in_room(Some("3"), "[SYNC] tick 40: 4/4 players match"),
            "room 3: [SYNC] tick 40: 4/4 players match"
        );
        assert_eq!(in_room(None, "[SYNC] tick 40"), "[SYNC] tick 40");
        let json = script_json(Some("3"), Level::Info, "[SYNC] tick 40", &[]);
        assert_eq!(json["room"], "3");
        assert_eq!(json["message"], "[SYNC] tick 40");
        assert_eq!(json["source"], "script");
        let one_world = script_json(None, Level::Error, "boom", &["Arena:3".to_owned()]);
        assert_eq!(one_world["room"], Value::Null);
        assert_eq!(one_world["trace"], json!(["Arena:3"]));
    }

    #[test]
    fn every_line_has_a_utc_time() {
        let time = network_json("x")["time"].as_str().unwrap().to_owned();
        assert!(
            chrono::DateTime::parse_from_rfc3339(&time).is_ok(),
            "{time}"
        );
        assert!(time.ends_with('Z'), "{time}");
    }
}
