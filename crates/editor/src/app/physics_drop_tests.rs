//! Physics Drop in the editor: Apply is one undo step, Discard and undo
//! put things back, nothing is recorded while parts fall, and Anchored
//! never changes.

use axcenity_core::Vector3;

use super::super::tests::copy_of_example;
use super::*;

/// An editor with an anchored floor and an anchored crate 10 units over
/// it, the crate selected.
fn app_with_crate(test: &str) -> (EditorApp, InstanceId) {
    let folder = copy_of_example("part", test);
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let block = |app: &mut EditorApp, size: Vector3, at: Vector3| {
        let id = app.world.create(ClassName::Part).unwrap();
        app.world.set_parent(id, Some(workspace)).unwrap();
        for (name, value) in [
            ("Size", Value::Vector3(size)),
            ("Position", Value::Vector3(at)),
            ("Anchored", Value::Bool(true)),
        ] {
            app.world.set_property(id, name, value).unwrap();
        }
        id
    };
    block(
        &mut app,
        Vector3::new(200.0, 1.0, 200.0),
        Vector3::new(0.0, 99.5, 0.0),
    );
    let crate_part = block(
        &mut app,
        Vector3::new(2.0, 2.0, 2.0),
        Vector3::new(0.0, 110.0, 0.0),
    );
    app.history = History::new();
    // As in a Collaborate session, so the test sees what would be sent.
    app.world.record_edits();
    app.selection = vec![crate_part];
    app.selected = Some(crate_part);
    (app, crate_part)
}

fn position(app: &EditorApp, id: InstanceId) -> Vector3 {
    app.world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn settle(app: &mut EditorApp) {
    for _ in 0..(60 * 30) {
        if !app.step_physics_drop(1.0 / 60.0) {
            break;
        }
    }
}

#[test]
fn applying_a_drop_keeps_where_it_landed_as_one_undo_step() {
    let (mut app, crate_part) = app_with_crate("physics-drop-apply");
    assert!(app.can_physics_drop());
    app.start_physics_drop();
    assert!(app.physics_drop.active());
    // A few frames in, it's falling on screen, but nothing is recorded.
    for _ in 0..10 {
        app.step_physics_drop(1.0 / 60.0);
    }
    assert!(position(&app, crate_part).y < 110.0);
    assert!(app.history.undo_label().is_none());
    assert!(app.world.take_edits().is_empty(), "the fall was sent");
    settle(&mut app);
    let landed = position(&app, crate_part);
    // Its 2-unit-tall bottom on the floor's top at Y = 100.
    assert!((landed.y - 101.0).abs() < 0.1, "{landed:?}");

    app.apply_physics_drop();
    assert!(!app.physics_drop.active());
    assert_eq!(position(&app, crate_part), landed);
    assert_eq!(app.history.undo_labels(), vec!["Physics Drop 1 part"]);
    // Collaborate sends the landing, as for any edit.
    assert!(!app.world.take_edits().is_empty());
    let anchored = app.world.get(crate_part).unwrap().property("Anchored");
    assert_eq!(anchored, Some(&Value::Bool(true)));

    app.undo();
    assert_eq!(position(&app, crate_part), Vector3::new(0.0, 110.0, 0.0));
    app.redo();
    assert_eq!(position(&app, crate_part), landed);
}

#[test]
fn discarding_a_drop_or_undoing_during_it_puts_the_parts_back() {
    let (mut app, crate_part) = app_with_crate("physics-drop-discard");
    app.start_physics_drop();
    settle(&mut app);
    assert!(position(&app, crate_part).y < 102.0);
    app.discard_physics_drop();
    assert_eq!(position(&app, crate_part), Vector3::new(0.0, 110.0, 0.0));
    assert!(app.history.undo_label().is_none());
    assert!(app.world.take_edits().is_empty());

    // Ctrl+Z while it falls ends the drop rather than undoing something else.
    app.start_physics_drop();
    for _ in 0..20 {
        app.step_physics_drop(1.0 / 60.0);
    }
    app.undo();
    assert!(!app.physics_drop.active());
    assert_eq!(position(&app, crate_part), Vector3::new(0.0, 110.0, 0.0));
}

#[test]
fn saving_during_a_drop_keeps_it() {
    let (mut app, crate_part) = app_with_crate("physics-drop-save");
    app.start_physics_drop();
    settle(&mut app);
    let landed = position(&app, crate_part);
    assert!(app.save());
    assert!(!app.physics_drop.active());
    assert_eq!(app.history.undo_labels(), vec!["Physics Drop 1 part"]);
    assert_eq!(position(&app, crate_part), landed);
}

#[test]
fn the_panel_draws_and_enter_applies_escape_discards() {
    let (mut app, crate_part) = app_with_crate("physics-drop-keys");
    let ctx = theme::test_context();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let key = |key: egui::Key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(rect),
            events,
            ..Default::default()
        };
        let _ = crate::theme::run(&ctx, input, |ui| {
            let ctx = &ui.ctx().clone();
            app.physics_drop_frame(ctx);
            app.physics_drop_panel(ctx, rect);
        });
    };
    app.start_physics_drop();
    for _ in 0..5 {
        frame(&mut app, Vec::new());
    }
    assert!(app.physics_drop.active());
    frame(&mut app, vec![key(egui::Key::Escape)]);
    assert!(!app.physics_drop.active());
    assert_eq!(position(&app, crate_part), Vector3::new(0.0, 110.0, 0.0));

    app.start_physics_drop();
    settle(&mut app);
    frame(&mut app, vec![key(egui::Key::Enter)]);
    assert!(!app.physics_drop.active());
    assert_eq!(app.history.undo_labels(), vec!["Physics Drop 1 part"]);
}
