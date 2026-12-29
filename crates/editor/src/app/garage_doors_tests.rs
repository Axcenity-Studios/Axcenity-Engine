//! Garage doors from the Floor Plan panel: how they open, their panels and
//! window row, each pick one undo step for every selected garage door,
//! and the cards fit a narrow panel.

use axcenity_core::{ClassName, EnumItem, Value};
use axcenity_render::glam::Vec2;

use super::garage_doors::{Pick, garage_button};
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{DoorOperation, GarageStyle, OpeningKind, Plan};

#[test]
fn garage_door_picks_are_one_undo_step_each() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(40.0, 20.0),
            Vec2::new(0.0, 20.0),
        ],
        closed: true,
    });
    app.history.seal();
    let wall = app
        .world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .unwrap();
    for offset in [10.0, 30.0] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Door,
            offset,
        });
        app.history.seal();
    }
    let doors = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    // Roll-up doors to begin with.
    for door in doors(&app) {
        app.world
            .set_property(
                door.id,
                "Operation",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanDoorOperation".to_owned(),
                    item: "RollUp".to_owned(),
                }),
            )
            .unwrap();
    }
    let all = doors(&app);
    app.set_garage_operations(&all, DoorOperation::Sectional);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Make 2 Doors open in sections")
    );
    assert!(
        doors(&app)
            .iter()
            .all(|o| o.operation == DoorOperation::Sectional)
    );
    let all = doors(&app);
    app.set_garage_styles(&all, GarageStyle::LongPanel);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Give 2 Doors long panels"));
    let all = doors(&app);
    app.set_garage_windows(&all, true);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Give 2 Doors a window row"));
    assert!(
        doors(&app)
            .iter()
            .all(|o| o.garage_windows && o.garage_style == GarageStyle::LongPanel)
    );
    // Picking what they already have changes nothing.
    let all = doors(&app);
    app.set_garage_windows(&all, true);
    assert_eq!(app.history.undo_label(), Some("Give 2 Doors a window row"));
    app.undo();
    app.undo();
    app.undo();
    assert!(doors(&app).iter().all(|o| {
        o.operation == DoorOperation::RollUp
            && o.garage_style == GarageStyle::ShortPanel
            && !o.garage_windows
    }));
}

#[test]
fn every_garage_door_card_draws_and_the_rows_fit_a_narrow_panel() {
    let size = egui::vec2(260.0, 200.0);
    let mut fit = None;
    let mut draw = |ui: &mut egui::Ui| {
        ui.horizontal_wrapped(|ui| {
            for operation in [DoorOperation::Sectional, DoorOperation::RollUp] {
                let pick = Pick::Operation(operation);
                let _ = garage_button(ui, operation == DoorOperation::Sectional, pick, false);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for style in GarageStyle::ALL {
                let _ = garage_button(
                    ui,
                    style == GarageStyle::ShortPanel,
                    Pick::Style(style),
                    true,
                );
            }
        });
        fit = Some(ui.min_rect());
    };
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::PathBuf::from(snapshots).join("garage-doors.png");
        crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], &mut draw);
    }
    let used = fit.expect("drawn");
    assert!(used.width() <= size.x + 0.5, "{used:?}");
}
