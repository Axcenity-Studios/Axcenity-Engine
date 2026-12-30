//! A title screen walked in the drawn editor (the game jobs walk,
//! 2026-12-30): Interface > Title Screen, Play shows it and holds the
//! player, and Enter (then, in a second Play, a click on Start) starts the
//! game.
//!
//! `AXCENITY_WALK=<folder> <test binary> app::first_jobs_walk::title::title_screen_walk --exact --ignored --test-threads 1`

use super::*;

fn showing(app: &EditorApp) -> bool {
    let Some(play) = app.play.as_ref() else {
        return false;
    };
    let world = play.world();
    world
        .all_of(ClassName::TitleScreen)
        .any(|id| world.get(id).unwrap().property("IsShowing") == Some(&Value::Bool(true)))
}

#[test]
#[ignore]
fn title_screen_walk() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let parent = std::env::temp_dir().join(format!("axcenity-walk-title-{}", std::process::id()));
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
    let mut walk = Walk::new(&mut app, &dir, "title");
    walk.click_text("Interface", rail());
    walk.click_text("Title Screen", top());
    let inserted = walk.app.world.all_of(ClassName::TitleScreen).count();
    walk.steps
        .push(serde_json::json!({"title screens": inserted}));

    let mut results = Vec::new();
    for (round, how) in [(1, "enter"), (2, "click start")] {
        walk.click_text("Play", top());
        walk.idle(60);
        walk.shoot(&format!("play {round} title shows"));
        let shown = showing(walk.app);
        if how == "enter" {
            let middle = walk.scene_point(0.5, 0.4);
            walk.hover(middle);
            walk.key(egui::Key::Enter, "enter");
        } else {
            // The game draws its Start button in the 3D view (no egui
            // text to find): its middle is at 60% down plus half its 64
            // pixels (`tree::title_screen`).
            let view = walk.app.viewport_rect.expect("the 3D view");
            let start = egui::pos2(view.center().x, view.top() + view.height() * 0.6 + 32.0);
            walk.click(start, "Start");
        }
        walk.idle(10);
        let gone = !showing(walk.app);
        walk.shoot(&format!("play {round} after {how}"));
        results.push(serde_json::json!({"round": round, "how": how, "shown at first": shown, "gone after": gone}));
        walk.click_text("Stop", top());
        walk.idle(10);
    }
    walk.finish(serde_json::json!({"title screens": inserted, "rounds": results}));
}
