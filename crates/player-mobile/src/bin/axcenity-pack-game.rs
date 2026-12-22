//! `axcenity-pack-game <project folder> <out.axgame>`: packs a project's
//! runtime files into the one game file a phone app carries (`game.axgame`,
//! the same format Build Game writes beside a desktop player). Runs on the
//! computer that builds the app; scripts/android/build-apk.sh calls it.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (Some(project), Some(out), None) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: axcenity-pack-game <project folder> <out.axgame>");
        return ExitCode::from(2);
    };
    let (project, out) = (PathBuf::from(project), PathBuf::from(out));
    let game = match axcenity_project::pack_game(&project) {
        Ok(game) => game,
        Err(err) => {
            eprintln!("could not pack `{}`: {err}", project.display());
            return ExitCode::FAILURE;
        }
    };
    if let Err(err) = std::fs::write(&out, &game) {
        eprintln!("could not write `{}`: {err}", out.display());
        return ExitCode::FAILURE;
    }
    println!(
        "packed `{}` into `{}` ({:.1} MB)",
        project.display(),
        out.display(),
        game.len() as f64 / 1_000_000.0
    );
    ExitCode::SUCCESS
}
