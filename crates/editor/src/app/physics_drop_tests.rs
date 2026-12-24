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

/// Paul's 2026-12-23 scene: a generated rock and a thin plank dropped onto
/// Terrain. At a 144 Hz editor they should fall smoothly (moving every
/// frame, not in 60 Hz jumps), come to rest within a few seconds, then
/// stay still, without sinking into the ground.
#[test]
fn a_rock_and_a_plank_fall_smoothly_onto_terrain_and_stop_dead() {
    use crate::app::debris::DebrisChoice;
    use axcenity_procedural::debris::Kind;

    let folder = copy_of_example("touched", "physics-drop-terrain");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    // Only the terrain: nothing else under the drop.
    for child in app.world.get(workspace).unwrap().children().to_vec() {
        let class = app.world.get(child).unwrap().class();
        if class.is_base_part() || class == ClassName::Model {
            let _ = app.world.destroy(child);
        }
    }
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    app.world.set_terrain(
        terrain,
        std::sync::Arc::new(axcenity_core::TerrainData::flat(128, 128, 0.25).unwrap()),
    );
    app.debris_choice(DebrisChoice::Insert(Kind::Boulder), None);
    let rock = *app.selection.last().unwrap();
    let ground = |app: &EditorApp, x: f32, z: f32| {
        axcenity_physics::cast_ray_excluding(
            &app.world,
            &app.assets,
            Vector3::new(x, 500.0, z),
            Vector3::new(0.0, -1000.0, 0.0),
            &[rock],
        )
        .unwrap()
        .position
        .y
    };
    let floor = ground(&app, 0.0, 0.0);
    let set = |app: &mut EditorApp, id, name: &str, value| {
        app.world.set_property(id, name, value).unwrap();
    };
    set(
        &mut app,
        rock,
        "Position",
        Value::Vector3(Vector3::new(0.0, floor + 12.0, 0.0)),
    );
    set(
        &mut app,
        rock,
        "Orientation",
        Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
    );
    set(&mut app, rock, "Anchored", Value::Bool(true));
    let plank = app.world.create(ClassName::Part).unwrap();
    app.world.set_parent(plank, Some(workspace)).unwrap();
    set(
        &mut app,
        plank,
        "Size",
        Value::Vector3(Vector3::new(8.0, 0.2, 0.6)),
    );
    set(
        &mut app,
        plank,
        "Position",
        Value::Vector3(Vector3::new(9.0, floor + 6.0, 2.0)),
    );
    set(
        &mut app,
        plank,
        "Orientation",
        Value::Vector3(Vector3::new(10.0, 30.0, 15.0)),
    );
    set(&mut app, plank, "Anchored", Value::Bool(true));
    app.history = History::new();
    app.selection = vec![rock, plank];
    app.selected = Some(plank);
    app.physics_drop.scatter = 0.25;
    app.start_physics_drop();

    let pose = |app: &EditorApp, id: InstanceId| {
        let read = |name| {
            app.world
                .get(id)
                .unwrap()
                .property(name)
                .and_then(Value::as_vector3)
                .unwrap()
        };
        (read("Position"), read("Orientation"))
    };
    let dt = 1.0 / 144.0;
    let mut frames = Vec::new();
    let mut settled_at = None;
    for frame in 0..(144 * 12) {
        let running = app.step_physics_drop(dt);
        frames.push([pose(&app, rock), pose(&app, plank)]);
        if !running && settled_at.is_none() {
            settled_at = Some(frame as f32 * dt as f32);
        }
    }
    let settled_at = settled_at.expect("the drop never settled");
    // While falling (the first half second), every frame moves both.
    // (The first few frames wait for the first step.)
    let still_frames = frames[4..72]
        .windows(2)
        .filter(|w| w[0][0].0 == w[1][0].0 || w[0][1].0 == w[1][1].0)
        .count();
    let rock_size = app
        .world
        .get(rock)
        .unwrap()
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    let (rock_at, _) = pose(&app, rock);
    let (plank_at, _) = pose(&app, plank);
    assert_eq!(still_frames, 0, "falling parts move in 60 Hz jumps");
    assert!(settled_at < 5.0, "took {settled_at} s to settle");
    // Once settled, nothing moves at all.
    let settled_frame = (settled_at as f64 / dt) as usize + 1;
    let rest = &frames[settled_frame..];
    assert!(
        rest.windows(2).all(|w| w[0] == w[1]),
        "it moved after settling"
    );
    // Resting on the ground, not in it: the plank's half thickness above.
    assert!(
        plank_at.y > floor + 0.1 - 0.02,
        "the plank sank: {plank_at:?}"
    );
    assert!(
        rock_at.y > floor + rock_size.y * 0.3,
        "the rock sank: {rock_at:?}"
    );
    app.apply_physics_drop();
    assert_eq!(pose(&app, plank).0, plank_at);
}
