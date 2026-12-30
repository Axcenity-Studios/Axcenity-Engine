//! Drawn roofs in the editor: the Draw Roof tool's roof is one undo step
//! in the house's roof look, and Draw It By Hand keeps the roof as it was.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_procedural::floor_plan::{Plan, RoofShape, drawn_outline};
use axcenity_render::glam::Vec2;

use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;

fn roofs(app: &EditorApp, plan: InstanceId) -> Vec<InstanceId> {
    app.world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::PlanRoof)
        .collect()
}

/// A plan with walls round a 20 by 20 square and its roof.
fn house(app: &mut EditorApp) -> InstanceId {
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
    app.add_plan_roof(plan);
    app.history.seal();
    plan
}

/// How many pieces the roof made.
fn pieces(app: &EditorApp, roof: InstanceId) -> usize {
    app.world.get(roof).unwrap().children().len()
}

#[test]
fn a_drawn_roof_is_one_step_in_the_houses_roof_look() {
    let mut app = EditorApp::new(None);
    let plan = house(&mut app);
    let main = roofs(&app, plan)[0];
    app.world
        .set_property(
            main,
            "Color",
            Value::Color3(axcenity_core::Color3::new(0.5, 0.1, 0.1)),
        )
        .unwrap();
    app.generate_frame();
    app.history.seal();
    app.plan_action(PlanAction::AddRoof {
        plan,
        shape: RoofShape::Mansard,
        outline: vec![
            Vec2::new(20.0, 4.0),
            Vec2::new(30.0, 4.0),
            Vec2::new(30.0, 16.0),
            Vec2::new(20.0, 16.0),
        ],
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Draw Roof2"));
    let drawn = roofs(&app, plan)[1];
    assert_eq!(app.selected, Some(drawn));
    let instance = app.world.get(drawn).unwrap();
    assert_eq!(
        instance.property("Color"),
        app.world.get(main).unwrap().property("Color")
    );
    // A mansard's top is nearly flat.
    assert_eq!(instance.property("Pitch"), Some(&Value::Number(15.0)));
    let Some(Value::String(outline)) = instance.property("Outline") else {
        panic!("no outline");
    };
    assert_eq!(drawn_outline(outline).len(), 4);
    assert!(pieces(&app, drawn) > 0, "the drawn roof is built");
    app.undo();
    assert_eq!(roofs(&app, plan).len(), 1);
}

#[test]
fn drawing_the_automatic_roof_by_hand_keeps_it_as_it_was() {
    let mut app = EditorApp::new(None);
    let plan = house(&mut app);
    let roof = roofs(&app, plan)[0];
    app.generate_frame();
    let before = pieces(&app, roof);
    let read = Plan::of(&app.world, plan).unwrap();
    assert!(read.roofs[0].outline.is_empty());
    app.draw_roof_by_hand(plan, roof);
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Draw Roof By Hand"));
    let read = Plan::of(&app.world, plan).unwrap();
    let outline = &read.roofs[0].outline;
    assert_eq!(outline.len(), 4, "{outline:?}");
    for corner in [Vec2::ZERO, Vec2::new(20.0, 20.0)] {
        assert!(
            outline.iter().any(|p| p.distance(corner) < 1e-3),
            "{corner} in {outline:?}"
        );
    }
    assert_eq!(pieces(&app, roof), before);
    app.undo();
    let read = Plan::of(&app.world, plan).unwrap();
    assert!(read.roofs[0].outline.is_empty());
}

#[test]
fn choosing_gable_ends_and_moving_a_drawn_corner_are_one_step_each() {
    let mut app = EditorApp::new(None);
    let plan = house(&mut app);
    let roof = roofs(&app, plan)[0];
    app.plan_action(PlanAction::SetGableEnds {
        roof,
        points: "20 10".to_owned(),
        shape: Some(RoofShape::Gable),
        what: "Gable an Edge of",
    });
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Gable an Edge of Roof"));
    assert_eq!(
        app.world.get(roof).unwrap().property("GableEnds"),
        Some(&Value::String("20 10".to_owned()))
    );
    // A corner's drag sends its outline each frame: one step.
    app.draw_roof_by_hand(plan, roof);
    app.history.seal();
    for x in [22.0, 24.0, 26.0] {
        app.plan_action(PlanAction::SetRoofOutline {
            roof,
            outline: format!("0 0, 20 0, {x} 20, 0 20"),
            what: "Move a corner of",
        });
    }
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move a corner of Roof"));
    app.undo();
    let read = Plan::of(&app.world, plan).unwrap();
    assert!(
        read.roofs[0]
            .outline
            .iter()
            .any(|p| p.distance(Vec2::new(20.0, 20.0)) < 1e-3),
        "{:?}",
        read.roofs[0].outline
    );
}

#[test]
fn a_new_roof_is_nine_in_twelve_in_asphalt_shingles_and_a_mansard_swaps_it() {
    use super::roof_coverings::{NEW_ROOF_COVERING, NEW_ROOF_PITCH};
    let mut app = EditorApp::new(None);
    let plan = house(&mut app);
    let main = roofs(&app, plan)[0];
    let roof = app.world.get(main).unwrap().clone();
    assert_eq!(roof.property("Pitch"), Some(&Value::Number(NEW_ROOF_PITCH)));
    assert!((NEW_ROOF_PITCH.to_radians().tan() - 9.0 / 12.0).abs() < 1e-4);
    assert!(matches!(
        roof.property("Covering"),
        Some(Value::EnumItem(item)) if item.item == "AsphaltShingles"
    ));
    assert_eq!(
        roof.property("Color"),
        Some(&Value::Color3(NEW_ROOF_COVERING.color()))
    );
    // A drawn roof with no roof to copy is a new roof too.
    let bare = inserted(&mut app, Insertable::FloorPlan, None);
    app.plan_action(PlanAction::AddRoof {
        plan: bare,
        shape: RoofShape::Gable,
        outline: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ],
    });
    let drawn = roofs(&app, bare)[0];
    let drawn = app.world.get(drawn).unwrap();
    assert_eq!(
        drawn.property("Pitch"),
        Some(&Value::Number(NEW_ROOF_PITCH))
    );
    assert_eq!(drawn.property("Covering"), roof.property("Covering"));
    // To a mansard and back: its nearly flat top, then a new roof's pitch.
    app.change_roof_shape(main, RoofShape::Mansard);
    let pitch = |app: &EditorApp| app.world.get(main).unwrap().property("Pitch").cloned();
    assert_eq!(pitch(&app), Some(Value::Number(15.0)));
    app.change_roof_shape(main, RoofShape::Gable);
    assert_eq!(pitch(&app), Some(Value::Number(NEW_ROOF_PITCH)));
}
