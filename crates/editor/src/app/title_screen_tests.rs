//! Insert > Title Screen (the game jobs walk, 2026-12-30): a title with a
//! Start button in one click, which holds the player safe until Start.

use axcenity_core::Value;
use axcenity_core::input::{InputEvent, InputKind};

use super::*;

const FRAME: f64 = 1.0 / 60.0;

fn new_ground_project(test: &str) -> std::path::PathBuf {
    let parent = std::env::temp_dir().join(format!("axcenity-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    axcenity_project::create_project_from(&parent, "Coin Run", axcenity_project::Template::Ground)
        .unwrap()
}

fn insert_title(app: &mut EditorApp) -> InstanceId {
    app.act(Action::Insert {
        what: Insertable::TitleScreen,
        near: None,
    });
    app.selected.expect("its settings are selected")
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

#[test]
fn a_title_screen_comes_in_one_step_named_for_the_game() {
    let folder = new_ground_project("insert-title");
    let mut app = EditorApp::new(Some(&folder));
    let settings = insert_title(&mut app);
    let instance = app.world.get(settings).unwrap();
    assert_eq!(instance.class(), ClassName::TitleScreen);
    assert_eq!(
        instance.property("Title"),
        Some(&Value::String("Coin Run".to_owned()))
    );
    let screen = instance.parent().unwrap();
    assert_eq!(app.world.get(screen).unwrap().class(), ClassName::ScreenGui);
    assert!(axcenity_gameplay::title_screen::start_button(&app.world, settings).is_some());
    assert_eq!(
        app.world.get(screen).unwrap().parent(),
        Some(app.world.workspace())
    );
    let css = folder.join("game-screens.css");
    let text = std::fs::read_to_string(&css).expect("the game screens' stylesheet");
    assert!(
        text.contains(".game-card"),
        "one look for every game screen"
    );
    assert!(text.contains("border-radius"));
    app.undo();
    assert!(!css.exists(), "the stylesheet goes with the undo");
    let in_game = |id| {
        app.world
            .get(id)
            .is_some_and(|_| app.world.is_descendant_of(id, app.world.root()))
    };
    assert!(!in_game(screen), "one undo takes it all away");
    assert!(!in_game(settings));
}

#[test]
fn in_play_the_title_holds_the_player_until_start_then_enter_on_the_next() {
    let folder = new_ground_project("play-title");
    let mut app = EditorApp::new(Some(&folder));
    let settings = insert_title(&mut app);
    let screen = app.world.get(settings).unwrap().parent().unwrap();
    let start = axcenity_gameplay::title_screen::start_button(&app.world, settings).unwrap();
    app.play();
    for _ in 0..60 {
        app.play_frame(FRAME, &[], None, None);
    }
    let health = |app: &EditorApp| {
        let game = app.play.as_ref().unwrap().world();
        let player = game.get(game.players()).unwrap().children()[0];
        let character = game
            .get(player)
            .unwrap()
            .property("Character")
            .and_then(Value::as_instance)
            .expect("the player has a character");
        game.all_below(character, |class| class == ClassName::Health)[0]
    };
    let game = app.play.as_ref().unwrap().world();
    assert!(flag(game, screen, "Enabled"));
    assert!(flag(game, settings, "IsShowing"));
    assert!(
        flag(game, health(&app), "Invulnerable"),
        "safe before Start"
    );

    // A click on Start.
    app.play_frame(FRAME, &[], Some(start), None);
    for _ in 0..3 {
        app.play_frame(FRAME, &[], None, None);
    }
    let game = app.play.as_ref().unwrap().world();
    assert!(!flag(game, screen, "Enabled"));
    assert!(!flag(game, health(&app), "Invulnerable"));
    app.stop();

    // Again, with Enter.
    app.play();
    for _ in 0..30 {
        app.play_frame(FRAME, &[], None, None);
    }
    assert!(flag(
        app.play.as_ref().unwrap().world(),
        settings,
        "IsShowing"
    ));
    let key = |pressed| {
        InputEvent::new(InputKind::Key {
            key: axcenity_core::KeyCode::Return,
            pressed,
        })
    };
    app.play_frame(FRAME, &[key(true)], None, None);
    app.play_frame(FRAME, &[key(false)], None, None);
    for _ in 0..3 {
        app.play_frame(FRAME, &[], None, None);
    }
    assert!(!flag(
        app.play.as_ref().unwrap().world(),
        settings,
        "IsShowing"
    ));
}
