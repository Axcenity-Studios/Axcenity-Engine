//! Writing events somewhere slow (a file, a log collector, later the Hub)
//! without ever holding a check: the Shield hands each event to a
//! bounded channel, and a thread of the sink's own writes it. A full
//! channel drops the event and counts it; the Shield's in-memory
//! [`Evidence`](crate::evidence::Evidence) still has it.
//!
//! [`EvidenceFile`] is the sink a dedicated server uses (Phase 5): each
//! session's events as JSON Lines, one file a session, and
//! [`remove_expired_evidence`] removes files past the policy's retention.
//! [`player_history`] reads a player's history back from them (Phase 6).
//! This module, and the ban list's own file (`bans.rs`), are the only
//! parts of Shield that touch files besides `Policy::load`.

use axcenity_platform::fs::File;
use axcenity_platform::fs::PathExt as _;
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::thread::JoinHandle;

use std::time::{Duration, SystemTime};

use crate::event::SecurityEvent;

/// The folder in a server's data folder that evidence files go in.
pub const EVIDENCE_FOLDER: &str = "shield-evidence";
/// The most an evidence file holds: past it, events are only counted.
pub const MOST_EVIDENCE_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Evidence files are `shield-<session>.jsonl`; nothing else in a folder
/// is ever removed.
const PREFIX: &str = "shield-";
const EXTENSION: &str = ".jsonl";

/// Where events go. Runs on the sink's own thread.
pub trait EventSink: Send + 'static {
    fn write(&mut self, event: &SecurityEvent);
    /// Called once when the Shield goes away, after the last event.
    fn flush(&mut self) {}
}

/// A sink on a thread of its own.
pub struct ThreadSink {
    sender: Option<SyncSender<SecurityEvent>>,
    thread: Option<JoinHandle<()>>,
    dropped: Arc<AtomicU64>,
}

impl ThreadSink {
    /// Starts `sink`'s thread, holding at most `capacity` events waiting.
    pub fn spawn(mut sink: impl EventSink, capacity: usize) -> ThreadSink {
        let (sender, receiver) = sync_channel::<SecurityEvent>(capacity.max(1));
        let thread = std::thread::Builder::new()
            .name("shield-telemetry".to_owned())
            .spawn(move || {
                for event in receiver {
                    sink.write(&event);
                }
                sink.flush();
            })
            .expect("the system can start a thread");
        ThreadSink {
            sender: Some(sender),
            thread: Some(thread),
            dropped: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Hands `event` over without waiting: false when the channel was full
    /// (and the drop counted).
    pub fn send(&self, event: &SecurityEvent) -> bool {
        let Some(sender) = &self.sender else {
            return false;
        };
        match sender.try_send(event.clone()) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    /// Events dropped because the sink fell behind.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl Drop for ThreadSink {
    /// Lets the thread write what's waiting, then waits for it.
    fn drop(&mut self) {
        self.sender = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A session's events, one JSON object a line, in
/// `<folder>/shield-<session>.jsonl`. Each line is written through, so a
/// crash loses nothing written. Once the file reaches its limit it ends
/// with a note (`{"note": …}`, not an event) and later events are only
/// counted ([`EvidenceFile::skipped`]), so a flood can't fill a disk.
pub struct EvidenceFile {
    writer: BufWriter<File>,
    written: u64,
    limit: u64,
    full: bool,
    skipped: u64,
}

impl EvidenceFile {
    /// Opens (or carries on) the file for `session` in `folder`, making
    /// the folder if it isn't there. The session's ID is used only as
    /// letters, digits, `-` and `_`, so it never names another folder.
    pub fn create(folder: &Path, session: &str) -> std::io::Result<(EvidenceFile, PathBuf)> {
        axcenity_platform::fs::create_dir_all(folder)?;
        let mut name: String = session
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(64)
            .collect();
        if name.is_empty() {
            name.push_str("session");
        }
        let path = folder.join(format!("{PREFIX}{name}{EXTENSION}"));
        let file = File::options().create(true).append(true).open(&path)?;
        let written = file.metadata().map_or(0, |meta| meta.len());
        Ok((
            EvidenceFile {
                writer: BufWriter::new(file),
                written,
                limit: MOST_EVIDENCE_FILE_BYTES,
                full: false,
                skipped: 0,
            },
            path,
        ))
    }

    /// The same file, holding at most `bytes` (tests).
    pub fn with_limit(mut self, bytes: u64) -> EvidenceFile {
        self.limit = bytes;
        self
    }

    /// Events not written because the file was full.
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    fn line(&mut self, text: &str) -> std::io::Result<()> {
        self.writer.write_all(text.as_bytes())?;
        self.writer.write_all(b"\n")?;
        self.writer.flush()?;
        self.written += text.len() as u64 + 1;
        Ok(())
    }
}

impl EventSink for EvidenceFile {
    fn write(&mut self, event: &SecurityEvent) {
        if self.full {
            self.skipped += 1;
            return;
        }
        let text = event.to_json();
        if self.written + text.len() as u64 + 1 > self.limit {
            self.full = true;
            self.skipped += 1;
            let note = format!(
                r#"{{"note":"this evidence file is full ({} bytes): later events of the session were not written"}}"#,
                self.limit
            );
            let _ = self.line(&note);
            return;
        }
        // A disk that refuses a line can't be told; the Shield's
        // in-memory evidence still has the event.
        let _ = self.line(&text);
    }

    fn flush(&mut self) {
        let _ = self.writer.flush();
    }
}

/// Removes the evidence files (`shield-*.jsonl`) in `folder` last written
/// more than `retention_days` before `now`, and nothing else: how many
/// went. A folder that isn't there has none.
pub fn remove_expired_evidence(
    folder: &Path,
    retention_days: u32,
    now: SystemTime,
) -> std::io::Result<usize> {
    let entries = match axcenity_platform::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(err) => return Err(err),
    };
    let keep = Duration::from_secs(u64::from(retention_days) * 24 * 60 * 60);
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !(name.starts_with(PREFIX) && name.ends_with(EXTENSION)) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let expired = meta
            .modified()
            .ok()
            .and_then(|written| now.duration_since(written).ok())
            .is_some_and(|age| age > keep);
        if expired && axcenity_platform::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// The most bytes of evidence files [`player_history`] reads.
const MOST_HISTORY_BYTES: u64 = 1024 * 1024 * 1024;

/// What a player's evidence says of them across sessions (Phase 6).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerHistory {
    pub user_id: u64,
    /// The names they were seen with.
    pub names: BTreeSet<String>,
    /// Sessions they were in the evidence of.
    pub sessions: usize,
    /// Events that counted against them.
    pub flags: usize,
    pub warnings: usize,
    pub restrictions: usize,
    pub kicks: usize,
    pub bans: usize,
    /// Bans lifted.
    pub lifted: usize,
    /// Their highest risk score.
    pub peak_score: f64,
    pub first_unix_ms: Option<u64>,
    pub last_unix_ms: Option<u64>,
    /// Evidence files read.
    pub files: usize,
    /// Whether it stopped at [`MOST_HISTORY_BYTES`].
    pub cut_short: bool,
    session_ids: BTreeSet<String>,
}

impl PlayerHistory {
    /// An empty history for `user_id`.
    pub fn new(user_id: u64) -> PlayerHistory {
        PlayerHistory {
            user_id,
            ..PlayerHistory::default()
        }
    }

    /// Takes `event` in, if it's about this player.
    pub fn add(&mut self, event: &SecurityEvent) {
        if self.user_id == 0 || event.player.user_id != self.user_id {
            return;
        }
        if !event.player.name.is_empty() {
            self.names.insert(event.player.name.clone());
        }
        if self.session_ids.insert(event.session.clone()) {
            self.sessions = self.session_ids.len();
        }
        let at = event.at.unix_ms;
        self.first_unix_ms = Some(self.first_unix_ms.map_or(at, |first| first.min(at)));
        self.last_unix_ms = Some(self.last_unix_ms.map_or(at, |last| last.max(at)));
        if let Some(score) = event.score {
            self.flags += 1;
            self.peak_score = self.peak_score.max(score);
        }
        if event.rule.name != crate::ACTION
            || event.context.get("dry_run") == Some(&crate::EvidenceValue::Bool(true))
        {
            return;
        }
        if let Some(crate::EvidenceValue::Text(action)) = event.context.get("action") {
            match action.as_str() {
                "warn" => self.warnings += 1,
                "restrict" => self.restrictions += 1,
                "kick" => self.kicks += 1,
                "ban" => self.bans += 1,
                "lift" => self.lifted += 1,
                _ => {}
            }
        }
    }

    /// The history in a few lines, for a console.
    pub fn lines(&self) -> Vec<String> {
        if self.sessions == 0 {
            return vec![format!(
                "UserId {}: nothing in {} evidence file(s)",
                self.user_id, self.files
            )];
        }
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let span = match (self.first_unix_ms, self.last_unix_ms) {
            (Some(first), Some(last)) => format!(
                ", from {} to {}",
                crate::bans::utc_text(first),
                crate::bans::utc_text(last)
            ),
            _ => String::new(),
        };
        let mut lines = vec![
            format!(
                "UserId {} ({}): in {} session(s){span}",
                self.user_id,
                names.join(", "),
                self.sessions
            ),
            format!(
                "  {} flag(s), peak risk score {:.1}; {} warning(s), {} restriction(s), {} kick(s), {} ban(s), {} lifted",
                self.flags,
                self.peak_score,
                self.warnings,
                self.restrictions,
                self.kicks,
                self.bans,
                self.lifted
            ),
        ];
        if self.cut_short {
            lines.push(format!(
                "  (read the first {} MiB of evidence only)",
                MOST_HISTORY_BYTES / (1024 * 1024)
            ));
        }
        lines
    }
}

/// `user_id`'s history from the evidence files (`shield-*.jsonl`) in
/// `folder`: their flags, warnings, restrictions, kicks and bans, and
/// their peak score, across every session kept. Lines that aren't events
/// are skipped. A folder that isn't there has no history. Reads files,
/// so a host runs it off its frame or on a command.
pub fn player_history(folder: &Path, user_id: u64) -> std::io::Result<PlayerHistory> {
    let mut history = PlayerHistory::new(user_id);
    let entries = match axcenity_platform::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(history),
        Err(err) => return Err(err),
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.fs_is_file()
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(PREFIX) && name.ends_with(EXTENSION))
        })
        .collect();
    paths.sort();
    let mut read = 0u64;
    let needle = format!("\"user_id\":{user_id}");
    for path in paths {
        let Ok(file) = File::open(&path) else {
            continue;
        };
        history.files += 1;
        for line in BufReader::new(file).lines() {
            let Ok(line) = line else {
                break;
            };
            read += line.len() as u64 + 1;
            if read > MOST_HISTORY_BYTES {
                history.cut_short = true;
                return Ok(history);
            }
            // Parsing every line is the slow part: only ones that could
            // be about them.
            if !line.contains(&needle) {
                continue;
            }
            if let Ok(event) = SecurityEvent::from_json(&line) {
                history.add(&event);
            }
        }
    }
    Ok(history)
}

/// A session's evidence file, read back for viewing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EvidenceRead {
    /// The newest events, oldest first.
    pub events: Vec<SecurityEvent>,
    /// Events the file holds (read so far).
    pub events_in_file: usize,
    /// Lines that aren't events: Shield's notes, or damage.
    pub other_lines: usize,
    /// Whether it stopped at the most a view reads.
    pub cut_short: bool,
}

/// The most of an evidence file a view reads.
const MOST_VIEW_BYTES: u64 = 256 * 1024 * 1024;

/// Reads the evidence file at `path` (one `shield-*.jsonl`), keeping the
/// newest `most` events. Reads a file, so the editor runs it on a command.
pub fn read_evidence_file(path: &Path, most: usize) -> std::io::Result<EvidenceRead> {
    let file = File::open(path)?;
    let mut read = EvidenceRead::default();
    let mut newest = std::collections::VecDeque::with_capacity(most.min(4096));
    let mut bytes = 0u64;
    for line in BufReader::new(file).lines() {
        let line = line?;
        bytes += line.len() as u64 + 1;
        if bytes > MOST_VIEW_BYTES {
            read.cut_short = true;
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        match SecurityEvent::from_json(&line) {
            Ok(event) => {
                read.events_in_file += 1;
                if most > 0 {
                    if newest.len() == most {
                        newest.pop_front();
                    }
                    newest.push_back(event);
                }
            }
            Err(_) => read.other_lines += 1,
        }
    }
    read.events = newest.into();
    Ok(read)
}

/// The evidence files in a folder, read for an export.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GatheredEvidence {
    /// Oldest first.
    pub events: Vec<SecurityEvent>,
    /// The files read.
    pub files: usize,
    /// Whether older files were left out to stay within the limit.
    pub cut_short: bool,
}

/// The events in `folder`'s evidence files (`shield-*.jsonl`), the newest
/// files first until `most_bytes`, returned oldest first.
pub fn gather_evidence(folder: &Path, most_bytes: u64) -> std::io::Result<GatheredEvidence> {
    let mut gathered = GatheredEvidence::default();
    let entries = match axcenity_platform::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(gathered),
        Err(err) => return Err(err),
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(PREFIX) && name.ends_with(EXTENSION))
        })
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(|meta| meta.is_file())?;
            Some((
                meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                meta.len(),
                entry.path(),
            ))
        })
        .collect();
    // Newest first, so a limit leaves out the oldest sessions.
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.2.cmp(&a.2)));
    let mut bytes = 0u64;
    let mut sessions: Vec<Vec<SecurityEvent>> = Vec::new();
    for (_, size, path) in files {
        if bytes.saturating_add(size) > most_bytes {
            gathered.cut_short = true;
            break;
        }
        bytes += size;
        let mut events = Vec::new();
        for line in BufReader::new(File::open(&path)?).lines() {
            if let Ok(event) = SecurityEvent::from_json(&line?) {
                events.push(event);
            }
        }
        gathered.files += 1;
        sessions.push(events);
    }
    gathered.events = sessions.into_iter().rev().flatten().collect();
    Ok(gathered)
}

/// Reads the Shield export at `path` (`*.shield-export.json`).
pub fn read_export_file(path: &Path) -> Result<crate::export::ShieldExport, String> {
    let size = axcenity_platform::fs::metadata(path)
        .map_err(|error| format!("couldn't read `{}`: {error}", path.display()))?
        .len();
    if size > MOST_EXPORT_BYTES {
        return Err(format!(
            "`{}` is {} MiB; an export is read up to {} MiB",
            path.display(),
            size / (1024 * 1024),
            MOST_EXPORT_BYTES / (1024 * 1024)
        ));
    }
    let text = axcenity_platform::fs::read_to_string(path)
        .map_err(|error| format!("couldn't read `{}`: {error}", path.display()))?;
    crate::export::ShieldExport::from_json(&text).map_err(|error| error.to_string())
}

/// The most of an export file that's read.
pub const MOST_EXPORT_BYTES: u64 = 256 * 1024 * 1024;
/// The most evidence files' bytes an export gathers: its JSON is bigger.
pub const MOST_EXPORT_EVIDENCE_BYTES: u64 = 128 * 1024 * 1024;
