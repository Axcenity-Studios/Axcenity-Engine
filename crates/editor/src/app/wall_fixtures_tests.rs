//! Wall fixtures from the Floor Plan panel: the Wall Fixture tool puts the
//! kind picked on a wall, and switching selected fixtures' kind is one undo
//! step.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::wall_fixtures::FixtureAsk;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{FixtureKind, Plan};

#[test]
fn the_tool_puts_the_kind_picked_on_a_wall_and_a_kind_switch_is_one_undo_step() {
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
    app.viewport.plan.fixture_kind = FixtureKind::ALL
        .iter()
        .position(|&k| k == FixtureKind::HoseTap)
        .unwrap();
    app.plan_action(PlanAction::AddFixture {
        plan,
        wall,
        offset: 6.0,
    });
    app.history.seal();
    let fixtures = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().fixtures;
    let all = fixtures(&app);
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0].kind, all[0].wall, all[0].offset),
        (FixtureKind::HoseTap, Some(wall), 6.0)
    );
    // It was built: its parts are its children.
    assert!(!app.world.get(all[0].id).unwrap().children().is_empty());

    app.selection = vec![all[0].id];
    app.do_fixture_ask(FixtureAsk::Kind(FixtureKind::AirConditioner));
    assert_eq!(app.history.undo_label(), Some("Make Air Conditioner"));
    assert_eq!(fixtures(&app)[0].kind, FixtureKind::AirConditioner);
    app.undo();
    assert_eq!(fixtures(&app)[0].kind, FixtureKind::HoseTap);
    app.undo();
    assert!(fixtures(&app).is_empty());
}
