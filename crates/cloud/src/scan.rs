//! Walking a project folder for sync: which files take part, their sizes and
//! times, their SHA-256s (reused from the last sync when a file's size and
//! time haven't changed), and checking paths that come from the Hub.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use crate::state::Entry;

/// Folders and files that never sync: per-computer data (`.axcenity/`: the
/// cooked cache, Version History, Collaborate's journal, this sync's own
/// state), Git's folder, rendered movies, and the system's litter. The same
/// list Collaborate's `.gitignore` keeps out of a repository.
pub const SKIPPED_FOLDERS: &[&str] = &[".axcenity", ".git", "movies"];
pub const SKIPPED_FILES: &[&str] = &["Thumbs.db", "desktop.ini", ".DS_Store"];
pub const SKIPPED_ENDINGS: &[&str] = &[".tmp", ".part", ".cloud-download"];

/// A file found in the folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub size: u64,
    pub modified: u128,
}

/// Whether `relative` (a `/` path) is a copy a sync left beside a file both
/// computers changed: `<stem> (cloud copy <n>).<ending>`. Those stay local.
pub fn is_conflict_copy(relative: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.rsplit_once(" (cloud copy ").is_some_and(|(_, rest)| {
        rest.strip_suffix(')')
            .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty())
    })
}

/// Whether a file at `relative` takes part in sync.
pub fn takes_part(relative: &str) -> bool {
    let mut parts = relative.split('/');
    let name = relative.rsplit('/').next().unwrap_or(relative);
    !parts.any(|part| SKIPPED_FOLDERS.contains(&part))
        && !SKIPPED_FILES.contains(&name)
        && !SKIPPED_ENDINGS.iter().any(|ending| name.ends_with(ending))
        && !is_conflict_copy(relative)
}

/// Every file in `dir` that takes part, by `/` path.
pub fn walk(dir: &Path) -> std::io::Result<BTreeMap<String, Found>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(dir.join(&folder))? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                log::warn!(
                    "skipping a file whose name isn't text in {}",
                    folder.display()
                );
                continue;
            };
            let relative = folder.join(name);
            let kind = entry.file_type()?;
            let text = to_slash(&relative);
            if kind.is_dir() {
                if !SKIPPED_FOLDERS.contains(&name) {
                    folders.push(relative);
                }
            } else if kind.is_file() && takes_part(&text) {
                let meta = entry.metadata()?;
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                found.insert(
                    text,
                    Found {
                        size: meta.len(),
                        modified,
                    },
                );
            }
            // Links are left alone: following one could leave the folder.
        }
    }
    Ok(found)
}

fn to_slash(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The SHA-256 of a file, as lower-case hex.
pub fn sha256_of(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Each found file's entry: the last sync's hash when its size and time are
/// the same, else a fresh one. `progress` gets each file as it's hashed.
pub fn hash_all(
    dir: &Path,
    found: &BTreeMap<String, Found>,
    known: &BTreeMap<String, Entry>,
    mut progress: impl FnMut(&str, u64),
) -> std::io::Result<BTreeMap<String, Entry>> {
    let mut entries = BTreeMap::new();
    for (path, file) in found {
        let reused = known
            .get(path)
            .filter(|e| e.size == file.size && e.modified == file.modified && file.modified != 0);
        let sha256 = match reused {
            Some(entry) => entry.sha256.clone(),
            None => {
                progress(path, file.size);
                sha256_of(&dir.join(path))?
            }
        };
        entries.insert(
            path.clone(),
            Entry {
                sha256,
                size: file.size,
                modified: file.modified,
            },
        );
    }
    Ok(entries)
}

/// `relative` (from the Hub) as a path inside `dir`, or `None` when it could
/// leave the folder or name something odd: only plain parts, no `..`, no
/// drive or root, no backslash, no control characters, nothing skipped.
pub fn safe_path(dir: &Path, relative: &str) -> Option<PathBuf> {
    if !takes_part(relative) {
        return None;
    }
    safe_path_any(dir, relative)
}

/// [`safe_path`] for a file sync writes that doesn't take part itself (a
/// conflict copy).
pub fn safe_path_any(dir: &Path, relative: &str) -> Option<PathBuf> {
    if relative.is_empty()
        || relative.len() > 400
        || relative.contains('\\')
        || relative.contains(':')
        || relative.chars().any(char::is_control)
        || relative
            .split('/')
            .any(|part| SKIPPED_FOLDERS.contains(&part))
    {
        return None;
    }
    let mut path = dir.to_path_buf();
    for part in relative.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        path.push(part);
    }
    Some(path)
}
