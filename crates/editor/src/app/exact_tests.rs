//! A number typed into the Measurements box straight after a drag changes
//! that drag, in its own undo step; anything done since ends it.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::exact::{Finished, Redo};

fn post(app: &mut EditorApp) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Post").unwrap();
    app.world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(1.0, 1.0, 0.0)),
        )
        .unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    app.history.seal();
    part
}

fn at(app: &EditorApp, id: InstanceId) -> Vec3 {
    match app.world.get(id).unwrap().property("Position") {
        Some(Value::Vector3(at)) => Vec3::new(at.x, at.y, at.z),
        other => panic!("{other:?}"),
    }
}

/// Drags `part` by its body 0.7 along +X and lets go, as the viewport does.
fn drag_along_x(app: &mut EditorApp, part: InstanceId) {
    let start = at(app, part);
    let moved = start + Vec3::new(0.7, 0.0, 0.0);
    let to = Value::Vector3(Vector3::new(moved.x, moved.y, moved.z));
    app.apply_drag(DragEdit {
        kind: viewport::DragKind::Move,
        parts: vec![(part, vec![("Position", to)])],
    });
    app.history.seal();
    app.viewport.exact.last = Some(Finished {
        redo: Redo::Line {
            way: Vec3::X,
            parts: vec![(part, start)],
            amount: 0.7,
        },
        step: None,
    });
    app.note_exact_step();
}

#[test]
fn a_typed_distance_after_a_drag_changes_that_drag_in_its_own_step() {
    let mut app = EditorApp::new(None);
    let part = post(&mut app);
    drag_along_x(&mut app, part);
    let steps = app.history.step_numbers().0.len();
    let unit = axcenity_editor_kit::lengths::shown().in_units() as f32;

    app.exact_redo("3");
    assert!(at(&app, part).abs_diff_eq(Vec3::new(1.0 + 3.0 * unit, 1.0, 0.0), 1e-4));
    assert_eq!(app.history.step_numbers().0.len(), steps, "one undo step");
    // Again, and back the other way.
    app.exact_redo("-2");
    assert!(at(&app, part).abs_diff_eq(Vec3::new(1.0 - 2.0 * unit, 1.0, 0.0), 1e-4));
    assert_eq!(app.history.step_numbers().0.len(), steps);
    assert!(app.exact_redo_ready());
    // Not a number: nothing changes and a warning says what to type.
    app.exact_redo("abc");
    assert!(at(&app, part).abs_diff_eq(Vec3::new(1.0 - 2.0 * unit, 1.0, 0.0), 1e-4));

    // One undo takes the whole drag back.
    app.undo();
    assert!(at(&app, part).abs_diff_eq(Vec3::new(1.0, 1.0, 0.0), 1e-4));
}

#[test]
fn anything_done_after_the_drag_ends_the_box() {
    let mut app = EditorApp::new(None);
    let part = post(&mut app);
    drag_along_x(&mut app, part);
    assert!(app.exact_redo_ready());
    // Another change on top: the box lets go of the drag.
    app.world.set_name(part, "Pole").unwrap();
    let other = post(&mut app);
    app.apply_drag(DragEdit {
        kind: viewport::DragKind::Move,
        parts: vec![(
            other,
            vec![("Position", Value::Vector3(Vector3::new(9.0, 1.0, 0.0)))],
        )],
    });
    app.history.seal();
    assert!(!app.exact_redo_ready());
    assert!(app.viewport.exact.last.is_none());
    let before = at(&app, part);
    app.exact_redo("5");
    assert_eq!(at(&app, part), before);
}
