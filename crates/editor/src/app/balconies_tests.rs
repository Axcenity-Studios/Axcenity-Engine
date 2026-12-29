//! Balconies from the Floor Plan panel: a click on an upper floor's door
//! puts the kind picked in front of it, a little wider than the door; its
//! ghost says where it can't go and why; switching selected balconies'
//! kind is one undo step.

use axcenity_core::ClassName;
use axcenity_render::glam::Vec2;

use super::balconies::{BalconyAsk, PAST_DOOR};
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;
use axcenity_procedural::floor_plan::{BalconyKind, OpeningKind, Plan};

/// A 20 by 20 house with a level above it, and that level's first wall
/// (along X), with a door 4 wide at 10 along it.
fn house(app: &mut EditorApp) -> (InstanceId, InstanceId, InstanceId, InstanceId) {
    let house = inserted(app, Insertable::FloorPlan, None);
    let corners = vec![
        Vec2::new(0.0, 0.0),
        Vec2::new(20.0, 0.0),
        Vec2::new(20.0, 20.0),
        Vec2::new(0.0, 20.0),
    ];
    app.plan_action(PlanAction::AddWalls {
        plan: house,
        corners: corners.clone(),
        closed: true,
    });
    let up = app.world.create(ClassName::FloorPlan).unwrap();
    app.world.set_parent(up, Some(house)).unwrap();
    app.plan_action(PlanAction::AddWalls {
        plan: up,
        corners,
        closed: true,
    });
    app.history.seal();
    let wall = app
        .world
        .get(up)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .unwrap();
    app.plan_action(PlanAction::AddOpening {
        plan: up,
        wall,
        kind: OpeningKind::Door,
        offset: 10.0,
    });
    app.history.seal();
    let door = Plan::of(&app.world, up).unwrap().openings[0].id;
    app.world
        .set_property(door, "Width", Value::Number(4.0))
        .unwrap();
    (house, up, wall, door)
}

/// Why a balcony of the kind picked can't go on `wall` at `offset`, if it
/// can't: what its ghost says.
fn reason(
    app: &EditorApp,
    plan: InstanceId,
    wall: InstanceId,
    offset: f32,
    door: Option<InstanceId>,
) -> Option<String> {
    let action = PlanAction::AddBalcony {
        plan,
        wall,
        offset,
        door,
    };
    let (plan, pieces) = app.new_plan_pieces(&action)?;
    app.plan_verdict(plan, &pieces).reason().map(str::to_owned)
}

#[test]
fn a_click_on_an_upstairs_door_puts_a_balcony_a_little_wider_in_front_of_it() {
    let mut app = EditorApp::new(None);
    let (_, up, wall, door) = house(&mut app);
    for (index, kind) in BalconyKind::ALL.into_iter().enumerate() {
        app.viewport.plan.balcony_kind = index;
        assert_eq!(reason(&app, up, wall, 10.0, Some(door)), None, "{kind:?}");
    }
    app.viewport.plan.balcony_kind = 0;
    app.plan_action(PlanAction::AddBalcony {
        plan: up,
        wall,
        offset: 10.0,
        door: Some(door),
    });
    app.history.seal();
    let balconies = Plan::of(&app.world, up).unwrap().balconies;
    assert_eq!(balconies.len(), 1);
    let balcony = &balconies[0];
    assert_eq!(balcony.kind, BalconyKind::Slab);
    assert!((balcony.offset - 10.0).abs() < 1e-3);
    assert!(
        (balcony.width - (4.0 + 2.0 * PAST_DOOR)).abs() < 1e-3,
        "{}",
        balcony.width
    );
    assert_eq!(
        app.world.get(balcony.id).unwrap().name(),
        super::balconies::kind_label(BalconyKind::Slab)
    );
}

#[test]
fn away_from_a_door_or_on_the_ground_floor_the_ghost_says_what_to_do() {
    let mut app = EditorApp::new(None);
    let (house, up, wall, _) = house(&mut app);
    let away = reason(&app, up, wall, 4.0, None).expect("blocked away from a door");
    assert!(away.contains("door"), "{away}");
    let ground_wall = app
        .world
        .get(house)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
        .unwrap();
    let ground = reason(&app, house, ground_wall, 10.0, None).expect("blocked on the ground");
    assert!(ground.contains("upper floor"), "{ground}");
}

#[test]
fn switching_selected_balconies_kind_is_one_undo_step() {
    let mut app = EditorApp::new(None);
    let (_, up, wall, door) = house(&mut app);
    app.plan_action(PlanAction::AddBalcony {
        plan: up,
        wall,
        offset: 10.0,
        door: Some(door),
    });
    app.history.seal();
    let id = Plan::of(&app.world, up).unwrap().balconies[0].id;
    app.selection = vec![id];
    app.do_balcony_ask(BalconyAsk::Kind(BalconyKind::Juliet));
    let kind = |app: &EditorApp| Plan::of(&app.world, up).unwrap().balconies[0].kind;
    assert_eq!(kind(&app), BalconyKind::Juliet);
    app.undo();
    assert_eq!(kind(&app), BalconyKind::Slab);
}

#[test]
fn a_pointer_on_the_wall_beside_a_door_takes_that_door() {
    use crate::viewport::floor_plan::door_at;
    let mut app = EditorApp::new(None);
    let (_, up, wall, door) = house(&mut app);
    let plan = Plan::of(&app.world, up).unwrap();
    // The door's hole runs 8 to 12 along the wall.
    for along in [10.0, 12.0, 14.5, 5.5] {
        assert_eq!(
            door_at(&plan, wall, along).map(|(id, _)| id),
            Some(door),
            "at {along}"
        );
        let (_, middle) = door_at(&plan, wall, along).unwrap();
        assert!((middle - 10.0).abs() < 1e-3, "{middle}");
    }
    for along in [15.5, 4.0] {
        assert_eq!(door_at(&plan, wall, along), None, "at {along}");
    }
}

#[test]
fn on_an_upstairs_window_the_ghost_says_to_make_it_a_door() {
    let mut app = EditorApp::new(None);
    let (_, up, wall, _) = house(&mut app);
    app.plan_action(PlanAction::AddOpening {
        plan: up,
        wall,
        kind: OpeningKind::Window,
        offset: 3.0,
    });
    app.history.seal();
    let window = reason(&app, up, wall, 3.0, None).expect("blocked on a window");
    assert!(
        window.contains("set its Kind to Door and Above floor to 0"),
        "{window}"
    );
}
