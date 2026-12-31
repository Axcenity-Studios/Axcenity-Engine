//! A room drawn onto a house (`house_rooms.rs`): it shares the house's
//! wall, becomes a room of the plan, is offered a way through, and beside
//! a floor above gets a roof of its own.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_procedural::floor_plan::{OpeningKind, Plan};
use axcenity_render::glam::Vec2;

use super::house_rooms::unshared;
use super::plan_drawing_tests::children_of;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::PlanAction;

fn rectangle(app: &mut EditorApp, plan: InstanceId, from: Vec2, to: Vec2) {
    app.plan_action(PlanAction::AddWalls {
        plan,
        corners: vec![from, Vec2::new(to.x, from.y), to, Vec2::new(from.x, to.y)],
        closed: true,
    });
    app.history.seal();
}

/// A 20 by 14 house, with a floor above when `storeys` is 2.
fn house(app: &mut EditorApp, storeys: usize) -> InstanceId {
    let ground = inserted(app, Insertable::FloorPlan, None);
    rectangle(app, ground, Vec2::ZERO, Vec2::new(20.0, 14.0));
    if storeys == 2 {
        app.add_level_above(ground);
        app.history.seal();
    }
    ground
}

/// The walls of `plan` lying along the house's back (y 0) between x 0 and
/// 10.
fn walls_along_the_back(app: &EditorApp, plan: InstanceId) -> usize {
    Plan::of(&app.world, plan)
        .unwrap()
        .walls
        .iter()
        .filter(|w| w.start.y.abs() < 0.01 && w.end.y.abs() < 0.01)
        .filter(|w| w.start.x.min(w.end.x) < 10.0 && w.start.x.max(w.end.x) > 0.0)
        .count()
}

#[test]
fn a_side_along_a_wall_is_left_out_and_the_rest_kept() {
    let mut app = EditorApp::new(None);
    let ground = house(&mut app, 1);
    let drawn = Plan::of(&app.world, ground).unwrap();
    // Along the back from x -5 to 10: 0..10 lies along the house's wall.
    let (pieces, shared) = unshared(&drawn, Vec2::new(-5.0, 0.0), Vec2::new(10.0, 0.0));
    assert_eq!(pieces.len(), 1);
    assert!(pieces[0].0.distance(Vec2::new(-5.0, 0.0)) < 0.01);
    assert!(pieces[0].1.distance(Vec2::new(0.0, 0.0)) < 0.01);
    assert_eq!(shared.len(), 1);
    assert!((shared[0].middle - 5.0).abs() < 0.01);
    assert!((shared[0].length - 10.0).abs() < 0.01);
    // Away from every wall: all of it.
    let (pieces, shared) = unshared(&drawn, Vec2::new(0.0, -9.0), Vec2::new(10.0, -9.0));
    assert_eq!((pieces.len(), shared.len()), (1, 0));
}

#[test]
fn a_room_drawn_onto_a_two_storey_house_shares_its_wall_with_a_roof_of_its_own() {
    let mut app = EditorApp::new(None);
    let ground = house(&mut app, 2);
    app.select_from_viewport(Some(ground));
    let rooms_before = children_of(&app, ground, ClassName::PlanRoom).len();
    rectangle(&mut app, ground, Vec2::new(0.0, 0.0), Vec2::new(10.0, -9.0));
    // Before, a second wall was laid over the house's back wall, and the
    // back room was no room of the plan and had no roof.
    assert_eq!(walls_along_the_back(&app, ground), 1, "one wall, shared");
    let rooms = children_of(&app, ground, ClassName::PlanRoom);
    assert_eq!(rooms.len(), rooms_before + 1);
    let new_room = *rooms.last().unwrap();
    let Some(Value::Instance(Some(roof))) = app.world.get(new_room).unwrap().property("Roof")
    else {
        panic!("the new room has a roof of its own");
    };
    assert_eq!(app.world.get(*roof).unwrap().class(), ClassName::PlanRoof);
    assert_eq!(app.world.get(*roof).unwrap().parent(), Some(ground));
    // A way through is offered, in the middle of what they share.
    let Some(crate::toast::OfferAction::Doorway { plan, wall, offset }) =
        app.toasts.offer.as_ref().map(|o| o.action)
    else {
        panic!("{:?}", app.toasts.offer);
    };
    assert_eq!(plan, ground);
    assert!((offset - 5.0).abs() < 0.01, "{offset}");
    app.take_doorway_offer(plan, wall, offset);
    let drawn = Plan::of(&app.world, ground).unwrap();
    assert!(
        drawn
            .openings
            .iter()
            .any(|o| o.wall == Some(wall) && o.kind == OpeningKind::Opening)
    );
    assert!(app.toasts.offer.is_none());
}

#[test]
fn a_room_drawn_onto_a_one_storey_house_shares_its_wall_under_the_house_roof() {
    let mut app = EditorApp::new(None);
    let ground = house(&mut app, 1);
    rectangle(&mut app, ground, Vec2::new(0.0, 0.0), Vec2::new(10.0, -9.0));
    assert_eq!(walls_along_the_back(&app, ground), 1);
    let rooms = children_of(&app, ground, ClassName::PlanRoom);
    assert_eq!(rooms.len(), 2);
    // No roof of its own: a roof over the house covers it with the rest.
    assert!(children_of(&app, ground, ClassName::PlanRoof).is_empty());
    assert!(matches!(
        app.toasts.offer.as_ref().map(|o| o.action),
        Some(crate::toast::OfferAction::Doorway { .. })
    ));
}

#[test]
fn a_first_room_on_an_empty_plan_is_offered_nothing() {
    let mut app = EditorApp::new(None);
    let _ = house(&mut app, 1);
    assert!(app.toasts.offer.is_none());
}
