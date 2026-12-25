//! Selecting a road's stretches and the segment bar's Curve, Straight and
//! Break segment (`app/road_segments.rs`).

use axcenity_procedural::PathPreset;
use axcenity_render::glam::{Vec2, Vec3};

use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::SplineAction;

/// A Street through `plan` (X, Z), on the ground, its Spline's points.
fn road(
    app: &mut EditorApp,
    terrain: InstanceId,
    plan: &[(f32, f32)],
) -> (InstanceId, Vec<InstanceId>) {
    let line: Vec<Vec3> = plan
        .iter()
        .map(|&(x, z)| Vec3::new(x, ground_at(app, terrain, x, z), z))
        .collect();
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    app.history.seal();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    app.select_from_viewport(Some(path));
    (spline, crate::splines::points(&app.world, spline))
}

/// The most the stretch from `start` strays from the line between its ends,
/// seen from above.
fn off_chord(app: &EditorApp, start: InstanceId) -> f32 {
    let line = crate::splines::stretch_line(&app.world, start);
    let (a, b) = (line[0], line[line.len() - 1]);
    let (a, b) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
    line.iter()
        .map(|p| {
            let p = Vec2::new(p.x, p.z);
            (p - a).perp_dot((b - a).normalize()).abs()
        })
        .fold(0.0, f32::max)
}

fn straight(app: &EditorApp, point: InstanceId) -> bool {
    app.world.get(point).unwrap().property("Straight") == Some(&Value::Bool(true))
}

#[test]
fn a_click_selects_a_stretch_and_shift_or_ctrl_adds_or_takes_one_away() {
    let (mut app, terrain) = sloped_ground();
    let (spline, points) = road(
        &mut app,
        terrain,
        &[(0.0, -60.0), (15.0, -20.0), (0.0, 20.0), (15.0, 60.0)],
    );
    let live = |app: &EditorApp| app.live_segments(Some(spline));
    app.spline_action(SplineAction::Segment {
        start: points[0],
        add: false,
    });
    assert_eq!(live(&app), vec![points[0]]);
    app.spline_action(SplineAction::Segment {
        start: points[2],
        add: true,
    });
    assert_eq!(live(&app), vec![points[0], points[2]]);
    app.spline_action(SplineAction::Segment {
        start: points[0],
        add: true,
    });
    assert_eq!(live(&app), vec![points[2]]);
    app.spline_action(SplineAction::Segment {
        start: points[1],
        add: false,
    });
    assert_eq!(live(&app), vec![points[1]]);
    // A point picked puts the stretches down.
    app.spline_action(SplineAction::Pick(points[1]));
    assert!(live(&app).is_empty());
}

#[test]
fn straight_runs_a_stretch_on_its_chord_and_curve_bends_it_back_each_one_step() {
    let (mut app, terrain) = sloped_ground();
    let (_, points) = road(
        &mut app,
        terrain,
        &[(0.0, -60.0), (10.0, -20.0), (10.0, 20.0), (0.0, 60.0)],
    );
    let bent = off_chord(&app, points[1]);
    assert!(bent > 0.5, "a curve to begin with: {bent}");
    app.spline_action(SplineAction::Segment {
        start: points[1],
        add: false,
    });
    app.spline_action(SplineAction::Straighten(true));
    assert!(straight(&app, points[1]));
    let now = off_chord(&app, points[1]);
    assert!(now < 0.05, "straight: {now} off its chord");
    assert_eq!(app.history.undo_label(), Some("Make segment straight"));
    app.spline_action(SplineAction::Straighten(false));
    assert!(!straight(&app, points[1]));
    app.undo();
    assert!(straight(&app, points[1]));
    app.undo();
    assert!(!straight(&app, points[1]));
}

#[test]
fn two_straights_meeting_at_a_corner_are_refused_and_nothing_changes() {
    let (mut app, terrain) = sloped_ground();
    let (_, points) = road(&mut app, terrain, &[(0.0, -60.0), (0.0, 0.0), (40.0, 0.0)]);
    let label = app.history.undo_label().map(str::to_owned);
    app.spline_action(SplineAction::Segment {
        start: points[0],
        add: false,
    });
    app.spline_action(SplineAction::Segment {
        start: points[1],
        add: true,
    });
    app.spline_action(SplineAction::Straighten(true));
    assert!(!straight(&app, points[0]) && !straight(&app, points[1]));
    assert_eq!(app.history.undo_label().map(str::to_owned), label);
}

#[test]
fn break_segment_splits_a_road_in_two_each_with_its_settings_in_one_step() {
    let (mut app, terrain) = sloped_ground();
    let (spline, points) = road(
        &mut app,
        terrain,
        &[(0.0, -60.0), (15.0, -20.0), (0.0, 20.0), (15.0, 60.0)],
    );
    let roads = |app: &EditorApp| {
        crate::splines::splines(&app.world)
            .into_iter()
            .filter(|&s| crate::splines::is_road(&app.world, s))
            .map(|s| crate::splines::points(&app.world, s).len())
            .collect::<Vec<_>>()
    };
    app.spline_action(SplineAction::Segment {
        start: points[1],
        add: false,
    });
    app.spline_action(SplineAction::Break);
    assert_eq!(roads(&app), vec![2, 2]);
    assert_eq!(
        crate::splines::points(&app.world, spline),
        points[..2].to_vec()
    );
    assert_eq!(app.history.undo_label(), Some("Break segment"));
    // Each part is a Street that lays its road.
    app.generate_frame();
    for s in crate::splines::splines(&app.world) {
        let path = app
            .world
            .get(s)
            .unwrap()
            .children()
            .iter()
            .copied()
            .find(|&c| app.world.get(c).unwrap().class() == ClassName::TerrainPath)
            .unwrap();
        assert_eq!(
            PathPreset::of(app.world.get(path).unwrap()),
            Some(PathPreset::Street)
        );
        assert!(!axcenity_core::spline::made_children(&app.world, path).is_empty());
    }
    app.undo();
    assert_eq!(roads(&app), vec![4]);
    // Breaking an end stretch leaves the rest; the lone end point goes.
    app.spline_action(SplineAction::Segment {
        start: points[2],
        add: false,
    });
    app.spline_action(SplineAction::Break);
    assert_eq!(roads(&app), vec![3]);
}
