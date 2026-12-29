//! Ceiling lights from the Floor Plan panel: the Ceiling Light tool hangs
//! the kind picked over the point clicked, it shines once built, and
//! switching selected lights' kind is one undo step.

use axcenity_core::{ClassName, Value};
use axcenity_render::glam::Vec2;

use super::ceiling_lights::CeilingAsk;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{CeilingKind, Plan};

#[test]
fn the_tool_hangs_the_kind_picked_where_clicked_and_a_kind_switch_is_one_undo_step() {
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
    app.viewport.plan.ceiling_kind = CeilingKind::ALL
        .iter()
        .position(|&k| k == CeilingKind::Pendant)
        .unwrap();
    app.plan_action(PlanAction::AddCeilingLight {
        plan,
        at: Vec2::new(8.0, 12.0),
    });
    app.history.seal();
    let lights = |app: &EditorApp| Plan::of(&app.world, plan).unwrap().ceiling_lights;
    let all = lights(&app);
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0].kind, all[0].at),
        (CeilingKind::Pendant, Vec2::new(8.0, 12.0))
    );
    let light = app.world.get(all[0].id).unwrap();
    assert_eq!(light.name(), "Ceiling Light", "one name whatever its kind");
    // It was built, and switched on it shines.
    assert!(!light.children().is_empty());
    let id = all[0].id;
    app.world
        .set_property(
            id,
            "Switch",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "PlanLightSwitch".to_owned(),
                item: "On".to_owned(),
            }),
        )
        .unwrap();
    app.generate_frame();
    let shines = app.world.get(id).unwrap().children().iter().any(|&c| {
        app.world
            .get(c)
            .is_some_and(|c| c.class() == ClassName::PointLight)
    });
    assert!(shines);

    app.selection = vec![id];
    app.do_ceiling_ask(CeilingAsk::Kind(CeilingKind::Flush));
    assert_eq!(app.history.undo_label(), Some("Make Flush Light"));
    assert_eq!(lights(&app)[0].kind, CeilingKind::Flush);
    app.undo();
    assert_eq!(lights(&app)[0].kind, CeilingKind::Pendant);
}
