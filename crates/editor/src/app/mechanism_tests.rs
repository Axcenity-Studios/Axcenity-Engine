//! Mechanisms M4 in the editor: a Mechanism shown open or closed and its
//! pivot set from Properties, each one undo step, and a Gear inserted
//! between the two joints selected.

use axcenity_core::Vector3;

use super::tests::inserted;
use super::*;
use crate::properties::Edit;

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn near(a: Vector3, b: Vector3) -> bool {
    (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3 && (a.z - b.z).abs() < 1e-3
}

#[test]
fn a_mechanism_is_shown_open_in_the_editor_and_undo_shuts_it() {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let door = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(door, "Door").unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(2.0, 3.5, 0.0))),
        ("Size", Value::Vector3(Vector3::new(4.0, 7.0, 0.2))),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(door, name, value).unwrap();
    }
    app.world.set_parent(door, Some(workspace)).unwrap();
    let m = inserted(&mut app, Insertable::Mechanism, Some(door));
    assert_eq!(app.world.get(m).unwrap().parent(), Some(door));

    app.apply(m, Edit::MechanismPivot("RightEdge"));
    assert_eq!(app.history.undo_label(), Some("Set Door's pivot"));
    let pivot = app.world.find_first_child(door, "Pivot").expect("a Pivot");
    assert_eq!(
        app.world.get(m).unwrap().property("Pivot"),
        Some(&Value::Instance(Some(pivot)))
    );

    app.apply(m, Edit::MechanismOpen(true));
    assert_eq!(app.history.undo_label(), Some("Open Door"));
    assert!(near(
        position(&app.world, door),
        Vector3::new(4.0, 3.5, -2.0)
    ));
    assert_eq!(
        app.world.get(m).unwrap().property("IsOpen"),
        Some(&Value::Bool(true))
    );

    app.undo();
    assert!(near(
        position(&app.world, door),
        Vector3::new(2.0, 3.5, 0.0)
    ));
    assert_eq!(
        app.world.get(m).unwrap().property("Openness"),
        Some(&Value::Number(0.0))
    );
}

#[test]
fn a_gear_inserted_with_two_joints_selected_joins_them() {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let joint = |app: &mut EditorApp, class| {
        let id = app.world.create(class).unwrap();
        app.world.set_parent(id, Some(workspace)).unwrap();
        id
    };
    let first = joint(&mut app, ClassName::HingeConstraint);
    let second = joint(&mut app, ClassName::PrismaticConstraint);
    app.selection = vec![first, second];
    app.selected = Some(second);
    let gear = inserted(&mut app, Insertable::Gear, None);
    let gear_of = app.world.get(gear).unwrap();
    assert_eq!(gear_of.class(), ClassName::GearConstraint);
    assert_eq!(gear_of.parent(), Some(workspace));
    assert_eq!(
        gear_of.property("Joint0"),
        Some(&Value::Instance(Some(first)))
    );
    assert_eq!(
        gear_of.property("Joint1"),
        Some(&Value::Instance(Some(second)))
    );

    // With nothing to join, it's left for Properties.
    app.selection = vec![workspace];
    app.selected = Some(workspace);
    let lone = inserted(&mut app, Insertable::Gear, None);
    assert_eq!(
        app.world.get(lone).unwrap().property("Joint0"),
        Some(&Value::Instance(None))
    );
}
