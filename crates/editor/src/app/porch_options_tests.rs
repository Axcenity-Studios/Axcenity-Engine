//! Simple porches in the Floor Plan panel (`porch_options.rs`): the kind
//! the Porch tool draws, changing selected porches, and porches and roofs
//! in the panel's drawing (`plan_sheet.rs`).

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_procedural::floor_plan::{PorchRoof, RoofCovering};
use axcenity_render::glam::Vec2;

use super::plan_drawing_tests::{children_of, two_rooms};
use super::plan_sheet::{Ink, Sheet};
use super::porch_options::{PorchAsk, PorchKind};
use super::*;
use crate::viewport::floor_plan::{PlanAction, PlanTool};

/// A porch drawn along the front wall (Y 0, the house towards +Y) of
/// `plan` with the Porch tool, as the cards picked `kind`.
fn draw_porch(app: &mut EditorApp, plan: InstanceId, kind: PorchKind) -> InstanceId {
    app.viewport.plan.porch_kind = PorchKind::ALL.iter().position(|&k| k == kind).unwrap();
    app.plan_action(PlanAction::AddPorch {
        plan,
        start: Vec2::new(4.0, 0.0),
        end: Vec2::new(16.0, 0.0),
    });
    app.history.seal();
    *children_of(app, plan, ClassName::PlanPorch).last().unwrap()
}

fn made(app: &EditorApp, porch: InstanceId) -> Vec<String> {
    app.world
        .get(porch)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect()
}

fn flag(app: &EditorApp, id: InstanceId, name: &str) -> bool {
    app.world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

#[test]
fn the_porch_tool_makes_a_porch_first_and_the_cards_pick_other_kinds() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    // The Porch tool makes a porch (the beginner house walk, 2026-12-31).
    assert_eq!(
        PorchKind::ALL[app.viewport.plan.porch_kind],
        PorchKind::Porch
    );
    let patio = draw_porch(&mut app, plan, PorchKind::Patio);
    let parts = made(&app, patio);
    assert!(parts.iter().any(|n| n == "Patio"), "{parts:?}");
    for name in ["Deck", "Column", "Beam", "Roof", "Skirt"] {
        assert!(!parts.iter().any(|n| n == name), "{name}: {parts:?}");
    }
    // A deck: raised, on piers, a railing, no roof.
    let deck = draw_porch(&mut app, plan, PorchKind::Deck);
    assert!(flag(&app, deck, "Raised") && flag(&app, deck, "Railings"));
    assert!(!flag(&app, deck, "Roof") && !flag(&app, deck, "Posts"));
    // A covered porch: a slab on the ground, posts and a roof.
    let covered = draw_porch(&mut app, plan, PorchKind::Covered);
    let parts = made(&app, covered);
    for name in ["Patio", "Column", "Beam", "Roof"] {
        assert!(parts.iter().any(|n| n == name), "{name}: {parts:?}");
    }
}

#[test]
fn selected_porches_change_kind_floor_roof_and_covering_one_undo_step_each() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let porch = draw_porch(&mut app, plan, PorchKind::Patio);
    app.select_from_viewport(Some(porch));
    app.do_porch_ask(plan, PorchAsk::Kind(PorchKind::Porch));
    assert_eq!(app.history.undo_label(), Some("Make Porch"));
    assert!(flag(&app, porch, "Raised") && flag(&app, porch, "Roof"));
    app.do_porch_ask(plan, PorchAsk::Roof(Some(PorchRoof::Hip)));
    assert_eq!(app.history.undo_label(), Some("Hip Porch Roof"));
    let shape = app.world.get(porch).unwrap().property("RoofShape").cloned();
    assert!(
        matches!(&shape, Some(Value::EnumItem(item)) if item.item == "Hip"),
        "{shape:?}"
    );
    app.do_porch_ask(plan, PorchAsk::Covering(Some(RoofCovering::StandingSeam)));
    assert!(!flag(&app, porch, "MatchHouseRoof"));
    app.do_porch_ask(plan, PorchAsk::Roof(None));
    assert!(!flag(&app, porch, "Roof"));
    assert!(!made(&app, porch).iter().any(|n| n == "Roof"));
    app.do_porch_ask(plan, PorchAsk::Switch("Posts", false));
    assert!(!made(&app, porch).iter().any(|n| n == "Column"));
    // Each was its own step: undo puts the posts back, then the roof.
    app.undo();
    assert!(flag(&app, porch, "Posts"));
    app.undo();
    assert!(flag(&app, porch, "Roof"));
}

#[test]
fn a_selected_porchs_posts_take_a_material_file_or_paint_one_undo_step_each() {
    use super::plan_materials::Finish;
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.history.seal();
    let porch = draw_porch(&mut app, plan, PorchKind::Porch);
    app.select_from_viewport(Some(porch));
    let variant = |app: &EditorApp| match app
        .world
        .get(porch)
        .unwrap()
        .property("PostMaterialVariant")
    {
        Some(Value::String(path)) => path.clone(),
        other => panic!("{other:?}"),
    };
    let oak = super::architectural_materials::entry("stained_oak")
        .unwrap()
        .material_file();
    app.do_porch_ask(plan, PorchAsk::Posts(Finish::File(oak.clone())));
    assert_eq!(variant(&app), oak);
    assert!(
        app.history
            .undo_label()
            .is_some_and(|l| l.ends_with("Porch Posts"))
    );
    app.do_porch_ask(plan, PorchAsk::Posts(Finish::Painted));
    assert_eq!(variant(&app), "");
    assert_eq!(app.history.undo_label(), Some("Painted Porch Posts"));
    app.undo();
    assert_eq!(variant(&app), oak);
}

#[test]
fn the_drawing_shows_porches_their_posts_and_roofs_and_the_house_roof() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let porch = draw_porch(&mut app, plan, PorchKind::Porch);
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    let sheet = Sheet::of(&app.world, plan).unwrap();
    // Its floor, out from the wall's face, picks the porch.
    assert!(
        sheet
            .shapes
            .iter()
            .any(|s| s.id == porch && s.ink == Ink::Leaf)
    );
    assert_eq!(sheet.pick(Vec2::new(10.0, -3.0), 0.1), Some(porch));
    // Its posts (square by default), its beam and its roof's edge.
    let posts = sheet
        .shapes
        .iter()
        .filter(|s| s.id == porch && s.ink == Ink::Railing)
        .count();
    assert!(posts >= 2, "{posts}");
    let above = sheet
        .lines
        .iter()
        .filter(|l| l.id == porch && l.ink == Ink::Above)
        .count();
    assert!(above >= 5, "a beam and four roof edges: {above}");
    // The house's gable roof: its eaves and ridge, dashed, never picked
    // over a room.
    let roof_lines = sheet.lines.iter().filter(|l| l.id == roof).count();
    assert!(roof_lines >= 3, "{roof_lines}");
    assert!(
        sheet
            .lines
            .iter()
            .filter(|l| l.id == roof)
            .all(|l| l.ink == Ink::Roof)
    );
    let rooms = children_of(&app, plan, ClassName::PlanRoom);
    let ridge = sheet
        .lines
        .iter()
        .find(|l| l.id == roof && (l.a.y - l.b.y).abs() < 0.01 && l.a.y > 1.0 && l.a.y < 19.0)
        .or_else(|| {
            sheet.lines.iter().find(|l| {
                l.id == roof && (l.a.x - l.b.x).abs() < 0.01 && l.a.x > 1.0 && l.a.x < 29.0
            })
        })
        .expect("a ridge over the rooms");
    let on_ridge = (ridge.a + ridge.b) / 2.0 + Vec2::new(0.3, 0.3);
    let picked = sheet.pick(on_ridge, 0.5);
    assert!(picked.is_some_and(|id| rooms.contains(&id)), "{picked:?}");

    // A patio shows its paving joints.
    app.select_from_viewport(Some(porch));
    app.do_porch_ask(plan, PorchAsk::Kind(PorchKind::Patio));
    let sheet = Sheet::of(&app.world, plan).unwrap();
    let joints = sheet
        .lines
        .iter()
        .filter(|l| l.id == porch && l.ink == Ink::Thin)
        .count();
    assert!(joints >= 6, "{joints}");
    assert_eq!(sheet.pick(Vec2::new(10.0, -3.0), 0.1), Some(porch));
}

#[test]
fn the_porch_options_draw_in_the_panel() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let porch = draw_porch(&mut app, plan, PorchKind::Covered);
    let size = egui::vec2(1000.0, 720.0);
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    // The drawing with the porch and the house's roof.
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        app.select_from_viewport(Some(porch));
        app.do_porch_ask(plan, PorchAsk::Roof(Some(PorchRoof::Hip)));
        let sheet = Sheet::of(&app.world, plan).unwrap();
        let path = std::path::PathBuf::from(&folder).join("porch-drawing.png");
        crate::snapshot::snapshot(&path, egui::vec2(560.0, 420.0), vec![Vec::new(); 2], |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let room = ui.available_size();
                super::plan_drawing::draw(ui, &sheet, room, &[porch], true);
            });
        });
        app.do_porch_ask(plan, PorchAsk::Kind(PorchKind::Patio));
        let sheet = Sheet::of(&app.world, plan).unwrap();
        let path = std::path::PathBuf::from(&folder).join("patio-drawing.png");
        crate::snapshot::snapshot(&path, egui::vec2(560.0, 420.0), vec![Vec::new(); 2], |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let room = ui.available_size();
                super::plan_drawing::draw(ui, &sheet, room, &[], true);
            });
        });
        app.do_porch_ask(plan, PorchAsk::Kind(PorchKind::Covered));
    }
    // The tool's kind cards, then a selected porch's options.
    for (tool, selected, name) in [
        (PlanTool::Porch, plan, "porch-tool.png"),
        (PlanTool::Select, porch, "porch-selected.png"),
    ] {
        app.viewport.plan.tool = tool;
        app.select_from_viewport(Some(selected));
        let ctx = crate::theme::test_context();
        for _ in 0..3 {
            let _ = crate::theme::run(&ctx, egui::RawInput::default(), |ui| {
                app.floor_plan_panel(ui.ctx(), viewport);
            });
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            super::plan_drawing::set_settings(
                &ctx,
                super::plan_drawing::DrawingSettings::default(),
            );
            let path = std::path::PathBuf::from(folder).join(name);
            crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], |ui| {
                let colors = crate::theme::palette(ui.ctx());
                ui.painter().rect_filled(viewport, 0.0, colors.inset);
                app.floor_plan_panel(ui.ctx(), viewport);
            });
        }
    }
}

#[test]
fn a_new_porchs_posts_are_painted_as_the_houses_trim() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let property = |app: &EditorApp, id: InstanceId, name: &str| {
        app.world.get(id).unwrap().property(name).cloned()
    };
    // No trim file: its posts in the plan's TrimColor, not the class's
    // pale wood.
    let trim = Value::Color3(axcenity_core::Color3::new(0.2, 0.3, 0.4));
    app.world
        .set_property(plan, "TrimColor", trim.clone())
        .unwrap();
    let porch = draw_porch(&mut app, plan, PorchKind::Porch);
    assert_eq!(property(&app, porch, "PostColor"), Some(trim));
    // A new plan's painted trim file: the same file, pictured white.
    let file = "assets/materials/architecture/Painted wood.material.json";
    app.world
        .set_property(plan, "TrimMaterialVariant", Value::String(file.into()))
        .unwrap();
    let porch = draw_porch(&mut app, plan, PorchKind::Porch);
    assert_eq!(
        property(&app, porch, "PostMaterialVariant"),
        Some(Value::String(file.into()))
    );
    assert_eq!(
        property(&app, porch, "PostColor"),
        Some(Value::Color3(axcenity_core::Color3::new(1.0, 1.0, 1.0)))
    );
}
