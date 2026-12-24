//! The pictures on the Floor Plan panel's option buttons
//! (`option_pictures.rs`): every preset, stair shape and roof shape gets
//! one, and a click picks it.

use super::option_pictures::{preset_button, roof_button, stair_button};
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanTool;
use axcenity_procedural::floor_plan::{OpeningKind, PRESETS, RoofShape, StairShape};

/// Every option button, in rows as the panel shows them.
fn every_button(ui: &mut egui::Ui) {
    for kind in [OpeningKind::Door, OpeningKind::Window, OpeningKind::Opening] {
        ui.horizontal_wrapped(|ui| {
            for (index, preset) in PRESETS.iter().enumerate().filter(|(_, p)| p.kind == kind) {
                preset_button(ui, index == 0, preset);
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for (shape, label) in [
            (StairShape::Straight, "Straight"),
            (StairShape::L, "L-Shape"),
            (StairShape::U, "U-Shape"),
            (StairShape::Spiral, "Spiral"),
        ] {
            stair_button(ui, shape == StairShape::L, shape, label, false);
        }
        // Turning left: the right turn's mirror image.
        for (shape, label) in [
            (StairShape::L, "L-Shape, left"),
            (StairShape::U, "U-Shape, left"),
        ] {
            stair_button(ui, false, shape, label, true);
        }
        for shape in RoofShape::ALL {
            roof_button(ui, shape == RoofShape::Gable, shape);
        }
    });
}

#[test]
fn every_preset_stair_and_roof_shape_draws_a_picture_that_fits_a_narrow_panel() {
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(260.0, 1200.0),
        )),
        ..Default::default()
    };
    let output = crate::theme::run(&ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            every_button(ui);
            assert!(ui.min_rect().width() <= 260.0, "{}", ui.min_rect().width());
        });
    });
    assert!(!output.shapes.is_empty());
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("floor-plan-option-pictures.png");
        crate::snapshot::snapshot(&path, egui::vec2(560.0, 600.0), vec![Vec::new(); 2], |ui| {
            egui::CentralPanel::default().show(ui, every_button);
        });
    }
}

#[test]
fn the_panel_shows_the_door_presets_as_pictures_and_a_click_picks_one() {
    let mut app = EditorApp::new(None);
    let _plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.viewport.plan.tool = PlanTool::Door;
    let ctx = crate::theme::test_context();
    let size = egui::vec2(900.0, 700.0);
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let run = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(viewport),
            events,
            ..Default::default()
        };
        crate::theme::run(&ctx, input, |ui| {
            app.floor_plan_panel(ui.ctx(), viewport);
        })
    };
    run(&mut app, Vec::new());
    let output = run(&mut app, Vec::new());
    // Find "Double Doors" among the texts drawn, and click its picture.
    let mut at = None;
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape
            && text.galley.text() == "Double Doors"
        {
            at = Some(text.pos + egui::vec2(text.galley.size().x / 2.0, -15.0));
        }
    }
    let at = at.expect("the Double Doors button is drawn with its name");
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    run(&mut app, vec![egui::Event::PointerMoved(at), click(true)]);
    run(&mut app, vec![click(false)]);
    assert_eq!(
        app.viewport.plan.preset(OpeningKind::Door).name,
        "Double Doors"
    );
}
