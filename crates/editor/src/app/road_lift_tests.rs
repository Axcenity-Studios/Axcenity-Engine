//! Changing a placed road point's height (`app/road_ground.rs`): its
//! handle, dragged, lifts it on whole road Steps over the ground, and a
//! raised point dragged across the land keeps its height over it.

use axcenity_core::spline::Elevation;
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::road_panel::{RAISE_STEP, RoadDrawSettings};
use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::SplineAction;

/// A Street along Z at X = 0 across `sloped_ground`'s slope, its points.
fn road(app: &mut EditorApp, terrain: InstanceId) -> Vec<InstanceId> {
    let line: Vec<Vec3> = [-90.0, 0.0, 90.0]
        .iter()
        .map(|&z| Vec3::new(0.0, ground_at(app, terrain, 0.0, z), z))
        .collect();
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    app.history.seal();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    crate::splines::points(&app.world, spline)
}

fn at(app: &EditorApp, point: InstanceId) -> Vec3 {
    let v = app
        .world
        .get(point)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    Vec3::new(v.x, v.y, v.z)
}

/// How high `point` stands over the ground, as Page Up reads it.
fn over(app: &EditorApp, point: InstanceId) -> f32 {
    let path = app.roads_changed_by(point)[0];
    app.point_over_ground(path, point).unwrap_or(0.0)
}

fn ground_point(app: &mut EditorApp, point: InstanceId) {
    let _ = app.world.set_property(
        point,
        "Elevation",
        super::point_keys::elevation_value(Elevation::Ground),
    );
    app.history.seal();
}

#[test]
fn a_road_points_height_handle_lifts_it_on_whole_steps_over_the_ground_in_one_step() {
    let (mut app, terrain) = sloped_ground();
    let points = road(&mut app, terrain);
    let middle = points[1];
    ground_point(&mut app, middle);
    let was = at(&app, middle);
    let label = app.history.undo_label().map(str::to_owned);
    // Selected, the point shows its handle, on the ground.
    app.spline_action(SplineAction::Pick(middle));
    let handle = app.road_lift_handle().expect("a handle on the point");
    assert_eq!(handle.point, middle);
    assert_eq!(handle.label, crate::viewport::road::raise_text(0.0));
    // Lifted a little over two steps: two steps up, Automatic now, and
    // the handle says how high.
    let step = RAISE_STEP as f32;
    let ground = was.y;
    app.spline_action(SplineAction::Lift {
        point: middle,
        y: ground + 2.3 * step,
    });
    assert_eq!(Elevation::of(&app.world, middle), Elevation::Automatic);
    assert!(
        (over(&app, middle) - 2.0 * step).abs() < 0.01,
        "{}",
        over(&app, middle)
    );
    let shown = app.road_lift_handle().unwrap().label;
    assert!(shown.starts_with('+'), "{shown}");
    let (x, z) = (at(&app, middle).x, at(&app, middle).z);
    assert_eq!((x, z), (was.x, was.z), "it only goes up");
    let check = app
        .viewport
        .road_reshaping
        .clone()
        .expect("checked as it's lifted");
    assert!(check.blocked.is_none(), "{check:?}");
    // Let go: one undo step, which puts it back.
    app.spline_action(SplineAction::Moved(middle));
    app.history.seal();
    assert_ne!(app.history.undo_label().map(str::to_owned), label);
    app.undo();
    assert_eq!(at(&app, middle), was);
}

#[test]
fn a_raised_road_point_dragged_over_the_land_keeps_its_height_over_it() {
    let (mut app, terrain) = sloped_ground();
    let points = road(&mut app, terrain);
    let middle = points[1];
    // Raised 6 over the ground, as Page Up leaves it.
    let raised = at(&app, middle) + Vec3::Y * 6.0;
    let _ = app.world.set_property(
        middle,
        "Elevation",
        super::point_keys::elevation_value(Elevation::Automatic),
    );
    let _ = app.world.set_property(
        middle,
        "Position",
        Value::Vector3(axcenity_core::Vector3::new(raised.x, raised.y, raised.z)),
    );
    app.history.seal();
    assert!((over(&app, middle) - 6.0).abs() < 0.05);
    // Dragged 30 uphill, the mouse on the ground there: it stays 6 over
    // that ground rather than dropping onto it.
    app.spline_action(SplineAction::Pick(middle));
    let to = Vec3::new(30.0, ground_at(&app, terrain, 30.0, 0.0), 0.0);
    app.spline_action(SplineAction::Move { point: middle, to });
    let now = over(&app, middle);
    assert!((now - 6.0).abs() < 0.05, "{now} over the ground");
    assert!(at(&app, middle).y > to.y + 5.0);
    // Let go, it stays where it was dragged (its new ground laid round it).
    let held = at(&app, middle);
    app.spline_action(SplineAction::Moved(middle));
    assert_eq!(at(&app, middle), held);
    // One on the ground goes onto the ground, as before.
    ground_point(&mut app, points[2]);
    app.spline_action(SplineAction::Pick(points[2]));
    let to = Vec3::new(20.0, ground_at(&app, terrain, 20.0, 90.0), 90.0);
    app.spline_action(SplineAction::Move {
        point: points[2],
        to,
    });
    assert!((at(&app, points[2]).y - to.y).abs() < 0.01);
    app.spline_action(SplineAction::Moved(points[2]));
}

#[test]
fn the_next_points_height_dragged_while_drawing_goes_to_the_nearest_step() {
    let mut draw = RoadDrawSettings::default();
    let step = draw.raise_step;
    assert_eq!(draw.elevation, Elevation::Automatic);
    draw.raise_to(4.4 * step);
    assert!((draw.raise - 4.0 * step).abs() < 1e-9);
    draw.raise_to(-1.6 * step);
    assert!((draw.raise + 2.0 * step).abs() < 1e-9);
    draw.raise_to(0.2 * step);
    assert_eq!(draw.raise, 0.0);
    // On the ground: always on it.
    draw.elevation = Elevation::Ground;
    draw.raise_to(3.0 * step);
    assert_eq!(draw.raise, 0.0);
}
