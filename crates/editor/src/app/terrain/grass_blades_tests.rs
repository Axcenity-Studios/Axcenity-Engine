//! Painting a grass layer grows grass blades there.

use super::*;
use crate::terrain_studio::grass::PaintedBlades;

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

/// How much of the painted grass named `name` grows at the sample nearest
/// `x` units along from the middle (0 to 1; 0 if there's no such type).
fn grass_at(app: &EditorApp, terrain: InstanceId, x: f32, name: &str) -> f32 {
    let Some(slot) = crate::terrain_studio::grass::painted_grass(&app.world, terrain)
        .into_iter()
        .find(|&(id, _)| app.world.get(id).is_some_and(|l| l.name() == name))
        .map(|(_, slot)| slot)
    else {
        return 0.0;
    };
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let at = Vec2::new(placement.position.x + x, placement.position.z);
    let (size_x, size_z) = data.size();
    let (mut best, mut nearest) = ((0, 0), f32::MAX);
    for z in 0..size_z {
        for x in 0..size_x {
            let distance = placement
                .to_world_xz(data, Vec2::new(x as f32, z as f32))
                .distance(at);
            if distance < nearest {
                (best, nearest) = ((x, z), distance);
            }
        }
    }
    data.grass_at(best.0, best.1, slot)
}

#[test]
fn painting_grass_grows_short_grass_blades_in_the_same_undo_step() {
    let (mut app, terrain, folder) = app_with_paint_brush("grass");
    assert_eq!(app.terrain.blades, PaintedBlades::ShortGrass, "the default");
    assert!(grass_names(&app, terrain).is_empty());
    let steps = app.history.undo_labels().len();
    app.terrain.paint_layer = 0;
    paint_at(&mut app, terrain, 0.0);
    assert_eq!(app.history.undo_label(), Some("Paint Grass"));
    assert_eq!(app.history.undo_labels().len(), steps + 1);
    assert_eq!(grass_names(&app, terrain), ["Short Grass"]);
    let layer = crate::terrain_studio::grass::grass_layers(&app.world, terrain)[0];
    let slot = axcenity_scene::grass_paint_slot(app.world.get(layer).unwrap());
    assert_eq!(slot, Some(0));
    assert!(grass_at(&app, terrain, 0.0, "Short Grass") > 0.0);
    // A second stroke paints the same type.
    paint_at(&mut app, terrain, 30.0);
    assert_eq!(grass_names(&app, terrain), ["Short Grass"]);
    // Undoing both takes the layer and its blades away; redo brings them.
    app.undo();
    app.undo();
    assert!(grass_names(&app, terrain).is_empty());
    assert!(!app.world.terrain(terrain).unwrap().has_grass_in(0));
    app.redo();
    assert_eq!(grass_names(&app, terrain), ["Short Grass"]);
    assert!(app.world.terrain(terrain).unwrap().has_grass_in(0));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn another_kind_changes_only_new_strokes_and_takes_the_place_of_old_grass() {
    let (mut app, terrain, folder) = app_with_paint_brush("kinds");
    app.terrain.paint_layer = 0;
    app.terrain.brush.strength = 1.0;
    paint_at(&mut app, terrain, 0.0);
    paint_at(&mut app, terrain, 30.0);
    app.terrain.blades = PaintedBlades::WildMeadow;
    for _ in 0..30 {
        paint_at(&mut app, terrain, 0.0);
    }
    assert_eq!(grass_names(&app, terrain), ["Short Grass", "Wild Meadow"]);
    // Where Wild Meadow was painted it took the Short Grass's place...
    assert_eq!(grass_at(&app, terrain, 0.0, "Short Grass"), 0.0);
    assert_eq!(grass_at(&app, terrain, 0.0, "Wild Meadow"), 1.0);
    // ...and the Short Grass painted before elsewhere is as it was.
    assert!(grass_at(&app, terrain, 30.0, "Short Grass") > 0.5);
    assert_eq!(grass_at(&app, terrain, 30.0, "Wild Meadow"), 0.0);
    // Lawn next, then Short Grass again: back to the layer there is.
    app.terrain.blades = PaintedBlades::Lawn;
    paint_at(&mut app, terrain, -30.0);
    app.terrain.blades = PaintedBlades::ShortGrass;
    paint_at(&mut app, terrain, -30.0);
    assert_eq!(
        grass_names(&app, terrain),
        ["Short Grass", "Wild Meadow", "Lawn"]
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_whole_terrain_layer_of_the_same_name_gets_one_painted_layer_beside_it() {
    let (mut app, terrain, folder) = app_with_paint_brush("named");
    let short = PaintedBlades::ShortGrass.preset().unwrap();
    let mut moves = Vec::new();
    app.make_grass(terrain, short, None, &mut moves).unwrap();
    app.terrain.paint_layer = 0;
    paint_at(&mut app, terrain, 0.0);
    paint_at(&mut app, terrain, 30.0);
    assert_eq!(grass_names(&app, terrain), ["Short Grass", "Short Grass2"]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn shift_erasing_grass_paint_takes_its_blades_too() {
    let (mut app, terrain, folder) = app_with_paint_brush("erase");
    app.terrain.paint_layer = 0;
    paint_at(&mut app, terrain, 0.0);
    app.terrain.blades = PaintedBlades::Lawn;
    paint_at(&mut app, terrain, 4.0);
    assert!(app.world.terrain(terrain).unwrap().has_grass_in(0));
    // Shift with the Grass layer picked: back to the automatic ground, and
    // every kind's blades there go (the layers stay for the rest).
    // (Each click takes a share of what's left, as erasing paint does.)
    // A bigger brush, over all of both strokes.
    app.terrain.brush.strength = 1.0;
    app.terrain.brush.radius = 14.0;
    for _ in 0..30 {
        click_at(&mut app, terrain, 2.0, egui::Modifiers::SHIFT);
    }
    assert_eq!(app.history.undo_label(), Some("Erase Terrain Paint"));
    let data = app.world.terrain(terrain).unwrap();
    assert!(!data.has_grass_in(0) && !data.has_grass_in(1));
    assert_eq!(grass_names(&app, terrain), ["Short Grass", "Lawn"]);
    // With the Dirt layer picked, Shift leaves blades alone.
    paint_at(&mut app, terrain, 0.0);
    app.terrain.paint_layer = 1;
    click_at(&mut app, terrain, 0.0, egui::Modifiers::SHIFT);
    assert!(app.world.terrain(terrain).unwrap().has_grass_in(1));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn none_or_painting_dirt_grows_no_blades() {
    let (mut app, terrain, folder) = app_with_paint_brush("dirt");
    app.terrain.paint_layer = 1;
    paint_at(&mut app, terrain, 0.0);
    assert_eq!(app.history.undo_label(), Some("Paint Dirt"));
    assert!(grass_names(&app, terrain).is_empty());
    app.terrain.paint_layer = 0;
    app.terrain.blades = PaintedBlades::None;
    paint_at(&mut app, terrain, 30.0);
    assert_eq!(app.history.undo_label(), Some("Paint Grass"));
    assert!(grass_names(&app, terrain).is_empty());
    assert!(!app.world.terrain(terrain).unwrap().has_grass_in(0));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_kind_last_picked_is_remembered() {
    let ctx = egui::Context::default();
    assert_eq!(PaintedBlades::remembered(&ctx), None);
    PaintedBlades::Lawn.remember(&ctx);
    assert_eq!(PaintedBlades::remembered(&ctx), Some(PaintedBlades::Lawn));
    for kind in PaintedBlades::ALL {
        kind.remember(&ctx);
        assert_eq!(PaintedBlades::remembered(&ctx), Some(kind));
    }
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
    assert!(super::made_from("Short Grass", "Short Grass"));
    assert!(super::made_from("Short Grass2", "Short Grass"));
    assert!(super::made_from("Short Grass 2", "Short Grass"));
    assert!(!super::made_from("Short Grass Tall", "Short Grass"));
    assert!(!super::made_from("Lawn", "Short Grass"));
}
