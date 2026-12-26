//! The Roof step's vent rows (`app/plan_vents.rs`): they draw under the
//! Gutters row, a pick goes on the roof (or the plan, for its soffits) as
//! one undo step and the roof is made again with it.

use axcenity_core::ClassName;
use axcenity_procedural::floor_plan::{GableVent, SoffitVents};

use super::floor_plan_panel::{Step, show_step};
use super::plan_drawing_tests::{children_of, two_rooms};
use super::*;

/// How many pieces named `name` the plan drew.
fn drawn(app: &EditorApp, plan: InstanceId, name: &str) -> usize {
    app.world
        .descendants(plan)
        .into_iter()
        .filter_map(|id| app.world.get(id))
        .filter(|i| i.name() == name)
        .count()
}

#[test]
fn each_vent_pick_is_one_undo_step_and_is_built() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    let name = app.world.get(roof).unwrap().name().to_owned();
    assert_eq!(drawn(&app, plan, "VentPipe"), 0);

    app.set_vent_pipes(roof, 2);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Give {name} 2 vent pipes").as_str())
    );
    assert_eq!(drawn(&app, plan, "VentPipe"), 2);

    app.set_soffit_vents(plan, SoffitVents::Grilles);
    app.history.seal();
    assert!(drawn(&app, plan, "SoffitGrille") > 0);

    // Picking what it has already is no new step.
    app.set_vent_pipes(roof, 2);
    app.history.seal();
    app.undo();
    assert_eq!(drawn(&app, plan, "SoffitGrille"), 0);
    assert_eq!(drawn(&app, plan, "VentPipe"), 2);
    app.undo();
    assert_eq!(
        drawn(&app, plan, "VentPipe"),
        0,
        "two steps back is as built"
    );

    app.set_gable_vent(roof, GableVent::Round);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Put round gable vents in {name}").as_str())
    );
}

/// Every text `shape` draws.
fn texts_in(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
        egui::Shape::Vec(all) => all.iter().for_each(|s| texts_in(s, out)),
        _ => {}
    }
}

#[test]
fn the_vent_rows_are_in_the_roof_step_under_the_gutters() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.add_plan_roof(plan);
    app.history.seal();
    let roof = children_of(&app, plan, ClassName::PlanRoof)[0];
    app.select_from_viewport(Some(roof));
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 2400.0));
    let ctx = crate::theme::test_context();
    let mut shown = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        };
        show_step(&ctx, Step::Roof);
        let out = crate::theme::run(&ctx, input, |ui| app.floor_plan_panel(ui.ctx(), viewport));
        shown.clear();
        for clipped in &out.shapes {
            texts_in(&clipped.shape, &mut shown);
        }
    }
    let at = |text: &str| {
        shown
            .iter()
            .position(|t| t == text)
            .unwrap_or_else(|| panic!("no {text:?} in {shown:?}"))
    };
    assert!(at("Gutters") < at("Gable vent"));
    assert!(at("Gable vent") < at("Vent pipes"));
    assert!(at("Vent pipes") < at("Soffit vents"));
    for tile in [
        "Triangle",
        "Round",
        "Half Round",
        "Rectangle",
        "Strip",
        "Grilles",
    ] {
        at(tile);
    }
}
