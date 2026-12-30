//! Joining two roads' ends (Paul 2026-12-30, "connect two existing points
//! together"): one end dragged onto the other's (`app/road_join_drag.rs`),
//! or the gap button "Join these two roads", as tracks have; and a point
//! on the ground stays on it as it's dragged.

use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::SplineAction;

/// A road of `preset` along Z at X = `x` from Z = `from` to `to`, on the
/// land (level along Z).
fn road_along(
    app: &mut EditorApp,
    terrain: InstanceId,
    preset: PathPreset,
    x: f32,
    (from, to): (f32, f32),
) -> (InstanceId, InstanceId) {
    let y = ground_at(app, terrain, x, 120.0);
    let line = [Vec3::new(x, y, from), Vec3::new(x, y, to)];
    let path = app.draw_road(preset, &line).expect("a road");
    let spline = app.world.get(path).unwrap().parent().unwrap();
    app.history.seal();
    (path, spline)
}

fn at(app: &EditorApp, point: InstanceId) -> Vec3 {
    let p = app
        .world
        .get(point)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap();
    Vec3::new(p.x, p.y, p.z)
}

fn roads(app: &EditorApp) -> usize {
    app.world
        .all_below(app.world.workspace(), |class| {
            class == ClassName::TerrainPath
        })
        .len()
}

#[test]
fn a_road_end_dragged_onto_another_roads_end_joins_them_in_one_step() {
    let (mut app, terrain) = sloped_ground();
    let (path, spline) = road_along(&mut app, terrain, PathPreset::Street, 0.0, (-80.0, -20.0));
    let (_, other) = road_along(&mut app, terrain, PathPreset::Street, 0.0, (25.0, 85.0));
    // A Footpath's end isn't offered: two kinds meet at a junction.
    road_along(&mut app, terrain, PathPreset::Footpath, 30.0, (-10.0, 10.0));
    app.finish_roads();
    let other_name = app.world.get(other).unwrap().name().to_owned();
    let end = *crate::splines::points(&app.world, spline).last().unwrap();
    let theirs = crate::splines::points(&app.world, other)[0];
    let target = at(&app, theirs);

    app.select_from_viewport(Some(end));
    app.spline_action(SplineAction::Pick(end));
    // Its rings: the other Street's two ends, not the Footpath's.
    let rings = app.road_join_ends();
    assert_eq!(rings.len(), 2, "{rings:?}");
    assert!(rings.iter().any(|r| r.distance(target) < 1e-3));
    // Halfway, it's on the ground; snapped onto the end, it says so.
    app.spline_action(SplineAction::Move {
        point: end,
        to: Vec3::new(0.0, target.y, 0.0),
    });
    assert_ne!(
        app.road_lift_handle().unwrap().label,
        format!("Let go to join {other_name}")
    );
    app.spline_action(SplineAction::Move {
        point: end,
        to: target,
    });
    assert_eq!(
        app.road_lift_handle().unwrap().label,
        format!("Let go to join {other_name}")
    );
    let steps = app.history.undo_labels().len();
    app.spline_action(SplineAction::Moved(end));
    app.finish_roads();

    assert_eq!(
        roads(&app),
        2,
        "the Streets are one road (and the Footpath)"
    );
    assert!(
        app.world.get(other).is_none(),
        "the other Street's Spline went"
    );
    let points = crate::splines::points(&app.world, spline);
    assert_eq!(points.len(), 3, "one point where they joined");
    assert!(at(&app, points[1]).distance(target) < 1e-3);
    assert!((at(&app, points[2]).z - 85.0).abs() < 1e-3);
    assert_eq!(app.history.undo_labels().len(), steps + 1, "one step");
    assert_eq!(app.history.undo_label(), Some("Join roads"));
    assert_eq!(app.world.get(path).unwrap().parent(), Some(spline));
    app.undo();
    app.finish_roads();
    assert_eq!(roads(&app), 3, "undo makes them two again");
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);
}

#[test]
fn two_road_ends_left_apart_get_a_join_button_that_makes_them_one_road() {
    let (mut app, terrain) = sloped_ground();
    let (path, spline) = road_along(&mut app, terrain, PathPreset::Street, 0.0, (-80.0, -20.0));
    let (_, other) = road_along(&mut app, terrain, PathPreset::Street, 0.0, (-5.0, 60.0));
    app.finish_roads();
    app.select_from_viewport(Some(path));
    let join = app.track_join_offer().expect("a join offered at the gap");
    assert!(!join.railway(&app.world));
    assert!(app.join_track_pair(join));
    app.finish_roads();
    assert!(app.world.get(other).is_none());
    assert_eq!(crate::splines::points(&app.world, spline).len(), 3);
    assert_eq!(app.history.undo_label(), Some("Join roads"));
}

#[test]
fn a_point_on_the_ground_stays_on_it_as_it_is_dragged_over_bumps() {
    // Paul's picture: an end dragged across open ground read "-1.19 under
    // the ground", as it went onto the bumps under the mouse.
    let (mut app, terrain) = sloped_ground();
    let (path, spline) = road_along(&mut app, terrain, PathPreset::Street, 0.0, (-60.0, 0.0));
    app.finish_roads();
    let end = *crate::splines::points(&app.world, spline).last().unwrap();
    app.select_from_viewport(Some(end));
    app.spline_action(SplineAction::Pick(end));
    for x in [10.0_f32, 20.0, 30.0] {
        let y = ground_at(&app, terrain, x, 0.0);
        app.spline_action(SplineAction::Move {
            point: end,
            to: Vec3::new(x, y - 1.19, 0.0),
        });
        let over = app.point_over_ground(path, end).expect("over the ground");
        assert!(over.abs() < 1e-2, "at {x}: {over}");
        assert_eq!(app.road_lift_handle().unwrap().label, "On the ground");
    }
    app.spline_action(SplineAction::Moved(end));
}
