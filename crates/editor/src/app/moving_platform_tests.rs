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

#[test]
fn the_end_goes_the_first_way_with_nothing_in_the_platforms_way() {
    let mut world = World::new();
    let block = |world: &mut World, at: Vector3, size: Vector3| {
        let id = world.create(ClassName::Part).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("Size", Value::Vector3(size)),
            ("Position", Value::Vector3(at)),
        ] {
            world.set_property(id, name, value).unwrap();
        }
        id
    };
    block(
        &mut world,
        Vector3::new(0.0, -0.5, 0.0),
        Vector3::new(60.0, 1.0, 60.0),
    );
    let (at, size) = (Vector3::new(0.0, 0.5, 0.0), Vector3::new(8.0, 1.0, 8.0));
    let eye = Vector3::new(0.0, 10.0, 30.0);
    let end = |world: &World| super::moving_platform::end_spot(world, at, size, 0.0, eye, |_| true);
    assert_eq!(end(&world), Vector3::new(16.0, 0.5, 0.0), "to the right");
    // A block on the way to the right: it goes left.
    let wall = block(
        &mut world,
        Vector3::new(9.0, 1.0, 0.0),
        Vector3::new(2.0, 2.0, 2.0),
    );
    assert_eq!(end(&world), Vector3::new(-16.0, 0.5, 0.0), "to the left");
    // Something that only sticks up to the platform's bottom isn't in the
    // way (a plate on the ground).
    world.destroy(wall).unwrap();
    block(
        &mut world,
        Vector3::new(9.0, 0.0, 0.0),
        Vector3::new(4.0, 0.05, 4.0),
    );
    assert_eq!(end(&world), Vector3::new(16.0, 0.5, 0.0));
}

#[test]
fn an_end_in_view_comes_before_one_out_of_it() {
    let mut world = World::new();
    let ground = world.create(ClassName::Part).unwrap();
    world.set_parent(ground, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        ("Size", Value::Vector3(Vector3::new(60.0, 1.0, 60.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
    ] {
        world.set_property(ground, name, value).unwrap();
    }
    let (at, size) = (Vector3::new(0.0, 0.5, 0.0), Vector3::new(8.0, 1.0, 8.0));
    let eye = Vector3::new(0.0, 10.0, 30.0);
    // Only the left is seen: it goes left though the right is clear.
    let end = super::moving_platform::end_spot(&world, at, size, 0.0, eye, |p| p.x < 0.0);
    assert_eq!(end, Vector3::new(-16.0, 0.5, 0.0));
}
