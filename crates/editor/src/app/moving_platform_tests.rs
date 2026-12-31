//! Insert > Moving Platform (the obstacle course walk, 2026-12-31).

use axcenity_core::Value;
use axcenity_render::glam::Vec3;

use super::tests::{example, part};
use super::*;

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn one_insert_makes_a_platform_where_the_view_is_aimed_and_its_end_beside_it() {
    let mut app = EditorApp::new(Some(&example("saves")));
    let block = part(&app, "Pad");
    app.selected = Some(block);
    app.act(Action::Insert {
        what: Insertable::MovingPlatform,
        near: Some(block),
    });
    let platform = app.selected.expect("the new platform is selected");
    let instance = app.world.get(platform).unwrap();
    assert_eq!(instance.class(), ClassName::Part);
    assert_eq!(
        instance.parent(),
        Some(app.world.workspace()),
        "on its own, not inside the selected part"
    );
    let mover = app
        .world
        .find_first_child(platform, "MovingPlatform")
        .expect("its settings inside");
    let end = match app.world.get(mover).unwrap().property("End") {
        Some(&Value::Instance(Some(end))) => end,
        other => panic!("no End: {other:?}"),
    };
    assert_eq!(
        app.world.get(end).unwrap().parent(),
        Some(app.world.workspace())
    );
    // In view, and the End a way off at the same height.
    let (from, to) = (position(&app.world, platform), position(&app.world, end));
    assert!(
        app.viewport.shows(Vec3::new(from.x, from.y, from.z), 0.2),
        "in view at {from:?}"
    );
    let apart = (to.x - from.x).hypot(to.z - from.z);
    assert!((apart - 16.0).abs() < 0.1, "the End is {apart} away");
    assert!((to.y - from.y).abs() < 0.01);
    // One undo step takes both away.
    assert_eq!(app.history.undo_label(), Some("Insert Moving Platform"));
    app.undo();
    for id in [platform, end] {
        assert!(!app.world.contains(id) || app.world.get(id).unwrap().parent().is_none());
    }
}

#[test]
fn speed_and_wait_show_on_the_platform_and_change_its_settings() {
    let mut app = EditorApp::new(Some(&example("part")));
    app.act(Action::Insert {
        what: Insertable::MovingPlatform,
        near: None,
    });
    let platform = app.selected.unwrap();
    let mover = app
        .world
        .find_first_child(platform, "MovingPlatform")
        .unwrap();
    app.apply(
        platform,
        Edit::PropertyOf(mover, "Speed", Value::Number(12.0)),
    );
    assert_eq!(
        app.world.get(mover).unwrap().property("Speed"),
        Some(&Value::Number(12.0))
    );
    app.undo();
    assert_eq!(
        app.world.get(mover).unwrap().property("Speed"),
        Some(&Value::Number(6.0))
    );
}
