//! Heads and sills from the Floor Plan panel: a pick is one undo step, a
//! door takes a head but no sill, and undo puts back what it had.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{OpeningHead, OpeningKind, OpeningSill, Plan};

#[test]
fn a_head_or_sill_picked_is_one_undo_step_and_a_door_takes_no_sill() {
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
    // A new window matches its wall; a new door outside has its cap.
    for o in &all {
        let new = if o.kind == OpeningKind::Door {
            OpeningHead::Cap
        } else {
            OpeningHead::Auto
        };
        assert_eq!(o.head_style, new);
    }
    app.set_opening_heads(&all, OpeningHead::Keystone);
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Give 2 Openings a keystone head")
    );
    assert!(
        openings(&app)
            .iter()
            .all(|o| o.head_style == OpeningHead::Keystone)
    );
    let all = openings(&app);
    app.set_opening_sills(&all, OpeningSill::Stone);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Give Window a stone sill"));
    for o in openings(&app) {
        let want = if o.kind == OpeningKind::Window {
            OpeningSill::Stone
        } else {
            OpeningSill::Auto
        };
        assert_eq!(o.sill_style, want);
    }
    app.undo();
    app.undo();
    for o in openings(&app) {
        let head = if o.kind == OpeningKind::Door {
            OpeningHead::Cap
        } else {
            OpeningHead::Auto
        };
        assert_eq!((o.head_style, o.sill_style), (head, OpeningSill::Auto));
    }
}
