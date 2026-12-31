//! Moving the selected Spline points with the arrow keys
//! (`app/point_keys.rs`).

use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::point_keys::Nudge;
use super::road_panel::RAISE_STEP;
use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::SplineAction;

/// A Street through `plan` (X, Z), on the ground, its Spline's points.
fn road(app: &mut EditorApp, terrain: InstanceId, plan: &[(f32, f32)]) -> Vec<InstanceId> {
    let line: Vec<Vec3> = plan
        .iter()
        .map(|&(x, z)| Vec3::new(x, ground_at(app, terrain, x, z), z))
        .collect();
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    app.history.seal();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    crate::splines::points(&app.world, spline)
}

/// The ground under the road's `point`, as Page Up reads it.
fn under(app: &EditorApp, point: InstanceId) -> f32 {
    use axcenity_procedural::paths;
    let spline = app.world.get(point).unwrap().parent().unwrap();
    let path = app
        .world
        .descendants(spline)
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::TerrainPath)
        .unwrap();
    let settings = paths::PathSettings::of(app.world.get(path).unwrap()).unwrap();
    paths::ground_under_points(&app.world, &settings, spline)
        .into_iter()
        .find(|(id, _)| *id == point)
        .and_then(|(_, g)| g)
        .unwrap()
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

#[test]
fn up_and_down_go_the_way_the_camera_looks_and_left_and_right_across_it() {
    // Looking toward -Z, a little to the right.
    let forward = Vec3::new(0.3, -0.5, -1.0);
    assert_eq!(Nudge::Ahead.way(forward), Vec3::new(0.0, 0.0, -1.0));
    assert_eq!(Nudge::Right.way(forward), Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(Nudge::Left.way(forward), Vec3::new(-1.0, 0.0, 0.0));
    assert_eq!(Nudge::Back.way(forward), Vec3::new(0.0, 0.0, 1.0));
    // Looking along +X.
    let forward = Vec3::new(1.0, -0.8, 0.2);
    assert_eq!(Nudge::Ahead.way(forward), Vec3::new(1.0, 0.0, 0.0));
    assert_eq!(Nudge::Right.way(forward), Vec3::new(0.0, 0.0, 1.0));
    assert_eq!(Nudge::Up.way(forward), Vec3::Y);
    assert_eq!(Nudge::Down.way(forward), -Vec3::Y);
}

#[test]
fn presses_move_the_selected_point_a_step_each_and_are_one_undo_step() {
    let (mut app, terrain) = sloped_ground();
    let points = road(&mut app, terrain, &[(0.0, -60.0), (0.0, 0.0), (0.0, 60.0)]);
    app.viewport
        .look_at(Vec3::new(0.0, 80.0, 80.0), Vec3::new(0.0, 0.0, 0.0));
    app.spline_action(SplineAction::Pick(points[1]));
    assert!(app.has_points_to_nudge());
    let label = app.history.undo_label().map(str::to_owned);
    let start = at(&app, points[1]);
    app.snap.move_on = true;
    app.snap.move_step = 2.0;
    for _ in 0..3 {
        app.nudge_points(Nudge::Right);
    }
    app.nudge_points(Nudge::Ahead);
    let moved = at(&app, points[1]) - start;
    assert!(
        (moved - Vec3::new(6.0, 0.0, -2.0)).length() < 1e-4,
        "{moved}"
    );
    // Nothing is a step until the keys stop.
    assert_eq!(app.history.undo_label().map(str::to_owned), label);
    app.finish_point_nudge();
    let name = app.world.get(points[1]).unwrap().name().to_owned();
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Move {name}").as_str())
    );
    app.undo();
    assert!((at(&app, points[1]) - start).length() < 1e-4);
    // With move snapping off, a step is a unit.
    app.snap.move_on = false;
    app.nudge_points(Nudge::Back);
    app.finish_point_nudge();
    assert!((at(&app, points[1]) - start - Vec3::new(0.0, 0.0, 1.0)).length() < 1e-4);
}

#[test]
fn the_keys_leave_a_selected_point_alone_while_a_road_is_being_drawn() {
    // Page Up/Down lift the Draw Road tool's next point instead.
    let (mut app, terrain) = sloped_ground();
    let points = road(&mut app, terrain, &[(0.0, -60.0), (0.0, 0.0), (0.0, 60.0)]);
    app.spline_action(SplineAction::Pick(points[1]));
    assert!(app.has_points_to_nudge());
    app.road_tool = Some(PathPreset::Street);
    assert!(!app.has_points_to_nudge());
}

#[test]
fn a_press_that_would_break_the_road_isnt_made() {
    let (mut app, terrain) = sloped_ground();
    let points = road(&mut app, terrain, &[(0.0, -40.0), (0.0, 0.0), (0.0, 40.0)]);
    app.viewport
        .look_at(Vec3::new(0.0, 80.0, 80.0), Vec3::new(0.0, 0.0, 0.0));
    app.spline_action(SplineAction::Pick(points[1]));
    let start = at(&app, points[1]);
    // So far out the road would fold back on itself at the point.
    app.snap.move_on = true;
    app.snap.move_step = 90.0;
    app.nudge_points(Nudge::Right);
    assert!((at(&app, points[1]) - start).length() < 1e-4);
    app.finish_point_nudge();
    assert!((at(&app, points[1]) - start).length() < 1e-4);
}

#[test]
fn with_stretches_selected_both_ends_of_each_move() {
    let (mut app, terrain) = sloped_ground();
    let points = road(
        &mut app,
        terrain,
        &[(0.0, -60.0), (0.0, -20.0), (0.0, 20.0), (0.0, 60.0)],
    );
    app.viewport
        .look_at(Vec3::new(0.0, 80.0, 80.0), Vec3::new(0.0, 0.0, 0.0));
    app.spline_action(SplineAction::Segment {
        start: points[1],
        add: false,
    });
    let was: Vec<Vec3> = points.iter().map(|&p| at(&app, p)).collect();
    app.snap.move_on = true;
    app.snap.move_step = 1.0;
    app.nudge_points(Nudge::Left);
    app.finish_point_nudge();
    let now: Vec<Vec3> = points.iter().map(|&p| at(&app, p)).collect();
    assert_eq!(now[0], was[0]);
    assert_eq!(now[3], was[3]);
    for k in [1, 2] {
        assert!((now[k] - was[k] - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-4);
    }
    assert_eq!(app.history.undo_label(), Some("Move 2 points"));
}

#[test]
fn the_arrow_keys_in_the_editor_move_the_selected_point_and_settle_into_one_step() {
    let (mut app, terrain) = sloped_ground();
    let points = road(&mut app, terrain, &[(0.0, -60.0), (0.0, 0.0), (0.0, 60.0)]);
    let ctx = crate::theme::test_context();
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let _ = crate::theme::run(&ctx, input, |ui| {
            // As if the Scene view were drawn (it isn't without a GPU).
            app.scene_drawn_pass = Some(crate::theme::frame_number(ui.ctx()));
            app.frame(ui, None);
        });
    };
    let key = |key, pressed| egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for _ in 0..3 {
        frame(&mut app, Vec::new());
    }
    ctx.memory_mut(|memory| memory.stop_text_input());
    app.viewport
        .look_at(Vec3::new(0.0, 80.0, 80.0), Vec3::new(0.0, 0.0, 0.0));
    app.spline_action(SplineAction::Pick(points[1]));
    app.snap.move_on = true;
    app.snap.move_step = 1.0;
    let start = at(&app, points[1]);
    let label = app.history.undo_label().map(str::to_owned);
    for _ in 0..2 {
        frame(
            &mut app,
            vec![
                key(egui::Key::ArrowRight, true),
                key(egui::Key::ArrowRight, false),
            ],
        );
    }
    frame(
        &mut app,
        vec![key(egui::Key::PageUp, true), key(egui::Key::PageUp, false)],
    );
    // Two units right, and up one road Step over the ground under it.
    let moved = at(&app, points[1]) - start;
    assert!(
        (Vec3::new(moved.x, 0.0, moved.z) - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-4,
        "{moved}"
    );
    assert!(
        (at(&app, points[1]).y - under(&app, points[1]) - RAISE_STEP as f32).abs() < 1e-3,
        "{moved}"
    );
    assert_eq!(app.history.undo_label().map(str::to_owned), label);
    std::thread::sleep(super::point_keys::SETTLE);
    frame(&mut app, Vec::new());
    let name = app.world.get(points[1]).unwrap().name().to_owned();
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Move {name}").as_str())
    );
}

#[test]
fn page_up_and_down_raise_a_placed_road_point_by_the_road_step_over_the_ground() {
    let (mut app, terrain) = sloped_ground();
    let points = road(&mut app, terrain, &[(0.0, -90.0), (0.0, 0.0), (0.0, 90.0)]);
    // A road made before Automatic heights (or by a script): on the ground.
    for &point in &points {
        let _ = app.world.set_property(
            point,
            "Elevation",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "RoadElevation".to_owned(),
                item: "Ground".to_owned(),
            }),
        );
    }
    app.history.seal();
    app.spline_action(SplineAction::Pick(points[1]));
    let elevation = |app: &EditorApp| axcenity_core::spline::Elevation::of(&app.world, points[1]);
    let over = |app: &EditorApp| at(app, points[1]).y - under(app, points[1]);
    // Up one step: Automatic now, a step over the ground, a note saying so.
    app.nudge_points(Nudge::Up);
    assert_eq!(elevation(&app), axcenity_core::spline::Elevation::Automatic);
    assert!(
        (over(&app) - RAISE_STEP as f32).abs() < 1e-3,
        "{}",
        over(&app)
    );
    let name = app.world.get(points[1]).unwrap().name().to_owned();
    // Plain Units read as metres, to a tenth (the second town block walk,
    // 2026-12-30, read bare numbers like "+2.857").
    let note = format!("{name}: +1 m over the ground");
    assert!(
        app.toasts.texts().contains(&note.as_str()),
        "{:?}",
        app.toasts.texts()
    );
    // Shift: five steps more, and one note, not one a press.
    app.nudge_points_by(Nudge::Up, true);
    assert!((over(&app) - 6.0 * RAISE_STEP as f32).abs() < 1e-3);
    assert_eq!(
        app.toasts
            .texts()
            .iter()
            .filter(|t| t.starts_with(&name))
            .count(),
        1
    );
    // With a Step of its own, on whole steps of it from the ground: 17.1
    // over is about 4 steps, one down is 3.
    app.road_draw.raise_step = 4.0;
    app.nudge_points(Nudge::Down);
    assert!((over(&app) - 12.0).abs() < 1e-3, "{}", over(&app));
    // One undo step for the run, the point back on the ground.
    app.finish_point_nudge();
    app.undo();
    assert_eq!(elevation(&app), axcenity_core::spline::Elevation::Ground);
    // A point that isn't a road's still moves by the move step.
    let spline = app.world.create(ClassName::Spline).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(spline, Some(workspace)).unwrap();
    let lone = super::splines::new_point(&mut app.world, spline, Vector3::new(500.0, 3.0, 0.0));
    app.world.set_parent(lone, Some(spline)).unwrap();
    app.spline_action(SplineAction::Pick(lone));
    app.snap.move_on = false;
    app.nudge_points(Nudge::Up);
    assert!((at(&app, lone).y - 4.0).abs() < 1e-4);
}

#[test]
fn no_scene_tool_shows_lit_while_a_road_is_being_drawn() {
    // The bar and the ribbon agree: Draw Road is the tool in use, not Select.
    let (mut app, _) = sloped_ground();
    assert!(app.tool_lit(crate::gizmo::Tool::Select));
    app.road_tool = Some(PathPreset::Street);
    assert!(!app.tool_lit(crate::gizmo::Tool::Select));
    app.road_tool = None;
    assert!(app.tool_lit(crate::gizmo::Tool::Select));
}
