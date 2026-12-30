//! Win or Lose walked in the drawn editor (the game jobs walk,
//! 2026-12-30): a coin, Interface > Win or Lose, then in Play the coin
//! wins, Play again starts over, and a Damage Zone loses.
//!
//! `AXCENITY_WALK=<folder> <test binary> app::first_jobs_walk::win_or_lose::win_or_lose_walk --exact --ignored --test-threads 1`

use super::*;

fn result_of(app: &EditorApp) -> Option<(InstanceId, World)> {
    let play = app.play.as_ref()?;
    let world = play.world();
    let result = world.all_of(ClassName::GameResult).next()?;
    Some((result, world.clone()))
}

pub(super) fn showing(app: &EditorApp) -> (bool, String, f64) {
    let Some((result, world)) = result_of(app) else {
        return (false, String::new(), 0.0);
    };
    let shows = world.get(result).unwrap().property("IsShowing") == Some(&Value::Bool(true));
    let screen = world.get(result).unwrap().parent().unwrap();
    let label = world
        .descendants(screen)
        .into_iter()
        .find(|&id| world.get(id).is_some_and(|i| i.name() == "Result"))
        .and_then(|id| world.get(id)?.property("Text")?.as_str().map(str::to_owned))
        .unwrap_or_default();
    let round = world
        .get(result)
        .unwrap()
        .property("Round")
        .and_then(Value::as_number)
        .unwrap_or(0.0);
    (shows, label, round)
}

/// Moves `thing` (a part) to the local player's character in Play.
pub(super) fn bring_to_player(app: &mut EditorApp, thing: InstanceId, below: f32) {
    let play = app.play.as_mut().unwrap();
    let world = play.world_mut();
    let player = world.get(world.players()).unwrap().children()[0];
    let character = world
        .get(player)
        .unwrap()
        .property("Character")
        .and_then(Value::as_instance)
        .unwrap();
    let Some(Value::Vector3(at)) = axcenity_character::body_parts(world, character)
        .into_iter()
        .find_map(|part| world.get(part)?.property("Position").cloned())
    else {
        return;
    };
    let at = Vector3::new(at.x, at.y - below, at.z);
    world
        .set_property(thing, "Position", Value::Vector3(at))
        .unwrap();
}

#[test]
#[ignore]
fn win_or_lose_walk() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let parent = std::env::temp_dir().join(format!("axcenity-walk-result-{}", std::process::id()));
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
    // The coin by code (its own walk is the coins one); a Damage Zone to
    // lose on, put aside.
    app.act(Action::Insert {
        what: Insertable::Coin,
        near: None,
    });
    let coin = app.selected.unwrap();
    app.act(Action::Insert {
        what: Insertable::DamageZone,
        near: None,
    });
    let zone = app.selected.unwrap();
    app.world
        .set_property(
            zone,
            "Position",
            Value::Vector3(Vector3::new(-16.0, 1.0, -16.0)),
        )
        .unwrap();
    let mut walk = Walk::new(&mut app, &dir, "result");
    walk.click_text("Interface", rail());
    walk.click_text("Win or Lose", top());
    let how = walk
        .app
        .world
        .all_of(ClassName::GameResult)
        .next()
        .and_then(|r| match walk.app.world.get(r)?.property("WinWhen") {
            Some(Value::EnumItem(item)) => Some(item.item.clone()),
            _ => None,
        });
    walk.shoot("inserted");
    walk.idle(2);
    walk.shoot("properties");
    walk.click_text("Play", top());
    walk.idle(60);
    let before = showing(walk.app);
    bring_to_player(walk.app, coin, 0.0);
    walk.idle(20);
    walk.shoot("coin taken you win");
    let won = showing(walk.app);
    let middle = walk.scene_point(0.5, 0.4);
    walk.hover(middle);
    walk.key(egui::Key::Enter, "enter");
    walk.idle(30);
    walk.shoot("after play again");
    let again = showing(walk.app);
    bring_to_player(walk.app, zone, 1.0);
    walk.idle(240);
    walk.shoot("on the damage zone you lose");
    // The card's button, where Win or Lose puts it.
    let lost = showing(walk.app);
    let view = walk.app.viewport_rect.expect("the 3D view");
    let button = egui::pos2(view.center().x, view.center().y + 36.0);
    walk.click(button, "Play again");
    walk.idle(30);
    walk.shoot("after the second play again");
    let third = showing(walk.app);
    walk.click_text("Stop", top());
    walk.idle(10);
    let rounds: Vec<_> = [
        ("playing", before),
        ("won", won),
        ("play again", again),
        ("lost", lost),
        ("play again 2", third),
    ]
    .into_iter()
    .map(|(when, (shows, label, round))| {
        serde_json::json!({"when": when, "showing": shows, "says": label, "round": round})
    })
    .collect();
    walk.finish(serde_json::json!({"wins by": how, "rounds": rounds}));
}
