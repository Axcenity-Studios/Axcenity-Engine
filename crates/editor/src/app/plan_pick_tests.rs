//! The plan Select tool's Vertex / Edge / Face switch, and an angle
//! changed at a corner, as one undo step.

use axcenity_core::{ClassName, InstanceId, Value, Vector2};
use axcenity_render::glam::Vec2;

use super::plan_pick::PlanPick;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::{PickMode, PlanAction, PlanTool};

fn walls_of(app: &EditorApp, plan: InstanceId) -> Vec<InstanceId> {
    app.world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .collect()
}

fn point(app: &EditorApp, id: InstanceId, name: &str) -> Option<Value> {
    app.world.get(id).and_then(|i| i.property(name).cloned())
}

#[test]
fn face_is_the_pull_tool_and_vertex_or_edge_put_it_away() {
    let mut app = EditorApp::new(None);
    inserted(&mut app, Insertable::FloorPlan, None);
    app.viewport.plan.tool = PlanTool::Select;
    assert_eq!(app.plan_pick(), PlanPick::Vertex);
    app.set_plan_pick(PlanPick::Face);
    assert!(app.pull_tool.is_some());
    assert_eq!(app.plan_pick(), PlanPick::Face);
    app.set_plan_pick(PlanPick::Edge);
    assert!(app.pull_tool.is_none());
    assert_eq!(app.viewport.plan.pick, PickMode::Edge);
    assert_eq!(app.plan_pick(), PlanPick::Edge);
}

#[test]
fn a_changed_angle_moves_the_wall_in_one_step_called_change_angle() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)],
        closed: false,
    });
    app.history.seal();
    let walls = walls_of(&app, plan);
    let to = Vec2::new(5.0, 8.660_254);
    app.plan_action(PlanAction::SetPoints {
        walls: vec![((walls[1], false), to)],
        others: Vec::new(),
        label: "Change Angle",
    });
    app.history.seal();
    assert_eq!(
        point(&app, walls[1], "End"),
        Some(Value::Vector2(Vector2::new(5.0, 8.6603)))
    );
    assert_eq!(app.history.undo_label(), Some("Change Angle"));
    app.undo();
    assert_eq!(
        point(&app, walls[1], "End"),
        Some(Value::Vector2(Vector2::new(10.0, 10.0)))
    );
}

/// Pictures of the switch with each picked, saved when
/// `AXCENITY_SNAPSHOTS` names a folder.
#[test]
fn pictures_of_the_switch() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    for (pick, name) in [
        (PlanPick::Vertex, "vertex"),
        (PlanPick::Edge, "edge"),
        (PlanPick::Face, "face"),
    ] {
        let mut app = EditorApp::new(None);
        inserted(&mut app, Insertable::FloorPlan, None);
        app.viewport.plan.tool = PlanTool::Select;
        app.set_plan_pick(pick);
        let path = folder.join(format!("plan-pick-switch-{name}.png"));
        crate::snapshot::snapshot(&path, egui::vec2(260.0, 44.0), vec![vec![]; 2], |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.plan_pick_switch(ui));
        });
    }
}
