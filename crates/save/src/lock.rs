//! One server per game save folder (EA07-3): a dedicated server holds an
//! exclusive lock on `server.lock` in the folder while it runs, so a second
//! server of the same game on the same machine can't share its players'
//! files (each keeps its own copy in memory and writes it every second, so
//! the last writer would win).
//!
//! The lock is the operating system's (`File::try_lock`), so it goes away
//! with the process, even when it crashes: there are no stale locks to
//! clear by hand. A server that stops cleanly also takes the file away
//! (production readiness P5), so a stopped game's folder has no
//! `server.lock` left to puzzle over.

use axcenity_platform::fs::PathExt as _;
use axcenity_platform::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

/// The lock file's name in a game's save folder.
pub const LOCK_FILE: &str = "server.lock";

/// Held while a server uses a game's save folder; dropping it lets go.
#[derive(Debug)]
pub struct FolderLock {
    _file: File,
    path: PathBuf,
}

impl FolderLock {
    /// The lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for FolderLock {
    /// Takes the file away while the lock is still held (the file closes,
    /// and the lock goes, after this): a server waiting on it finds it held
    /// until then, and the next one makes a new file.
    fn drop(&mut self) {
        let _ = axcenity_platform::fs::remove_file(&self.path);
    }
}

/// Why [`lock_game_folder`] didn't lock.
#[derive(Debug)]
pub enum LockError {
    /// Another process holds it; its note (what it wrote when it locked,
    /// such as its process ID and port), when it could be read.
    Held { note: Option<String> },
    /// The folder or file can't be made or locked here (some network
    /// drives don't lock).
    Unavailable(std::io::Error),
}

/// Locks `folder` (a game's save folder, made if missing) for this
/// process, writing `note` into the lock file for whoever finds it held.
pub fn lock_game_folder(folder: &Path, note: &str) -> Result<FolderLock, LockError> {
    axcenity_platform::fs::create_dir_all(folder).map_err(LockError::Unavailable)?;
    let path = folder.join(LOCK_FILE);
    // A server stopping as this one opens the file can take it away just
    // before this one locks it: then the lock is on a file no longer in
    // the folder, which the next server wouldn't see, so lock afresh.
    for _ in 0..3 {
        if let Some(lock) = lock_file(path.clone(), note)? {
            return Ok(lock);
        }
    }
    Err(LockError::Unavailable(std::io::Error::other(
        "the lock file kept going away as it was locked",
    )))
}

/// One try at [`lock_game_folder`]: `None` when the file it locked was
/// gone from the folder by then (it closes, unlocked, and stays gone).
fn lock_file(path: PathBuf, note: &str) -> Result<Option<FolderLock>, LockError> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(LockError::Unavailable)?;
    match file.try_lock() {
        Ok(()) if !path.fs_exists() => Ok(None),
        Ok(()) => {
            // Best effort: the note only helps the message of a second
            // server.
            let _ = file
                .set_len(0)
                .and_then(|()| file.rewind())
                .and_then(|()| file.write_all(note.as_bytes()))
                .and_then(|()| file.flush());
            Ok(Some(FolderLock { _file: file, path }))
        }
        Err(axcenity_platform::fs::TryLockError::WouldBlock) => {
            // Windows refuses to read a locked file; then there's no note.
            let mut text = String::new();
            let note = File::open(&path)
                .and_then(|mut other| other.read_to_string(&mut text))
                .ok()
                .map(|_| text.trim().to_owned())
                .filter(|text| !text.is_empty());
            Err(LockError::Held { note })
        }
        Err(axcenity_platform::fs::TryLockError::Error(err)) => Err(LockError::Unavailable(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_lock_on_the_folder_is_refused_until_the_first_goes() {
        let folder =
            std::env::temp_dir().join(format!("axcenity-save-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let first = lock_game_folder(&folder, "pid 1, port 47800").unwrap();
        assert_eq!(first.path(), folder.join(LOCK_FILE));
        match lock_game_folder(&folder, "pid 2, port 47801") {
            Err(LockError::Held { note }) => {
                if cfg!(unix) {
                    assert_eq!(note.as_deref(), Some("pid 1, port 47800"));
                }
            }
            other => panic!("the second lock was {other:?}"),
        }
        drop(first);
        assert!(
            !folder.join(LOCK_FILE).exists(),
            "letting go takes the file away"
        );
        let again = lock_game_folder(&folder, "pid 3, port 47802").unwrap();
        drop(again);
        assert!(!folder.join(LOCK_FILE).exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
