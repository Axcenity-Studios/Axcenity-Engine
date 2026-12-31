//! Resizing a house by an outside wall (`house_resize.rs`): the wall moves
//! on every floor it lines up with, and windows keep their place along the
//! walls it stretches.

use axcenity_core::{ClassName, InstanceId};
use axcenity_procedural::floor_plan::{OpeningKind, Plan};
use axcenity_render::glam::Vec2;

use super::plan_drawing_tests::children_of;
use super::tests::inserted;
use super::*;
use crate::viewport::floor_plan::{PlanAction, WallEnd};

/// A 20 by 14 house with a window on its front (the wall from (20, 14)
/// to (0, 14)) at x 15, and a floor above: (ground floor, upper floor).
fn house(app: &mut EditorApp) -> (InstanceId, InstanceId) {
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
    let front = wall_from(app, ground, Vec2::new(20.0, 14.0));
    app.plan_action(PlanAction::AddOpening {
        plan: ground,
        wall: front,
        kind: OpeningKind::Window,
        offset: 5.0,
    });
    app.history.seal();
    app.add_level_above(ground);
    app.history.seal();
    let upper = children_of(app, ground, ClassName::FloorPlan)[0];
    (ground, upper)
}

/// The wall of `plan` that starts at `at`.
fn wall_from(app: &EditorApp, plan: InstanceId, at: Vec2) -> InstanceId {
    let plan = Plan::of(&app.world, plan).unwrap();
    plan.walls
        .iter()
        .find(|w| w.start.distance(at) < 0.01)
        .unwrap()
        .id
}

/// Every wall end of `plan` at `at`.
fn ends_at(app: &EditorApp, plan: InstanceId, at: Vec2) -> Vec<WallEnd> {
    let plan = Plan::of(&app.world, plan).unwrap();
    plan.walls
        .iter()
        .flat_map(|w| [((w.id, true), w.start), ((w.id, false), w.end)])
        .filter(|(_, p)| p.distance(at) < 0.01)
        .map(|(end, _)| end)
        .collect()
}

/// Drags `plan`'s right wall (x 20) out to x `to`, in a few frames as the
/// Edge drag sends them, as one step.
fn drag_right_wall(app: &mut EditorApp, plan: InstanceId, to: f32) {
    let (low, high) = (
        ends_at(app, plan, Vec2::new(20.0, 0.0)),
        ends_at(app, plan, Vec2::new(20.0, 14.0)),
    );
    for step in 1..=4 {
        let x = 20.0 + (to - 20.0) * step as f32 / 4.0;
        let mut moves: Vec<(WallEnd, Vec2)> = low.iter().map(|&e| (e, Vec2::new(x, 0.0))).collect();
        moves.extend(high.iter().map(|&e| (e, Vec2::new(x, 14.0))));
        app.plan_action(PlanAction::SetEnds(moves));
    }
    app.history.seal();
}

/// The x the windows of `plan` stand at.
fn windows_x(app: &EditorApp, plan: InstanceId) -> Vec<f32> {
    let drawn = Plan::of(&app.world, plan).unwrap();
    drawn
        .openings
        .iter()
        .map(|o| {
            let wall = drawn.walls.iter().find(|w| Some(w.id) == o.wall).unwrap();
            (wall.start + (wall.end - wall.start).normalize() * o.offset).x
        })
        .collect()
}

fn right_walls_x(app: &EditorApp, plan: InstanceId) -> Vec<f32> {
    let drawn = Plan::of(&app.world, plan).unwrap();
    drawn
        .walls
        .iter()
        .filter(|w| (w.start.x - w.end.x).abs() < 0.01 && w.start.x > 1.0)
        .map(|w| w.start.x)
        .collect()
}

#[test]
fn dragging_an_outside_wall_moves_it_on_every_floor_and_windows_stay_put() {
    let mut app = EditorApp::new(None);
    let (ground, upper) = house(&mut app);
    assert_eq!(windows_x(&app, ground), vec![15.0]);
    assert_eq!(windows_x(&app, upper), vec![15.0]);

    drag_right_wall(&mut app, ground, 25.0);
    assert_eq!(right_walls_x(&app, ground), vec![25.0]);
    assert_eq!(
        right_walls_x(&app, upper),
        vec![25.0],
        "the upper floor goes along"
    );
    // Before, the front wall's Start moved out with the corner and its
    // window went 5 to the right with it.
    assert_eq!(windows_x(&app, ground), vec![15.0]);
    assert_eq!(windows_x(&app, upper), vec![15.0]);

    // One step undoes it on both floors.
    app.undo();
    assert_eq!(right_walls_x(&app, ground), vec![20.0]);
    assert_eq!(right_walls_x(&app, upper), vec![20.0]);
    assert_eq!(windows_x(&app, upper), vec![15.0]);

    // From the upper floor, the ground floor goes along too.
    drag_right_wall(&mut app, upper, 23.0);
    assert_eq!(right_walls_x(&app, ground), vec![23.0]);
    assert_eq!(right_walls_x(&app, upper), vec![23.0]);
}

#[test]
fn with_every_floor_off_only_the_edited_floor_changes() {
    let mut app = EditorApp::new(None);
    let (ground, upper) = house(&mut app);
    app.viewport.plan.every_floor = false;
    drag_right_wall(&mut app, ground, 25.0);
    assert_eq!(right_walls_x(&app, ground), vec![25.0]);
    assert_eq!(right_walls_x(&app, upper), vec![20.0]);
    assert_eq!(windows_x(&app, ground), vec![15.0]);
}

#[test]
fn an_inside_wall_moves_on_its_own_floor_only() {
    let mut app = EditorApp::new(None);
    let ground = inserted(&mut app, Insertable::FloorPlan, None);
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
    app.plan_action(PlanAction::AddWalls {
        plan: ground,
        corners: vec![Vec2::new(10.0, 0.0), Vec2::new(10.0, 14.0)],
        closed: false,
    });
    app.history.seal();
    app.add_level_above(ground);
    app.history.seal();
    let upper = children_of(&app, ground, ClassName::FloorPlan)[0];
    let inside = |app: &EditorApp, plan| {
        Plan::of(&app.world, plan)
            .unwrap()
            .walls
            .iter()
            .filter(|w| {
                w.start.y.abs() < 0.01 && w.end.y > 13.0 && w.start.x > 1.0 && w.start.x < 19.0
            })
            .map(|w| w.start.x)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        inside(&app, upper),
        vec![10.0],
        "Add Level copies the inside wall"
    );
    let wall = Plan::of(&app.world, ground)
        .unwrap()
        .walls
        .iter()
        .find(|w| (w.start.x - 10.0).abs() < 0.01 && (w.end.x - 10.0).abs() < 0.01)
        .unwrap()
        .id;
    app.plan_action(PlanAction::SetEnds(vec![
        ((wall, true), Vec2::new(12.0, 0.0)),
        ((wall, false), Vec2::new(12.0, 14.0)),
    ]));
    app.history.seal();
    assert_eq!(inside(&app, ground), vec![12.0]);
    assert_eq!(inside(&app, upper), vec![10.0]);
}
