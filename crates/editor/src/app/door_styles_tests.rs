//! Door styles from the Floor Plan panel: a pick is one undo step, glass
//! and a style take each other's place, and undo puts back what it had.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::door_styles::{Pick, style_button};
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{DoorStyle, OpeningKind, Plan};

#[test]
fn a_door_style_picked_is_one_undo_step_and_glass_and_styles_take_each_others_place() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(20.0, 20.0),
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
    for offset in [6.0, 14.0] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Door,
            offset,
        });
        app.history.seal();
    }
    let doors = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    let all = doors(&app);
    assert!(
        all.iter()
            .all(|o| o.door_style == DoorStyle::Shaker && !o.glazed)
    );
    app.set_door_styles(&all, Pick::Style(DoorStyle::SixPanel));
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Make 2 Doors six panel"));
    assert!(
        doors(&app)
            .iter()
            .all(|o| o.door_style == DoorStyle::SixPanel)
    );
    // Glass, then a style again: Glazed comes off as the style goes on.
    let first = vec![doors(&app)[0].clone()];
    app.set_door_styles(&first, Pick::Glass);
    app.history.seal();
    assert!(doors(&app)[0].glazed);
    let first = vec![doors(&app)[0].clone()];
    app.set_door_styles(&first, Pick::Style(DoorStyle::Dutch));
    app.history.seal();
    let now = &doors(&app)[0];
    assert!(!now.glazed && now.door_style == DoorStyle::Dutch);
    app.undo();
    app.undo();
    app.undo();
    assert!(
        doors(&app)
            .iter()
            .all(|o| o.door_style == DoorStyle::Shaker && !o.glazed)
    );
}

#[test]
fn every_style_card_draws_and_the_row_fits_a_narrow_panel() {
    let size = egui::vec2(260.0, 260.0);
    let mut fit = None;
    let mut draw = |ui: &mut egui::Ui| {
        ui.horizontal_wrapped(|ui| {
            let picks =
                std::iter::once(Pick::Glass).chain(DoorStyle::ALL.into_iter().map(Pick::Style));
            for pick in picks {
                let _ = style_button(ui, pick == Pick::Style(DoorStyle::SixPanel), pick);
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
        let path = std::path::PathBuf::from(snapshots).join("door-styles.png");
        crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], &mut draw);
    }
    let used = fit.expect("drawn");
    assert!(used.width() <= size.x + 0.5, "{used:?}");
}
