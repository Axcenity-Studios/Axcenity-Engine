//! The Axcenity player hosted in a phone app (cross-platform expansion
//! AXP2 for Android, AXP6 for iOS). The engine runs exactly as on the
//! desktop (`axcenity_player::run`); this crate is only the part each phone
//! OS needs around it:
//!
//! - **Start.** Android starts the app's native library through
//!   NativeActivity (decision D3: no Java, no Gradle), which calls
//!   `android_main` here with the activity. On iOS the app's program is
//!   this crate's `axcenity-ios`, whose `main` runs the player ([`ios`]);
//!   winit runs UIKit's loop from there.
//! - **The game.** A phone app has no folder beside its program: the packed
//!   game is `assets/game.axgame` inside the APK (or `game.axgame` in the
//!   iOS app's bundle), read into memory and run from its bytes
//!   ([`GAME_ASSET`]).
//! - **Folders.** Saves, logs and caches go in the app's own storage, which
//!   the OS hands the app ([`android_folders`], [`ios_folders`]).
//! - **Developer arguments.** An Android phone has no command line, so a
//!   development build reads the player's flags (`--dev`, `--bench`,
//!   `--quality low`...) from the `debug.axcenity.args` system property
//!   ([`split_arguments`]); iOS passes them to the program as arguments.
//! - **Log.** On Android the player's output (its log lines and a panic's
//!   message) goes to the system log, read with `adb logcat -s Axcenity`;
//!   on iOS standard error is the device's console already.
//!
//! Desktop builds of this crate compile the rules above (and their tests)
//! and the `axcenity-pack-game` tool, which packs a project into the
//! `game.axgame` the app carries. How to build and install an app:
//! `scripts/android/build-apk.sh`, `scripts/ios/build-app.sh` and
//! docs/architecture/portability.md ("Android", "iOS").

use std::path::{Path, PathBuf};

use axcenity_platform::HostFolders;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
pub mod ios;

#[cfg(test)]
mod tests;

/// Where the packed game is in the app's package: `assets/game.axgame` in
/// an APK, read through Android's asset manager by this name.
pub const GAME_ASSET: &str = "game.axgame";

/// The system property a development build reads the player's arguments
/// from: `adb shell setprop debug.axcenity.args "--dev --quality low"`.
/// Android lets any app read `debug.*` properties and only a computer over
/// USB (or a rooted phone) set them, so a player's phone never has one.
pub const ARGUMENTS_PROPERTY: &str = "debug.axcenity.args";

/// The system property a development build reads environment variables
/// from, for the switches the desktop player takes from its environment
/// (`RUST_LOG`, `AXCENITY_*`): `adb shell setprop debug.axcenity.env
/// "RUST_LOG=info,wgpu_core=info"`. Read like [`ARGUMENTS_PROPERTY`]. A
/// property holds at most 91 bytes, so more go in
/// [`MORE_ENVIRONMENT_PROPERTIES`].
pub const ENVIRONMENT_PROPERTY: &str = "debug.axcenity.env";

/// Further properties read like [`ENVIRONMENT_PROPERTY`], after it.
pub const MORE_ENVIRONMENT_PROPERTIES: [&str; 3] = [
    "debug.axcenity.env.1",
    "debug.axcenity.env.2",
    "debug.axcenity.env.3",
];

/// The `NAME=value` pairs in an [`ENVIRONMENT_PROPERTY`] line, split like
/// [`split_arguments`]. A word without `=`, or with nothing before it, is
/// left out.
pub fn environment_settings(line: &str) -> Vec<(String, String)> {
    split_arguments(line)
        .into_iter()
        .filter_map(|word| {
            let (name, value) = word.split_once('=')?;
            (!name.is_empty()).then(|| (name.to_owned(), value.to_owned()))
        })
        .collect()
}

/// The engine's folders for an Android app whose internal storage the OS
/// gives as `files` (`Context.getFilesDir()`, such as
/// `/data/user/0/com.example.game/files`):
///
/// - data (saves, logs, the player identity): `files` itself, kept until the
///   app is uninstalled and backed up with the app's data;
/// - cache (pipeline caches): the app's cache folder beside it, `…/cache`
///   (`Context.getCacheDir()`), which Android may empty when space runs
///   low, and the engine rebuilds;
/// - temp (the game unpacked to run): `…/cache/tmp`.
///
/// NativeActivity reports only the files folder, so the cache folder is
/// found beside it, where every Android version puts it.
pub fn android_folders(files: &Path) -> HostFolders {
    let cache = files
        .parent()
        .map(|app| app.join("cache"))
        .unwrap_or_else(|| files.join("cache"));
    HostFolders {
        data: Some(files.to_path_buf()),
        temp: Some(cache.join("tmp")),
        cache: Some(cache),
    }
}

/// The engine's folders for an iOS app, from its container's `home`
/// (`$HOME`, the app's sandbox) and the `temp` folder iOS gives it
/// (`$TMPDIR`), where Apple asks apps to keep each kind of file:
///
/// - data: `Library/Application Support/Axcenity`, kept and backed up;
/// - cache: `Library/Caches/Axcenity`, which iOS may empty when space runs
///   low, and the engine rebuilds;
/// - temp: `temp`.
pub fn ios_folders(home: &Path, temp: &Path) -> HostFolders {
    let library = home.join("Library");
    HostFolders {
        data: Some(library.join("Application Support").join("Axcenity")),
        cache: Some(library.join("Caches").join("Axcenity")),
        temp: Some(temp.to_path_buf()),
    }
}

/// The folders in [`HostFolders`] that must exist before the player starts
/// (the player makes its own subfolders, not these).
pub fn folders_to_make(folders: &HostFolders) -> Vec<PathBuf> {
    [&folders.data, &folders.cache, &folders.temp]
        .into_iter()
        .flatten()
        .cloned()
        .collect()
}

/// Splits a line of player arguments as a shell would, for the few rules a
/// developer types into a system property: spaces separate arguments, and
/// single or double quotes keep spaces inside one (`--quality "low"`,
/// `--bench 'my run'`). A backslash keeps the next character as it is.
pub fn split_arguments(line: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (_, '\\') => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
                started = true;
            }
            (Some(open), c) if c == open => quote = None,
            (Some(_), c) => current.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started {
                    arguments.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            (None, c) => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        arguments.push(current);
    }
    arguments
}
