//! A floor plan's door and trim material rows (`app/plan_materials.rs`):
//! a pick goes on the selected doors or the plan in one undo step, the
//! plan is made again with it, and the rows draw in their steps.

use axcenity_core::Value;
use axcenity_procedural::floor_plan::{OpeningKind, Plan};

use super::floor_plan_panel::{Step, show_step};
use super::plan_drawing_tests::two_rooms;
use super::plan_materials::{Finish, open_row};
use super::*;

const OAK: &str = "assets/materials/architecture/Stained oak.material.json";

/// The pieces the plan drew with `path` as their material file.
fn drawn_with(app: &EditorApp, plan: InstanceId, path: &str) -> usize {
    app.world
        .descendants(plan)
        .into_iter()
        .filter(|&id| {
            app.world.get(id).unwrap().property("MaterialVariant")
                == Some(&Value::String(path.to_owned()))
        })
        .count()
}

/// The plan's doors.
fn doors_of(app: &EditorApp, plan: InstanceId) -> Vec<InstanceId> {
    Plan::of(&app.world, plan)
        .unwrap()
        .openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Door)
        .map(|o| o.id)
        .collect()
}

/// Every text `shape` draws.
fn texts_in(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
        egui::Shape::Vec(all) => all.iter().for_each(|s| texts_in(s, out)),
        _ => {}
    }
}

#[test]
fn a_door_or_trim_material_goes_on_in_one_undo_step_and_paint_takes_it_off() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.history.seal();
    let doors = doors_of(&app, plan);
    assert!(!doors.is_empty());
    let leaf = |app: &EditorApp| {
        app.world
            .get(doors[0])
            .unwrap()
            .property("LeafMaterialVariant")
            .cloned()
    };
    let trim = |app: &EditorApp| {
        app.world
            .get(plan)
            .unwrap()
            .property("TrimMaterialVariant")
            .cloned()
    };
    let empty = Some(Value::String(String::new()));
    assert_eq!(drawn_with(&app, plan, OAK), 0);

    app.set_plan_materials(
        &doors,
        "LeafMaterialVariant",
        "Door",
        &Finish::File(OAK.to_owned()),
    );
    assert_eq!(leaf(&app), Some(Value::String(OAK.to_owned())));
    let leaves = drawn_with(&app, plan, OAK);
    assert!(leaves > 0, "the doors are drawn in oak");

    app.set_plan_materials(
        &[plan],
        "TrimMaterialVariant",
        "Trim",
        &Finish::File(OAK.to_owned()),
    );
    assert_eq!(trim(&app), Some(Value::String(OAK.to_owned())));
    assert!(drawn_with(&app, plan, OAK) > leaves, "and the trims too");

    app.set_plan_materials(&[plan], "TrimMaterialVariant", "Trim", &Finish::Painted);
    assert_eq!(trim(&app), empty);
    assert_eq!(
        drawn_with(&app, plan, OAK),
        leaves,
        "Paint takes the trims' file off"
    );

    app.undo();
    assert_eq!(trim(&app), Some(Value::String(OAK.to_owned())));
    app.undo();
    app.undo();
    assert_eq!(
        (leaf(&app), trim(&app)),
        (empty.clone(), empty),
        "three picks, three steps"
    );
    assert_eq!(drawn_with(&app, plan, OAK), 0);
}

#[test]
fn the_door_row_is_in_doors_and_windows_and_the_trim_row_in_finishes() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.history.seal();
    let door = doors_of(&app, plan)[0];
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0));
    let texts = |app: &mut EditorApp, step: Step, salt: &'static str| {
        let ctx = crate::theme::test_context();
        let mut shown = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            };
            show_step(&ctx, step);
            open_row(&ctx, salt);
            let out = crate::theme::run(&ctx, input, |ui| app.floor_plan_panel(ui.ctx(), viewport));
            shown.clear();
            for clipped in &out.shapes {
                texts_in(&clipped.shape, &mut shown);
            }
        }
        shown
    };
    app.select_from_viewport(Some(door));
    let doors = texts(&mut app, Step::Openings, "plan door leaves");
    assert!(doors.iter().any(|t| t == "Door"), "{doors:?}");
    assert!(doors.iter().any(|t| t == "Painted"), "{doors:?}");
    assert!(
        doors.iter().any(|t| t == "Done"),
        "the picker is open: {doors:?}"
    );
    app.select_from_viewport(Some(plan));
    let finishes = texts(&mut app, Step::Finishes, "plan trims");
    assert!(finishes.iter().any(|t| t == "Trim"), "{finishes:?}");
    assert!(finishes.iter().any(|t| t == "Done"), "{finishes:?}");
}

#[test]
fn a_house_style_brings_its_materials_into_the_project_and_draws_with_them() {
    let folder = super::tests::copy_of_example("part", "house-style-materials");
    let mut app = EditorApp::new(Some(&folder));
    let plan = two_rooms(&mut app);
    app.history.seal();
    let style = axcenity_procedural::floor_plan::STYLES
        .iter()
        .find(|s| s.name == "Modern Farmhouse")
        .unwrap();
    // Every file a style names is one of the architectural materials.
    for style in axcenity_procedural::floor_plan::STYLES {
        for file in style.material_files() {
            assert!(
                architectural_materials::is_library_file(&file),
                "{}: {file}",
                style.name
            );
        }
    }
    app.apply_plan_style(plan, style);
    app.history.seal();
    assert!(
        app.history
            .undo_label()
            .is_some_and(|label| label.ends_with("Modern Farmhouse"))
    );
    for file in style.material_files() {
        assert!(folder.join(&file).exists(), "{file} not written");
    }
    const METAL: &str = "assets/materials/architecture/Matte black metal.material.json";
    const FLOOR: &str = "assets/materials/architecture/Light oak planks.material.json";
    assert!(drawn_with(&app, plan, METAL) > 0, "trims");
    assert!(drawn_with(&app, plan, FLOOR) > 0, "floors");
    assert!(drawn_with(&app, plan, OAK) > 0, "door leaves");
    assert_eq!(
        app.world
            .get(doors_of(&app, plan)[0])
            .unwrap()
            .property("LeafMaterialVariant"),
        Some(&Value::String(OAK.to_owned()))
    );
    // Another style takes them off again, and one undo puts them back.
    let cottage = axcenity_procedural::floor_plan::STYLES
        .iter()
        .find(|s| s.name == "Brick Cottage")
        .unwrap();
    app.apply_plan_style(plan, cottage);
    app.history.seal();
    assert_eq!(drawn_with(&app, plan, METAL), 0);
    assert_eq!(drawn_with(&app, plan, OAK), 0);
    app.undo();
    assert!(drawn_with(&app, plan, METAL) > 0);
}
