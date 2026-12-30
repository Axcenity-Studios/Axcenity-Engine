//! What a rescan of the Assets panel reads from disk: the project's asset
//! files, its Toolbox sources, the global assets and each asset library's,
//! and the custom folders under `assets/`. The scan every couple of seconds
//! that finds files other programs added, renamed or deleted reads them on
//! a thread of its own (2026-12-30: 1.4 to 1.8 ms of the frame each time
//! in forest projects in a release build in the cloud, almost all of it
//! walking folders; about 0.1 ms to start it and to take what it read); the
//! first scan of a project, and one the editor asks for after changing
//! files itself, read them at once, so what it just made shows on the next
//! frame.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use axcenity_toolbox::provenance::Snapshot;

use super::scan::scan;
use super::{AssetEntry, scan_custom_folders};

/// The folders a scan reads: the project's, the global assets' and each
/// asset library's. A scan read for folders that have changed since is
/// thrown away.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ScanOf {
    pub(super) folder: Option<PathBuf>,
    pub(super) library: Option<PathBuf>,
    pub(super) libraries: Vec<PathBuf>,
}

/// What a scan found.
pub(super) struct DiskScan {
    pub(super) of: ScanOf,
    pub(super) files: Vec<AssetEntry>,
    pub(super) sources: Snapshot,
    /// The global assets (none with no project open, to use them in).
    pub(super) global: Vec<AssetEntry>,
    /// Each of `of.libraries`' assets (none with no project open).
    pub(super) libraries: Vec<Vec<AssetEntry>>,
    pub(super) custom_folders: Vec<String>,
}

impl ScanOf {
    /// Reads everything the panel lists from disk.
    pub(super) fn read(self) -> DiskScan {
        let files = self.folder.as_deref().map(scan).unwrap_or_default();
        let sources = self
            .folder
            .as_deref()
            .and_then(|folder| Snapshot::read(folder).ok())
            .unwrap_or_default();
        let open = self.folder.is_some();
        let global = match (open, &self.library) {
            (true, Some(library)) => scan(library),
            _ => Vec::new(),
        };
        let libraries = if open {
            self.libraries.iter().map(|folder| scan(folder)).collect()
        } else {
            Vec::new()
        };
        let custom_folders = self
            .folder
            .as_deref()
            .map(scan_custom_folders)
            .unwrap_or_default();
        DiskScan {
            of: self,
            files,
            sources,
            global,
            libraries,
            custom_folders,
        }
    }

    /// [`read`](Self::read) on a thread of its own; `None` if no thread
    /// could be started.
    pub(super) fn read_in_background(self) -> Option<Receiver<DiskScan>> {
        let (send, receive) = mpsc::channel();
        std::thread::Builder::new()
            .name("asset rescan".into())
            .spawn(move || {
                let _ = send.send(self.read());
            })
            .ok()?;
        Some(receive)
    }
}

/// A scan read on its thread: the scan once it's there, `None` while it's
/// still being read. A thread that died without one hands back nothing and
/// is forgotten.
pub(super) fn take(pending: &mut Option<Receiver<DiskScan>>) -> Option<DiskScan> {
    let receive = pending.as_ref()?;
    match receive.try_recv() {
        Ok(scan) => {
            *pending = None;
            Some(scan)
        }
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            *pending = None;
            None
        }
    }
}
