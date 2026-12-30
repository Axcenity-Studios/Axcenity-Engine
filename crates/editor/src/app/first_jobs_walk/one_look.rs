//! The game screens walked together in the drawn editor (the game jobs
//! plan, 2026-12-30): a coin, a title screen, a Damage Zone (which brings
//! the player's health bar) and Win or Lose, then in Play the title, the
//! coin counter and health bar while playing, a win and a loss, for one
//! sheet of pictures in one look.
//!
//! `AXCENITY_WALK=<folder> <test binary> app::first_jobs_walk::one_look::one_look_walk --exact --ignored --test-threads 1`

use super::win_or_lose::{bring_to_player, showing};
use super::*;

/// The player's health in Play, and what their health bar shows.
fn health_and_bar(app: &EditorApp) -> (f64, f64) {
    let Some(play) = app.play.as_ref() else {
        return (0.0, 0.0);
    };
    let world = play.world();
    let number = |id: InstanceId, name: &str| {
        world
            .get(id)
            .and_then(|i| i.property(name))
            .and_then(Value::as_number)
            .unwrap_or(-1.0)
    };
    let player = world.get(world.players()).unwrap().children()[0];
    let health = world
        .get(player)
        .and_then(|p| p.property("Character"))
        .and_then(Value::as_instance)
        .and_then(|c| {
            world
                .get(c)?
                .children()
                .iter()
                .copied()
                .find(|&h| world.get(h).is_some_and(|h| h.class() == ClassName::Health))
        });
    let bar = axcenity_gameplay::health::unbound_bars(world)
        .into_iter()
        .next();
    (
        health.map_or(-1.0, |h| number(h, "Health")),
        bar.map_or(-1.0, |b| number(b, "Value")),
    )
}

#[test]
#[ignore]
fn one_look_walk() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let parent = std::env::temp_dir().join(format!("axcenity-walk-look-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project_from(
        &parent,
        "Coin Run",
        axcenity_project::Template::Ground,
    )
    .unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.graphics = axcenity_render::GraphicsSettings::preset(axcenity_render::Quality::Low);
    let insert = |app: &mut EditorApp, what| {
        app.act(Action::Insert { what, near: None });
        app.selected.unwrap()
    };
    let coin = insert(&mut app, Insertable::Coin);
    insert(&mut app, Insertable::TitleScreen);
    let zone = insert(&mut app, Insertable::DamageZone);
    let brought = app.history.undo_label() == Some("Add a health bar");
    let aside = Value::Vector3(Vector3::new(-16.0, 1.0, -16.0));
    app.world
        .set_property(zone, "Position", aside.clone())
        .unwrap();
    insert(&mut app, Insertable::GameResult);
    let mut walk = Walk::new(&mut app, &dir, "look");
    walk.shoot("editing");
    walk.click_text("Play", top());
    walk.idle(60);
    walk.shoot("title");
    let middle = walk.scene_point(0.5, 0.4);
    walk.hover(middle);
    walk.key(egui::Key::Enter, "enter");
    walk.idle(40);
    walk.shoot("playing");
    let full = health_and_bar(walk.app);
    // A moment in the zone, then out of it: the bar drops.
    bring_to_player(walk.app, zone, 1.0);
    walk.idle(45);
    let play = walk.app.play.as_mut().unwrap();
    play.world_mut()
        .set_property(zone, "Position", aside.clone())
        .unwrap();
    walk.idle(10);
    walk.shoot("playing hurt");
    let hurt = health_and_bar(walk.app);
    bring_to_player(walk.app, coin, 0.0);
    walk.idle(20);
    walk.shoot("win");
    let won = showing(walk.app);
    walk.key(egui::Key::Enter, "enter");
    walk.idle(40);
    walk.key(egui::Key::Enter, "enter");
    walk.idle(40);
    bring_to_player(walk.app, zone, 1.0);
    for _ in 0..30 {
        walk.idle(30);
        if showing(walk.app).0 {
            break;
        }
    }
    walk.idle(10);
    walk.shoot("lose");
    let lost = showing(walk.app);
    walk.click_text("Stop", top());
    walk.idle(10);
    walk.finish(serde_json::json!({
        "health bar brought": brought,
        "playing (health, bar)": full,
        "hurt (health, bar)": hurt,
        "won": won,
        "lost": lost,
    }));
}
