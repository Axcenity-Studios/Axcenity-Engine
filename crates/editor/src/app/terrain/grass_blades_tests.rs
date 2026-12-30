//! Painting a grass layer grows grass blades there.

use super::*;

/// A project with a new 128 by 64 unit terrain (its first layer Grass,
/// its second Dirt) and the Paint brush picked.
fn app_with_paint_brush(name: &str) -> (EditorApp, InstanceId, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-blades-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Blades Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 64.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    app.terrain.pick(Some(TerrainTool::Paint));
    app.terrain.brush.radius = 8.0;
    (app, terrain, parent)
}

/// One click of the brush `x` units along from the terrain's middle.
fn paint_at(app: &mut EditorApp, terrain: InstanceId, x: f32) {
    click_at(app, terrain, x, egui::Modifiers::NONE);
}

/// One click with `modifiers` held (Shift erases).
fn click_at(app: &mut EditorApp, terrain: InstanceId, x: f32, modifiers: egui::Modifiers) {
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let (x, z) = (placement.position.x + x, placement.position.z);
    let start = Vec3::new(x, placement.ground_y(data, x, z).unwrap(), z);
    let at = |pressed, released| TerrainPointer {
        point: Some(start),
        pressed,
        down: pressed,
        released,
        modifiers,
        seconds: 1.0 / 60.0,
        ..Default::default()
    };
    app.terrain_pointer(at(true, false));
    app.terrain_pointer(at(false, true));
}

/// The terrain's GrassLayers' names.
fn grass_names(app: &EditorApp, terrain: InstanceId) -> Vec<String> {
    crate::terrain_studio::grass::grass_layers(&app.world, terrain)
        .into_iter()
        .filter_map(|id| app.world.get(id).map(|l| l.name().to_owned()))
        .collect()
}

#[test]
fn painting_grass_grows_wild_meadow_blades_in_the_same_undo_step() {
    let (mut app, terrain, folder) = app_with_paint_brush("grass");
    assert!(grass_names(&app, terrain).is_empty());
    let steps = app.history.undo_labels().len();
    app.terrain.paint_layer = 0;
    paint_at(&mut app, terrain, 0.0);
    assert_eq!(app.history.undo_label(), Some("Paint Grass"));
    assert_eq!(app.history.undo_labels().len(), steps + 1);
    assert_eq!(grass_names(&app, terrain), ["Wild Meadow"]);
    let layer = crate::terrain_studio::grass::grass_layers(&app.world, terrain)[0];
    let slot = axcenity_scene::grass_paint_slot(app.world.get(layer).unwrap());
    assert_eq!(slot, Some(0));
    assert!(app.world.terrain(terrain).unwrap().has_grass_in(0));
    // A second stroke paints the same type.
    paint_at(&mut app, terrain, 30.0);
    assert_eq!(grass_names(&app, terrain), ["Wild Meadow"]);
    // Undoing both takes the layer and its blades away; redo brings them.
    app.undo();
    app.undo();
    assert!(grass_names(&app, terrain).is_empty());
    assert!(!app.world.terrain(terrain).unwrap().has_grass_in(0));
    app.redo();
    assert_eq!(grass_names(&app, terrain), ["Wild Meadow"]);
    assert!(app.world.terrain(terrain).unwrap().has_grass_in(0));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn shift_erasing_grass_paint_takes_its_blades_too() {
    let (mut app, terrain, folder) = app_with_paint_brush("erase");
    app.terrain.paint_layer = 0;
    paint_at(&mut app, terrain, 0.0);
    assert!(app.world.terrain(terrain).unwrap().has_grass_in(0));
    // Shift with the Grass layer picked: back to the automatic ground, and
    // the blades the brush grew there go (the layer stays for the rest).
    // (Each click takes a share of what's left, as erasing paint does.)
    app.terrain.brush.strength = 1.0;
    for _ in 0..30 {
        click_at(&mut app, terrain, 0.0, egui::Modifiers::SHIFT);
    }
    assert_eq!(app.history.undo_label(), Some("Erase Terrain Paint"));
    assert!(!app.world.terrain(terrain).unwrap().has_grass_in(0));
    assert_eq!(grass_names(&app, terrain), ["Wild Meadow"]);
    // With the Dirt layer picked, Shift leaves blades alone.
    paint_at(&mut app, terrain, 0.0);
    app.terrain.paint_layer = 1;
    click_at(&mut app, terrain, 0.0, egui::Modifiers::SHIFT);
    assert!(app.world.terrain(terrain).unwrap().has_grass_in(0));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn unticked_or_painting_dirt_grows_no_blades() {
    let (mut app, terrain, folder) = app_with_paint_brush("dirt");
    app.terrain.paint_layer = 1;
    paint_at(&mut app, terrain, 0.0);
    assert_eq!(app.history.undo_label(), Some("Paint Dirt"));
    assert!(grass_names(&app, terrain).is_empty());
    app.terrain.paint_layer = 0;
    app.terrain.grow_blades = false;
    paint_at(&mut app, terrain, 30.0);
    assert_eq!(app.history.undo_label(), Some("Paint Grass"));
    assert!(grass_names(&app, terrain).is_empty());
    assert!(!app.world.terrain(terrain).unwrap().has_grass_in(0));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn only_grass_meadow_and_lawn_layers_count_as_grass() {
    use crate::terrain_studio::grass::is_grass_layer;
    for name in ["Grass", "Forest Grass", "Meadow", "Lawn 2"] {
        assert!(is_grass_layer(name), "{name}");
    }
    for name in ["Dirt", "Rock", "Bank Mud", "Forest Floor"] {
        assert!(!is_grass_layer(name), "{name}");
    }
}
