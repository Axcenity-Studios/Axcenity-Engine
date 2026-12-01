use axcenity_core::{ClassName, Value, World};

use super::*;

/// A ScreenGui with `theme`, in a world of its own.
fn gui(theme: &str) -> (World, InstanceId) {
    let mut world = World::new();
    let gui = world.create(ClassName::ScreenGui).unwrap();
    let workspace = world.workspace();
    world.set_parent(gui, Some(workspace)).unwrap();
    world
        .set_property(gui, "Theme", Value::String(theme.into()))
        .unwrap();
    (world, gui)
}

fn classes(world: &World, id: InstanceId) -> Vec<String> {
    world
        .get(id)
        .and_then(|instance| instance.property("Class"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_catalog_is_grouped_and_every_name_is_its_own() {
    for component in COMPONENTS {
        assert!(GROUPS.contains(&component.group), "{}", component.name);
        assert_eq!(Component::named(component.name), Some(component));
    }
    for group in GROUPS {
        assert!(
            COMPONENTS.iter().any(|c| c.group == *group),
            "{group} is empty"
        );
    }
}

#[test]
fn every_component_pastes_with_only_classes_the_kit_has() {
    let known = |class: &str| {
        axcenity_ui::kit::TONES.contains(&class)
            || axcenity_ui::kit::COMPONENTS_CSS.contains(&format!(".{class} "))
            || axcenity_ui::kit::COMPONENTS_CSS.contains(&format!(".{class}."))
            || axcenity_ui::kit::COMPONENTS_CSS.contains(&format!(".{class}:"))
            || axcenity_ui::kit::COMPONENTS_CSS.contains(&format!(".{class},"))
    };
    for &size in SIZES {
        let look = Look {
            tone: "success",
            size: size.0,
        };
        for component in COMPONENTS {
            let (mut world, gui) = gui("Ember");
            let clipboard = component.clipboard(look, [30.0, 40.0]);
            assert!(clipboard.rules.is_empty());
            let added = axcenity_project::parse_prefab(&clipboard.prefab, &mut world, gui)
                .unwrap_or_else(|err| panic!("{}: {err}", component.name));
            assert_eq!(added.len(), 1, "{}", component.name);
            let root = added[0];
            if component.name != "Modal" {
                let position = world.get(root).unwrap().property("Position").cloned();
                assert_eq!(
                    position,
                    Some(Value::UDim2(UDim2::new(0.0, 30.0, 0.0, 40.0))),
                    "{} goes where it's dropped",
                    component.name
                );
            }
            for id in std::iter::once(root).chain(world.descendants(root)) {
                for class in classes(&world, id) {
                    assert!(
                        known(&class),
                        "{}: .{class} isn't a kit class",
                        component.name
                    );
                }
            }
            // It lays out and draws.
            let layout =
                axcenity_ui::layout_artboard(&world, gui, &[], (1280, 720), 1.0, [0.0, 0.0]);
            assert!(!layout.draw_items.is_empty(), "{} draws", component.name);
        }
    }
}

#[test]
fn the_tone_and_size_picked_go_on_as_classes() {
    let look = Look {
        tone: "danger",
        size: "lg",
    };
    let (mut world, gui) = gui("Axcenity");
    let clipboard = Component::named("Button")
        .unwrap()
        .clipboard(look, [0.0, 0.0]);
    let button = axcenity_project::parse_prefab(&clipboard.prefab, &mut world, gui).unwrap()[0];
    assert_eq!(classes(&world, button), ["btn", "danger", "lg"]);
    // A card's main button takes the tone; the card itself doesn't.
    let clipboard = Component::named("Card")
        .unwrap()
        .clipboard(look, [0.0, 0.0]);
    let card = axcenity_project::parse_prefab(&clipboard.prefab, &mut world, gui).unwrap()[0];
    assert_eq!(classes(&world, card), ["card"]);
    let primary = world
        .find_first_child(card, "Actions")
        .and_then(|actions| world.find_first_child(actions, "Primary"))
        .unwrap();
    assert_eq!(classes(&world, primary), ["btn", "danger"]);
}

#[test]
fn a_theme_above_is_found_on_any_ancestor() {
    let (mut world, gui) = gui("");
    let frame = world.create(ClassName::Frame).unwrap();
    world.set_parent(frame, Some(gui)).unwrap();
    assert_eq!(theme_above(&world, frame), None);
    world
        .set_property(frame, "Theme", Value::String(" Forest ".into()))
        .unwrap();
    assert_eq!(theme_above(&world, frame).as_deref(), Some("Forest"));
    world
        .set_property(frame, "Theme", Value::String(String::new()))
        .unwrap();
    world
        .set_property(gui, "Theme", Value::String("Ocean".into()))
        .unwrap();
    assert_eq!(theme_above(&world, frame).as_deref(), Some("Ocean"));
}
