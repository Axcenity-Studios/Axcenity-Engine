//! Bay windows from the Floor Plan panel: the Bay Window tool stands the
//! kind picked out from a wall, its ghost says where it can't go and why,
//! and switching selected bays' kind is one undo step.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::bay_windows::BayAsk;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{BayBase, BayShape, OpeningKind, Plan};

/// A 20 by 20 house with its walls, and its first wall (along X).
fn house(app: &mut EditorApp) -> (InstanceId, InstanceId) {
    let plan = inserted(app, Insertable::FloorPlan, None);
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
    (plan, wall)
}

fn bays(app: &EditorApp, plan: InstanceId) -> Vec<axcenity_procedural::floor_plan::Bay> {
    Plan::of(&app.world, plan).unwrap().bays
}

/// Why a bay of the kind picked can't go on `wall` at `offset`, if it
/// can't: what its ghost says.
fn reason(app: &EditorApp, plan: InstanceId, wall: InstanceId, offset: f32) -> Option<String> {
    let (plan, pieces) = app.new_plan_pieces(&PlanAction::AddBay { plan, wall, offset })?;
    app.plan_verdict(plan, &pieces).reason().map(str::to_owned)
}

#[test]
fn the_tool_stands_the_kind_picked_out_from_a_wall_and_a_kind_switch_is_one_undo_step() {
    let mut app = EditorApp::new(None);
    let (plan, wall) = house(&mut app);
    app.viewport.plan.bay_kind = BayShape::ALL
        .iter()
        .position(|&k| k == BayShape::Bow)
        .unwrap();
    assert_eq!(reason(&app, plan, wall, 10.0), None);
    app.plan_action(PlanAction::AddBay {
        plan,
        wall,
        offset: 10.0,
    });
    app.history.seal();
    let all = bays(&app, plan);
    assert_eq!(all.len(), 1);
    // A bow starts wide and hung on brackets, made as the house is.
    assert_eq!(
        (all[0].shape, all[0].base, all[0].wall, all[0].offset),
        (BayShape::Bow, BayBase::Brackets, Some(wall), 10.0)
    );
    assert_eq!(all[0].width, 12.0);
    assert!(all[0].match_windows);
    assert_eq!(app.world.get(all[0].id).unwrap().name(), "Bow Window");
    // It was built: its parts are its children.
    assert!(!app.world.get(all[0].id).unwrap().children().is_empty());

    app.selection = vec![all[0].id];
    app.do_bay_ask(BayAsk::Kind(BayShape::Box));
    assert_eq!(app.history.undo_label(), Some("Make Box Bay"));
    assert_eq!(bays(&app, plan)[0].shape, BayShape::Box);
    app.undo();
    assert_eq!(bays(&app, plan)[0].shape, BayShape::Bow);
    app.undo();
    assert!(bays(&app, plan).is_empty());
}

#[test]
fn its_ghost_says_why_a_bay_cant_go_there_and_a_click_there_adds_nothing() {
    let mut app = EditorApp::new(None);
    let (plan, wall) = house(&mut app);
    // Over a window already in the wall.
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall,
        kind: OpeningKind::Window,
        offset: 10.0,
    });
    app.history.seal();
    let window = Plan::of(&app.world, plan).unwrap().openings[0].id;
    let name = app.world.get(window).unwrap().name().to_owned();
    assert!(name.starts_with("Window"), "{name}");
    let words = name.trim_start_matches("Window");
    let words = if words.is_empty() {
        "the window".to_owned()
    } else {
        format!("window {words}")
    };
    assert_eq!(
        reason(&app, plan, wall, 10.0),
        Some(format!("Overlaps {words}"))
    );
    // A name of its own reads as words too, one typed with spaces as it is.
    app.world.set_name(window, "FrontDoor").unwrap();
    assert_eq!(
        reason(&app, plan, wall, 10.0).as_deref(),
        Some("Overlaps the front door")
    );
    app.world.set_name(window, "Kitchen Window").unwrap();
    assert_eq!(
        reason(&app, plan, wall, 10.0).as_deref(),
        Some("Overlaps Kitchen Window")
    );
    app.plan_action(PlanAction::AddBay {
        plan,
        wall,
        offset: 10.0,
    });
    assert!(bays(&app, plan).is_empty(), "a red ghost isn't added");
    // Wider than the wall: a bow is 12 units across, a short wall less.
    app.viewport.plan.bay_kind = BayShape::ALL
        .iter()
        .position(|&k| k == BayShape::Bow)
        .unwrap();
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(30.0, 0.0), Vec2::new(36.0, 0.0)],
        closed: false,
    });
    app.history.seal();
    let short = Plan::of(&app.world, plan)
        .unwrap()
        .walls
        .iter()
        .find(|w| w.start.x > 29.0)
        .unwrap()
        .id;
    let text = reason(&app, plan, short, 3.0).unwrap_or_default();
    assert!(text.starts_with("Wall too short"), "{text}");
    // A wall with rooms on both sides has no outside to stand out into.
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    let inner = Plan::of(&app.world, plan)
        .unwrap()
        .walls
        .iter()
        .find(|w| (w.start.x - 10.0).abs() < 0.01 && (w.end.x - 10.0).abs() < 0.01)
        .unwrap()
        .id;
    app.viewport.plan.bay_kind = 0;
    assert_eq!(
        reason(&app, plan, inner, 10.0).as_deref(),
        Some("Put a bay on an outside wall")
    );
}
