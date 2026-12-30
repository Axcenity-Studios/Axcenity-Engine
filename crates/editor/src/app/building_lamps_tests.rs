//! Lamps from the Lights menu and search: they pick the floor plan the
//! view is on and the tool that makes them, never a new empty plan; and a
//! Point Light put on a house's roof offers a ceiling lamp instead.

use axcenity_render::glam::{Vec2, Vec3};

use super::building_lamps::Lamp;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::{PlanAction, PlanTool};
use axcenity_procedural::floor_plan::{CeilingKind, FixtureKind};

fn plans(app: &EditorApp) -> usize {
    let workspace = app.world.workspace();
    app.world
        .descendants_iter(workspace)
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::FloorPlan)
        .count()
}

/// A 20 x 20 house with a roof, not selected.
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
    app.generate_frame();
    app.select_from_viewport(None);
    app.viewport.plan.tool = PlanTool::Select;
    plan
}

#[test]
fn a_lamp_picks_the_house_and_its_tool_and_makes_no_new_plan() {
    let mut app = EditorApp::new(None);
    // No floor plan: nothing to put one in, and none is made.
    assert_eq!(app.plan_for_lamp(), None);
    app.place_lamp(Lamp::Ceiling);
    assert_eq!(plans(&app), 0);

    let plan = house(&mut app);
    assert_eq!(app.plan_for_lamp(), Some(plan));
    app.place_lamp(Lamp::Ceiling);
    assert_eq!(plans(&app), 1, "the house's plan, not a new one");
    assert_eq!(app.floor_plan_editing(), Some(plan));
    assert_eq!(app.viewport.plan.tool, PlanTool::CeilingLight);
    assert_eq!(
        CeilingKind::ALL[app.viewport.plan.ceiling_kind],
        CeilingKind::Flush
    );
    app.place_lamp(Lamp::Wall);
    assert_eq!(app.viewport.plan.tool, PlanTool::Fixture);
    assert_eq!(
        FixtureKind::ALL[app.viewport.plan.fixture_kind],
        FixtureKind::WallLantern
    );
}

#[test]
fn a_point_light_on_the_roof_offers_a_ceiling_lamp_instead() {
    let mut app = EditorApp::new(None);
    let plan = house(&mut app);
    let at = app
        .world
        .get(plan)
        .and_then(|plan| plan.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    // Straight down onto the middle of the house: its roof.
    let ray = axcenity_scene::Ray {
        origin: Vec3::new(at.x + 10.0, at.y + 200.0, at.z + 10.0),
        direction: Vec3::NEG_Y,
    };
    let hit = axcenity_scene::pick_hit(&app.world, ray, None).expect("the roof");
    // Its ridge, under the plan's roof.
    let roof = app.world.get(hit.part).and_then(|part| part.parent());
    assert_eq!(
        roof.and_then(|roof| app.world.get(roof))
            .map(|roof| roof.class()),
        Some(ClassName::PlanRoof)
    );
    app.build.light = ClassName::PointLight;
    app.place_light(crate::viewport::LightDrop {
        point: ray.at(hit.distance),
        normal: Some(hit.normal),
    });
    let light = app.selected.unwrap();
    let offer = app.toasts.offer.clone().expect("the ceiling lamp offer");
    assert_eq!(
        offer.action,
        crate::toast::OfferAction::CeilingLamp { light, plan }
    );
    app.follow_offer(crate::toast::Clicks {
        accepted: true,
        ..Default::default()
    });
    assert!(app.world.get(light).and_then(|l| l.parent()).is_none());
    assert_eq!(app.toasts.offer, None);
    assert_eq!(app.viewport.plan.tool, PlanTool::CeilingLight);
    assert_eq!(app.floor_plan_editing(), Some(plan));

    // On open ground it's left alone.
    app.viewport.plan.tool = PlanTool::Select;
    app.select_from_viewport(None);
    app.place_light(crate::viewport::LightDrop {
        point: Vec3::new(at.x - 40.0, at.y, at.z - 40.0),
        normal: Some(Vec3::Y),
    });
    assert_eq!(app.toasts.offer, None);
}

#[test]
fn the_wall_fixture_tool_goes_by_the_lamp_picked() {
    let index = |kind| FixtureKind::ALL.iter().position(|&k| k == kind).unwrap();
    let name = super::wall_fixtures::tool_name;
    assert_eq!(
        name(PlanTool::Fixture, index(FixtureKind::WallLantern)),
        "Wall Lantern"
    );
    assert_eq!(
        name(PlanTool::Fixture, index(FixtureKind::HoseTap)),
        "Wall Fixture"
    );
    assert_eq!(
        name(PlanTool::CeilingLight, index(FixtureKind::WallLantern)),
        "Ceiling Light"
    );
}
