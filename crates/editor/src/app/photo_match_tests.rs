//! Match Photo in the editor: Apply puts the match in one Camera, as one
//! undo step, looks through it with the photo's field of view, and a
//! second Apply moves the same Camera.

use axcenity_render::glam::Vec3;

use super::photo_match::CAMERA_NAME;
use super::tests::copy_of_example;
use super::*;
use crate::photo_match::Match;

fn cameras_named(app: &EditorApp, name: &str) -> Vec<InstanceId> {
    app.world
        .descendants(app.world.workspace())
        .into_iter()
        .filter(|&id| {
            app.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Camera && i.name() == name)
        })
        .collect()
}

#[test]
fn applying_a_match_puts_one_camera_where_the_photo_was_taken_and_looks_through_it() {
    let mut app = EditorApp::new(Some(&copy_of_example("touched", "photo-match")));
    let before = app.history.undo_label().map(str::to_owned);
    let first = Match {
        position: Vec3::new(14.0, 4.6, 18.0),
        forward: Vec3::new(-0.6, -0.15, -0.78).normalize(),
        field_of_view: 48.0,
        roll: 0.0,
    };
    app.apply_photo_match(first);
    let found = cameras_named(&app, CAMERA_NAME);
    assert_eq!(found.len(), 1);
    let camera = found[0];
    assert_eq!(app.history.undo_label(), Some("Match Photo"));
    assert_eq!(app.looking_through(), Some(camera));
    let instance = app.world.get(camera).unwrap();
    let position = instance
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    assert!((Vec3::new(position.x, position.y, position.z) - first.position).length() < 1e-3);
    let fov = axcenity_core::optics::field_of_view_of(instance);
    assert!((fov - 48.0).abs() < 1e-3, "{fov}");
    let looks = app.viewport.render_camera();
    let forward = (looks.look_at - looks.position).normalize();
    assert!(forward.distance(first.forward) < 1e-3, "{forward}");
    assert!((looks.fov_y_degrees - 48.0).abs() < 1e-3);

    // Again: the same Camera moves, one more step.
    let second = Match {
        position: Vec3::new(-6.0, 3.0, 12.0),
        ..first
    };
    app.apply_photo_match(second);
    assert_eq!(cameras_named(&app, CAMERA_NAME), vec![camera]);
    let position = app
        .world
        .get(camera)
        .and_then(|i| i.property("Position").and_then(Value::as_vector3))
        .unwrap();
    assert!((position.x + 6.0).abs() < 1e-3, "{position:?}");

    // Two undos take it back out.
    app.stop_looking_through();
    app.undo();
    app.undo();
    assert!(cameras_named(&app, CAMERA_NAME).is_empty());
    assert_eq!(app.history.undo_label().map(str::to_owned), before);
}
