//! Writing events somewhere slow (a file, a log collector, later the Hub)
//! without ever holding a check: the Shield hands each event to a
//! bounded channel, and a thread of the sink's own writes it. A full
//! channel drops the event and counts it; the Shield's in-memory
//! [`Evidence`](crate::evidence::Evidence) still has it.
//!
//! [`EvidenceFile`] is the sink a dedicated server uses (Phase 5): each
//! session's events as JSON Lines, one file a session, and
//! [`remove_expired_evidence`] removes files past the policy's retention.
//! This module is the only part of Shield that writes files.

use std::fs::File;
use std::io::{BufWriter, Write};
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
        std::fs::create_dir_all(folder)?;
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
    let entries = match std::fs::read_dir(folder) {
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
        if expired && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}
