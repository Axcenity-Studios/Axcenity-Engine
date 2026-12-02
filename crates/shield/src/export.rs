//! Shield exports (Phase 10): a server's evidence and bans in one file,
//! `*.shield-export.json`, to hand to another server or, later, the Hub.
//! Its manifest carries the SHA-256 of each part, so a damaged or
//! hand-edited file is refused. It isn't signed: it shows what a server
//! wrote, not who ran it.

use serde::{Deserialize, Serialize};

use crate::bans::Ban;
use crate::event::SecurityEvent;
use crate::policy::Profile;

/// What an export's manifest says it is.
pub const EXPORT_FORMAT: &str = "axcenity-shield-export";
/// The newest export this engine writes and reads.
pub const EXPORT_FORMAT_VERSION: u32 = 1;
/// How an export file's name ends.
pub const EXPORT_EXTENSION: &str = ".shield-export.json";

/// One session's share of an export's events.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportSession {
    pub id: String,
    pub events: usize,
}

/// What an export holds, and the hash of each part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportManifest {
    pub format: String,
    pub format_version: u32,
    /// The engine version that wrote it.
    pub engine: String,
    pub written_unix_ms: u64,
    /// Where it came from, in words: the game and the server.
    pub source: String,
    pub game: String,
    pub profile: String,
    pub revision: u32,
    /// The game's content hash, when the server had one.
    pub content: Option<String>,
    /// What the game's developer signature said.
    pub signature: Option<String>,
    pub sessions: Vec<ExportSession>,
    pub events: usize,
    pub bans: usize,
    /// Whether older evidence was left out to keep the file small.
    pub cut_short: bool,
    pub events_sha256: String,
    pub bans_sha256: String,
}

/// What a server says about itself in an export.
#[derive(Clone, Debug)]
pub struct ExportAbout {
    pub engine: String,
    pub source: String,
    pub game: String,
    pub profile: Profile,
    pub revision: u32,
    pub content: Option<String>,
    pub signature: Option<String>,
    pub written_unix_ms: u64,
}

/// A server's evidence and bans.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShieldExport {
    pub manifest: ExportManifest,
    /// Oldest first.
    pub events: Vec<SecurityEvent>,
    /// Every ban, lifted and ended ones too, with their evidence.
    pub bans: Vec<Ban>,
}

/// Why an export doesn't read.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ExportError {
    #[error("this isn't a Shield export: {0}")]
    NotAnExport(String),
    #[error(
        "this Shield export has format_version {0}, which is newer than this engine reads; update Axcenity"
    )]
    TooNew(u32),
    #[error("this Shield export is damaged or was edited: {0}")]
    Damaged(String),
}

impl ShieldExport {
    /// An export of `events` and `bans`, its manifest made from `about`
    /// and what they hold.
    pub fn new(
        about: ExportAbout,
        events: Vec<SecurityEvent>,
        bans: Vec<Ban>,
        cut_short: bool,
    ) -> ShieldExport {
        let manifest = ExportManifest {
            format: EXPORT_FORMAT.to_owned(),
            format_version: EXPORT_FORMAT_VERSION,
            engine: about.engine,
            written_unix_ms: about.written_unix_ms,
            source: about.source,
            game: about.game,
            profile: about.profile.to_string(),
            revision: about.revision,
            content: about.content,
            signature: about.signature,
            sessions: sessions_of(&events),
            events: events.len(),
            bans: bans.len(),
            cut_short,
            events_sha256: sha256_of(&events),
            bans_sha256: sha256_of(&bans),
        };
        ShieldExport {
            manifest,
            events,
            bans,
        }
    }

    /// The file's text.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("an export is plain data");
        text.push('\n');
        text
    }

    /// Reads an export's text, refusing one whose parts don't match its
    /// manifest.
    pub fn from_json(text: &str) -> Result<ShieldExport, ExportError> {
        // The format first, so a newer export says so rather than naming
        // a field this engine doesn't know.
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|error| ExportError::NotAnExport(error.to_string()))?;
        let manifest = value.get("manifest");
        let format = manifest
            .and_then(|m| m.get("format"))
            .and_then(|f| f.as_str());
        if format != Some(EXPORT_FORMAT) {
            return Err(ExportError::NotAnExport(format!(
                "its manifest doesn't say \"{EXPORT_FORMAT}\""
            )));
        }
        let version = manifest
            .and_then(|m| m.get("format_version"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if version == 0 {
            return Err(ExportError::NotAnExport(
                "it has no format_version".to_owned(),
            ));
        }
        if version > u64::from(EXPORT_FORMAT_VERSION) {
            return Err(ExportError::TooNew(
                u32::try_from(version).unwrap_or(u32::MAX),
            ));
        }
        let export: ShieldExport = serde_json::from_value(value)
            .map_err(|error| ExportError::Damaged(error.to_string()))?;
        let manifest = &export.manifest;
        if manifest.events != export.events.len()
            || manifest.events_sha256 != sha256_of(&export.events)
        {
            return Err(ExportError::Damaged(
                "its events aren't the ones its manifest names".to_owned(),
            ));
        }
        if manifest.bans != export.bans.len() || manifest.bans_sha256 != sha256_of(&export.bans) {
            return Err(ExportError::Damaged(
                "its bans aren't the ones its manifest names".to_owned(),
            ));
        }
        if manifest.sessions != sessions_of(&export.events) {
            return Err(ExportError::Damaged(
                "its sessions aren't the ones its events name".to_owned(),
            ));
        }
        Ok(export)
    }

    /// What it holds, in words.
    pub fn describe(&self) -> Vec<String> {
        let m = &self.manifest;
        let mut lines = vec![
            format!(
                "From {}, written {} by Axcenity {}",
                m.source,
                crate::bans::utc_text(m.written_unix_ms),
                m.engine
            ),
            format!(
                "{} event(s) from {} session(s), {} ban(s){}",
                m.events,
                m.sessions.len(),
                m.bans,
                if m.cut_short {
                    " (older evidence left out)"
                } else {
                    ""
                }
            ),
            format!(
                "{}: the {} profile, revision {}",
                m.game, m.profile, m.revision
            ),
        ];
        if let Some(content) = &m.content {
            lines.push(format!(
                "Game content {}, {}",
                content.chars().take(16).collect::<String>(),
                m.signature.as_deref().unwrap_or("signature not checked")
            ));
        }
        lines
    }
}

/// Each session's number of events, in the order they first appear.
fn sessions_of(events: &[SecurityEvent]) -> Vec<ExportSession> {
    let mut sessions: Vec<ExportSession> = Vec::new();
    for event in events {
        match sessions.iter_mut().find(|s| s.id == event.session) {
            Some(session) => session.events += 1,
            None => sessions.push(ExportSession {
                id: event.session.clone(),
                events: 1,
            }),
        }
    }
    sessions
}

/// SHA-256 of a part as the export writes it (compact JSON), in hex.
fn sha256_of<T: Serialize>(part: &T) -> String {
    use sha2::{Digest, Sha256};
    let bytes = serde_json::to_vec(part).expect("plain data");
    Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
