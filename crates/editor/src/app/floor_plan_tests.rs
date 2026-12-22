//! World building in the editor: Insert a Floor Plan, draw walls (rooms
//! come with the spaces they close), drag a corner, cut a door, and Bake,
//! each one undo step.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::*;
use crate::properties::Edit;
use crate::viewport::floor_plan::{PlanAction, PlanTool};
use axcenity_procedural::floor_plan::{OpeningKind, PRESETS, Plan};

use super::floor_plans::OpeningChange;

fn children_of(app: &EditorApp, plan: InstanceId, class: ClassName) -> Vec<InstanceId> {
    app.world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == class)
        .collect()
}

fn square(app: &mut EditorApp, plan: InstanceId) {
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
}

#[test]
fn an_inserted_floor_plan_is_edited_with_the_wall_tool_picked() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    let instance = app.world.get(plan).unwrap();
    assert_eq!(instance.class(), ClassName::FloorPlan);
    assert_eq!(instance.name(), "Floor Plan");
    assert_eq!(instance.parent(), Some(app.world.workspace()));
    assert_eq!(app.floor_plan_editing(), Some(plan));
    assert_eq!(app.viewport.plan.tool, PlanTool::Wall);
}

#[test]
fn a_room_of_walls_is_one_step_with_its_floor_and_a_wall_across_it_adds_a_room() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.history.seal();
    square(&mut app, plan);
    assert_eq!(children_of(&app, plan, ClassName::PlanWall).len(), 4);
    let rooms = children_of(&app, plan, ClassName::PlanRoom);
    assert_eq!(rooms.len(), 1);
    // The room made its floor, and the walls their parts.
    assert_eq!(app.world.get(rooms[0]).unwrap().children().len(), 1);
    assert_eq!(app.history.undo_label(), Some("Add 4 Walls"));
    // A wall across it splits it: the new half gets a room too.
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 20.0)],
        closed: false,
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Add Wall"));
    assert_eq!(children_of(&app, plan, ClassName::PlanRoom).len(), 2);
    app.undo();
    assert_eq!(children_of(&app, plan, ClassName::PlanRoom).len(), 1);
    assert_eq!(children_of(&app, plan, ClassName::PlanWall).len(), 4);
    app.undo();
    assert!(children_of(&app, plan, ClassName::PlanWall).is_empty());
    assert!(children_of(&app, plan, ClassName::PlanRoom).is_empty());
}

fn end(app: &EditorApp, id: InstanceId, name: &str) -> Option<Value> {
    app.world.get(id).unwrap().property(name).cloned()
}

#[test]
fn dragging_a_corner_moves_every_wall_end_there_as_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    for x in [22.0, 25.0, 30.0] {
        app.plan_action(PlanAction::SetEnds(vec![
            ((walls[0], false), Vec2::new(x, 0.0)),
            ((walls[1], true), Vec2::new(x, 0.0)),
        ]));
    }
    app.history.seal();
    assert_eq!(
        end(&app, walls[0], "End"),
        Some(Value::Vector2(axcenity_core::Vector2::new(30.0, 0.0)))
    );
    assert_eq!(
        end(&app, walls[1], "Start"),
        Some(Value::Vector2(axcenity_core::Vector2::new(30.0, 0.0)))
    );
    assert_eq!(app.history.undo_label(), Some("Move Corner"));
    app.undo();
    assert_eq!(
        end(&app, walls[0], "End"),
        Some(Value::Vector2(axcenity_core::Vector2::new(20.0, 0.0)))
    );
}

#[test]
fn a_door_is_cut_selected_and_the_plan_stays_edited() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    let door = app.selected.unwrap();
    let instance = app.world.get(door).unwrap();
    assert_eq!(instance.class(), ClassName::PlanOpening);
    assert_eq!(instance.name(), "Door");
    assert_eq!(instance.property("Sill"), Some(&Value::Number(0.0)));
    assert_eq!(
        instance.property("Wall"),
        Some(&Value::Instance(Some(walls[0])))
    );
    // Its frame (two sides and a head) and the first preset's leaf.
    let named = |name: &str| {
        instance
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == name)
            .count()
    };
    assert_eq!((named("Frame"), named("Leaf")), (3, 1));
    assert_eq!(app.floor_plan_editing(), Some(plan));
    // A part a wall made edits the plan too.
    let part = app.world.get(walls[1]).unwrap().children()[0];
    app.select_from_viewport(Some(part));
    assert_eq!(app.floor_plan_editing(), Some(plan));
}

#[test]
fn baking_any_wall_bakes_the_whole_plan_into_one_model() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    let made: usize = app
        .world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().children().len())
        .sum();
    app.apply(walls[2], Edit::BakeSpline);
    assert!(app.world.get(plan).is_none());
    let model = app.selected.unwrap();
    let baked = app.world.get(model).unwrap();
    assert_eq!(baked.class(), ClassName::Model);
    assert_eq!(baked.name(), "Floor Plan");
    assert_eq!(baked.children().len(), made);
    assert_eq!(app.history.undo_label(), Some("Bake Floor Plan"));
    app.undo();
    app.generate_frame();
    assert_eq!(children_of(&app, plan, ClassName::PlanWall).len(), 4);
}

fn preset_index(name: &str) -> usize {
    PRESETS.iter().position(|p| p.name == name).unwrap()
}

#[test]
fn the_door_tool_makes_the_preset_picked_in_the_panel() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    app.viewport
        .plan
        .pick_preset(OpeningKind::Door, preset_index("Double Doors"));
    app.plan_action(PlanAction::AddOpening {
        plan,
        wall: walls[0],
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    let door = app.selected.unwrap();
    let instance = app.world.get(door).unwrap();
    assert_eq!(instance.property("Leaves"), Some(&Value::Number(2.0)));
    assert_eq!(instance.property("Width"), Some(&Value::Number(6.0)));
    // A window tool keeps its own preset.
    assert_eq!(app.viewport.plan.preset(OpeningKind::Window).name, "Single");
}

#[test]
fn a_preset_or_a_flip_changes_the_selected_openings_in_one_step() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    square(&mut app, plan);
    let walls = children_of(&app, plan, ClassName::PlanWall);
    for wall in [walls[0], walls[2]] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Door,
            offset: 10.0,
        });
        app.history.seal();
    }
    let doors = children_of(&app, plan, ClassName::PlanOpening);
    let read = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    app.change_openings(
        &read(&app),
        OpeningChange::Preset(preset_index("French Doors")),
    );
    app.history.seal();
    assert_eq!(
        app.history.undo_label(),
        Some("Make 2 Openings French Doors")
    );
    assert!(read(&app).iter().all(|o| o.glazed && o.leaves == 2));
    let glass = |app: &EditorApp| {
        app.world
            .get(doors[0])
            .unwrap()
            .children()
            .iter()
            .filter(|&&id| app.world.get(id).unwrap().name() == "Glass")
            .count()
    };
    // Two leaves, four panes up each.
    assert_eq!(glass(&app), 8);

    let first = read(&app)[0].clone();
    app.change_openings(&[first], OpeningChange::Flip);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Flip Door"));
    assert!(read(&app)[0].flip && !read(&app)[1].flip);

    app.undo();
    app.undo();
    assert!(
        read(&app)
            .iter()
            .all(|o| !o.glazed && o.leaves == 1 && !o.flip)
    );
    assert_eq!(glass(&app), 0);
}
