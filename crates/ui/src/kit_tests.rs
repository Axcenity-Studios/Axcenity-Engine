//! The UI kit: themes and component classes.

use axcenity_core::{ClassName, InstanceId, UDim2, Value, World};

use super::*;
use crate::{
    Stylesheet, UiDrawItem, UiInput, UiInteraction, UiState, applied_declarations,
    style_value_in_state,
};

fn gui(world: &mut World, theme: &str) -> InstanceId {
    let gui = world.create(ClassName::ScreenGui).unwrap();
    world.set_parent(gui, Some(world.workspace())).unwrap();
    world
        .set_property(gui, "Theme", Value::String(theme.to_owned()))
        .unwrap();
    gui
}

fn child(world: &mut World, parent: InstanceId, class: ClassName, classes: &str) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    world
        .set_property(id, "Class", Value::String(classes.to_owned()))
        .unwrap();
    world
        .set_property(id, "Size", Value::UDim2(UDim2::new(0.0, 120.0, 0.0, 40.0)))
        .unwrap();
    id
}

fn value(world: &World, id: InstanceId, sheets: &[Stylesheet], property: &str) -> Option<String> {
    style_value_in_state(world, id, sheets, UiState::Normal, property)
}

fn sheet(source: &str) -> Vec<Stylesheet> {
    let (sheet, warnings) = parse_stylesheet("ui.css", source);
    assert!(warnings.is_empty(), "{warnings:?}");
    vec![sheet]
}

#[test]
fn the_kit_parses_without_warnings() {
    for (name, source) in [("themes", THEMES_CSS), ("components", COMPONENTS_CSS)] {
        let (_, warnings) = parse_stylesheet(name, source);
        assert!(warnings.is_empty(), "{name}: {warnings:#?}");
    }
}

#[test]
fn every_built_in_theme_has_a_rule_and_every_rule_a_theme() {
    let written: Vec<&str> = THEMES_CSS
        .lines()
        .filter_map(|line| line.strip_prefix(".theme-")?.strip_suffix(" {"))
        .collect();
    let listed: Vec<String> = THEMES
        .iter()
        .map(|theme| theme_class(theme.name).unwrap()["theme-".len()..].to_owned())
        .collect();
    assert_eq!(written, listed);
}

#[test]
fn theme_names_become_classes() {
    assert_eq!(theme_class("Night Sky").as_deref(), Some("theme-night-sky"));
    assert_eq!(theme_class("  Ember ").as_deref(), Some("theme-ember"));
    assert_eq!(theme_class(" "), None);
}

#[test]
fn components_take_the_theme_and_their_tone() {
    let mut world = World::new();
    let gui = gui(&mut world, "Axcenity");
    let primary = child(&mut world, gui, ClassName::TextButton, "btn primary");
    let plain = child(&mut world, gui, ClassName::TextButton, "btn");
    assert_eq!(
        value(&world, primary, &[], "background-color").as_deref(),
        Some("#3b82f6")
    );
    assert_eq!(
        value(&world, primary, &[], "color").as_deref(),
        Some("#ffffff")
    );
    // A button with no tone is neutral.
    assert_eq!(
        value(&world, plain, &[], "background-color").as_deref(),
        Some("#3a414e")
    );
    // Switching the theme restyles it.
    world
        .set_property(gui, "Theme", Value::String("Daylight".into()))
        .unwrap();
    assert_eq!(
        value(&world, primary, &[], "background-color").as_deref(),
        Some("#2563eb")
    );
    assert_eq!(
        value(&world, primary, &[], "font-family").as_deref(),
        Some("\"Inter\"")
    );
}

#[test]
fn without_a_theme_the_kit_does_nothing() {
    let mut world = World::new();
    let gui = gui(&mut world, "");
    let button = child(&mut world, gui, ClassName::TextButton, "btn primary");
    assert_eq!(value(&world, button, &[], "background-color"), None);
    assert_eq!(value(&world, button, &[], "--tone"), None);
}

#[test]
fn a_theme_on_a_frame_themes_only_what_is_inside_it() {
    let mut world = World::new();
    let gui = gui(&mut world, "Axcenity");
    let panel = child(&mut world, gui, ClassName::Frame, "card");
    world
        .set_property(panel, "Theme", Value::String("Ember".into()))
        .unwrap();
    let inside = child(&mut world, panel, ClassName::TextButton, "btn primary");
    let outside = child(&mut world, gui, ClassName::TextButton, "btn primary");
    assert_eq!(
        value(&world, inside, &[], "background-color").as_deref(),
        Some("#f97316")
    );
    assert_eq!(
        value(&world, outside, &[], "background-color").as_deref(),
        Some("#3b82f6")
    );
    // Ember's card corners, from its own variables.
    assert_eq!(
        value(&world, panel, &[], "border-radius").as_deref(),
        Some("6px")
    );
}

#[test]
fn the_project_wins_over_the_kit_and_can_add_a_theme() {
    let mut world = World::new();
    let gui = gui(&mut world, "Night Sky");
    let button = child(&mut world, gui, ClassName::TextButton, "btn primary");
    let sheets = sheet(
        ".theme-night-sky { --ax-primary: #123456; }
         .btn { font-size: 40px; }",
    );
    assert_eq!(
        value(&world, button, &sheets, "background-color").as_deref(),
        Some("#123456")
    );
    assert_eq!(
        value(&world, button, &sheets, "font-size").as_deref(),
        Some("40px")
    );
    // What the project's theme leaves out is the first theme's.
    assert_eq!(
        value(&world, button, &sheets, "border-radius").as_deref(),
        Some("8px")
    );
    // The Style panel only lists the project's own rules.
    let applied = applied_declarations(&world, button, &sheets);
    assert!(applied.iter().all(|d| d.path == "ui.css"), "{applied:?}");
}

#[test]
fn a_tone_on_a_container_reaches_what_has_none_of_its_own() {
    let mut world = World::new();
    let gui = gui(&mut world, "Axcenity");
    let steps = child(&mut world, gui, ClassName::Frame, "steps success");
    let step = child(&mut world, steps, ClassName::TextLabel, "step done");
    let button = child(&mut world, steps, ClassName::TextButton, "btn");
    assert_eq!(
        value(&world, step, &[], "background-color").as_deref(),
        Some("#22c55e")
    );
    // A button keeps its own (neutral) tone.
    assert_eq!(
        value(&world, button, &[], "background-color").as_deref(),
        Some("#3a414e")
    );
}

#[test]
fn widget_parts_are_themed() {
    let mut world = World::new();
    let gui = gui(&mut world, "Axcenity");
    let switch = child(&mut world, gui, ClassName::Toggle, "switch success");
    world
        .set_property(switch, "Value", Value::Bool(true))
        .unwrap();
    let mut interaction = UiInteraction::default();
    let layout = interaction.layout(&world, (800, 600), &[], UiInput::default(), None, 0.0);
    // The track is drawn in the success green, a pill.
    let green = [
        0x22 as f32 / 255.0,
        0xc5 as f32 / 255.0,
        0x5e as f32 / 255.0,
    ];
    assert!(
        layout.draw_items.iter().any(|item| matches!(
            item,
            UiDrawItem::Rectangle(r) if r.shadow.is_none()
                && (0..3).all(|i| (r.color[i] - green[i]).abs() < 0.01)
        )),
        "no green track"
    );
}

#[test]
fn every_theme_has_a_swatch_of_its_own() {
    let swatches: Vec<_> = THEMES
        .iter()
        .map(|theme| super::swatch(theme.name).unwrap_or_else(|| panic!("{}", theme.name)))
        .collect();
    // Axcenity's primary is its blue, #3b82f6.
    let blue = swatches[0][2];
    assert!(
        (blue.r - 0x3b as f32 / 255.0).abs() < 0.01 && (blue.b - 0xf6 as f32 / 255.0).abs() < 0.01
    );
    // No two themes look the same.
    for (i, a) in swatches.iter().enumerate() {
        for b in &swatches[i + 1..] {
            assert_ne!(a, b);
        }
    }
    assert_eq!(super::swatch("Not a theme"), None);
    assert_eq!(super::swatch(""), None);
}
