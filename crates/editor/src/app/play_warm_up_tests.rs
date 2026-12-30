//! Play's character is read as a project opens (`play_warm_up.rs`), and
//! pressing Play before that's done plays as before.

use super::tests::play_for;
use super::*;

fn arena(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-play-warm-up-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    axcenity_project::create_project_from_sample(
        &folder,
        "Arena",
        &axcenity_samples::project("arena"),
    )
    .unwrap()
}

#[test]
fn opening_a_project_reads_plays_character_before_play_is_pressed() {
    let folder = arena("read");
    let mut app = EditorApp::new(Some(&folder));
    let models = app
        .play_warm_up
        .take()
        .expect("started as the project opened")
        .join()
        .unwrap();
    // The look's body, clothes and hair, not only the stand-in body.
    let has = |file: &str| models.iter().any(|mesh_id| mesh_id.contains(file));
    assert!(has("HumanParts.glb#"), "{models:?}");
    assert!(has("/wardrobe/"), "{models:?}");
    assert!(has("/hair/"), "{models:?}");
    for mesh_id in &models {
        assert!(app.assets.model_ready(mesh_id).is_some(), "{mesh_id}");
    }
    // Read on a copy: the edited world has no StarterCharacter put in.
    let starter = app
        .world
        .find_first_child(app.world.starter_player(), axcenity_core::STARTER_CHARACTER);
    assert!(starter.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn pressing_play_before_the_character_is_read_plays_as_before() {
    let folder = arena("early");
    let mut app = EditorApp::new(Some(&folder));
    // At once, while the thread is still reading.
    app.play();
    play_for(&mut app, 0.5);
    assert!(app.playing());
    let game = shown(&app.world, &app.play);
    let humanoids = game
        .descendants(game.workspace())
        .into_iter()
        .filter(|&id| {
            game.get(id)
                .is_some_and(|i| i.class() == ClassName::Humanoid)
        })
        .count();
    assert!(humanoids >= 1, "a character spawned");
    app.stop();
    if let Some(thread) = app.play_warm_up.take() {
        let models = thread.join().unwrap();
        for mesh_id in &models {
            assert!(app.assets.model_ready(mesh_id).is_some(), "{mesh_id}");
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}
