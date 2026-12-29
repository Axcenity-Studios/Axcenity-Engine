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

/// The texts the Finishes step draws for `plan`, with nothing selected.
fn finishes_texts(app: &mut EditorApp) -> Vec<String> {
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 1400.0));
    let ctx = crate::theme::test_context();
    let mut shown = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        };
        show_step(&ctx, Step::Finishes);
        let out = crate::theme::run(&ctx, input, |ui| app.floor_plan_panel(ui.ctx(), viewport));
        shown.clear();
        for clipped in &out.shapes {
            texts_in(&clipped.shape, &mut shown);
        }
    }
    shown
}

/// Where `text` is first drawn among `texts`.
fn at(texts: &[String], text: &str) -> usize {
    texts
        .iter()
        .position(|t| t == text)
        .unwrap_or_else(|| panic!("no {text:?} in {texts:?}"))
}

#[test]
fn the_trim_row_shows_painted_the_projects_most_used_then_a_basic_set_and_more() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    let tiles = "assets/materials/Blue tiles.material.json";
    let _ = app
        .world
        .set_property(plan, "TrimMaterialVariant", Value::String(tiles.into()));
    // Two other buildings with oak trims: oak is the most used.
    let workspace = app.world.workspace();
    for _ in 0..2 {
        let other = app
            .world
            .create(axcenity_core::ClassName::FloorPlan)
            .unwrap();
        let _ = app
            .world
            .set_property(other, "TrimMaterialVariant", Value::String(OAK.into()));
        let _ = app.world.set_parent(other, Some(workspace));
    }
    app.history.seal();
    app.select_from_viewport(Some(plan));
    let texts = finishes_texts(&mut app);
    // The tiles start at Painted, after the row's label and the name of
    // what the trim is now.
    let trim = at(&texts, "Trim");
    let first = trim + at(&texts[trim..], "Painted");
    let tile = |name| at(&texts[first..], name);
    // Painted first, then the project's own (most used first), then the
    // basic set, then More.
    assert!(tile("Painted") < tile("Stained oak"), "{texts:?}");
    assert!(tile("Stained oak") < tile("Blue tiles"), "{texts:?}");
    assert!(tile("Blue tiles") < tile("Painted wood"), "{texts:?}");
    for name in ["Painted wood", "Dark walnut", "Matte black metal"] {
        assert!(tile(name) < tile("More"), "{name}: {texts:?}");
    }
    assert_eq!(
        texts[trim..].iter().filter(|t| *t == "Blue tiles").count(),
        2,
        "its name beside Trim, and its tile once: {texts:?}"
    );
    assert_eq!(
        texts[trim..].iter().filter(|t| *t == "Stained oak").count(),
        1,
        "a basic material the project uses is shown once, with the most used"
    );
}

#[test]
fn the_walls_rows_are_tiles_match_and_plain_first_with_each_sides_own_finishes() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.history.seal();
    app.select_from_viewport(Some(plan));
    let texts = finishes_texts(&mut app);
    let outside = at(&texts, "House outside");
    let inside = at(&texts, "House inside");
    assert!(outside < inside);
    let (outs, ins) = (&texts[outside..inside], &texts[inside..]);
    assert!(at(outs, "Plain wall") < at(outs, "Red brick"), "{outs:?}");
    for name in [
        "Lap siding",
        "Board and batten",
        "Stucco",
        "Fieldstone",
        "More",
    ] {
        assert!(outs.contains(&name.to_owned()), "{name}: {outs:?}");
    }
    for name in ["Painted drywall", "Wood paneling", "Wainscoting", "More"] {
        assert!(ins.contains(&name.to_owned()), "{name}: {ins:?}");
    }
    assert!(
        !outs.contains(&"Match house".to_owned()),
        "the house itself has nothing to match"
    );

    // A selected wall's own sides start with what they'd match.
    let wall = Plan::of(&app.world, plan).unwrap().walls[0].id;
    app.select_from_viewport(Some(wall));
    let texts = finishes_texts(&mut app);
    let outside = at(&texts, "Outside");
    let inside = at(&texts, "Inside");
    assert!(at(&texts[outside..inside], "Match house") < at(&texts[outside..inside], "Plain wall"));
    assert!(at(&texts[inside..], "Match room") < at(&texts[inside..], "Plain wall"));
}

#[test]
fn a_selected_walls_finish_tiles_lead_its_properties() {
    let mut app = EditorApp::new(None);
    let plan = two_rooms(&mut app);
    app.history.seal();
    let wall = Plan::of(&app.world, plan).unwrap().walls[0].id;
    app.select_from_viewport(Some(wall));
    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360.0, 1400.0));
    let ctx = crate::theme::test_context();
    let mut shown = Vec::new();
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        };
        let out = crate::theme::run(&ctx, input, |ui| app.properties_pane(ui));
        shown.clear();
        for clipped in &out.shapes {
            texts_in(&clipped.shape, &mut shown);
        }
    }
    // The tiles come before the wall's own rows, which no longer repeat
    // the finish outside Advanced.
    assert!(at(&shown, "Outside") < at(&shown, "Height"), "{shown:?}");
    assert!(at(&shown, "Stucco") < at(&shown, "Height"), "{shown:?}");
    assert!(!shown.contains(&"Outside finish".to_owned()), "{shown:?}");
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
