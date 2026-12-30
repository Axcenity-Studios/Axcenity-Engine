//! Shaped tops from the Floor Plan panel: a pick is one undo step, and a
//! free shape starts as the top the opening had.

use axcenity_core::{ClassName, Value};
use axcenity_render::glam::Vec2;

use super::opening_tops::Reshape;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{FreeShape, OpeningKind, OpeningTop, Plan};

#[test]
fn a_free_top_starts_as_the_arch_it_had_and_goes_back_to_a_box_in_one_step() {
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
    for kind in [OpeningKind::Window, OpeningKind::Door] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind,
            offset: if kind == OpeningKind::Door { 15.0 } else { 6.0 },
        });
        app.history.seal();
    }
    let openings = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    let all = openings(&app);
    app.set_opening_tops(&all, OpeningTop::Round);
    app.history.seal();
    let all = openings(&app);
    let window = all.iter().find(|o| o.kind == OpeningKind::Window).unwrap();
    let round = Plan::of(&app.world, plan).unwrap().hole(window).unwrap();
    app.set_opening_tops(&all, OpeningTop::Free);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Make Window Free shape"));
    let all = openings(&app);
    let window = all.iter().find(|o| o.kind == OpeningKind::Window).unwrap();
    let door = all.iter().find(|o| o.kind == OpeningKind::Door).unwrap();
    // The window's points are its half round's (as saved, to a ten
    // thousandth); the door keeps its arch.
    assert_eq!(window.top, OpeningTop::Free);
    assert_eq!(
        FreeShape::of(&window.shape_points),
        FreeShape::of(&FreeShape::from_hole(&round).text())
    );
    assert_eq!(door.top, OpeningTop::Round);
    app.reshape_openings(&all, Reshape::Box);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Make Window a box again"));
    let points = app
        .world
        .get(window.id)
        .unwrap()
        .property("ShapePoints")
        .cloned();
    assert_eq!(points, Some(Value::String(FreeShape::rectangle().text())));
}
