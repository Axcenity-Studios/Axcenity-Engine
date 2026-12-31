//! The beginner house walk's small fixes (coordinator 2026-12-31, E): a
//! porch drawn out from the front wall goes on it, a tool hands back to
//! Select after one piece with another a click away, a refused stair says
//! how wide stairs are, and a spawn pad under a new house moves out in
//! front of it.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_procedural::floor_plan::Plan;
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::{PlanAction, PlanTool};

/// A 20 by 20 room on a new floor plan; its walls, the first along the
/// plan's X with the outside at negative Y.
fn square(app: &mut EditorApp) -> (InstanceId, Vec<InstanceId>) {
    let plan = inserted(app, Insertable::FloorPlan, None);
    app.viewport.plan.tool = PlanTool::Room;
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
    let walls = app.world.get(plan).unwrap().children().iter().copied();
    let walls = walls
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .collect();
    (plan, walls)
}

#[test]
fn a_porch_drawn_a_little_way_out_from_a_wall_goes_on_it_with_posts_and_the_tool_hands_back() {
    let mut app = EditorApp::new(None);
    let (plan, _) = square(&mut app);
    assert_eq!(
        app.viewport.plan.tool,
        PlanTool::Select,
        "the Room tool handed back"
    );
    assert_eq!(app.viewport.plan.again, Some(PlanTool::Room));
    app.viewport.plan.tool = PlanTool::Porch;
    // As the walk drew it: 1.5 out from the wall's line, along it.
    app.plan_action(PlanAction::AddPorch {
        plan,
        start: Vec2::new(4.0, -1.5),
        end: Vec2::new(16.0, -1.5),
    });
    let read = Plan::of(&app.world, plan).unwrap();
    let porch = read.porches.first().expect("a porch");
    assert!(
        porch.start.y.abs() < 1e-3 && porch.end.y.abs() < 1e-3,
        "{porch:?}"
    );
    assert!(porch.depth * 0.35 >= 1.5, "a usable depth: {}", porch.depth);
    assert!(
        porch.posts && porch.roof,
        "a porch, with posts under its roof"
    );
    let instance = app.world.get(porch.id).unwrap();
    assert!(instance.children().len() > 4, "built against the house");
    assert_eq!(app.viewport.plan.tool, PlanTool::Select);
    assert_eq!(app.viewport.plan.again, Some(PlanTool::Porch));
}

#[test]
fn a_tool_whose_piece_was_refused_stays_on_and_says_how_wide_stairs_are() {
    let mut app = EditorApp::new(None);
    let (plan, _) = square(&mut app);
    app.viewport.plan.tool = PlanTool::Stairs;
    app.viewport.plan.again = None;
    // Across the front wall: refused.
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(10.0, -6.0),
        end: Vec2::new(10.0, 6.0),
    });
    let said = &app.output.lines().last().unwrap().text;
    assert!(said.starts_with("Can't place it there"), "{said}");
    assert!(said.contains("m wide"), "{said}");
    assert_eq!(
        app.viewport.plan.tool,
        PlanTool::Stairs,
        "still on, to try again"
    );
    assert_eq!(app.viewport.plan.again, None);
    // Inside: placed, and back to Select.
    app.plan_action(PlanAction::AddStair {
        plan,
        start: Vec2::new(4.0, 4.0),
        end: Vec2::new(4.0, 14.0),
    });
    assert_eq!(app.viewport.plan.tool, PlanTool::Select);
    assert_eq!(app.viewport.plan.again, Some(PlanTool::Stairs));
}

#[test]
fn a_spawn_pad_under_a_new_house_moves_out_in_front_of_it_in_its_own_undo_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    let read = Plan::of(&app.world, plan).unwrap();
    let under = read.to_world(Vec2::new(10.0, 10.0), 0.0);
    let spawn = app.world.create(ClassName::SpawnLocation).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(spawn, Some(workspace)).unwrap();
    let at = Vector3::new(under.x, under.y, under.z);
    app.world
        .set_property(spawn, "Position", Value::Vector3(at))
        .unwrap();
    app.viewport.plan.tool = PlanTool::Room;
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
    let Some(Value::Vector3(now)) = app.world.get(spawn).unwrap().property("Position").cloned()
    else {
        panic!("a position");
    };
    let read = Plan::of(&app.world, plan).unwrap();
    let on_plan = read.to_plan(axcenity_render::glam::Vec3::new(now.x, now.y, now.z));
    let inside = (-8.0..=28.0).contains(&on_plan.x) && (-8.0..=28.0).contains(&on_plan.y);
    assert!(!inside, "clear of the house: {on_plan}");
    assert!(
        app.output
            .lines()
            .iter()
            .any(|line| line.text.contains("spawn point")),
        "said so"
    );
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Move Spawn Point Clear of the House")
    );
    app.undo();
    assert_eq!(
        app.world.get(spawn).unwrap().property("Position"),
        Some(&Value::Vector3(at)),
        "undone alone, the house still there"
    );
    assert!(!Plan::of(&app.world, plan).unwrap().walls.is_empty());
}
