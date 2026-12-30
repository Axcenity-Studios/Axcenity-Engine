//! Insert > Win or Lose (the game jobs walk, 2026-12-30): "You win" or
//! "You lose" and Play again, with no script.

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

fn insert(app: &mut EditorApp, what: Insertable) -> InstanceId {
    app.act(Action::Insert { what, near: None });
    app.selected.expect("what was inserted is selected")
}

fn win_when(world: &World, result: InstanceId) -> String {
    match world.get(result).unwrap().property("WinWhen") {
        Some(Value::EnumItem(item)) => item.item.clone(),
        other => panic!("{other:?}"),
    }
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

#[test]
fn win_or_lose_comes_in_one_step_and_wins_the_way_the_game_suggests() {
    let folder = new_ground_project("insert-result");
    let mut app = EditorApp::new(Some(&folder));
    let result = insert(&mut app, Insertable::GameResult);
    assert_eq!(
        app.world.get(result).unwrap().class(),
        ClassName::GameResult
    );
    assert_eq!(
        win_when(&app.world, result),
        "TouchPart",
        "nothing else to win by"
    );
    let screen = app.world.get(result).unwrap().parent().unwrap();
    assert!(
        !flag(&app.world, screen, "Enabled"),
        "hidden until the game ends"
    );
    assert!(axcenity_gameplay::game_result::play_again_button(&app.world, result).is_some());
    app.undo();
    assert!(!app.world.is_descendant_of(screen, app.world.root()));

    insert(&mut app, Insertable::Coin);
    let result = insert(&mut app, Insertable::GameResult);
    assert_eq!(win_when(&app.world, result), "CounterGoal");
    insert(&mut app, Insertable::EnemyFighter);
    let result = insert(&mut app, Insertable::GameResult);
    assert_eq!(win_when(&app.world, result), "KnockOutEnemies");
}

#[test]
fn in_play_the_coin_wins_and_play_again_starts_over_twice() {
    let folder = new_ground_project("play-result");
    let mut app = EditorApp::new(Some(&folder));
    let coin = insert(&mut app, Insertable::Coin);
    let result = insert(&mut app, Insertable::GameResult);
    let start = app.world.get(coin).unwrap().property("Position").cloned();
    app.play();
    for _ in 0..60 {
        app.play_frame(FRAME, &[], None, None);
    }
    let enter = |pressed| {
        InputEvent::new(InputKind::Key {
            key: axcenity_core::KeyCode::Return,
            pressed,
        })
    };
    for round in 1..=3 {
        let game = app.play.as_ref().unwrap().world();
        let round_now = game.get(result).unwrap().property("Round").cloned();
        assert_eq!(round_now, Some(Value::Number(round as f64)));
        assert!(!flag(game, result, "IsShowing"), "round {round}: playing");
        assert_eq!(game.get(coin).unwrap().property("Position").cloned(), start);
        let player = game.get(game.players()).unwrap().children()[0];
        assert_eq!(axcenity_gameplay::pickups::stat(game, player, "Coins"), 0.0);
        if round == 3 {
            break;
        }
        // Bring the coin to the player's character.
        let character = game
            .get(player)
            .unwrap()
            .property("Character")
            .and_then(Value::as_instance)
            .unwrap();
        let at = axcenity_character::body_parts(game, character)
            .into_iter()
            .find_map(|part| game.get(part)?.property("Position").cloned())
            .unwrap();
        let world = app.play.as_mut().unwrap().world_mut();
        world.set_property(coin, "Position", at).unwrap();
        for _ in 0..10 {
            app.play_frame(FRAME, &[], None, None);
        }
        let game = app.play.as_ref().unwrap().world();
        let winner = game.get(result).unwrap().property("Winner").cloned();
        assert_eq!(winner, Some(Value::Instance(Some(player))), "round {round}");
        assert!(flag(game, result, "IsShowing"));
        app.play_frame(FRAME, &[enter(true)], None, None);
        app.play_frame(FRAME, &[enter(false)], None, None);
        for _ in 0..10 {
            app.play_frame(FRAME, &[], None, None);
        }
    }
    app.stop();
}

#[test]
fn the_screens_and_the_coin_counter_share_one_look() {
    let folder = new_ground_project("one-look");
    let mut app = EditorApp::new(Some(&folder));
    insert(&mut app, Insertable::Coin);
    let counter = app
        .world
        .all_of(ClassName::Counter)
        .next()
        .expect("the first coin's Counter");
    assert_eq!(
        app.world.get(counter).unwrap().property("Class"),
        Some(&Value::String(tree::GAME_HUD_CLASS.to_owned()))
    );
    let css = folder.join("game-screens.css");
    let text = std::fs::read_to_string(&css).expect("made with the first coin");
    assert!(text.contains(".game-hud") && text.contains("text-align: center"));
    let result = insert(&mut app, Insertable::GameResult);
    let card = app
        .world
        .descendants(app.world.get(result).unwrap().parent().unwrap())
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().name() == "Card")
        .expect("a card in the middle");
    assert_eq!(
        app.world.get(card).unwrap().property("Class"),
        Some(&Value::String(tree::GAME_CARD_CLASS.to_owned()))
    );
    // The sheet is made once and kept: Win or Lose made no second one.
    let sheets = std::fs::read_dir(&folder)
        .unwrap()
        .filter(|entry| {
            let path = entry.as_ref().unwrap().path();
            path.extension().is_some_and(|e| e == "css") && !path.ends_with("menu.css")
        })
        .count();
    assert_eq!(sheets, 1);
    app.undo();
    app.undo();
    assert!(
        !css.exists(),
        "the stylesheet goes with the first coin's undo"
    );
}
