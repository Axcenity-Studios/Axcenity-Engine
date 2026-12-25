//! Ctrl+drag copies: the original stays, a copy goes where the move went,
//! one undo step, and x5 makes an array of it afterwards.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};

use super::*;
use crate::viewport::{DragEdit, DragKind};

fn post(app: &mut EditorApp) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Post").unwrap();
    app.world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(0.0, 1.0, 0.0)),
        )
        .unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn xs(app: &EditorApp) -> Vec<f32> {
    let mut xs: Vec<f32> = app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::Part)
        .into_iter()
        .map(|id| match app.world.get(id).unwrap().property("Position") {
            Some(Value::Vector3(at)) => at.x,
            other => panic!("{other:?}"),
        })
        .collect();
    xs.sort_by(f32::total_cmp);
    xs
}

/// A body drag of `part` to `x`, as the viewport sends it frame by frame.
fn drag_to(app: &mut EditorApp, part: InstanceId, x: f32) {
    let edit = DragEdit {
        kind: DragKind::Move,
        parts: vec![(
            part,
            vec![("Position", Value::Vector3(Vector3::new(x, 1.0, 0.0)))],
        )],
    };
    app.last_drag = Some(edit.clone());
    app.apply_drag(edit);
}

#[test]
fn ctrl_drag_leaves_the_part_and_puts_a_copy_where_it_went_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    let post = post(&mut app);
    app.history.seal();
    app.select_many(vec![post]);
    let steps = app.history.step_numbers().0.len();
    drag_to(&mut app, post, 2.0);
    drag_to(&mut app, post, 4.0);
    // Let go with Ctrl held.
    app.copy_dragged();
    app.history.seal();
    app.copy_run_after_drag();
    assert_eq!(xs(&app), [0.0, 4.0], "the original stays, the copy is at 4");
    let copy = app.selected.unwrap();
    assert_ne!(copy, post, "the copy is selected");
    assert_eq!(app.selection, [copy]);
    assert_eq!(app.history.step_numbers().0.len(), steps + 1, "one step");
    assert_eq!(app.history.undo_label(), Some("Copy Post"));
    // x5 straight after: an array of it, as after Duplicate and a move.
    app.copy_array(3, false);
    assert_eq!(xs(&app), [0.0, 4.0, 8.0, 12.0]);
    app.undo();
    app.undo();
    assert_eq!(xs(&app), [0.0], "one undo for the copy");
}

#[test]
fn a_ctrl_drag_that_isnt_a_move_stays_an_ordinary_drag() {
    let mut app = EditorApp::new(None);
    let post = post(&mut app);
    app.history.seal();
    app.select_many(vec![post]);
    let edit = DragEdit {
        kind: DragKind::Resize,
        parts: vec![(
            post,
            vec![("Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0)))],
        )],
    };
    app.last_drag = Some(edit.clone());
    app.apply_drag(edit);
    app.copy_dragged();
    assert_eq!(xs(&app), [0.0], "no copy");
    assert_eq!(app.selected, Some(post));
}
