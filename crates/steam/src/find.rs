//! Finding the developer's copy of Valve's Steam library.

use std::path::{Path, PathBuf};

/// The library's file name on this system.
pub fn library_file_name() -> &'static str {
    if cfg!(windows) {
        "steam_api64.dll"
    } else if cfg!(target_os = "macos") {
        "libsteam_api.dylib"
    } else {
        "libsteam_api.so"
    }
}

/// The SDK's folder for this system's library, under
/// `sdk/redistributable_bin`.
fn sdk_platform_folder() -> &'static str {
    if cfg!(windows) {
        "win64"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux64"
    }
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

/// The library in the first of `places` that has it: the folder itself,
/// or an SDK's `redistributable_bin/<system>` (the SDK folder or its
/// `sdk` folder).
pub fn find_library(places: &[PathBuf]) -> Option<PathBuf> {
    let name = library_file_name();
    places.iter().find_map(|place| {
        [
            place.join(name),
            place
                .join("redistributable_bin")
                .join(sdk_platform_folder())
                .join(name),
            place
                .join("sdk")
                .join("redistributable_bin")
                .join(sdk_platform_folder())
                .join(name),
        ]
        .into_iter()
        .find(|path| path.is_file())
    })
}
