//! Folding the Scene View's bars, walked in the drawn editor (Paul
//! 2026-12-30): the terrain bar, the viewport bar, the ray tracing bar,
//! the view cube and the wind dial each fold into a round button at the
//! edge with one click, and come back with one.
//!
//! `AXCENITY_WALK=<folder> <test binary> app::first_jobs_walk::folds::scene_folds_walk --exact --ignored --test-threads 1`

use super::*;
use crate::scene_folds;

fn area(walk: &Walk, id: egui::Id) -> Option<egui::Rect> {
    walk.recorder.ctx().memory(|memory| memory.area_rect(id))
}

/// The fold button at a bar's right end, `margin` in from it.
fn right_end(rect: egui::Rect, margin: f32) -> egui::Pos2 {
    egui::pos2(rect.right() - margin - 9.0, rect.center().y)
}

#[test]
#[ignore]
fn scene_folds_walk() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let folder = copy_of_example("part", "walk-folds");
    let mut app = EditorApp::new(Some(&folder));
    // Ray traced shadows wanted, so the ray tracing bar shows (saying why
    // it's off, on a machine that can't trace).
    app.graphics = axcenity_render::GraphicsSettings {
        ray_traced_shadows: Some(axcenity_render::RayTracedShadows::High),
        ray_tracing: Some(true),
        ..axcenity_render::GraphicsSettings::preset(axcenity_render::Quality::Low)
    };
    app.show_terrain_studio();
    let mut walk = Walk::new(&mut app, &dir, "folds");
    walk.idle(6);
    walk.shoot("all open");

    let bars: [(&str, egui::Id, f32); 5] = [
        (
            scene_folds::RAY_BADGE,
            egui::Id::new("ray tracing badge"),
            8.0,
        ),
        (
            "pill:terrain",
            egui::Id::new(("scene pill", "terrain")),
            10.0,
        ),
        (
            scene_folds::VIEWPORT_BAR,
            egui::Id::new("viewport bar"),
            8.0,
        ),
        (
            scene_folds::WIND_DIAL,
            egui::Id::new(("fold scene bar", scene_folds::WIND_DIAL)),
            0.0,
        ),
        (
            scene_folds::VIEW_CUBE,
            egui::Id::new(("fold scene bar", scene_folds::VIEW_CUBE)),
            0.0,
        ),
    ];
    let mut folded = Vec::new();
    for (name, id, margin) in bars {
        let Some(rect) = area(&walk, id) else {
            walk.steps.push(serde_json::json!({"not drawn": name}));
            continue;
        };
        let at = if margin > 0.0 {
            right_end(rect, margin)
        } else {
            rect.center()
        };
        walk.click(at, &format!("fold the {name}"));
        let ctx = walk.recorder.ctx().clone();
        let done = scene_folds::is_folded(&ctx, name);
        walk.steps
            .push(serde_json::json!({"folded": name, "took": done}));
        if done {
            folded.push(name);
        }
    }
    walk.idle(4);
    walk.shoot("all folded");

    let mut back = Vec::new();
    for name in folded.iter().rev() {
        let Some(rect) = area(&walk, egui::Id::new(("folded scene bar", *name))) else {
            walk.steps.push(serde_json::json!({"no button": name}));
            continue;
        };
        walk.click(rect.center(), &format!("bring back the {name}"));
        let ctx = walk.recorder.ctx().clone();
        if !scene_folds::is_folded(&ctx, name) {
            back.push(*name);
        }
    }
    walk.idle(4);
    walk.shoot("all back");
    walk.finish(serde_json::json!({"folded": folded, "brought back": back}));
}
