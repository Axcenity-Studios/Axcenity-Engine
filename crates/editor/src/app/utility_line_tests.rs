//! The Utility line tool: runs laid along existing roads on the side the
//! mouse was on, flipped with their handle, each one undo step.

use crate::viewport::utility_line::UtilityLineAction;
use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::*;

fn ground(app: &mut EditorApp) {
    let plate = app.world.create(ClassName::Part).unwrap();
    for (property, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
        ("Size", Value::Vector3(Vector3::new(1024.0, 1.0, 1024.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(plate, property, value).unwrap();
    }
    let workspace = app.world.workspace();
    app.world.set_parent(plate, Some(workspace)).unwrap();
}

fn pole_zs(app: &EditorApp, road: InstanceId) -> Vec<f32> {
    app.world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| app.world.get(id))
        .filter(|i| i.class() == ClassName::StreetFixture)
        .filter_map(|i| i.property("Position").and_then(Value::as_vector3))
        .map(|p| p.z)
        .collect()
}

#[test]
fn a_utility_line_puts_poles_on_the_side_it_was_drawn_along_and_flips() {
    let mut app = EditorApp::new(None);
    ground(&mut app);
    // A road without poles, drawn west to east.
    let road = app
        .draw_road(
            PathPreset::Road,
            &[Vec3::new(-300.0, 0.0, 0.0), Vec3::new(300.0, 0.0, 0.0)],
        )
        .unwrap();
    app.generate_frame();
    assert!(pole_zs(&app, road).is_empty());
    app.history.seal();

    // Its south side (+Z, its right going east), not the north side
    // poles pick by themselves.
    app.toggle_utility_line();
    assert!(app.utility_line.is_some());
    app.utility_line_action(UtilityLineAction::Run(vec![(road, 0)]));
    let zs = pole_zs(&app, road);
    assert!(zs.len() >= 4, "{zs:?}");
    assert!(zs.iter().all(|&z| z > 10.0), "{zs:?}");
    // Its handle stands on that side.
    let handle = super::utility_line::handle_of(&app.world, road).unwrap();
    assert!(handle.z > 10.0, "{handle:?}");

    // The handle puts them on the north side.
    app.history.seal();
    app.utility_line_action(UtilityLineAction::Flip(road));
    let zs = pole_zs(&app, road);
    assert!(zs.iter().all(|&z| z < -10.0), "{zs:?}");
    let handle = super::utility_line::handle_of(&app.world, road).unwrap();
    assert!(handle.z < -10.0, "{handle:?}");

    // Each was one step: undone, the road has no poles again.
    app.undo();
    app.generate_frame();
    assert!(pole_zs(&app, road).iter().all(|&z| z > 10.0));
    app.undo();
    app.generate_frame();
    assert!(pole_zs(&app, road).is_empty());

    app.utility_line_action(UtilityLineAction::Stop);
    assert!(app.utility_line.is_none());
}

#[test]
fn the_mouse_points_at_the_side_of_the_road_it_is_over() {
    use crate::screen::Screen;
    use crate::viewport::utility_line::{RoadSide, side_at};
    use eframe::egui;
    let road = EditorApp::new(None).world.workspace();
    let roads = [RoadSide {
        road,
        line: vec![Vec3::new(-100.0, 0.0, 0.0), Vec3::new(100.0, 0.0, 0.0)],
        half_width: 15.0,
        poles: None,
    }];
    // Looking straight down on it from above.
    let camera = axcenity_render::Camera {
        position: Vec3::new(0.0, 200.0, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    };
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 800.0));
    let screen = Screen::new(camera, rect);
    let at = |p: Vec3| screen.point(p).unwrap();
    // +Z is its right going east (0), -Z its left (1).
    assert_eq!(
        side_at(&screen, &roads, at(Vec3::new(10.0, 0.0, 12.0))),
        Some((road, 0))
    );
    assert_eq!(
        side_at(&screen, &roads, at(Vec3::new(-30.0, 0.0, -20.0))),
        Some((road, 1))
    );
    // Far off it, nothing.
    assert_eq!(
        side_at(&screen, &roads, at(Vec3::new(0.0, 0.0, 90.0))),
        None
    );
}
