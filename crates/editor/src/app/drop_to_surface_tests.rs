//! End drops the selection onto the surface below: each lands on the first
//! thing under it, a stack lands on itself, one undo step.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};

use eframe::egui;

use super::*;

/// A 2-unit cube with its middle at `at`.
fn block(app: &mut EditorApp, name: &str, at: (f32, f32, f32)) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, name).unwrap();
    let vector = |(x, y, z)| Value::Vector3(Vector3::new(x, y, z));
    app.world
        .set_property(part, "Position", vector(at))
        .unwrap();
    app.world
        .set_property(part, "Size", vector((2.0, 2.0, 2.0)))
        .unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn y_of(app: &EditorApp, id: InstanceId) -> f32 {
    match app.world.get(id).unwrap().property("Position") {
        Some(Value::Vector3(at)) => at.y,
        other => panic!("{other:?}"),
    }
}

#[test]
fn end_drops_each_selected_thing_onto_what_is_under_it_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    // A floor whose top is at 0, a crate floating over it, and a box
    // stacked high over the crate.
    let floor = block(&mut app, "Floor", (0.0, -1.0, 0.0));
    app.world
        .set_property(floor, "Size", Value::Vector3(Vector3::new(40.0, 2.0, 40.0)))
        .unwrap();
    let low = block(&mut app, "Crate", (0.0, 5.0, 0.0));
    let high = block(&mut app, "Box", (0.0, 20.0, 0.0));
    app.history.seal();
    let steps = app.history.step_numbers().0.len();
    app.select_many(vec![high, low]);
    app.drop_selection_to_surface();
    assert!((y_of(&app, low) - 1.0).abs() < 1e-3, "{}", y_of(&app, low));
    assert!(
        (y_of(&app, high) - 3.0).abs() < 1e-3,
        "the box lands on the crate where it ended up: {}",
        y_of(&app, high)
    );
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    assert_eq!(
        app.history.undo_label(),
        Some("Drop 2 items to the surface")
    );
    app.undo();
    assert_eq!(y_of(&app, low), 5.0);
    assert_eq!(y_of(&app, high), 20.0);
}

#[test]
fn something_with_nothing_under_it_stays_put() {
    let mut app = EditorApp::new(None);
    let lone = block(&mut app, "Lone", (500.0, 10.0, 500.0));
    app.history.seal();
    app.select_many(vec![lone]);
    app.drop_selection_to_surface();
    assert_eq!(y_of(&app, lone), 10.0);
}

#[test]
fn the_end_key_drops_the_selection() {
    let mut app = EditorApp::new(Some(&super::tests::example("touched")));
    let part = block(&mut app, "Falling Crate", (0.0, 60.0, 0.0));
    app.select_many(vec![part]);
    super::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::End);
    assert!(y_of(&app, part) < 59.0, "{}", y_of(&app, part));
    assert_eq!(
        app.history.undo_label(),
        Some("Drop Falling Crate to the surface")
    );
}
