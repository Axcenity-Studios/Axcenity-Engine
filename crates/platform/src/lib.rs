//! Where the engine keeps files on this computer, outside any game or
//! project (cross-platform expansion AXP1-B): the per-user **data** folder
//! (saves, logs, the player identity), the **cache** folder (pipeline
//! caches) and the **temp** folder (a packed game unpacked to run).
//!
//! On desktop the answer comes from the OS's environment, the same paths the
//! engine always used:
//!
//! | Folder | Windows | macOS | Linux and others |
//! |---|---|---|---|
//! | data | `%APPDATA%\Axcenity` | `~/Library/Application Support/Axcenity` | `$XDG_DATA_HOME/axcenity` or `~/.local/share/axcenity` |
//! | cache | `%LOCALAPPDATA%\Axcenity\Cache` | `~/Library/Caches/Axcenity` | `$XDG_CACHE_HOME/axcenity` (if absolute) or `~/.cache/axcenity` |
//! | temp | the system's | the system's | the system's |
//!
//! Android and iOS apps don't get those variables: their host calls
//! [`set_host_folders`] at start with the folders the OS gives the app (the
//! activity's files and cache folders; the iOS container's `Library` and
//! `tmp`), before anything asks.
//!
//! Each user of a folder adds its own subfolder named with [`folder_name`]
//! (`Saves` on Windows and macOS, `saves` elsewhere), and keeps its own
//! environment override (`AXCENITY_SAVE_DIR`, `AXCENITY_PIPELINE_CACHE`),
//! which wins over both.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;

pub mod fs;
pub mod streamed;

/// The clock a web page's host sets with [`set_clock`].
static CLOCK: OnceLock<fn() -> std::time::Duration> = OnceLock::new();

/// Gives [`system_now`] the time since 1970, for a web page, where
/// `SystemTime::now` panics. Desktop and phones never call it.
pub fn set_clock(since_1970: fn() -> std::time::Duration) -> bool {
    CLOCK.set(since_1970).is_ok()
}

/// `SystemTime::now`, also in a web page (from the clock its host set).
pub fn system_now() -> std::time::SystemTime {
    #[cfg(target_arch = "wasm32")]
    return std::time::UNIX_EPOCH
        + CLOCK
            .get()
            .map_or(std::time::Duration::ZERO, |clock| clock());
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now()
}

/// This program's process id, as `std::process::id`; 0 in a web page,
/// which has none (`std::process::id` panics there).
pub fn process_id() -> u32 {
    #[cfg(target_arch = "wasm32")]
    return 0;
    #[cfg(not(target_arch = "wasm32"))]
    std::process::id()
}

#[cfg(test)]
mod tests;

/// The folders an app's host gives the engine. A `None` folder keeps the
/// OS's answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostFolders {
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub temp: Option<PathBuf>,
}

static HOST: OnceLock<HostFolders> = OnceLock::new();

/// Sets this process's folders, once, before anything asks for one (the
/// first answer may be kept by whoever asked). Returns `false`, changing
/// nothing, if they were already set.
pub fn set_host_folders(folders: HostFolders) -> bool {
    HOST.set(folders).is_ok()
}

/// The per-user data folder (see the module's table), or `None` when
/// neither the host nor the environment says where.
pub fn data_folder() -> Option<PathBuf> {
    data_with(Os::CURRENT, HOST.get(), &env)
}

/// The per-user cache folder: files the engine can rebuild if they're lost.
pub fn cache_folder() -> Option<PathBuf> {
    cache_with(Os::CURRENT, HOST.get(), &env)
}

/// Where temporary files go: the host's temp folder, else the system's.
pub fn temp_folder() -> PathBuf {
    temp_with(HOST.get())
}

/// `name` as a subfolder name on this OS: as written on Windows and macOS
/// (`Saves`), lower case elsewhere (`saves`), as each OS's own apps do.
///
/// ```
/// let saves = axcenity_platform::folder_name("Saves");
/// if cfg!(any(windows, target_os = "macos")) {
///     assert_eq!(saves, "Saves");
/// } else {
///     assert_eq!(saves, "saves");
/// }
/// ```
pub fn folder_name(name: &str) -> String {
    folder_name_on(Os::CURRENT, name)
}

/// Which OS's conventions to follow. A parameter, so tests check every
/// OS's paths on any computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Os {
    Windows,
    Mac,
    /// Linux, and every other OS until its host sets the folders.
    Other,
}

impl Os {
    const CURRENT: Os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        Os::Other
    };
}

/// An environment variable of this process.
fn env(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// `name` from `var` as a path, if set and not empty.
fn set(var: &dyn Fn(&str) -> Option<OsString>, name: &str) -> Option<PathBuf> {
    var(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn data_with(
    os: Os,
    host: Option<&HostFolders>,
    var: &dyn Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    if let Some(folder) = host.and_then(|host| host.data.clone()) {
        return Some(folder);
    }
    match os {
        Os::Windows => Some(set(var, "APPDATA")?.join("Axcenity")),
        Os::Mac => Some(
            set(var, "HOME")?
                .join("Library/Application Support")
                .join("Axcenity"),
        ),
        Os::Other => Some(
            set(var, "XDG_DATA_HOME")
                .or_else(|| Some(set(var, "HOME")?.join(".local/share")))?
                .join("axcenity"),
        ),
    }
}

fn cache_with(
    os: Os,
    host: Option<&HostFolders>,
    var: &dyn Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    if let Some(folder) = host.and_then(|host| host.cache.clone()) {
        return Some(folder);
    }
    match os {
        Os::Windows => Some(set(var, "LOCALAPPDATA")?.join("Axcenity").join("Cache")),
        Os::Mac => Some(set(var, "HOME")?.join("Library/Caches/Axcenity")),
        Os::Other => Some(
            set(var, "XDG_CACHE_HOME")
                .filter(|dir| dir.is_absolute())
                .or_else(|| Some(set(var, "HOME")?.join(".cache")))?
                .join("axcenity"),
        ),
    }
}

fn temp_with(host: Option<&HostFolders>) -> PathBuf {
    host.and_then(|host| host.temp.clone())
        .unwrap_or_else(std::env::temp_dir)
}

fn folder_name_on(os: Os, name: &str) -> String {
    match os {
        Os::Windows | Os::Mac => name.to_owned(),
        Os::Other => name.to_lowercase(),
    }
}
