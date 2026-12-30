//! The ground a road leaves when it changes rather than goes away
//! (`app/road_changes.rs`): made another kind, narrower, or set lower in
//! Properties, it leaves the ground as the road drawn so from the start
//! would, in the same undo step as the change.

use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::properties::Edit;

/// A `preset` along Z at X = 0, across `sloped_ground`'s slope, through
/// `rise` over the land at Z -80, -20, 20 and 80.
fn road(
    app: &mut EditorApp,
    terrain: InstanceId,
    preset: PathPreset,
    rise: [f32; 4],
) -> InstanceId {
    let y = ground_at(app, terrain, 0.0, 120.0);
    let line: Vec<Vec3> = [-80.0, -20.0, 20.0, 80.0]
        .into_iter()
        .zip(rise)
        .map(|(z, up)| Vec3::new(0.0, y + up, z))
        .collect();
    let path = app.draw_road(preset, &line).expect("a road");
    app.generate_frame();
    app.history.seal();
    path
}

/// The ground a `preset` drawn so from the start lays.
fn as_if_drawn(preset: PathPreset, rise: [f32; 4], width: Option<f64>) -> EditorApp {
    let (mut app, terrain) = sloped_ground();
    let y = ground_at(&app, terrain, 0.0, 120.0);
    let line: Vec<Vec3> = [-80.0, -20.0, 20.0, 80.0]
        .into_iter()
        .zip(rise)
        .map(|(z, up)| Vec3::new(0.0, y + up, z))
        .collect();
    if let Some(width) = width {
        // Drawn with the Roads panel set this narrow.
        app.road_options = super::road_panel::RoadOptions::of(preset);
        app.road_options.width = width;
    }
    app.draw_road(preset, &line).expect("a road");
    app.generate_frame();
    app
}

/// The most two worlds' ground differs by.
fn most_off(a: &EditorApp, b: &EditorApp, terrain: InstanceId) -> f32 {
    let mut most = 0.0_f32;
    for x in (-100..=100).step_by(2) {
        for z in (-110..=110).step_by(4) {
            let (x, z) = (x as f32, z as f32);
            most = most.max((ground_at(a, terrain, x, z) - ground_at(b, terrain, x, z)).abs());
        }
    }
    most
}

fn points_of(app: &EditorApp, path: InstanceId) -> Vec<InstanceId> {
    let spline = app.world.get(path).unwrap().parent().unwrap();
    crate::splines::points(&app.world, spline)
}

const FLAT: [f32; 4] = [0.0; 4];
const RAISED: [f32; 4] = [0.0, 6.0, 6.0, 0.0];

#[test]
fn a_street_made_a_footpath_gives_back_the_ground_only_the_street_laid() {
    let (mut app, terrain) = sloped_ground();
    let path = road(&mut app, terrain, PathPreset::Street, FLAT);
    let street = app.world.terrain(terrain).unwrap().clone();
    let wide = most_off(
        &app,
        &as_if_drawn(PathPreset::Footpath, FLAT, None),
        terrain,
    );
    assert!(
        wide > 1.0,
        "a Street's bank is wider than a footpath's: {wide}"
    );
    app.set_path_preset(path, PathPreset::Footpath);
    let off = most_off(
        &app,
        &as_if_drawn(PathPreset::Footpath, FLAT, None),
        terrain,
    );
    assert!(off < 0.05, "{off} off a footpath's ground");
    // One undo: the Street and its ground.
    app.undo();
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        street.heights()
    );
}

#[test]
fn a_narrower_width_typed_in_properties_gives_its_edges_back_as_one_step() {
    let (mut app, terrain) = sloped_ground();
    let path = road(&mut app, terrain, PathPreset::Road, FLAT);
    let wide = app.world.terrain(terrain).unwrap().clone();
    // Typed as 1, then 12: one run, laid once it settles.
    app.apply(path, Edit::Property("Width", Value::Number(1.0)));
    app.apply(path, Edit::Property("Width", Value::Number(12.0)));
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        wide.heights(),
        "not yet"
    );
    app.finish_road_edit();
    let off = most_off(
        &app,
        &as_if_drawn(PathPreset::Road, FLAT, Some(12.0)),
        terrain,
    );
    assert!(off < 0.05, "{off} off a 12-wide road's ground");
    assert_eq!(app.history.undo_label(), Some("Change Width of Road"));
    app.undo();
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        wide.heights()
    );
    let width = app
        .world
        .get(path)
        .unwrap()
        .property("Width")
        .unwrap()
        .as_number();
    assert_eq!(width, Some(20.0), "back as drawn");
}

#[test]
fn a_raised_roads_points_lowered_in_properties_take_its_embankment_away() {
    let (mut app, terrain) = sloped_ground();
    let path = road(&mut app, terrain, PathPreset::Road, RAISED);
    let y = ground_at(&app, terrain, 0.0, 120.0);
    for &point in &points_of(&app, path)[1..3] {
        let at = app
            .world
            .get(point)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap();
        app.apply(
            point,
            Edit::Property("Position", Value::Vector3(Vector3::new(at.x, y, at.z))),
        );
        app.history.seal();
    }
    app.finish_road_edit();
    let off = most_off(&app, &as_if_drawn(PathPreset::Road, FLAT, None), terrain);
    assert!(off < 0.05, "{off} of the embankment left");
}

/// Lowered a point at a time by its handles, the embankment's sides go
/// too: they reach farther out than the road's strip and falloff (22
/// units here, against 19), and a strip of the old slope stayed.
#[test]
fn a_raised_road_lowered_a_point_at_a_time_leaves_none_of_its_slopes() {
    let (mut app, terrain) = sloped_ground();
    let path = road(&mut app, terrain, PathPreset::Road, RAISED);
    let y = ground_at(&app, terrain, 0.0, 120.0);
    for &id in &points_of(&app, path)[1..3] {
        let at = app
            .world
            .get(id)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap();
        let parts: crate::gizmo::PartValues = vec![(
            id,
            vec![("Position", Value::Vector3(Vector3::new(at.x, y, at.z)))],
        )];
        assert!(app.drag_point_handles(&parts));
        app.let_go_point_handles();
    }
    let off = most_off(&app, &as_if_drawn(PathPreset::Road, FLAT, None), terrain);
    assert!(off < 0.05, "{off} of the embankment's sides left");
}
