//! Awnings from the Floor Plan panel: a pick is one undo step, an
//! opening (no door or window) takes none, and undo puts back what it had.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{CanopyStyle, OpeningKind, Plan};

#[test]
fn an_awning_picked_is_one_undo_step() {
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
    for (kind, offset) in [(OpeningKind::Window, 6.0), (OpeningKind::Door, 15.0)] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind,
            offset,
        });
        app.history.seal();
    }
    let openings = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    let all = openings(&app);
    assert!(all.iter().all(|o| o.canopy.style == CanopyStyle::None));
    app.set_opening_canopies(&all, CanopyStyle::Striped);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Hang a striped awning over 2 Openings")
    );
    assert!(
        openings(&app)
            .iter()
            .all(|o| o.canopy.style == CanopyStyle::Striped)
    );
    // Picking it again changes nothing, so it's no new step.
    let all = openings(&app);
    app.set_opening_canopies(&all, CanopyStyle::Striped);
    app.undo();
    assert!(
        openings(&app)
            .iter()
            .all(|o| o.canopy.style == CanopyStyle::None)
    );
}
