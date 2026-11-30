//! Grass layers in the editor (foliage plan G1).

use super::*;
use crate::terrain_studio::grass::GRASS_PRESETS;
use crate::terrain_studio::grass::grass_layers;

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
    assert_eq!(layer.property("BladeHeight"), Some(&Value::Number(0.35)));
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
