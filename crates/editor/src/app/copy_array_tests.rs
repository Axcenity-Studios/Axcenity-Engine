//! Copy arrays: Duplicate, move the copy, then x5 makes five copies that
//! far apart and /5 five spread up to it, one undo step on top of the move;
//! a count typed again changes the array instead of adding one.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use eframe::egui;

use super::copy_array::typed_count;
use super::*;

fn block(app: &mut EditorApp, x: f32) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Post").unwrap();
    app.world
        .set_property(part, "Position", Value::Vector3(Vector3::new(x, 1.0, 0.0)))
        .unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn x_of(app: &EditorApp, id: InstanceId) -> f32 {
    match app.world.get(id).unwrap().property("Position") {
        Some(Value::Vector3(at)) => at.x,
        other => panic!("{other:?}"),
    }
}

fn posts(app: &EditorApp) -> Vec<f32> {
    let mut xs: Vec<f32> = app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::Part)
        .into_iter()
        .map(|id| x_of(app, id))
        .collect();
    xs.sort_by(f32::total_cmp);
    xs
}

/// Duplicates `part` and moves the copy `by` along X as a drag would.
fn copy_and_move(app: &mut EditorApp, part: InstanceId, by: f32) {
    app.selection = vec![part];
    app.selected = Some(part);
    app.duplicate_selected();
    let copy = app.selected.unwrap();
    assert_ne!(copy, part);
    let before = app.world.clone();
    let at = x_of(app, copy) + by;
    app.world
        .set_property(copy, "Position", Value::Vector3(Vector3::new(at, 1.0, 0.0)))
        .unwrap();
    app.history
        .record_world(&mut app.world, "Move Post".to_owned(), before);
    app.history.seal();
    app.copy_run_after_drag();
}

fn near(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

#[test]
fn counts_are_typed_as_times_or_divided_by() {
    assert_eq!(typed_count("x5"), Some((5, false)));
    assert_eq!(typed_count("*12"), Some((12, false)));
    assert_eq!(typed_count("/4"), Some((4, true)));
    assert_eq!(typed_count("x0"), None);
    assert_eq!(typed_count("5"), None);
    assert_eq!(typed_count("x1000"), None);
}

#[test]
fn a_moved_copy_becomes_a_row_and_a_new_count_changes_the_row() {
    let mut app = EditorApp::new(None);
    let post = block(&mut app, 0.0);
    app.history.seal();
    copy_and_move(&mut app, post, 4.0);
    assert!(near(&posts(&app), &[0.0, 4.0]));
    let steps = app.history.step_numbers().0.len();
    app.copy_array(5, false);
    assert!(
        near(&posts(&app), &[0.0, 4.0, 8.0, 12.0, 16.0, 20.0]),
        "{:?}",
        posts(&app)
    );
    assert_eq!(app.selection.len(), 5, "the copies are selected");
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    // Divided instead: five between the original and the moved copy, in
    // place of the row.
    app.copy_array(4, true);
    assert!(
        near(&posts(&app), &[0.0, 1.0, 2.0, 3.0, 4.0]),
        "{:?}",
        posts(&app)
    );
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    // One undo: back to the one moved copy.
    app.undo();
    assert!(near(&posts(&app), &[0.0, 4.0]), "{:?}", posts(&app));
}

#[test]
fn a_count_typed_and_entered_after_the_move_makes_the_array() {
    let mut app = EditorApp::new(None);
    let post = block(&mut app, 0.0);
    app.history.seal();
    copy_and_move(&mut app, post, 2.0);
    let ctx = crate::theme::test_context();
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let raw = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut taken = false;
        crate::theme::run(&ctx, raw, |ui| taken = app.copy_array_keys(ui.ctx()));
        taken
    };
    assert!(
        !frame(&mut app, vec![egui::Event::Text("5".to_owned())]),
        "a bare number is a tool key"
    );
    assert!(frame(&mut app, vec![egui::Event::Text("x3".to_owned())]));
    let enter = egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    frame(&mut app, vec![enter]);
    assert!(
        near(&posts(&app), &[0.0, 2.0, 4.0, 6.0]),
        "{:?}",
        posts(&app)
    );
}

#[test]
fn moving_something_else_ends_the_copy_run() {
    let mut app = EditorApp::new(None);
    let post = block(&mut app, 0.0);
    let other = block(&mut app, 10.0);
    app.history.seal();
    app.selection = vec![post];
    app.selected = Some(post);
    app.duplicate_selected();
    app.selection = vec![other];
    app.selected = Some(other);
    app.copy_run_after_drag();
    assert!(app.copy_run.is_none());
}
