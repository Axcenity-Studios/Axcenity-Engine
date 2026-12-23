//! Finding the developer's copy of Valve's Steam library.

use axcenity_platform::fs::PathExt as _;
use std::path::{Path, PathBuf};

/// A system a game runs on, for the library it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOS,
    Linux,
}

impl Platform {
    /// This system.
    pub fn current() -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::MacOS
        } else {
            Platform::Linux
        }
    }

    /// The library's file name there.
    pub fn library_file_name(self) -> &'static str {
        match self {
            Platform::Windows => "steam_api64.dll",
            Platform::MacOS => "libsteam_api.dylib",
            Platform::Linux => "libsteam_api.so",
        }
    }

    /// The SDK's folder for its library, under `sdk/redistributable_bin`.
    fn sdk_folder(self) -> &'static str {
        match self {
            Platform::Windows => "win64",
            Platform::MacOS => "osx",
            Platform::Linux => "linux64",
        }
    }
}

/// The library's file name on this system.
pub fn library_file_name() -> &'static str {
    Platform::current().library_file_name()
}

/// Where to look, in order: beside the running program (a built game
/// ships it there), then the folder `AXCENITY_STEAM_SDK` names (a
/// developer's Steamworks SDK, or a folder holding the library).
pub fn default_places() -> Vec<PathBuf> {
    let mut places = Vec::new();
    if let Some(folder) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        places.push(folder);
    }
    if let Some(sdk) = std::env::var_os("AXCENITY_STEAM_SDK") {
        places.push(PathBuf::from(sdk));
    }
    places
}

/// This system's library in the first of `places` that has it.
pub fn find_library(places: &[PathBuf]) -> Option<PathBuf> {
    find_library_for(places, Platform::current())
}

/// `platform`'s library in the first of `places` that has it: the folder
/// itself, or an SDK's `redistributable_bin/<system>` (the SDK folder or
/// its `sdk` folder). Build Game uses it to copy the library for the
/// system it builds for.
pub fn find_library_for(places: &[PathBuf], platform: Platform) -> Option<PathBuf> {
    let name = platform.library_file_name();
    let folder = platform.sdk_folder();
    places.iter().find_map(|place| {
        [
            place.join(name),
            place.join("redistributable_bin").join(folder).join(name),
            place
                .join("sdk")
                .join("redistributable_bin")
                .join(folder)
                .join(name),
        ]
        .into_iter()
        .find(|path| path.fs_is_file())
    })
}
