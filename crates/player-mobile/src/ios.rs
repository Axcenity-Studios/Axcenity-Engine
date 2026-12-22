//! iOS's entry point. The app's program is `axcenity-ios` (this crate's
//! binary): winit runs UIKit's own loop from `main`, on the main thread,
//! so the program only sets the folders, finds the game in its bundle and
//! hands both to the player.

use std::path::Path;

use anyhow::{Context, Result};
use axcenity_player::{Game, Launch};

use crate::{GAME_ASSET, folders_to_make, ios_folders};

/// Runs the game in the app's bundle until iOS ends the app.
pub fn main() -> Result<()> {
    let home = std::env::var_os("HOME").context("iOS gave the app no HOME folder")?;
    let folders = ios_folders(Path::new(&home), &std::env::temp_dir());
    for folder in folders_to_make(&folders) {
        std::fs::create_dir_all(&folder)
            .with_context(|| format!("could not make `{}`", folder.display()))?;
    }
    axcenity_platform::set_host_folders(folders);

    // The bundle is the program's folder: `<Game>.app/game.axgame`.
    let program = std::env::current_exe().context("could not find the app's program")?;
    let game = program
        .parent()
        .context("the app's program has no folder")?
        .join(GAME_ASSET);
    let bytes =
        std::fs::read(&game).with_context(|| format!("could not read `{}`", game.display()))?;
    eprintln!("starting the game ({} bytes)", bytes.len());
    // A development run's flags come on the command line:
    // `xcrun simctl launch <device> <app id> --dev`.
    axcenity_player::run(Launch {
        arguments: std::env::args_os().skip(1).collect(),
        game: Some(Game::Bytes(bytes)),
        event_loop: None,
        // winit reports iOS's safe area itself.
        safe_area: None,
    })
}
