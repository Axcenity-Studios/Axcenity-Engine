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
    assert_eq!(
        win_when(&app.world, result),
        "CounterGoal",
        "a coin game, even with an enemy in it"
    );

    let folder = new_ground_project("insert-result-enemy");
    let mut app = EditorApp::new(Some(&folder));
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

/// The first-game walk (2026-12-30): with coins and an enemy, Win or Lose
/// counts the coins, says so, and beating the enemies is one click away.
#[test]
fn with_coins_and_an_enemy_win_or_lose_counts_the_coins_and_offers_the_enemies() {
    let folder = new_ground_project("coins-and-enemy");
    let mut app = EditorApp::new(Some(&folder));
    insert(&mut app, Insertable::Coin);
    insert(&mut app, Insertable::EnemyFighter);
    app.toasts.offer = None;
    let result = insert(&mut app, Insertable::GameResult);
    assert_eq!(win_when(&app.world, result), "CounterGoal");
    let offer = app.toasts.offer.clone().expect("the choice, in words");
    assert_eq!(offer.text, "Players win by collecting the coins.");
    assert_eq!(
        offer.action,
        crate::toast::OfferAction::WinByEnemies { result }
    );
    app.follow_offer(crate::toast::Clicks {
        accepted: true,
        ..Default::default()
    });
    assert_eq!(win_when(&app.world, result), "KnockOutEnemies");
    assert!(app.toasts.offer.is_none());
    app.undo();
    assert_eq!(win_when(&app.world, result), "CounterGoal", "one undo step");
}

/// The first-game walk: both players read "You lose" once Player2 walked
/// into the lava. They had spawned in one spot, so the lava had them both;
/// one player's loss alone is theirs alone.
#[test]
fn with_two_players_one_loss_leaves_the_other_playing() {
    let folder = new_ground_project("two-lose");
    let mut app = EditorApp::new(Some(&folder));
    insert(&mut app, Insertable::Coin);
    let zone = insert(&mut app, Insertable::DamageZone);
    let result = insert(&mut app, Insertable::GameResult);
    app.play_settings.clients = 2;
    app.play();
    let character = |world: &World, name: &str| {
        let player = world.find_first_child(world.players(), name)?;
        world.get(player)?.property("Character")?.as_instance()
    };
    for _ in 0..600 {
        let play = app.play.as_ref().unwrap();
        if character(play.server().world(), "Player").is_some()
            && character(play.server().world(), "Player2").is_some()
        {
            break;
        }
        app.play_frame(FRAME, &[], None, None);
    }
    // The lava under Player2 only, Player far from it.
    {
        let world = app.play.as_mut().unwrap().server_mut().world_mut();
        let second = character(world, "Player2").expect("Player2 joined");
        let at = axcenity_character::body_parts(world, second)
            .into_iter()
            .find_map(|part| {
                world
                    .get(part)?
                    .property("Position")
                    .and_then(Value::as_vector3)
            })
            .unwrap();
        world
            .set_property(
                zone,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(at.x, at.y - 1.0, at.z)),
            )
            .unwrap();
        world
            .set_property(
                zone,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(3.0, 4.0, 3.0)),
            )
            .unwrap();
        let first = character(world, "Player").unwrap();
        for part in axcenity_character::body_parts(world, first) {
            if let Some(Value::Vector3(p)) = world
                .get(part)
                .and_then(|i| i.property("Position"))
                .cloned()
            {
                let moved = axcenity_core::Vector3::new(p.x + 12.0, p.y, p.z);
                world
                    .set_property(part, "Position", Value::Vector3(moved))
                    .unwrap();
            }
        }
    }
    let showing = |app: &EditorApp, device: usize| {
        let world = app.play.as_ref().unwrap().device(device).unwrap().world();
        flag(world, result, "IsShowing")
    };
    for _ in 0..1200 {
        if showing(&app, 1) {
            break;
        }
        app.play_frame(FRAME, &[], None, None);
    }
    assert!(showing(&app, 1), "Player2 lost in the lava");
    for _ in 0..30 {
        app.play_frame(FRAME, &[], None, None);
    }
    assert!(!showing(&app, 0), "Player plays on");
    app.stop();
}

/// A way to win set by hand stays: coins and an enemy added later change
/// nothing (only Win or Lose's own insert, and the offer's button, choose).
#[test]
fn a_way_to_win_set_by_hand_stays_when_coins_and_an_enemy_come_later() {
    let folder = new_ground_project("result-by-hand");
    let mut app = EditorApp::new(Some(&folder));
    let result = insert(&mut app, Insertable::GameResult);
    app.apply(
        result,
        Edit::Property(
            "WinWhen",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "GameWinWhen".to_owned(),
                item: "Never".to_owned(),
            }),
        ),
    );
    app.selected = None;
    insert(&mut app, Insertable::Coin);
    app.selected = None;
    insert(&mut app, Insertable::EnemyFighter);
    assert_eq!(win_when(&app.world, result), "Never");
    assert!(
        !matches!(
            app.toasts.offer.as_ref().map(|offer| offer.action),
            Some(crate::toast::OfferAction::WinByEnemies { .. })
        ),
        "nothing offers to change it"
    );
}
