//! Mechanisms M4 and M5 in the editor: a Mechanism shown open or closed and
//! its pivot set from Properties, each one undo step; a Gear inserted
//! between the two joints selected; and the assembly inspector on what
//! holds Mechanisms.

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

/// A cabinet Model with two doors, each a part holding a Mechanism
/// hinged on its own left edge.
fn cabinet(app: &mut EditorApp) -> (InstanceId, [InstanceId; 2], [InstanceId; 2]) {
    let workspace = app.world.workspace();
    let model = app.world.create(ClassName::Model).unwrap();
    app.world.set_name(model, "Cabinet").unwrap();
    app.world.set_parent(model, Some(workspace)).unwrap();
    let mut doors = [model; 2];
    let mut mechanisms = [model; 2];
    for (i, (name, x)) in [("Left Door", 1.0), ("Right Door", 3.0)]
        .into_iter()
        .enumerate()
    {
        let door = app.world.create(ClassName::Part).unwrap();
        app.world.set_name(door, name).unwrap();
        for (property, value) in [
            ("Position", Value::Vector3(Vector3::new(x, 2.0, 0.0))),
            ("Size", Value::Vector3(Vector3::new(2.0, 4.0, 0.2))),
            ("Anchored", Value::Bool(true)),
        ] {
            app.world.set_property(door, property, value).unwrap();
        }
        app.world.set_parent(door, Some(model)).unwrap();
        let m = app.world.create(ClassName::Mechanism).unwrap();
        app.world.set_parent(m, Some(door)).unwrap();
        doors[i] = door;
        mechanisms[i] = m;
    }
    (model, doors, mechanisms)
}

#[test]
fn the_assembly_inspector_drags_a_door_part_way_as_one_undo_step() {
    let mut app = EditorApp::new(None);
    let (model, [left, right], [m_left, m_right]) = cabinet(&mut app);
    assert_eq!(
        axcenity_gameplay::mechanism::inside(&app.world, model),
        [m_left, m_right]
    );
    let shut = position(&app.world, left);

    // One drag, three frames, is one step.
    app.history.seal();
    for openness in [0.2, 0.4, 0.5] {
        app.apply(model, Edit::MechanismOpenness(m_left, openness));
    }
    app.history.seal();
    assert_eq!(app.history.undo_label(), Some("Move Left Door"));
    assert_eq!(
        app.world.get(m_left).unwrap().property("Openness"),
        Some(&Value::Number(0.5))
    );
    assert!(!near(position(&app.world, left), shut));
    assert!(near(
        position(&app.world, right),
        Vector3::new(3.0, 2.0, 0.0)
    ));
    app.undo();
    assert!(near(position(&app.world, left), shut));
    assert_eq!(
        app.world.get(m_left).unwrap().property("Openness"),
        Some(&Value::Number(0.0))
    );
    assert_eq!(app.history.undo_label(), None);

    // Open all, then Close all.
    app.apply(model, Edit::MechanismsAll(true));
    assert_eq!(app.history.undo_label(), Some("Open everything in Cabinet"));
    for m in [m_left, m_right] {
        assert_eq!(
            app.world.get(m).unwrap().property("IsOpen"),
            Some(&Value::Bool(true))
        );
    }
    // Swung 90° around its left edge (x 0), toward -Z.
    assert!(near(
        position(&app.world, left),
        Vector3::new(0.0, 2.0, -1.0)
    ));
    app.apply(model, Edit::MechanismsAll(false));
    assert!(near(position(&app.world, left), shut));
    app.undo();
    assert!(near(
        position(&app.world, left),
        Vector3::new(0.0, 2.0, -1.0)
    ));

    // Locking is a step of its own, and a name selects its Mechanism.
    app.apply(model, Edit::MechanismLocked(m_right, true));
    assert_eq!(app.history.undo_label(), Some("Lock Right Door"));
    assert_eq!(
        app.world.get(m_right).unwrap().property("IsLocked"),
        Some(&Value::Bool(true))
    );
    app.apply(model, Edit::Select(m_right));
    assert_eq!(app.selected, Some(m_right));
    assert_eq!(app.selection, [m_right]);
}

#[test]
fn the_assembly_inspector_draws_for_a_model_with_mechanisms_and_edits_nothing_alone() {
    let mut app = EditorApp::new(None);
    let (model, _, _) = cabinet(&mut app);
    let world = app.world.clone();
    let mut edits = Vec::new();
    let mut draw = |ui: &mut egui::Ui| {
        egui::Panel::right("properties")
            .default_size(320.0)
            .show(ui, |ui| {
                edits.extend(crate::properties::show(
                    ui,
                    &world,
                    &Default::default(),
                    Some(model),
                    false,
                    &[],
                    |_| {},
                ));
            });
    };
    match std::env::var_os("AXCENITY_SNAPSHOTS") {
        Some(folder) => crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("assembly-inspector.png"),
            egui::vec2(340.0, 600.0),
            vec![Vec::new(); 3],
            &mut draw,
        ),
        None => {
            let ctx = crate::theme::test_context();
            for _ in 0..3 {
                let _ = crate::theme::run(&ctx, Default::default(), |ui| draw(ui));
            }
        }
    }
    assert!(edits.is_empty(), "drawing alone edits nothing: {edits:?}");
}

/// A bus line's Properties listed its bus's doors ("Moving parts",
/// FrontDoorFore…) as if the line had doors (2026-12-30). The line makes
/// its buses and opens their doors itself, so it shows none; the bus
/// picked by itself still does.
#[test]
fn a_transit_lines_properties_leave_out_its_buses_doors() {
    let mut app = EditorApp::new(None);
    let (bus, _, _) = cabinet(&mut app);
    let line = app.world.create(ClassName::TransitLine).unwrap();
    app.world
        .set_parent(line, Some(app.world.workspace()))
        .unwrap();
    app.world.set_parent(bus, Some(line)).unwrap();
    let texts_for = |app: &EditorApp, id: InstanceId| {
        let ctx = crate::theme::test_context();
        let mut texts = Vec::new();
        for _ in 0..2 {
            let output = crate::theme::run(&ctx, Default::default(), |ui| {
                let _ = crate::properties::show(
                    ui,
                    &app.world,
                    &Default::default(),
                    Some(id),
                    false,
                    &[],
                    |_| {},
                );
            });
            texts = super::tests::drawn_texts(&output)
                .into_iter()
                .map(|(text, _)| text)
                .collect::<Vec<_>>();
        }
        texts
    };
    let has = |texts: &[String]| texts.iter().any(|t| t.contains("Moving parts"));
    assert!(!has(&texts_for(&app, line)), "the line shows no doors");
    assert!(has(&texts_for(&app, bus)), "its bus still does");
}
