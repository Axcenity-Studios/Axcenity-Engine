//! Window grilles from the Floor Plan panel: a pick is one undo step for
//! every selected opening with glass, stained glass takes a pattern, and
//! the cards fit a narrow panel.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::opening_grilles::{Pick, grille_button};
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{Grille, OpeningKind, Plan, StainedPattern};

#[test]
fn a_grille_picked_is_one_undo_step_and_stained_glass_takes_a_pattern() {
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
            kind: OpeningKind::Window,
            offset,
        });
        app.history.seal();
    }
    let windows = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    let all = windows(&app);
    assert!(all.iter().all(|o| o.grille == Grille::Grid));
    app.set_grilles(&all, Grille::Leaded);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Give 2 Openings leaded glass")
    );
    assert!(windows(&app).iter().all(|o| o.grille == Grille::Leaded));
    let all = windows(&app);
    app.set_grilles(&all, Grille::Stained);
    app.history.seal();
    let all = windows(&app);
    assert!(all.iter().all(|o| o.stained == StainedPattern::Border));
    app.set_stained_patterns(&all, StainedPattern::Sunrise);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Give 2 Openings the sunrise pattern")
    );
    assert!(
        windows(&app)
            .iter()
            .all(|o| o.grille == Grille::Stained && o.stained == StainedPattern::Sunrise)
    );
    // Picking what they already have changes nothing.
    let all = windows(&app);
    app.set_grilles(&all, Grille::Stained);
    assert_eq!(
        app.history.undo_label(),
        Some("Give 2 Openings the sunrise pattern")
    );
    app.undo();
    app.undo();
    app.undo();
    assert!(
        windows(&app)
            .iter()
            .all(|o| o.grille == Grille::Grid && o.stained == StainedPattern::Border)
    );
}

#[test]
fn every_grille_and_pattern_card_draws_and_the_rows_fit_a_narrow_panel() {
    let size = egui::vec2(260.0, 260.0);
    let mut fit = None;
    let mut draw = |ui: &mut egui::Ui| {
        ui.horizontal_wrapped(|ui| {
            for grille in Grille::ALL {
                let _ = grille_button(ui, grille == Grille::Leaded, Pick::Grille(grille));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for pattern in StainedPattern::ALL {
                let pick = Pick::Pattern(pattern);
                let _ = grille_button(ui, pattern == StainedPattern::Sunrise, pick);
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
        let path = std::path::PathBuf::from(snapshots).join("opening-grilles.png");
        crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], &mut draw);
    }
    let used = fit.expect("drawn");
    assert!(used.width() <= size.x + 0.5, "{used:?}");
}
