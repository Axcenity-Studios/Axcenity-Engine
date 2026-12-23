//! The player as a library (AXP1-C): where [`run`]'s game comes from.

use std::path::Path;

use super::*;

fn part_sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/part")
}

fn name_of(folder: &Path) -> String {
    axcenity_project::load(folder).unwrap().manifest.name
}

#[test]
fn a_game_runs_from_bytes_with_no_file_on_disk() {
    // What an Android or iOS host does: the packed game's bytes from the
    // app's package, never a `.axgame` file.
    let sample = part_sample();
    let bytes = axcenity_project::pack_game(&sample).unwrap();
    let folder = open_game(Some(bytes), None).unwrap();
    assert!(folder.path.starts_with(axcenity_platform::temp_folder()));
    assert_eq!(name_of(&folder.path), name_of(&sample));
    let unpacked = folder.path.clone();
    drop(folder);
    assert!(!unpacked.exists(), "the unpacked game is removed");
}

#[test]
fn a_folder_and_a_packed_file_open_as_before() {
    let sample = part_sample();
    let folder = open_game(None, Some(sample.clone())).unwrap();
    assert_eq!(folder.path, sample);
    drop(folder);
    assert!(sample.is_dir(), "a project folder is never removed");

    let file = axcenity_platform::temp_folder().join(format!(
        "axcenity-launch-{}.axgame",
        axcenity_platform::process_id()
    ));
    fs::write(&file, axcenity_project::pack_game(&sample).unwrap()).unwrap();
    let folder = open_game(None, Some(file.clone())).unwrap();
    assert_ne!(folder.path, file);
    assert_eq!(name_of(&folder.path), name_of(&sample));
    drop(folder);
    let _ = fs::remove_file(&file);
}

#[test]
fn bytes_that_arent_a_game_say_so() {
    let Err(err) = open_game(Some(b"not a game".to_vec()), None) else {
        panic!("bytes that aren't a game opened");
    };
    assert!(
        format!("{err:#}").contains("could not unpack the game"),
        "{err:#}"
    );
}

#[test]
fn version_and_help_return_without_a_window() {
    for flag in ["--version", "--help"] {
        let launch = Launch {
            arguments: vec![flag.into()],
            game: Some(Game::Folder(part_sample())),
            event_loop: None,
            safe_area: None,
        };
        run(launch).unwrap();
    }
}

#[test]
fn a_game_played_in_a_headset_without_a_menu_gets_the_built_in_one() {
    let mut on_screen = axcenity_project::load(&part_sample()).unwrap();
    assert!(give_built_in_menu(&mut on_screen, vr_start::VrStart::Window, false).is_none());
    assert!(!axcenity_project::has_game_menu(
        &on_screen.world,
        &on_screen.scripts
    ));

    let mut in_headset = axcenity_project::load(&part_sample()).unwrap();
    let menu = give_built_in_menu(&mut in_headset, vr_start::VrStart::IfThere, false)
        .expect("the part sample has no menu of its own");
    assert!(!menu.mark.is_empty());
    let root = in_headset.world.root();
    assert!(
        in_headset
            .world
            .find_first_descendant(root, "GameMenu")
            .is_some()
    );
    assert!(
        in_headset
            .scripts
            .iter()
            .any(|script| script.path == "scripts/GameMenu.client.lua")
    );
    assert!(
        in_headset
            .stylesheets
            .iter()
            .any(|sheet| sheet.path == axcenity_project::BUILT_IN_MENU_CSS)
    );
    // Given once: the game has a menu now.
    assert!(give_built_in_menu(&mut in_headset, vr_start::VrStart::Must, false).is_none());

    // A phone or tablet has no Escape key either.
    let mut on_phone = axcenity_project::load(&part_sample()).unwrap();
    assert!(give_built_in_menu(&mut on_phone, vr_start::VrStart::Window, true).is_some());
}
