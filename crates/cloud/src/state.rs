//! `.axcenity/cloud.json`: which cloud project a folder syncs with, and the
//! files as they were at the last sync (the state both sides started from).
//! Per computer, like the rest of `.axcenity/`, so it never syncs itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file's place in a project.
pub const FILE: &str = ".axcenity/cloud.json";

/// A file as last synced. `modified` (nanoseconds since 1970) with `size`
/// lets a pass skip hashing a file that hasn't changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub modified: u128,
}

/// A folder's link to a cloud project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncState {
    /// The Hub (`https://axcenity.com`).
    pub hub: String,
    /// The cloud project's id.
    pub project: String,
    pub name: String,
    /// The saved state last synced (0: none yet).
    pub base: u32,
    /// When the last sync finished, in seconds since 1970.
    #[serde(default)]
    pub synced_at: u64,
    pub files: BTreeMap<String, Entry>,
}

pub fn path_in(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// The folder's link, if it has one (a damaged file is no link).
pub fn read(dir: &Path) -> Option<SyncState> {
    let text = std::fs::read_to_string(path_in(dir)).ok()?;
    match serde_json::from_str(&text) {
        Ok(state) => Some(state),
        Err(why) => {
            log::warn!(
                "{} can't be read ({why}); treating the project as not synced",
                FILE
            );
            None
        }
    }
}

/// Writes the link (a temporary file, then a rename, so it's never half written).
pub fn write(dir: &Path, state: &SyncState) -> std::io::Result<()> {
    let path = path_in(dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(state).map_err(std::io::Error::other)?;
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, &path)
}

/// Unlinks the folder (its files stay).
pub fn remove(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path_in(dir)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
