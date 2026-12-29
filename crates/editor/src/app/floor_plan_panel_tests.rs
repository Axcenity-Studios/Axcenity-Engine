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
            plan,
            super::floor_plan_panel::Step::Finishes,
            "panel-8-finishes.png",
        ),
        (
            plan,
            super::floor_plan_panel::Step::Structure,
            "panel-9-porch-beams.png",
        ),
        (
            room,
            super::floor_plan_panel::Step::Finishes,
            "panel-10-room-finishes.png",
        ),
    ];
    for (selected, step, name) in ctx_steps {
        app.select_from_viewport(Some(selected));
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

/// Draws the panel once over a 1000 by 640 view with `ctx`.
fn draw_once(app: &mut EditorApp, ctx: &egui::Context) {
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 640.0));
    let input = egui::RawInput {
        screen_rect: Some(viewport),
        ..Default::default()
    };
    let _ = crate::theme::run(ctx, input, |ui| app.floor_plan_panel(ui.ctx(), viewport));
}

#[test]
fn every_tool_is_in_one_step_and_select_in_all() {
    use super::floor_plan_panel::Step;
    for tool in PlanTool::ALL {
        let steps: Vec<Step> = Step::ALL
            .into_iter()
            .filter(|s| s.tools().contains(&tool))
            .collect();
        if tool == PlanTool::Select {
            assert_eq!(steps.len(), Step::ALL.len());
            assert!(Step::ALL.iter().all(|s| s.tools()[0] == PlanTool::Select));
        } else {
            assert_eq!(steps.len(), 1, "{tool:?} is in {steps:?}");
            assert_eq!(Step::of_tool(tool), Some(steps[0]));
        }
    }
}

#[test]
fn the_panel_shows_the_step_for_the_tool_picked_and_the_thing_selected() {
    use super::floor_plan_panel::{Step, show_step, shown_step};
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let ctx = crate::theme::test_context();
    app.select_from_viewport(Some(plan));
    draw_once(&mut app, &ctx);
    assert_eq!(
        shown_step(&ctx),
        Step::Walls,
        "a new plan starts at its walls"
    );
    // A tool picked from the ribbon shows its step.
    app.pick_plan_tool(PlanTool::Stairs);
    draw_once(&mut app, &ctx);
    assert_eq!(shown_step(&ctx), Step::Stairs);
    // Selecting a door or the roof shows theirs.
    app.viewport.plan.tool = PlanTool::Select;
    let door = children_of(&app, plan, ClassName::PlanOpening)[0];
    app.select_from_viewport(Some(door));
    draw_once(&mut app, &ctx);
    assert_eq!(shown_step(&ctx), Step::Openings);
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    app.select_from_viewport(Some(roof));
    draw_once(&mut app, &ctx);
    assert_eq!(shown_step(&ctx), Step::Roof);
    // In Finishes, picking a room stays there, where its finish is.
    show_step(&ctx, Step::Finishes);
    let room = children_of(&app, plan, ClassName::PlanRoom)[0];
    app.select_from_viewport(Some(room));
    draw_once(&mut app, &ctx);
    assert_eq!(shown_step(&ctx), Step::Finishes);
    // A step clicked stays while nothing else changes.
    show_step(&ctx, Step::Structure);
    draw_once(&mut app, &ctx);
    draw_once(&mut app, &ctx);
    assert_eq!(shown_step(&ctx), Step::Structure);
}

#[test]
fn the_docked_panel_fits_a_narrow_tab() {
    use super::floor_plan_panel::{Step, show_step};
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.select_from_viewport(Some(plan));
    app.viewport.plan.tool = PlanTool::Select;
    let ctx = crate::theme::test_context();
    let size = egui::vec2(270.0, 560.0);
    let mut widest = 0.0f32;
    for step in Step::ALL {
        show_step(&ctx, step);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.floor_plan_pane(ui));
        });
        for clipped in &output.shapes {
            if let egui::Shape::Text(text) = &clipped.shape {
                // Where it really ends: a tile's name is centred on its
                // position.
                widest = widest.max(text.visual_bounding_rect().max.x);
            }
        }
    }
    assert!(widest <= size.x + 1.0, "text runs off the tab: {widest}");
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        for (step, name) in [
            (Step::Walls, "panel-narrow-walls.png"),
            (Step::Openings, "panel-narrow-openings.png"),
            (Step::Finishes, "panel-narrow-finishes.png"),
        ] {
            let path = std::path::PathBuf::from(&folder).join(name);
            let mut first = true;
            crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], |ui| {
                if first {
                    // Once the panel has seen the selection, pick the step.
                    egui::CentralPanel::default().show(ui, |ui| app.floor_plan_pane(ui));
                    show_step(ui.ctx(), step);
                    first = false;
                }
                egui::CentralPanel::default().show(ui, |ui| app.floor_plan_pane(ui));
            });
        }
    }
}

#[test]
fn a_floor_picked_in_finishes_goes_on_every_selected_room_in_one_undo_step() {
    use super::material_picker::PickedMaterial;
    use axcenity_core::{Material, Value};
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.history.seal();
    let ids = children_of(&app, plan, ClassName::PlanRoom);
    let floor = |app: &EditorApp, id| {
        let room = app.world.get(id).unwrap();
        (
            room.property("FloorMaterial").cloned(),
            room.property("FloorMaterialVariant").cloned(),
        )
    };
    let before: Vec<_> = ids.iter().map(|&id| floor(&app, id)).collect();
    let rooms: Vec<_> = axcenity_procedural::floor_plan::Plan::of(&app.world, plan)
        .unwrap()
        .rooms;
    app.set_room_floors(&rooms, &PickedMaterial::BuiltIn(Material::Marble));
    for &id in &ids {
        assert_eq!(floor(&app, id).0, Some(Value::Material(Material::Marble)));
    }
    let file = "assets/materials/oak.material".to_owned();
    app.set_room_floors(&rooms, &PickedMaterial::File(file.clone()));
    for &id in &ids {
        assert_eq!(floor(&app, id).1, Some(Value::String(file.clone())));
    }
    app.undo();
    app.undo();
    let after: Vec<_> = ids.iter().map(|&id| floor(&app, id)).collect();
    assert_eq!(after, before, "two picks undo in two steps");
}

#[test]
fn the_floor_picker_opens_in_finishes_for_a_selected_room() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.history.seal();
    let room = children_of(&app, plan, ClassName::PlanRoom)[0];
    app.rename_plan_item(room, "Living Room".to_owned());
    app.select_from_viewport(Some(room));
    let ctx = crate::theme::test_context();
    draw_once(&mut app, &ctx);
    super::floor_plan_panel::show_step(&ctx, super::floor_plan_panel::Step::Finishes);
    super::floor_plan_panel::open_floor_picker(&ctx);
    draw_once(&mut app, &ctx);
    assert_eq!(
        super::floor_plan_panel::shown_step(&ctx),
        super::floor_plan_panel::Step::Finishes
    );
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let path = std::path::PathBuf::from(folder).join("panel-10-floor-picker.png");
    let size = egui::vec2(1000.0, 760.0);
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let mut first = true;
    crate::snapshot::snapshot(&path, size, vec![Vec::new(); 4], |ui| {
        if first {
            app.floor_plan_panel(ui.ctx(), viewport);
            super::floor_plan_panel::show_step(ui.ctx(), super::floor_plan_panel::Step::Finishes);
            super::floor_plan_panel::open_floor_picker(ui.ctx());
            first = false;
        }
        let colors = crate::theme::palette(ui.ctx());
        ui.painter().rect_filled(viewport, 0.0, colors.inset);
        app.floor_plan_panel(ui.ctx(), viewport);
    });
}

/// The pill's texts drawn over a view `width` wide, and how tall the pill
/// is.
fn pill_texts(width: f32) -> (Vec<String>, f32) {
    let mut app = EditorApp::new(None);
    let _plan = two_rooms(&mut app);
    let ctx = crate::theme::test_context();
    let view = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0));
    let mut texts = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(view),
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| app.floor_plan_panel(ui.ctx(), view));
        texts = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
    }
    let pill = egui::Id::new(("scene pill", "floor plan"));
    let height = ctx
        .memory(|memory| memory.area_rect(pill))
        .expect("the pill is drawn")
        .height();
    (texts, height)
}

/// Coordinator 2026-12-29: with the tools off the ribbon, each step says
/// its name, so a newcomer sees where Door and Roof went; on a narrow view
/// only the shown step does. The pill is one row high.
#[test]
fn the_pills_steps_say_their_names_in_one_row() {
    let (wide, height) = pill_texts(1440.0);
    for name in [
        "Walls & Rooms",
        "Doors & Windows",
        "Stairs & Levels",
        "Roof",
        "Porch & Beams",
        "Finishes",
    ] {
        assert!(
            wide.iter().any(|text| text.contains(name)),
            "{name} in {wide:?}"
        );
    }
    assert!(height < 50.0, "one row high: {height}");
    let (narrow, _) = pill_texts(900.0);
    assert!(
        narrow.iter().any(|text| text.contains("Walls & Rooms")),
        "the shown step"
    );
    assert!(
        !narrow.iter().any(|text| text.contains("Doors & Windows")),
        "the others only on hover: {narrow:?}"
    );
}
