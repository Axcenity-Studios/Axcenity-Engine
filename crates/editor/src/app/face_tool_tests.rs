//! The Offset tool and Sweep Around: an offset draws a face's outline in
//! or out as flat shapes in one step; Sweep Around runs a sketch's shape
//! round a face's edge, its right side out.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_mesh_edit::profile::Shape;
use axcenity_render::glam::{DVec2, Quat, Vec3};

use super::*;
use crate::viewport::face_tool::{FaceAction, FaceToolKind};
use crate::viewport::pull::face_under;
use crate::viewport::sketch::{SketchAction, surface_under};

fn block(app: &mut EditorApp, at: Vec3, size: Vec3) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Block").unwrap();
    let vector = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
    app.world
        .set_property(part, "Position", vector(at))
        .unwrap();
    app.world.set_property(part, "Size", vector(size)).unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn sketches_in(app: &EditorApp) -> Vec<InstanceId> {
    app.world
        .all_below(app.world.workspace(), |c| c == ClassName::Sketch)
}

fn shapes_of(app: &EditorApp, sketch: InstanceId) -> Vec<Vec<DVec2>> {
    axcenity_procedural::sketch::outlines(&app.world, sketch)
        .into_iter()
        .map(|(_, o)| o)
        .collect()
}

fn area(points: &[DVec2]) -> f64 {
    axcenity_mesh_edit::profile::signed_area(points).abs()
}

fn down_at(x: f32, z: f32) -> axcenity_scene::Ray {
    axcenity_scene::Ray {
        origin: Vec3::new(x, 10.0, z),
        direction: -Vec3::Y,
    }
}

#[test]
fn offsetting_a_parts_face_in_draws_the_smaller_outline_flat_on_it() {
    let mut app = EditorApp::new(None);
    block(&mut app, Vec3::new(0.0, 0.5, 0.0), Vec3::new(6.0, 1.0, 4.0));
    app.history.seal();
    app.toggle_offset_tool();
    assert!(app.face_tool.is_some());
    let surface = surface_under(&app.world, down_at(1.0, 1.0), None, 0.0).unwrap();
    let outer: Vec<DVec2> = surface.loops[0]
        .iter()
        .map(|&p| {
            let local = surface.turn.inverse() * (p - surface.origin);
            DVec2::new(local.x.into(), local.z.into())
        })
        .collect();
    let steps = app.history.step_numbers().0.len();
    app.face_action(FaceAction::Offset {
        surface,
        outer,
        distance: -0.5,
    });
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    let made = sketches_in(&app);
    assert_eq!(made.len(), 1);
    let shapes = shapes_of(&app, made[0]);
    assert_eq!(shapes.len(), 1);
    assert!(
        (area(&shapes[0]) - 5.0 * 3.0).abs() < 1e-3,
        "{}",
        area(&shapes[0])
    );
    // Too far in: refused, nothing made.
    let surface = surface_under(&app.world, down_at(-2.5, -1.5), None, 0.0).unwrap();
    let outer = vec![
        DVec2::new(-3.0, -2.0),
        DVec2::new(3.0, -2.0),
        DVec2::new(3.0, 2.0),
        DVec2::new(-3.0, 2.0),
    ];
    app.face_action(FaceAction::Offset {
        surface,
        outer,
        distance: -2.5,
    });
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    app.undo();
    assert!(sketches_in(&app).is_empty());
}

#[test]
fn offsetting_a_flat_shape_in_leaves_a_ring_round_a_new_inner_shape() {
    let mut app = EditorApp::new(None);
    app.sketch_action(SketchAction::DrawOn {
        into: None,
        origin: Vec3::ZERO,
        turn: Quat::IDENTITY,
        shape: Shape::Rectangle {
            center: DVec2::ZERO,
            size: DVec2::new(4.0, 4.0),
            corner_radius: 0.0,
            rotation: 0.0,
        },
        name: None,
        host: None,
    });
    let first = sketches_in(&app)[0];
    app.toggle_offset_tool();
    let surface = surface_under(&app.world, down_at(0.5, 0.5), None, 0.0).unwrap();
    assert_eq!(surface.sketch, Some(first));
    let outer = shapes_of(&app, first).remove(0);
    app.face_action(FaceAction::Offset {
        surface,
        outer,
        distance: -1.0,
    });
    // The first sketch is a ring now: its rectangle and the hole.
    assert_eq!(shapes_of(&app, first).len(), 2);
    let others: Vec<InstanceId> = sketches_in(&app)
        .into_iter()
        .filter(|&s| s != first)
        .collect();
    assert_eq!(others.len(), 1);
    let inner = shapes_of(&app, others[0]);
    assert_eq!(inner.len(), 1);
    assert!((area(&inner[0]) - 4.0).abs() < 1e-3);
    // Both pull: the ring's edge, and the panel in the middle.
    let ring = face_under(&app.world, down_at(1.7, 0.0), None).unwrap();
    let panel = face_under(&app.world, down_at(0.0, 0.0), None).unwrap();
    assert_ne!(ring.target, panel.target);
}

#[test]
fn sweep_around_runs_a_sketchs_shape_round_a_faces_edge_on_the_outside() {
    let mut app = EditorApp::new(None);
    block(&mut app, Vec3::new(0.0, 1.0, 0.0), Vec3::new(4.0, 2.0, 4.0));
    // A small square to sweep, off to the side.
    app.sketch_action(SketchAction::DrawOn {
        into: None,
        origin: Vec3::new(20.0, 0.0, 0.0),
        turn: Quat::IDENTITY,
        shape: Shape::Rectangle {
            center: DVec2::new(0.25, 0.25),
            size: DVec2::new(0.5, 0.5),
            corner_radius: 0.0,
            rotation: 0.0,
        },
        name: None,
        host: None,
    });
    let profile = sketches_in(&app)[0];
    app.start_sweep_around(profile);
    assert_eq!(
        app.face_tool.as_ref().map(|t| t.kind),
        Some(FaceToolKind::SweepAround)
    );
    let top = face_under(&app.world, down_at(0.5, 0.5), None).unwrap();
    app.face_action(FaceAction::SweepAround { face: top });
    assert!(app.face_tool.is_none(), "done after one face");
    let sweep = app.selected.expect("the Sweep is selected");
    assert_eq!(app.world.get(sweep).unwrap().class(), ClassName::Sweep);
    let Some(Value::Instance(Some(spline))) =
        app.world.get(sweep).unwrap().property("Path").cloned()
    else {
        panic!("it follows a Spline");
    };
    assert_eq!(
        app.world.get(spline).unwrap().property("Closed"),
        Some(&Value::Bool(true))
    );
    assert_eq!(app.world.get(spline).unwrap().children().len(), 4);
    // The solid runs round the outside of the top: past the block's sides.
    let model = axcenity_procedural::sketch::sweep_model(&app.world, sweep).unwrap();
    // 4 across, and the 0.5 square on each side outside it.
    let [across, _, deep] = model.size;
    assert!(
        (across - 5.0).abs() < 0.01 && (deep - 5.0).abs() < 0.01,
        "{:?}",
        model.size
    );
    app.undo();
    assert!(app.world.get(spline).is_none());
}
