use super::*;
use crate::app::tests::{copy_of_example, property};

fn part_named(app: &EditorApp, name: &str) -> InstanceId {
    app.world
        .find_first_child(app.world.workspace(), name)
        .expect("the part")
}

#[test]
fn a_variant_is_recorded_by_editing_and_switching_back_restores_the_scene() {
    let folder = copy_of_example("part", "variants-record");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Door").unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    app.history.seal();
    let was = property(&app, part, "Color");

    app.variant_action(VariantAction::NewSet);
    let set = variants::sets(&app.world)[0];
    app.variant_action(VariantAction::NewVariant(set));
    let option = variants::variants(&app.world, set)[0];
    assert_eq!(app.world.get(option).unwrap().name(), "Option");

    // Record: the Variant becomes active; a change made meanwhile is kept
    // as one of its overrides at Stop.
    app.variant_action(VariantAction::Record(option));
    assert_eq!(variants::active(&app.world, set), Some(option));
    let red = Value::Color3(axcenity_core::Color3::new(1.0, 0.0, 0.0));
    app.change(
        part,
        Field::Property("Color"),
        "Change Color".into(),
        vec![Edit::Property("Color", red.clone())],
    );
    app.variant_action(VariantAction::StopRecording);
    assert_eq!(variants::overrides(&app.world, option).len(), 1);
    assert_eq!(app.history.undo_label(), Some("Record Option"));

    // None puts the door back; the Variant puts it red again.
    app.variant_action(VariantAction::Activate(set, None));
    assert_eq!(property(&app, part, "Color"), was);
    app.variant_action(VariantAction::Activate(set, Some("Option".into())));
    assert_eq!(property(&app, part, "Color"), red);
    // Each switch is one undo step.
    app.undo();
    assert_eq!(property(&app, part, "Color"), was);
    assert_eq!(part_named(&app, "Door"), part);
}

#[test]
fn only_changed_properties_that_an_override_can_hold_are_found() {
    let mut before = World::new();
    let part = before.create(ClassName::Part).unwrap();
    before.set_parent(part, Some(before.workspace())).unwrap();
    let mut after = before.clone();
    after
        .set_property(part, "Transparency", Value::Number(0.5))
        .unwrap();
    let found = changed_properties(&before, &after);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1, "Transparency");
}
