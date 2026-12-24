//! The Floor Plan panel's layout: pictures of it in each state, for
//! review (`AXCENITY_SNAPSHOTS`), and that each state draws.

use axcenity_core::ClassName;

use super::plan_drawing::{DrawingSettings, set_settings};
use super::plan_drawing_tests::{children_of, two_rooms};
use super::*;
use crate::viewport::floor_plan::PlanTool;

/// The panel over a viewport of `size`, drawn a few frames, saved as
/// `name` when snapshots are asked for.
fn picture(app: &mut EditorApp, name: &str, size: egui::Vec2) {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let path = std::path::PathBuf::from(folder).join(name);
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], |ui| {
        let colors = crate::theme::palette(ui.ctx());
        ui.painter().rect_filled(viewport, 0.0, colors.inset);
        app.floor_plan_panel(ui.ctx(), viewport);
    });
}

#[test]
fn the_floor_plan_panel_in_each_state() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let rooms = children_of(&app, plan, ClassName::PlanRoom);
    app.rename_plan_item(rooms[0], "Living Room".to_owned());
    app.rename_plan_item(rooms[1], "Kitchen".to_owned());
    let size = egui::vec2(1000.0, 640.0);
    app.select_from_viewport(Some(plan));
    app.viewport.plan.tool = PlanTool::Select;
    picture(&mut app, "panel-1-select.png", size);
    app.viewport.plan.tool = PlanTool::Door;
    picture(&mut app, "panel-2-door-tool.png", size);
    app.viewport.plan.tool = PlanTool::Stairs;
    picture(&mut app, "panel-3-stairs-tool.png", size);
    app.viewport.plan.tool = PlanTool::Select;
    let room = children_of(&app, plan, ClassName::PlanRoom)[0];
    app.select_from_viewport(Some(room));
    picture(&mut app, "panel-4-room-selected.png", size);
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    app.select_from_viewport(Some(roof));
    picture(&mut app, "panel-5-roof-selected.png", size);
    let door = children_of(&app, plan, ClassName::PlanOpening)[0];
    app.select_from_viewport(Some(door));
    picture(&mut app, "panel-6-door-selected.png", size);
    app.select_from_viewport(Some(plan));
    let ctx_steps = [
        (
            super::floor_plan_panel::Step::Finishes,
            "panel-8-finishes.png",
        ),
        (
            super::floor_plan_panel::Step::Structure,
            "panel-9-porch-beams.png",
        ),
    ];
    for (step, name) in ctx_steps {
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let path = std::path::PathBuf::from(folder).join(name);
            let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let mut first = true;
            crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], |ui| {
                if first {
                    // Once the panel has seen the selection, pick the step.
                    app.floor_plan_panel(ui.ctx(), viewport);
                    super::floor_plan_panel::show_step(ui.ctx(), step);
                    first = false;
                }
                let colors = crate::theme::palette(ui.ctx());
                ui.painter().rect_filled(viewport, 0.0, colors.inset);
                app.floor_plan_panel(ui.ctx(), viewport);
            });
        }
    }
    // With the drawing open.
    app.select_from_viewport(Some(plan));
    let ctx = crate::theme::test_context();
    set_settings(
        &ctx,
        DrawingSettings {
            open: true,
            dimensions: true,
        },
    );
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("panel-7-drawing.png");
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0));
        crate::snapshot::snapshot(&path, viewport.size(), vec![Vec::new(); 3], |ui| {
            set_settings(
                ui.ctx(),
                DrawingSettings {
                    open: true,
                    dimensions: true,
                },
            );
            let colors = crate::theme::palette(ui.ctx());
            ui.painter().rect_filled(viewport, 0.0, colors.inset);
            app.floor_plan_panel(ui.ctx(), viewport);
        });
    }
}
