//! A house's floors as a beginner meets them (`house_floors.rs`): the
//! switch names them, Add Roof goes on top, porches on the ground, and a
//! house's first stairs start on the ground floor.

use axcenity_core::{ClassName, InstanceId};
use axcenity_render::glam::Vec2;

use super::plan_drawing_tests::children_of;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::{PlanAction, PlanTool};

/// A square house of two floors, the upper one selected as Add Level
/// leaves it: (ground floor, upper floor).
fn two_floors(app: &mut EditorApp) -> (InstanceId, InstanceId) {
    let ground = inserted(app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddWalls {
        plan: ground,
        corners: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(20.0, 14.0),
            Vec2::new(0.0, 14.0),
        ],
        closed: true,
    });
    app.history.seal();
    app.add_level_above(ground);
    app.history.seal();
    let upper = children_of(app, ground, ClassName::FloorPlan)[0];
    (ground, upper)
}

#[test]
fn the_floor_switch_names_each_floor_and_goes_to_the_one_picked() {
    let mut app = EditorApp::new(None);
    let (ground, upper) = two_floors(&mut app);
    // Add Level leaves the new floor edited, and the switch says so.
    assert_eq!(app.floor_plan_editing(), Some(upper));
    let names: Vec<String> = app
        .floor_switch(upper)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(names, ["Ground floor", "Upper floor"]);
    app.go_to_floor(ground);
    assert_eq!(app.floor_plan_editing(), Some(ground));
    // A third floor goes on the top one, from whichever floor is edited.
    app.add_level_above(app.top_floor_of(ground));
    app.history.seal();
    let names: Vec<String> = app
        .floor_switch(ground)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(names, ["Ground floor", "Floor 2", "Floor 3"]);
    assert!(children_of(&app, ground, ClassName::FloorPlan).len() == 1);
    // A one-floor house has no switch.
    let mut alone = EditorApp::new(None);
    let plan = inserted(&mut alone, Insertable::FloorPlan, None);
    assert_eq!(alone.floor_switch(plan).len(), 1);
}

#[test]
fn add_roof_goes_on_the_top_floor_whichever_floor_is_edited() {
    let mut app = EditorApp::new(None);
    let (ground, upper) = two_floors(&mut app);
    app.go_to_floor(ground);
    let shown = app.shown_roof(ground);
    assert!(shown.is_none());
    app.click_roof_card(ground, shown.as_ref());
    app.history.seal();
    assert!(children_of(&app, ground, ClassName::PlanRoof).is_empty());
    let roofs = children_of(&app, upper, ClassName::PlanRoof);
    assert_eq!(roofs.len(), 1);
    // From the ground floor again, the card shows that roof and selects it
    // rather than adding another.
    app.go_to_floor(ground);
    let shown = app.shown_roof(ground);
    assert_eq!(shown.as_ref().map(|r| r.id), Some(roofs[0]));
    app.click_roof_card(ground, shown.as_ref());
    assert_eq!(app.selected, Some(roofs[0]));
    assert_eq!(children_of(&app, upper, ClassName::PlanRoof).len(), 1);
}

#[test]
fn a_porch_and_a_houses_first_stairs_are_drawn_on_the_ground_floor() {
    let mut app = EditorApp::new(None);
    let (ground, upper) = two_floors(&mut app);
    // The Porch tool picked on the upper floor goes down, saying so.
    app.pick_plan_tool(PlanTool::Porch);
    assert_eq!(app.floor_plan_editing(), Some(ground));
    assert_eq!(app.viewport.plan.tool, PlanTool::Porch);
    let said = app.output.lines().last().unwrap().text.clone();
    assert!(said.contains("Ground floor"), "{said}");
    // Stairs picked up there, with none in the house yet, start below.
    app.go_to_floor(upper);
    app.pick_plan_tool(PlanTool::Stairs);
    assert_eq!(app.floor_plan_editing(), Some(ground));
    // Once the house has stairs, Stairs stays on the floor edited.
    app.plan_action(PlanAction::AddStair {
        plan: ground,
        start: Vec2::new(4.0, 3.0),
        end: Vec2::new(15.0, 3.0),
    });
    app.history.seal();
    app.go_to_floor(upper);
    app.pick_plan_tool(PlanTool::Stairs);
    assert_eq!(app.floor_plan_editing(), Some(upper));
    // Other tools stay where they are.
    app.pick_plan_tool(PlanTool::Window);
    assert_eq!(app.floor_plan_editing(), Some(upper));
}
