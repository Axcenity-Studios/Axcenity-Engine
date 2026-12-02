//! Shield Phase 10 on a dedicated server: writing exports of its evidence
//! and bans (`--shield-export`, the console's `export`), taking another
//! server's bans in (`bans import`), and the signed rule bundle it runs
//! under (`--shield-rules` with `--shield-rules-key`).
//!
//! Exports and imports read and write files, so the console's run on a
//! thread of their own and hand back what they read; the frame never
//! waits on a disk.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use axcenity_net::shield::{
    Ban, ExportAbout, MOST_EXPORT_EVIDENCE_BYTES, Profile, RuleBundle, SecurityEvent, ShieldExport,
    gather_evidence, read_export_file,
};

/// What a server says about itself in its exports.
#[derive(Clone, Debug)]
pub struct About {
    /// The game and the server, in words.
    pub source: String,
    pub game: String,
    pub content: Option<String>,
    pub signature: Option<String>,
}

impl About {
    /// The export's own words about the server, under `profile` and
    /// `revision`, now.
    pub fn for_export(&self, profile: Profile, revision: u32) -> ExportAbout {
        ExportAbout {
            engine: axcenity_release::Version::current().to_string(),
            source: self.source.clone(),
            game: self.game.clone(),
            profile,
            revision,
            content: self.content.clone(),
            signature: self.signature.clone(),
            written_unix_ms: now_ms(),
        }
    }
}

/// Where a server's exports name it from: its game, and its certificate's
/// fingerprint when it's secured.
pub fn source(game: &str, fingerprint: Option<&str>) -> String {
    match fingerprint {
        Some(fingerprint) => format!(
            "{game} (server {})",
            axcenity_net::short_fingerprint(fingerprint)
        ),
        None => format!("{game} (an unsecured server)"),
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// Writes an export to `path`: the evidence files in `evidence` (or, with
/// none, `in_memory`) and `bans`. The file is written whole or not at
/// all. Returns what it holds, in words.
pub fn write_export(
    path: &Path,
    about: ExportAbout,
    evidence: Option<&Path>,
    in_memory: Vec<SecurityEvent>,
    bans: Vec<Ban>,
) -> Result<Vec<String>, String> {
    let (events, cut_short) = match evidence {
        Some(folder) => {
            let gathered =
                gather_evidence(folder, MOST_EXPORT_EVIDENCE_BYTES).map_err(|error| {
                    format!("can't read the evidence in {}: {error}", folder.display())
                })?;
            (gathered.events, gathered.cut_short)
        }
        None => (in_memory, false),
    };
    let export = ShieldExport::new(about, events, bans, cut_short);
    if let Some(folder) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("can't make {}: {error}", folder.display()))?;
    }
    let mut writing = path.as_os_str().to_owned();
    writing.push(".writing");
    let writing = PathBuf::from(writing);
    std::fs::write(&writing, export.to_json())
        .and_then(|()| std::fs::rename(&writing, path))
        .map_err(|error| {
            let _ = std::fs::remove_file(&writing);
            format!("can't write {}: {error}", path.display())
        })?;
    Ok(export.describe())
}

/// The console's `export`: writes it on a thread, and says when it's done.
pub fn export_in_background(
    path: PathBuf,
    about: ExportAbout,
    evidence: Option<PathBuf>,
    in_memory: Vec<SecurityEvent>,
    bans: Vec<Ban>,
) {
    let spawned = std::thread::Builder::new()
        .name("shield export".to_owned())
        .spawn(
            move || match write_export(&path, about, evidence.as_deref(), in_memory, bans) {
                Ok(lines) => {
                    println!("Shield export written to {}:", path.display());
                    for line in lines {
                        println!("  {line}");
                    }
                }
                Err(why) => println!("Can't export: {why}."),
            },
        );
    if let Err(error) = spawned {
        println!("Can't export now: {error}.");
    }
}

/// An export read for `bans import`: where it came from and its bans, or
/// why it doesn't read.
pub type ReadImport = Result<(String, Vec<Ban>), String>;

/// The console's `bans import`: reads the export on a thread and sends
/// what it read to `done`, for the frame to take in.
pub fn read_import_in_background(path: PathBuf, done: mpsc::Sender<ReadImport>) {
    let spawned = std::thread::Builder::new()
        .name("shield import".to_owned())
        .spawn(move || {
            let read = read_export_file(&path).map(|export| (export.manifest.source, export.bans));
            let _ = done.send(read);
        });
    if let Err(error) = spawned {
        println!("Can't import bans now: {error}.");
    }
}

/// The rule bundle at `path`, checked with the minisign public key `key`
/// (its text, or a `.pub` file's path).
pub fn load_bundle(path: &Path, key: &str) -> Result<RuleBundle, String> {
    let key = match std::fs::read_to_string(key) {
        Ok(text) => text,
        Err(_) if !Path::new(key).exists() => key.to_owned(),
        Err(error) => return Err(format!("can't read the key file `{key}`: {error}")),
    };
    RuleBundle::load(path, &key).map_err(|error| format!("{error} (`{}`)", path.display()))
}
