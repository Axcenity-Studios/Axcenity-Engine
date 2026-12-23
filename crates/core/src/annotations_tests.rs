use super::*;
use crate::{Color3, EnumItem, Vector3};

#[test]
fn pins_and_lines_are_read_from_the_workspace_with_their_settings() {
    let mut world = World::new();
    let workspace = world.workspace();
    let pin = world.create(ClassName::Annotation).unwrap();
    world.set_parent(pin, Some(workspace)).unwrap();
    world
        .set_property(pin, "Position", Value::Vector3(Vector3::new(1.0, 2.0, 3.0)))
        .unwrap();
    world
        .set_property(pin, "Label", Value::String("Check the sill".into()))
        .unwrap();
    world
        .set_property(
            pin,
            "Status",
            Value::EnumItem(EnumItem {
                enum_name: "AnnotationStatus".into(),
                item: "Resolved".into(),
            }),
        )
        .unwrap();
    let line = world.create(ClassName::Dimension).unwrap();
    world.set_parent(line, Some(workspace)).unwrap();
    world
        .set_property(line, "End", Value::Vector3(Vector3::new(3.0, 4.0, 0.0)))
        .unwrap();
    world
        .set_property(line, "Color", Value::Color3(Color3::new(1.0, 0.0, 0.0)))
        .unwrap();

    let pins = pins(&world);
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].position, [1.0, 2.0, 3.0]);
    assert_eq!(pins[0].label, "Check the sill");
    assert_eq!(pins[0].status, Status::Resolved);
    let lines = lines(&world);
    assert_eq!(lines.len(), 1);
    assert!((lines[0].length() - 5.0).abs() < 1e-6);
    assert_eq!(lines[0].text, None);
    assert_eq!(lines[0].color, [1.0, 0.0, 0.0]);
    // A new pin is Open, and stands free for the Move handles.
    assert_eq!(Status::default(), Status::Open);
    assert!(ClassName::Annotation.can_stand_free());
}
