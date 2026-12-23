//! A game's dedicated server build (production readiness P2.1): the same
//! `game.axgame` a player build carries, beside `axcenity-server`, a start
//! script, the hosting samples from `packaging/server/` and a README, in
//! `<destination>/<Game>/Server/<OS>/`, zipped beside it for uploading to a
//! panel (`docs/project/export.md`, "Dedicated server").
//!
//! The game goes in `game/game.axgame`: the server serves a folder that
//! holds only a built game as that game, so the egg's, the systemd unit's
//! and the Dockerfile's `game` folder take it as it is.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use axcenity_project::BuildReport;

use super::{
    BuiltGame, Contents, ExportTarget, Layout, Prepared, Profile, Program, Progress, asset_credits,
    mark_executable, write_archive,
};

/// The folder in a server build that holds the game.
pub const GAME_FOLDER: &str = "game";
/// The folder in a server build that holds the hosting samples.
pub const HOSTING_FOLDER: &str = "hosting";
/// The port a server build's start script serves on unless `PORT` says
/// otherwise (the server's own default).
pub const PORT: u16 = 47800;
/// The newest C library the egg's image has (Ubuntu 24.04's), as
/// `packaging/server/README.md` says.
const EGG_GLIBC: (u32, u32) = (2, 39);

/// The hosting samples a Linux server build carries, as they are in
/// `packaging/server/` (their own tests check them against the server's
/// flags).
const SAMPLES: [(&str, &str); 3] = [
    (
        "axcenity-server.service",
        include_str!("../../../../packaging/server/axcenity-server.service"),
    ),
    (
        "Dockerfile",
        include_str!("../../../../packaging/server/Dockerfile"),
    ),
    (
        "egg-axcenity-server.json",
        include_str!("../../../../packaging/server/egg-axcenity-server.json"),
    ),
];

/// The script that starts the server from its own folder.
fn start_script(target: ExportTarget) -> (&'static str, String) {
    match target {
        ExportTarget::Windows => (
            "start.bat",
            format!(
                "@echo off\r\n\
                 rem Starts this game's dedicated server. Players join on UDP port %PORT% \
                 (TCP on the same number hands out connect tokens).\r\n\
                 rem Set PORT to serve on another; anything after start.bat goes to \
                 axcenity-server (axcenity-server.exe --help lists it).\r\n\
                 cd /d \"%~dp0\"\r\n\
                 if \"%PORT%\"==\"\" set PORT={PORT}\r\n\
                 axcenity-server.exe {GAME_FOLDER} --port %PORT% --data data %*\r\n"
            ),
        ),
        _ => (
            "start.sh",
            format!(
                "#!/bin/sh\n\
                 # Starts this game's dedicated server. Players join on UDP port $PORT \
                 (TCP on the same number hands out connect tokens).\n\
                 # PORT=27015 ./start.sh serves on another; anything after start.sh goes to \
                 axcenity-server (./axcenity-server --help lists it).\n\
                 cd \"$(dirname \"$0\")\" || exit 1\n\
                 exec ./axcenity-server {GAME_FOLDER} --port \"${{PORT:-{PORT}}}\" --data data \"$@\"\n"
            ),
        ),
    }
}

/// The newest `GLIBC_2.x` version a Linux program asks for, read from its
/// symbol versions; `None` when it names none.
pub fn glibc_needed(program: &[u8]) -> Option<(u32, u32)> {
    const MARK: &[u8] = b"GLIBC_2.";
    let mut newest = None;
    let mut at = 0;
    while let Some(found) = program[at..]
        .windows(MARK.len())
        .position(|window| window == MARK)
    {
        let start = at + found + MARK.len();
        let digits = program[start..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        at = start;
        if digits == 0 {
            continue;
        }
        let minor = std::str::from_utf8(&program[start..start + digits])
            .ok()
            .and_then(|text| text.parse().ok());
        if let Some(minor) = minor {
            newest = newest.max(Some((2, minor)));
        }
    }
    newest
}

/// The server build's README: how to start it, open its port and host it.
fn readme(name: &str, target: ExportTarget, glibc: Option<(u32, u32)>, signed: bool) -> String {
    let (script, _) = start_script(target);
    let program = target.program_file(Program::Server);
    let start = match target {
        ExportTarget::Windows => format!("Double-click {script}, or run it in a terminal."),
        _ => format!("Run ./{script} in a terminal."),
    };
    let mut text = format!(
        "{name}: dedicated server ({os})\n\
         \n\
         This folder runs {name} for players to join, with no window and no player of its own.\n\
         \n\
         Start it\n\
         --------\n\
         {start} It prints [READY] once players can join, and stops cleanly on Ctrl+C.\n\
         Players join on UDP port {PORT}; TCP on the same number hands out connect tokens,\n\
         so open or forward both. PORT=<number> serves on another. Its certificate, saves\n\
         and DatabaseService file go in data/ beside it. Every option: {program} --help.\n\
         \n\
         Players join by this computer's address: from a Join screen the game has, or\n\
         with --join <address>:{PORT} on the game's command line.\n\
         \n\
         Files\n\
         -----\n\
         {program}   Axcenity's dedicated server\n\
         {GAME_FOLDER}/game.axgame   the game, the same file the players' build carries\n\
         {script}   starts the server here\n\
         LICENSE, NOTICE, THIRD_PARTY_LICENSES.txt   the server's licenses (Apache-2.0)\n",
        os = target.label(),
    );
    if target == ExportTarget::Linux {
        text.push_str(&format!(
            "{HOSTING_FOLDER}/   samples for hosting it, below\n\
             \n\
             Host it\n\
             -------\n\
             A game panel (Pterodactyl or Pelican): import {HOSTING_FOLDER}/egg-axcenity-server.json\n\
             (Admin > Eggs > Import), make a server with it, upload this folder's zip to the\n\
             server's files and unzip it there (its files go at the top). The egg's Game\n\
             setting is already {GAME_FOLDER}.\n\
             \n\
             systemd: copy {program} to /opt/axcenity/ and the {GAME_FOLDER} folder to\n\
             /srv/axcenity/game, make an axcenity user, then install\n\
             {HOSTING_FOLDER}/axcenity-server.service in /etc/systemd/system/ and run\n\
             systemctl enable --now axcenity-server.\n\
             \n\
             Docker: docker build -f {HOSTING_FOLDER}/Dockerfile -t my-game . then\n\
             docker run -p {PORT}:{PORT}/udp -p {PORT}:{PORT}/tcp -v \"$PWD/{GAME_FOLDER}:/game:ro\" -v my-game-data:/data my-game\n"
        ));
        if let Some((major, minor)) = glibc {
            text.push_str(&format!(
                "\nThis server needs a Linux with glibc {major}.{minor} or newer (Ubuntu 24.04 has 2.39,\n\
                 Debian 12 has 2.36).\n"
            ));
        }
    }
    if signed {
        text.push_str(
            "\nThe game is signed with your developer key: start the server with\n\
             --require-signed-by <your key> to serve only games you signed (the build's log\n\
             names the key).\n",
        );
    }
    text
}

/// Writes the [`prepare_game`](super::prepare_game)d game's dedicated
/// server for `target` into `<destination>/<Game>/Server/<OS>/`, with the
/// server program at `server`, and zips it beside that folder.
#[allow(clippy::too_many_arguments)]
pub fn write_server(
    folder: &Path,
    destination: &Path,
    target: ExportTarget,
    server: &Path,
    profile: &Profile,
    prepared: &Prepared,
    progress: &mut dyn FnMut(Progress),
) -> Result<BuiltGame, String> {
    if !server.is_file() {
        return Err(format!(
            "the server program `{}` is missing. Build `axcenity-server` for {} and put it {}.",
            server.display(),
            target.directory(),
            target.program_place(Program::Server)
        ));
    }
    progress(Progress::new("Writing the server's files", 0.0));
    let manifest = axcenity_project::read_manifest(folder);
    let name = manifest
        .as_ref()
        .map(|manifest| manifest.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Axcenity Game".to_owned());
    let layout = Layout::server(destination, &name, target);
    layout.clear_previous()?;
    let base = layout.folder.clone();
    let mut written: Vec<(PathBuf, bool)> = Vec::new();
    let mut write = |relative: &str, contents: Contents, runs: bool| -> Result<(), String> {
        let path = base.join(relative);
        let failed = |err: io::Error| format!("could not write `{}`: {err}", path.display());
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        match contents {
            Contents::Copy(from) => fs::copy(from, &path).map(|_| ()),
            Contents::Bytes(bytes) => fs::write(&path, bytes),
        }
        .map_err(failed)?;
        if runs {
            mark_executable(&path).map_err(failed)?;
        }
        written.push((PathBuf::from(relative), runs));
        Ok(())
    };
    let program = target.program_file(Program::Server);
    write(
        program,
        Contents::Copy(server),
        target != ExportTarget::Windows,
    )?;
    write(
        &format!("{GAME_FOLDER}/game.axgame"),
        Contents::Bytes(&prepared.game),
        false,
    )?;
    let (script, text) = start_script(target);
    write(script, Contents::Bytes(text.as_bytes()), true)?;
    // The Dockerfile copies these three beside the server into its image.
    write(
        "LICENSE",
        Contents::Bytes(include_str!("../../../../LICENSE").as_bytes()),
        false,
    )?;
    write(
        "NOTICE",
        Contents::Bytes(include_str!("../../../../NOTICE").as_bytes()),
        false,
    )?;
    write(
        "THIRD_PARTY_LICENSES.txt",
        Contents::Bytes(include_str!("../../../../THIRD_PARTY_LICENSES.txt").as_bytes()),
        false,
    )?;
    if let Some(text) = asset_credits(folder)? {
        write("CREDITS.txt", Contents::Bytes(text.as_bytes()), false)?;
    }
    let mut notes = Vec::new();
    let glibc = if target == ExportTarget::Linux {
        fs::read(server).ok().as_deref().and_then(glibc_needed)
    } else {
        None
    };
    if target == ExportTarget::Linux {
        for (file, text) in SAMPLES {
            write(
                &format!("{HOSTING_FOLDER}/{file}"),
                Contents::Bytes(text.as_bytes()),
                false,
            )?;
        }
        if let Some(needed) = glibc.filter(|needed| *needed > EGG_GLIBC) {
            notes.push(format!(
                "The Linux server needs glibc {}.{}, newer than the game panel egg's image \
                 (Ubuntu 24.04, {}.{}), so it won't start there. Build the server from an \
                 installed editor, or on Ubuntu 24.04 or older.",
                needed.0, needed.1, EGG_GLIBC.0, EGG_GLIBC.1
            ));
        }
    }
    write(
        "README.txt",
        Contents::Bytes(readme(&name, target, glibc, profile.settings.sign).as_bytes()),
        false,
    )?;
    progress(Progress::new("Zipping the server", 0.6));
    let archive = layout.game.join(format!(
        "{}-{}-server.zip",
        layout.program_name,
        target.directory()
    ));
    // Unzipped at the top of a panel server's files, as the egg runs it.
    write_archive(&layout.folder, &written, "", &archive)
        .map_err(|err| format!("could not write `{}`: {err}", archive.display()))?;

    let mut report = BuildReport::new(
        folder,
        profile.name,
        profile.settings,
        &format!("{}-server", target.directory()),
        &prepared.game,
        &prepared.packed,
    );
    report.engine_version = env!("CARGO_PKG_VERSION").to_owned();
    report.problems = prepared.problems.clone();
    report.uncooked = prepared
        .cooked
        .failed
        .iter()
        .map(|(path, reason)| format!("{path}: {reason}"))
        .collect();
    report.notes = notes.clone();
    report.seconds = prepared.started.elapsed().as_secs_f64();
    fs::create_dir_all(&layout.reports)
        .and_then(|()| report.write(&layout.reports))
        .map_err(|err| format!("could not write the build report: {err}"))?;
    Ok(BuiltGame {
        run: layout.folder.join(script),
        folder: layout.folder.clone(),
        cooked: prepared.cooked.cooked,
        uncooked: prepared.cooked.failed.clone(),
        archive: Some(archive),
        unsigned: None,
        notes,
        steam_note: None,
        vr_note: None,
        report,
        report_path: layout
            .reports
            .join(axcenity_project::BUILD_REPORT_TEXT_FILE),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_glibc_a_program_asks_for_is_read_from_its_symbols() {
        let program = b"\0GLIBC_2.2.5\0GLIBC_2.34\0libc.so.6\0GLIBC_2.39\0GLIBC_2.\0GLIBC_PRIVATE";
        assert_eq!(glibc_needed(program), Some((2, 39)));
        assert_eq!(glibc_needed(b"no versions here"), None);
    }

    #[test]
    fn the_start_scripts_serve_the_game_folder_on_the_default_port() {
        for target in ExportTarget::DESKTOP {
            let (name, text) = start_script(target);
            assert!(
                text.contains(&format!("{GAME_FOLDER} --port")),
                "{name}: {text}"
            );
            assert!(text.contains(&PORT.to_string()), "{name}: {text}");
            assert_eq!(name.ends_with(".bat"), target == ExportTarget::Windows);
        }
    }
}
