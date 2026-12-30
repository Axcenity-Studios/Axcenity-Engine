//! Insert > Coin and Counter (the game jobs walk, 2026-12-30): ten coins
//! and a count on the screen with no script.

use axcenity_core::Value;
use axcenity_render::glam::Vec3;

use std::path::PathBuf;

use super::tests::copy_of_example;
use super::*;

const FRAME: f64 = 1.0 / 60.0;

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn insert_coin(app: &mut EditorApp) -> InstanceId {
    app.act(Action::Insert {
        what: Insertable::Coin,
        near: None,
    });
    app.selected.expect("the new coin is selected")
}

fn counters(world: &World) -> Vec<InstanceId> {
    world.all_below(world.root(), |class| class == ClassName::Counter)
}

#[test]
fn the_first_coin_brings_a_counter_and_the_next_ones_line_up_beside_it() {
    let folder = copy_of_example("part", "insert-coins");
    let mut app = EditorApp::new(Some(&folder));
    app.viewport
        .look_at(Vec3::new(0.0, 12.0, 30.0), Vec3::new(0.0, 0.0, 0.0));
    let first = insert_coin(&mut app);
    let coin = app.world.get(first).unwrap();
    assert_eq!(coin.name(), "Coin");
    assert_eq!(coin.property("Anchored"), Some(&Value::Bool(true)));
    assert_eq!(coin.property("CanCollide"), Some(&Value::Bool(false)));
    assert!(app.world.find_first_child(first, "Pickup").is_some());
    assert!(app.world.find_first_child(first, "Sparkle").is_some());
    assert_eq!(app.history.undo_label(), Some("Insert Coin"));
    let counter = counters(&app.world);
    assert_eq!(counter.len(), 1, "the first coin adds a Counter");
    let screen = app.world.get(counter[0]).unwrap().parent().unwrap();
    assert_eq!(app.world.get(screen).unwrap().class(), ClassName::ScreenGui);

    // With a coin selected, the next goes a step beside it, at its height.
    let mut last = first;
    for _ in 0..9 {
        let next = insert_coin(&mut app);
        let (a, b) = (position(&app.world, last), position(&app.world, next));
        let apart = ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt();
        assert!((apart - 5.0).abs() < 0.01, "{apart}");
        assert_eq!(a.y, b.y);
        last = next;
    }
    assert_eq!(counters(&app.world).len(), 1, "one Counter for them all");
    let coins = app
        .world
        .all_below(app.world.workspace(), |class| class == ClassName::Pickup);
    assert_eq!(coins.len(), 10);

    // Undo takes the last coin away; ten undos take the Counter too.
    app.undo();
    assert!(!app.world.contains(last) || app.world.get(last).unwrap().parent().is_none());
    for _ in 0..9 {
        app.undo();
    }
    assert!(counters(&app.world).iter().all(|&c| {
        app.world.get(c).unwrap().parent().is_none()
            || !app.world.is_descendant_of(c, app.world.workspace())
    }));
}

/// What File > New Project makes: the Ground template.
fn new_ground_project(test: &str) -> PathBuf {
    let parent = std::env::temp_dir().join(format!("axcenity-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    axcenity_project::create_project_from(&parent, "My Game", axcenity_project::Template::Ground)
        .unwrap()
}

#[test]
fn in_play_walking_into_a_coin_counts_it_on_the_counter() {
    let folder = new_ground_project("play-coins");
    let mut app = EditorApp::new(Some(&folder));
    app.viewport
        .look_at(Vec3::new(0.0, 12.0, 30.0), Vec3::new(0.0, 0.0, 0.0));
    let coin = insert_coin(&mut app);
    insert_coin(&mut app);
    let counter = counters(&app.world)[0];
    app.play();
    for _ in 0..90 {
        app.play_frame(FRAME, &[], None, None);
    }
    let game = app.play.as_ref().unwrap().world();
    assert_eq!(
        game.get(counter).unwrap().property("Text"),
        Some(&Value::String("Coins 0 / 2".to_owned()))
    );
    // Bring the coin to the player's character.
    let player = game.get(game.players()).unwrap().children()[0];
    let character = game
        .get(player)
        .unwrap()
        .property("Character")
        .and_then(Value::as_instance)
        .expect("the player has a character");
    let root = axcenity_character::body_parts(game, character)
        .into_iter()
        .map(|part| position(game, part))
        .next()
        .unwrap();
    let world = app.play.as_mut().unwrap().world_mut();
    world
        .set_property(coin, "Position", Value::Vector3(root))
        .unwrap();
    for _ in 0..10 {
        app.play_frame(FRAME, &[], None, None);
    }
    let game = app.play.as_ref().unwrap().world();
    assert_eq!(
        game.get(coin).unwrap().property("Transparency"),
        Some(&Value::Number(1.0))
    );
    assert_eq!(axcenity_gameplay::pickups::stat(game, player, "Coins"), 1.0);
    assert_eq!(
        game.get(counter).unwrap().property("Text"),
        Some(&Value::String("Coins 1 / 2".to_owned()))
    );
    app.stop();
    // Stop puts the world back as it was.
    assert_ne!(
        app.world.get(coin).unwrap().property("Transparency"),
        Some(&Value::Number(1.0))
    );
}

/// In a new project, whose ground is 40 units across, a row of ten coins
/// turns back at the edge instead of running off it (the walk's row ran
/// past x = 20 into the air).
#[test]
fn a_row_of_coins_stays_on_the_ground() {
    let folder = new_ground_project("coin-row");
    let mut app = EditorApp::new(Some(&folder));
    let coins: Vec<InstanceId> = (0..10).map(|_| insert_coin(&mut app)).collect();
    for &coin in &coins {
        let at = position(&app.world, coin);
        assert!(
            at.x.abs() < 20.0 && at.z.abs() < 20.0,
            "{at:?} is off the ground"
        );
    }
    for (i, &a) in coins.iter().enumerate() {
        for &b in &coins[i + 1..] {
            let (a, b) = (position(&app.world, a), position(&app.world, b));
            let apart = ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt();
            assert!(apart > 2.0, "two coins at {a:?} and {b:?}");
        }
    }
}
