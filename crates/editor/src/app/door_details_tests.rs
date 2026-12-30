//! Door details from the Floor Plan panel: a pick is one undo step named
//! for what it does, windows take none, and undo puts back what it had.

use axcenity_core::{ClassName, EnumItem};
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{Doorbell, OpeningKind, Plan, PorchLight};

#[test]
fn a_door_detail_picked_is_one_undo_step_and_windows_take_none() {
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
    for (kind, offset) in [(OpeningKind::Window, 4.0), (OpeningKind::Door, 12.0)] {
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind,
            offset,
        });
        app.history.seal();
    }
    let openings = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().openings;
    let door = |app: &EditorApp| {
        openings(app)
            .into_iter()
            .find(|o| o.kind == OpeningKind::Door)
            .unwrap()
    };
    let window = |app: &EditorApp| {
        openings(app)
            .into_iter()
            .find(|o| o.kind == OpeningKind::Window)
            .unwrap()
    };
    let lanterns = Value::EnumItem(EnumItem {
        enum_name: "PlanPorchLight".to_owned(),
        item: "Lanterns".to_owned(),
    });
    let all = openings(&app);
    app.set_door_detail(&all, "PorchLight", lanterns.clone(), "Light it".to_owned());
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Light it"));
    assert_eq!(door(&app).details.light, PorchLight::Lanterns);
    // The window took none.
    assert_eq!(window(&app).details.light, PorchLight::None);
    // Picking it again changes nothing, so it's no new step.
    app.set_door_detail(&all, "PorchLight", lanterns, "Again".to_owned());
    assert_eq!(app.history.undo_label(), Some("Light it"));
    let video = Value::EnumItem(EnumItem {
        enum_name: "PlanDoorbell".to_owned(),
        item: "Video".to_owned(),
    });
    app.set_door_detail(&all, "Doorbell", video, "Ring it".to_owned());
    app.history.seal();
    app.set_door_detail(
        &all,
        "HouseNumber",
        Value::String("27".to_owned()),
        "Number it".to_owned(),
    );
    app.history.seal();
    let now = door(&app).details;
    assert_eq!((now.bell, now.number.as_str()), (Doorbell::Video, "27"));
    app.undo();
    app.undo();
    app.undo();
    // Back to the lantern a door placed in an outside wall comes with.
    let back = door(&app).details;
    assert_eq!(back.light, PorchLight::Lantern);
    assert_eq!(back.bell, Doorbell::None);
    assert!(back.number.is_empty());
}
