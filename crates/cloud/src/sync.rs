//! One sync pass between a project folder and its cloud project.
//!
//! Three views of every file: **here** (the folder now), **base** (both
//! sides at the last sync, in `.axcenity/cloud.json`) and **there** (the
//! cloud project's newest saved state). For each path:
//!
//! | here vs base | there vs base | Result |
//! |---|---|---|
//! | same | same | nothing to do |
//! | same | changed or deleted | take theirs: download it, or delete it here |
//! | changed or deleted | same | keep ours: upload it, or leave it out |
//! | changed | changed differently | keep ours, and put theirs beside it as `<stem> (cloud copy <n>).<ending>` |
//!
//! Then, when the result differs from there: upload the files the account
//! doesn't hold yet (the Hub keeps each file once, so a file anyone already
//! uploaded from this account isn't sent again) and save a new state from
//! there's number. If another computer saved meanwhile (409), the pass
//! starts over from its state, a few times at most.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::client::{Client, CloudError, RemoteFile, Summary};
use crate::scan;
use crate::state::{self, Entry, SyncState};

/// How many times a pass starts over when another computer saved meanwhile.
const TRIES: usize = 3;

/// What a pass is doing, for a progress bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Scanning,
    Hashing,
    Downloading,
    Uploading,
    Saving,
}

impl Stage {
    pub fn words(self) -> &'static str {
        match self {
            Stage::Scanning => "Looking for changes",
            Stage::Hashing => "Checking files",
            Stage::Downloading => "Downloading",
            Stage::Uploading => "Uploading",
            Stage::Saving => "Saving to the cloud",
        }
    }
}

/// Where a pass is: `done` of `total` bytes (or files, for Scanning).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub total: u64,
    pub file: String,
}

/// What a pass did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The saved state the folder now matches.
    pub revision: u32,
    pub uploaded: Vec<String>,
    pub downloaded: Vec<String>,
    /// Deleted here because another computer deleted them.
    pub deleted: Vec<String>,
    /// Changed on both sides: ours kept, theirs saved beside it (that path).
    pub conflicts: Vec<(String, String)>,
    /// Too large for the cloud (over `Summary::max_file`): left out.
    pub too_large: Vec<String>,
    /// Bytes sent.
    pub sent: u64,
}

impl Outcome {
    pub fn changed(&self) -> bool {
        !(self.uploaded.is_empty()
            && self.downloaded.is_empty()
            && self.deleted.is_empty()
            && self.conflicts.is_empty())
    }

    /// One line for the person.
    pub fn summary(&self) -> String {
        if !self.changed() {
            return "Up to date".into();
        }
        let mut parts = Vec::new();
        let count = |n: usize, one: &str, many: &str| {
            if n == 1 {
                format!("1 {one}")
            } else {
                format!("{n} {many}")
            }
        };
        if !self.uploaded.is_empty() {
            parts.push(format!(
                "{} uploaded",
                count(self.uploaded.len(), "file", "files")
            ));
        }
        if !self.downloaded.is_empty() {
            parts.push(format!(
                "{} downloaded",
                count(self.downloaded.len(), "file", "files")
            ));
        }
        if !self.deleted.is_empty() {
            parts.push(format!(
                "{} removed",
                count(self.deleted.len(), "file", "files")
            ));
        }
        if !self.conflicts.is_empty() {
            parts.push(format!(
                "{} changed on both computers (their copy kept beside yours)",
                count(self.conflicts.len(), "file", "files")
            ));
        }
        parts.join(", ")
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Links `dir` to a new cloud project called `name` and syncs it up.
pub fn link(
    client: &Client,
    dir: &Path,
    name: &str,
    computer: &str,
    progress: &mut dyn FnMut(Progress),
) -> Result<Outcome, CloudError> {
    let project = client.create_project(name)?;
    let state = SyncState {
        hub: client.base().to_owned(),
        project: project.uid.clone(),
        name: project.name.clone(),
        ..SyncState::default()
    };
    state::write(dir, &state).map_err(|e| local("couldn't write the sync state", e))?;
    sync(client, dir, computer, progress)
}

/// Downloads cloud project `uid` into `dest` (a new or empty folder) and
/// links it there.
pub fn download_project(
    client: &Client,
    uid: &str,
    dest: &Path,
    computer: &str,
    progress: &mut dyn FnMut(Progress),
) -> Result<Outcome, CloudError> {
    std::fs::create_dir_all(dest).map_err(|e| local("couldn't make the folder", e))?;
    let has_files = std::fs::read_dir(dest)
        .map_err(|e| local("couldn't read the folder", e))?
        .next()
        .is_some();
    if has_files {
        return Err(CloudError::Local(format!(
            "{} isn't empty: choose an empty folder for the project",
            dest.display()
        )));
    }
    let project = client.project(uid)?;
    let state = SyncState {
        hub: client.base().to_owned(),
        project: project.uid,
        name: project.name,
        ..SyncState::default()
    };
    state::write(dest, &state).map_err(|e| local("couldn't write the sync state", e))?;
    sync(client, dest, computer, progress)
}

/// One pass for the linked folder `dir` (see the module's table).
pub fn sync(
    client: &Client,
    dir: &Path,
    computer: &str,
    progress: &mut dyn FnMut(Progress),
) -> Result<Outcome, CloudError> {
    let Some(mut base) = state::read(dir) else {
        return Err(CloudError::Local(
            "this project isn't linked to a cloud project yet".into(),
        ));
    };
    let summary = client.summary()?;
    let mut outcome = Outcome::default();
    for _ in 0..TRIES {
        match pass(
            client,
            &summary,
            dir,
            &mut base,
            computer,
            progress,
            &mut outcome,
        ) {
            Err(CloudError::Conflict { .. }) => continue,
            other => return other.map(|()| outcome),
        }
    }
    Err(CloudError::Local(
        "other computers kept saving this project while it synced. Try again in a moment.".into(),
    ))
}

fn local(what: &str, error: std::io::Error) -> CloudError {
    CloudError::Local(format!("{what}: {error}"))
}

fn pass(
    client: &Client,
    summary: &Summary,
    dir: &Path,
    base: &mut SyncState,
    computer: &str,
    progress: &mut dyn FnMut(Progress),
    outcome: &mut Outcome,
) -> Result<(), CloudError> {
    // Here.
    progress(Progress {
        stage: Stage::Scanning,
        done: 0,
        total: 0,
        file: String::new(),
    });
    let mut found = scan::walk(dir).map_err(|e| local("couldn't read the project folder", e))?;
    for (path, file) in &found {
        if file.size > summary.max_file && !outcome.too_large.contains(path) {
            outcome.too_large.push(path.clone());
        }
    }
    found.retain(|_, file| file.size <= summary.max_file);
    let to_hash: u64 = found
        .iter()
        .filter(|(path, file)| {
            base.files
                .get(*path)
                .is_none_or(|e| e.size != file.size || e.modified != file.modified)
        })
        .map(|(_, file)| file.size)
        .sum();
    let mut hashed = 0;
    let here = scan::hash_all(dir, &found, &base.files, |path, size| {
        hashed += size;
        progress(Progress {
            stage: Stage::Hashing,
            done: hashed,
            total: to_hash,
            file: path.into(),
        });
    })
    .map_err(|e| local("couldn't read a project file", e))?;

    // There.
    let project = client.project(&base.project)?;
    let there: BTreeMap<String, RemoteFile> = if project.head == base.base {
        base.files
            .iter()
            .map(|(path, e)| {
                (
                    path.clone(),
                    RemoteFile {
                        path: path.clone(),
                        sha256: e.sha256.clone(),
                        size: e.size,
                    },
                )
            })
            .collect()
    } else {
        client
            .files(&base.project, project.head)?
            .into_iter()
            .filter(|f| scan::takes_part(&f.path))
            .map(|f| (f.path.clone(), f))
            .collect()
    };

    // The table.
    let mut result: BTreeMap<String, RemoteFile> = BTreeMap::new();
    let mut downloads: Vec<(RemoteFile, PathBuf)> = Vec::new();
    let mut deletions: Vec<String> = Vec::new();
    let paths: BTreeSet<&String> = here
        .keys()
        .chain(base.files.keys())
        .chain(there.keys())
        .collect();
    for path in paths {
        let ours = here.get(path);
        let was = base.files.get(path);
        let theirs = there.get(path);
        let theirs_sha = theirs.map(|f| f.sha256.as_str());
        let ours_file = || {
            ours.map(|e| RemoteFile {
                path: path.clone(),
                sha256: e.sha256.clone(),
                size: e.size,
            })
        };
        if sha(ours) == theirs_sha {
            result.extend(ours_file().map(|f| (path.clone(), f)));
        } else if sha(ours) == sha(was) {
            // Only they changed it.
            match theirs {
                Some(file) => {
                    let target = scan::safe_path(dir, path).ok_or_else(|| {
                        CloudError::Local(format!(
                            "the cloud project lists a path that can't be written safely: {path}"
                        ))
                    })?;
                    downloads.push((file.clone(), target));
                    result.insert(path.clone(), file.clone());
                }
                None => deletions.push(path.clone()),
            }
        } else if theirs_sha == sha(was) {
            // Only we changed it.
            result.extend(ours_file().map(|f| (path.clone(), f)));
        } else {
            // Both changed it differently: ours wins; theirs goes beside it.
            result.extend(ours_file().map(|f| (path.clone(), f)));
            if let Some(file) = theirs {
                let copy = conflict_name(path, project.head);
                if let Some(target) = scan::safe_path_any(dir, &copy) {
                    downloads.push((file.clone(), target));
                    outcome.conflicts.push((path.clone(), copy));
                }
            }
        }
    }

    // Bring theirs down first, so a failed upload leaves the folder complete.
    let total: u64 = downloads.iter().map(|(f, _)| f.size).sum();
    let mut done = 0;
    for (file, target) in &downloads {
        progress(Progress {
            stage: Stage::Downloading,
            done,
            total,
            file: file.path.clone(),
        });
        fetch(client, &summary.transfer_url, file, target)?;
        done += file.size;
        if !outcome
            .conflicts
            .iter()
            .any(|(_, copy)| target.ends_with(copy))
        {
            outcome.downloaded.push(file.path.clone());
        }
    }
    for path in &deletions {
        if let Some(target) = scan::safe_path(dir, path) {
            match std::fs::remove_file(&target) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(local(&format!("couldn't remove {path}"), e));
                }
                _ => outcome.deleted.push(path.clone()),
            }
        }
    }

    // Send ours up and save, when the result isn't what's there.
    let mut revision = project.head;
    let same_as_there = result.len() == there.len()
        && result
            .iter()
            .all(|(path, f)| there.get(path).is_some_and(|t| t.sha256 == f.sha256));
    if !same_as_there {
        let mut hashes: Vec<String> = result.values().map(|f| f.sha256.clone()).collect();
        hashes.sort();
        hashes.dedup();
        let missing: BTreeSet<String> = client.missing(&hashes)?.into_iter().collect();
        let uploads: Vec<&RemoteFile> = {
            let mut seen = BTreeSet::new();
            result
                .values()
                .filter(|f| missing.contains(&f.sha256) && seen.insert(f.sha256.clone()))
                .collect()
        };
        let total: u64 = uploads.iter().map(|f| f.size).sum();
        let mut done = 0;
        for file in uploads {
            progress(Progress {
                stage: Stage::Uploading,
                done,
                total,
                file: file.path.clone(),
            });
            client.upload(&summary.transfer_url, &file.sha256, &dir.join(&file.path))?;
            done += file.size;
            outcome.sent += file.size;
            outcome.uploaded.push(file.path.clone());
        }
        progress(Progress {
            stage: Stage::Saving,
            done: 0,
            total: 0,
            file: String::new(),
        });
        let files: Vec<RemoteFile> = result.values().cloned().collect();
        revision = client.commit(&base.project, project.head, &files, computer)?;
    }

    // The new base: what both sides now hold, with this folder's times.
    let refreshed = scan::walk(dir).map_err(|e| local("couldn't read the project folder", e))?;
    base.files = result
        .into_iter()
        .map(|(path, f)| {
            let modified = refreshed.get(&path).map_or(0, |found| found.modified);
            (
                path,
                Entry {
                    sha256: f.sha256,
                    size: f.size,
                    modified,
                },
            )
        })
        .collect();
    base.base = revision;
    base.name = project.name;
    base.synced_at = now();
    state::write(dir, base).map_err(|e| local("couldn't write the sync state", e))?;
    outcome.revision = revision;
    Ok(())
}

fn sha(entry: Option<&Entry>) -> Option<&str> {
    entry.map(|e| e.sha256.as_str())
}

/// Downloads `file` to `target` through a temporary file, checking its SHA-256.
fn fetch(
    client: &Client,
    transfer: &str,
    file: &RemoteFile,
    target: &Path,
) -> Result<(), CloudError> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| local("couldn't make a folder", e))?;
    }
    let mut temporary = target.as_os_str().to_owned();
    temporary.push(".cloud-download");
    let temporary = PathBuf::from(temporary);
    client.download(transfer, &file.sha256, &temporary)?;
    let got = scan::sha256_of(&temporary).map_err(|e| local("couldn't read a download", e))?;
    if got != file.sha256 {
        let _ = std::fs::remove_file(&temporary);
        return Err(CloudError::Local(format!(
            "{} arrived damaged; sync again to retry",
            file.path
        )));
    }
    std::fs::rename(&temporary, target)
        .map_err(|e| local(&format!("couldn't write {}", file.path), e))
}

/// `assets/brick.png` → `assets/brick (cloud copy 7).png`.
pub fn conflict_name(path: &str, revision: u32) -> String {
    let (folder, name) = path.rsplit_once('/').map_or(("", path), |(f, n)| (f, n));
    let named = match name.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() => {
            format!("{stem} (cloud copy {revision}).{ending}")
        }
        _ => format!("{name} (cloud copy {revision})"),
    };
    if folder.is_empty() {
        named
    } else {
        format!("{folder}/{named}")
    }
}
