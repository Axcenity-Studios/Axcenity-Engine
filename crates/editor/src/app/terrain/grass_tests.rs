//! Grass layers in the editor (foliage plan G1).

use super::*;
use crate::terrain_studio::grass::GRASS_PRESETS;
use crate::terrain_studio::grass::{grass_layers, painted_grass};

#[test]
fn a_grass_preset_adds_a_selected_layer_as_one_step() {
    let parent = std::env::temp_dir().join(format!("axcenity-editor-grass-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Grass Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 64.0,
        length: 64.0,
        height: 16.0,
        samples: 33,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    let lawn = GRASS_PRESETS
        .into_iter()
        .find(|p| p.name == "Lawn")
        .unwrap();
    app.terrain_action(TerrainAction::AddGrass(lawn));
    let layers = grass_layers(&app.world, terrain);
    assert_eq!(layers.len(), 1);
    let layer = app.world.get(layers[0]).unwrap();
    assert_eq!(layer.name(), "Lawn");
    assert_eq!(layer.property("BladeHeight"), Some(&Value::Number(0.22)));
    assert_eq!(layer.property("Lawn"), Some(&Value::Number(1.0)));
    assert_eq!(app.selected, Some(layers[0]));
    assert_eq!(app.history.undo_label(), Some("Add Lawn"));
    app.undo();
    assert!(grass_layers(&app.world, terrain).is_empty());
    app.redo();
    assert_eq!(grass_layers(&app.world, terrain).len(), 1);
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn every_grass_preset_sets_only_grass_layer_properties() {
    let mut world = World::new();
    let layer = world.create(ClassName::GrassLayer).unwrap();
    for preset in GRASS_PRESETS {
        for (property, value) in preset.properties() {
            assert!(
                world.get(layer).unwrap().property(property).is_some(),
                "{}: {property} isn't a GrassLayer property",
                preset.name
            );
            world
                .set_property(layer, property, value)
                .unwrap_or_else(|e| panic!("{}: {property}: {e:?}", preset.name));
        }
    }
}

fn grass_app(name: &str) -> (EditorApp, InstanceId, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-grass-brush-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Grass Brush Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 64.0,
        length: 64.0,
        height: 16.0,
        samples: 33,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    (app, terrain, parent)
}

fn stroke(app: &mut EditorApp, at: Vec3, shift: bool) {
    let modifiers = if shift {
        egui::Modifiers::SHIFT
    } else {
        egui::Modifiers::NONE
    };
    for (pressed, down, released) in [(true, true, false), (false, false, true)] {
        app.terrain_pointer(TerrainPointer {
            point: Some(at),
            pressed,
            down,
            released,
            picked: false,
            seconds: 1.0 / 60.0,
            modifiers,
        });
    }
}

fn wind(app: &EditorApp) -> Value {
    app.world
        .get(app.world.workspace())
        .unwrap()
        .property("GlobalWind")
        .cloned()
        .unwrap()
}

/// Paul (2026-12-02): grass as a terrain tool, painting any grass type,
/// swaying in the wind on its own.
#[test]
fn the_grass_brush_paints_a_type_that_sways_saves_undoes_and_shift_erases() {
    let (mut app, terrain, parent) = grass_app("paint");
    let calm = wind(&app);
    app.terrain.pick(Some(TerrainTool::Grass));
    app.terrain.brush.radius = 4.0;
    app.terrain.brush.strength = 1.0;
    app.terrain.brush.falloff = 0.0;
    // Picking a type adds it as a painted layer, with a breeze, in one step.
    let tall = GRASS_PRESETS
        .into_iter()
        .find(|p| p.name == "Tall Grass")
        .unwrap();
    app.terrain_action(TerrainAction::PaintGrass(tall));
    let painted = painted_grass(&app.world, terrain);
    assert_eq!(painted.len(), 1);
    let (layer, slot) = painted[0];
    assert_eq!(app.terrain.grass_type, Some(layer));
    assert_eq!(app.world.get(layer).unwrap().name(), "Tall Grass");
    assert_eq!(app.history.undo_label(), Some("Add Tall Grass Grass"));
    assert_ne!(wind(&app), calm, "a calm world gets a breeze");
    // Picking it again picks the same layer, no new step.
    app.terrain_action(TerrainAction::PaintGrass(tall));
    assert_eq!(painted_grass(&app.world, terrain).len(), 1);
    assert_eq!(app.history.undo_label(), Some("Add Tall Grass Grass"));
    // It grows only where painted.
    stroke(&mut app, Vec3::ZERO, false);
    assert_eq!(app.history.undo_label(), Some("Paint Tall Grass"));
    let data = app.world.terrain(terrain).unwrap();
    assert_eq!(data.grass_at(16, 16, slot), 1.0);
    assert_eq!(data.grass_at(1, 1, slot), 0.0);
    // It saves with the terrain.
    assert!(app.save());
    let project = app.project.as_ref().unwrap().folder.clone();
    assert!(
        project
            .join("assets/terrain/Terrain/grass-1-4.png")
            .exists()
    );
    // Shift erases.
    stroke(&mut app, Vec3::ZERO, true);
    assert_eq!(app.history.undo_label(), Some("Erase Grass"));
    assert!(!app.world.terrain(terrain).unwrap().has_grass());
    app.undo();
    assert!(app.world.terrain(terrain).unwrap().has_grass());
    app.undo();
    assert!(!app.world.terrain(terrain).unwrap().has_grass());
    // Undoing the type takes the layer and the breeze away together.
    app.undo();
    assert!(painted_grass(&app.world, terrain).is_empty());
    assert_eq!(wind(&app), calm);
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn painting_with_no_type_starts_a_wild_meadow_and_each_type_gets_its_own_slot() {
    let (mut app, terrain, parent) = grass_app("slots");
    app.terrain.pick(Some(TerrainTool::Grass));
    app.terrain.brush.radius = 3.0;
    stroke(&mut app, Vec3::ZERO, false);
    let painted = painted_grass(&app.world, terrain);
    assert_eq!(painted.len(), 1);
    assert_eq!(app.world.get(painted[0].0).unwrap().name(), "Wild Meadow");
    assert!(
        app.world
            .terrain(terrain)
            .unwrap()
            .has_grass_in(painted[0].1)
    );
    for preset in GRASS_PRESETS {
        app.terrain_action(TerrainAction::PaintGrass(preset));
    }
    let painted = painted_grass(&app.world, terrain);
    assert_eq!(painted.len(), GRASS_PRESETS.len());
    let mut slots: Vec<usize> = painted.iter().map(|&(_, slot)| slot).collect();
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), GRASS_PRESETS.len(), "one slot each");
    // A GrassLayer selected in Explorer edits its terrain.
    app.terrain.target = None;
    assert_eq!(
        crate::terrain_studio::terrain_of(&app.world, painted[2].0),
        Some(terrain)
    );
    std::fs::remove_dir_all(parent).unwrap();
}

/// Paul's new project (2026-12-29): its Lowland Forest's grass was saved
/// as Forest Grass made it then. Opening it gives an untouched layer, at
/// either of the older versions' numbers, today's preset, and leaves one
/// the user changed as they set it.
#[test]
fn an_untouched_old_forest_grass_takes_todays_preset_when_opened() {
    let (mut app, terrain, parent) = grass_app("old-forest-grass");
    let forest = crate::terrain_studio::grass::FOREST_GRASS;
    for _ in 0..3 {
        app.terrain_action(TerrainAction::AddGrass(forest));
    }
    let layers = grass_layers(&app.world, terrain);
    assert_eq!(layers.len(), 3);
    // As a project saved them, each by the preset's name.
    for &layer in &layers {
        app.world.set_name(layer, forest.name.to_owned()).unwrap();
    }
    let set = |app: &mut EditorApp, layer, numbers: &[(&str, f64)]| {
        for &(name, value) in numbers {
            app.world
                .set_property(layer, name, Value::Number(value))
                .unwrap();
        }
    };
    let older = [
        ("BladeHeight", 1.1),
        ("Dryness", 0.25),
        ("Weeds", 0.14),
        ("Flowers", 0.02),
        ("SeedHeads", 0.03),
        ("DeadBrush", 0.12),
    ];
    // The first version, and the one after it.
    set(&mut app, layers[0], &older);
    set(
        &mut app,
        layers[0],
        &[("Clumping", 0.65), ("ClumpSize", 5.0)],
    );
    set(&mut app, layers[1], &older);
    set(
        &mut app,
        layers[1],
        &[("Clumping", 0.45), ("ClumpSize", 6.0)],
    );
    // The user's own: the second version, thicker.
    set(&mut app, layers[2], &older);
    set(
        &mut app,
        layers[2],
        &[("Clumping", 0.45), ("Density", 20.0)],
    );
    let changed = super::refresh_old_grass_presets(&mut app.world);
    assert_eq!(changed, vec!["Forest Grass".to_owned(); 2]);
    let number = |layer, name| app.world.get(layer).unwrap().property(name).cloned();
    for &layer in &layers[..2] {
        for &(name, value) in forest.numbers {
            assert_eq!(number(layer, name), Some(Value::Number(value)), "{name}");
        }
    }
    assert_eq!(number(layers[2], "BladeHeight"), Some(Value::Number(1.1)));
    assert_eq!(number(layers[2], "Density"), Some(Value::Number(20.0)));
    // Today's is left as it is.
    assert!(super::refresh_old_grass_presets(&mut app.world).is_empty());
    std::fs::remove_dir_all(parent).unwrap();
}

/// The coordinator (2026-12-29): Wildflowers had a few flowers sunk in the
/// grass beside photos of a flowering meadow. An untouched old layer takes
/// today's many more as the project opens; one with its own share keeps it.
#[test]
fn an_untouched_old_wildflowers_takes_todays_flowers_when_opened() {
    let (mut app, terrain, parent) = grass_app("old-wildflowers");
    let meadow = crate::terrain_studio::grass::WILDFLOWERS;
    for _ in 0..2 {
        app.terrain_action(TerrainAction::AddGrass(meadow));
    }
    let layers = grass_layers(&app.world, terrain);
    assert_eq!(layers.len(), 2);
    for (i, &layer) in layers.iter().enumerate() {
        app.world.set_name(layer, meadow.name.to_owned()).unwrap();
        let flowers = if i == 0 { 0.3 } else { 0.4 };
        app.world
            .set_property(layer, "Flowers", Value::Number(flowers))
            .unwrap();
    }
    let changed = super::refresh_old_grass_presets(&mut app.world);
    assert_eq!(changed, vec!["Wildflowers".to_owned()]);
    let flowers = |layer| app.world.get(layer).unwrap().property("Flowers").cloned();
    assert_eq!(flowers(layers[0]), Some(Value::Number(0.9)));
    assert_eq!(flowers(layers[1]), Some(Value::Number(0.4)));
    std::fs::remove_dir_all(parent).unwrap();
}

/// The Lawn grass type was a field's tufts, only short: from the editor's
/// view it read as leafy rows like a crop. Today's grows as a mown lawn
/// (`Lawn` 1), shorter and a watered lawn's deeper green, and an untouched
/// old one takes it, colours too, as the project opens.
#[test]
fn an_untouched_old_lawn_grows_as_a_mown_lawn_when_opened() {
    let (mut app, terrain, parent) = grass_app("old-lawn");
    let lawn = crate::terrain_studio::grass::LAWN;
    assert_eq!(lawn.name, "Lawn");
    app.terrain_action(TerrainAction::AddGrass(lawn));
    let layer = grass_layers(&app.world, terrain)[0];
    app.world.set_name(layer, lawn.name.to_owned()).unwrap();
    let old = [("BladeHeight", 0.35), ("Lawn", 0.0)];
    for (name, value) in old {
        app.world
            .set_property(layer, name, Value::Number(value))
            .unwrap();
    }
    // As the layer was made then: the layer's own colours.
    for name in ["RootColor", "TipColor"] {
        let grey = Value::Color3(axcenity_core::Color3::new(0.5, 0.5, 0.5));
        app.world.set_property(layer, name, grey).unwrap();
    }
    assert_eq!(
        super::refresh_old_grass_presets(&mut app.world),
        vec!["Lawn".to_owned()]
    );
    let instance = app.world.get(layer).unwrap();
    for (name, value) in lawn.properties() {
        assert_eq!(instance.property(name), Some(&value), "{name}");
    }
    assert_eq!(instance.property("Lawn"), Some(&Value::Number(1.0)));
    std::fs::remove_dir_all(parent).unwrap();
}

/// Paul (2026-12-29): grass a layer grows over the whole terrain (no brush
/// painted it) couldn't be taken away. Right-click Remove grass here takes
/// it away under the brush as one step and leaves the Grass brush in its
/// Thin mode; Thin leaves some, Shift brings it back, and Shift with the
/// paint brush takes it away too, without adding a grass type to do it.
#[test]
fn grass_a_layer_grows_everywhere_is_removed_thinned_and_brought_back_in_the_scene() {
    let (mut app, terrain, parent) = grass_app("thin");
    let lawn = GRASS_PRESETS
        .into_iter()
        .find(|p| p.name == "Lawn")
        .unwrap();
    app.terrain_action(TerrainAction::AddGrass(lawn));
    assert!(painted_grass(&app.world, terrain).is_empty());
    app.terrain.brush.radius = 4.0;
    app.terrain.brush.strength = 1.0;
    app.terrain.brush.falloff = 0.0;
    let at = |app: &EditorApp| {
        let data = app.world.terrain(terrain).unwrap();
        data.thinned_at(16, 16)
    };
    let middle = Vec3::new(0.0, 0.0, 0.0);
    app.grass_picked(crate::viewport::GrassPick {
        terrain,
        point: middle,
        remove: true,
    });
    assert_eq!(app.terrain.tool, Some(TerrainTool::Grass));
    assert_eq!(app.terrain.grass_mode, GrassMode::Thin);
    assert_eq!(at(&app), 1.0, "all the grass is gone there");
    assert_eq!(
        app.world.terrain(terrain).unwrap().thinned_at(2, 2),
        0.0,
        "away from the brush it grows"
    );
    assert_eq!(app.history.undo_label(), Some("Remove Grass"));
    app.undo();
    assert_eq!(at(&app), 0.0);
    app.redo();
    assert_eq!(at(&app), 1.0);
    // Thin grass here leaves half; Shift brings all of it back.
    app.grass_picked(crate::viewport::GrassPick {
        terrain,
        point: middle,
        remove: false,
    });
    assert_eq!(
        app.terrain.grass_leave,
        crate::terrain_studio::GRASS_THIN_LEAVE
    );
    assert!((at(&app) - 0.5).abs() < 0.01, "{}", at(&app));
    assert_eq!(app.history.undo_label(), Some("Thin Grass"));
    stroke(&mut app, middle, true);
    assert_eq!(at(&app), 0.0);
    assert_eq!(app.history.undo_label(), Some("Bring Back Grass"));
    // The paint brush's Shift erases every grass there, adding no type.
    app.terrain.grass_mode = GrassMode::Paint;
    stroke(&mut app, middle, true);
    assert_eq!(at(&app), 1.0);
    assert_eq!(app.history.undo_label(), Some("Erase Grass"));
    assert!(painted_grass(&app.world, terrain).is_empty());
    std::fs::remove_dir_all(parent).unwrap();
}
