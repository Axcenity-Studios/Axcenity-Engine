//! The Floor Plan panel's tool row as picture cards (`plan_tool_icons.rs`):
//! every tool gets one that fits a narrow panel, and a click picks it.

use super::plan_tool_icons::{level_button, roof_button, style_button, tool_button};
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanTool;

fn every_tool(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        for tool in PlanTool::ALL {
            tool_button(ui, tool == PlanTool::Wall, tool, tool.label());
        }
        level_button(ui);
        roof_button(ui, false);
        roof_button(ui, true);
        style_button(ui);
    });
}

#[test]
fn every_tool_draws_a_picture_card_that_fits_a_narrow_panel() {
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(260.0, 600.0),
        )),
        ..Default::default()
    };
    let output = crate::theme::run(&ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            every_tool(ui);
            assert!(ui.min_rect().width() <= 260.0, "{}", ui.min_rect().width());
        });
    });
    // Each tool's name is drawn under its picture, and the other buttons'.
    for name in ["Add Level", "Add Roof", "Roof", "Style"] {
        assert!(
            output.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.text() == name
            )),
            "{name} has no card"
        );
    }
    for tool in PlanTool::ALL {
        assert!(
            output.shapes.iter().any(|clipped| matches!(
                &clipped.shape,
                egui::Shape::Text(text) if text.galley.text() == tool.label()
            )),
            "{} has no card",
            tool.label()
        );
    }
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(folder).join("floor-plan-tool-icons.png");
        crate::snapshot::snapshot(&path, egui::vec2(260.0, 400.0), vec![Vec::new(); 2], |ui| {
            egui::CentralPanel::default().show(ui, every_tool);
        });
    }
}

#[test]
fn clicking_a_tools_card_in_the_panel_picks_that_tool() {
    let mut app = EditorApp::new(None);
    let _plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.viewport.plan.tool = PlanTool::Select;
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
    // Ramp is in the Stairs & Levels step.
    super::floor_plan_panel::show_step(&ctx, super::floor_plan_panel::Step::Stairs);
    let output = run(&mut app, Vec::new());
    let mut at = None;
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape
            && text.galley.text() == "Ramp"
        {
            at = Some(text.pos + egui::vec2(text.galley.size().x / 2.0, -10.0));
        }
    }
    let at = at.expect("the Ramp card is drawn with its name");
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    run(&mut app, vec![egui::Event::PointerMoved(at), click(true)]);
    run(&mut app, vec![click(false)]);
    assert_eq!(app.viewport.plan.tool, PlanTool::Ramp);
}
