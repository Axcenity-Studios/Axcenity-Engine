//! Make Drivable from the Explorer: one undo step, said in Output.

use super::tests::copy_of_example;
use super::*;
use crate::explorer::{Action, can_make_drivable};
use crate::output::OutputKind;

fn part(app: &mut EditorApp, model: InstanceId, name: &str, size: [f32; 3], at: [f32; 3]) {
    let id = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(id, name).unwrap();
    for (property, [x, y, z]) in [("Size", size), ("Position", at)] {
        let value = Value::Vector3(axcenity_core::Vector3::new(x, y, z));
        app.world.set_property(id, property, value).unwrap();
    }
    app.world
        .set_property(id, "Anchored", Value::Bool(true))
        .unwrap();
    app.world.set_parent(id, Some(model)).unwrap();
}

/// A Model named `name` with a body and, if `wheels`, four wheels named
/// by corner, front toward +Z.
fn car(app: &mut EditorApp, name: &str, wheels: bool) -> InstanceId {
    let model = app.world.create(ClassName::Model).unwrap();
    app.world.set_name(model, name).unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(model, Some(workspace)).unwrap();
    part(app, model, "Body", [6.0, 3.0, 14.0], [0.0, 3.0, 0.0]);
    if wheels {
        for (corner, x, z) in [
            ("FL", 2.5, 5.0),
            ("FR", -2.5, 5.0),
            ("RL", 2.5, -4.5),
            ("RR", -2.5, -4.5),
        ] {
            part(
                app,
                model,
                &format!("Wheel_{corner}"),
                [0.6, 2.0, 2.0],
                [x, 1.0, z],
            );
        }
    }
    model
}

fn seats(app: &EditorApp, model: InstanceId) -> usize {
    app.world
        .all_below(model, |class| class == ClassName::VehicleSeat)
        .len()
}

#[test]
fn make_drivable_is_one_undo_step_and_selects_the_seat() {
    let folder = copy_of_example("part", "make-drivable");
    let mut app = EditorApp::new(Some(&folder));
    let truck = car(&mut app, "Truck", true);
    assert!(can_make_drivable(&app.world, truck));

    app.act(Action::MakeDrivable(truck));

    assert_eq!(seats(&app, truck), 1);
    assert!(!can_make_drivable(&app.world, truck), "made once only");
    let seat = app.selected.expect("the seat is selected");
    assert_eq!(app.world.get(seat).unwrap().class(), ClassName::VehicleSeat);
    assert_eq!(
        app.world.get(seat).unwrap().property("VehiclePreset"),
        Some(&Value::String("Truck".to_owned())),
        "a truck by its name"
    );
    let said = &app.output.lines().last().unwrap().text;
    assert!(said.contains("Truck is drivable"), "{said}");

    app.undo();
    assert_eq!(seats(&app, truck), 0, "undo takes it all back");
    assert_eq!(
        app.world
            .all_below(truck, |class| class == ClassName::VehicleWheel)
            .len(),
        0
    );
}

#[test]
fn a_model_without_wheels_is_left_alone_and_output_says_why() {
    let folder = copy_of_example("part", "make-drivable-no-wheels");
    let mut app = EditorApp::new(Some(&folder));
    let crate_model = car(&mut app, "Crate", false);
    let before = app.world.clone();

    app.act(Action::MakeDrivable(crate_model));

    assert_eq!(seats(&app, crate_model), 0);
    assert_eq!(
        crate::history::snapshot(&app.world, crate_model),
        crate::history::snapshot(&before, crate_model)
    );
    let line = app.output.lines().last().unwrap();
    assert_eq!(line.kind, OutputKind::Error);
    assert!(line.text.contains("wheel"), "{}", line.text);
}
