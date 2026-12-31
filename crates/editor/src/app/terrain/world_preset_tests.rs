//! World presets in the editor (procedural worlds PW3).

use super::*;
use crate::terrain_studio::{built_in_world_presets, scatter_rules};

fn app_with_terrain(name: &str) -> (EditorApp, PathBuf, InstanceId) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-world-presets-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "World Preset Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 128.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    app.refresh_world_presets();
    (app, parent, terrain)
}

fn children(app: &EditorApp, terrain: InstanceId) -> Vec<String> {
    axcenity_project::preset_objects(&app.world, terrain)
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect()
}

#[test]
fn six_worlds_are_built_in_and_each_sets_up_a_terrain() {
    let presets = built_in_world_presets();
    let names: Vec<&str> = presets.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Temperate Forest",
            "Alpine",
            "Desert",
            "Tropical Island",
            "Tundra",
            "Meadow"
        ]
    );
    let (mut app, folder, terrain) = app_with_terrain("built-in");
    for (index, preset) in presets.iter().enumerate() {
        app.terrain_action(TerrainAction::ApplyWorldPreset(index));
        let rules = scatter_rules(&app.world, terrain);
        let grass = crate::terrain_studio::grass::grass_layers(&app.world, terrain);
        assert!(
            !rules.is_empty() || !grass.is_empty(),
            "{} has rules or grass",
            preset.name
        );
        // Tree Studio's trees (grown into the project) and GrassLayers,
        // never the built-in block plants or grass cards.
        let project = app.project.as_ref().unwrap().folder.clone();
        for rule in rules {
            let models = app.world.get(rule).unwrap().property("Models");
            let models = models.and_then(Value::as_str).unwrap();
            assert!(!models.contains("plant:"), "{}: {models}", preset.name);
            for model in models
                .split(';')
                .map(str::trim)
                .filter(|m| m.ends_with(".glb"))
            {
                assert!(project.join(model).is_file(), "{}: {model}", preset.name);
            }
        }
        assert!(
            materials::layers(&app.world, terrain).len() >= 2,
            "{} has layers",
            preset.name
        );
        let water = app.world.get(terrain).unwrap().property("Water");
        assert_eq!(
            water,
            Some(&Value::Bool(preset.water.is_some())),
            "{}",
            preset.name
        );
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn materials_and_rules_only_keeps_the_shape_as_one_undo_step() {
    let (mut app, folder, terrain) = app_with_terrain("objects");
    let before = children(&app, terrain);
    let heights = app.world.terrain(terrain).unwrap().heights().to_vec();
    app.terrain_action(TerrainAction::ApplyWorldPreset(0));
    assert_eq!(
        children(&app, terrain),
        [
            "Grass",
            "Dirt",
            "Rock",
            "Bank Mud",
            "Forest Floor",
            "Lowland Forest",
            "Meadow Grass",
            "Meadow",
            "Forest Grass",
            "Wildflowers"
        ]
    );
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        heights.as_slice()
    );
    assert_eq!(
        app.history.undo_label(),
        Some("Use Temperate Forest Materials and Rules")
    );
    app.undo();
    assert_eq!(children(&app, terrain), before);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn generating_with_a_preset_applies_landscape_objects_and_water_together() {
    let (mut app, folder, terrain) = app_with_terrain("generate");
    app.terrain.new_terrain.samples = 65;
    app.terrain.new_terrain.width = 128.0;
    app.terrain.new_terrain.length = 128.0;
    let before = children(&app, terrain);
    let island = 3;
    app.terrain_action(TerrainAction::GenerateWorldPreset(island));
    assert_eq!(app.terrain.generator.preset, generate::Preset::Island);
    let ctx = egui::Context::default();
    while app.terrain.job.is_some() {
        std::thread::sleep(Duration::from_millis(5));
        app.poll_terrain_job(&ctx);
    }
    assert_eq!(children(&app, terrain), before, "nothing until Apply");
    app.terrain_action(TerrainAction::ApplyPreview);
    assert!(children(&app, terrain).contains(&"Jungle".to_owned()));
    assert_eq!(
        app.world.get(terrain).unwrap().property("Water"),
        Some(&Value::Bool(true))
    );
    // Its sea is a clear coastal sea, not the default's murky navy, and
    // its grass keeps above the water so the sand shows round it.
    let coastal = axcenity_core::water::presets::water_preset("Coastal Sea").unwrap();
    assert!(coastal.look_matches(app.world.get(terrain).unwrap()));
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let level = match app.world.get(terrain).unwrap().property("WaterLevel") {
        Some(Value::Number(level)) => *level as f32,
        other => panic!("{other:?}"),
    };
    let rules = axcenity_terrain::materials::MaterialRules::of(&app.world, terrain);
    let names: Vec<String> = materials::layers(&app.world, terrain)
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    let grass = names.iter().position(|name| name == "Grass").unwrap();
    let at_water = rules.auto_weights(
        level - placement.position.y,
        5.0,
        axcenity_terrain::shore::FAR_FROM_WATER,
        axcenity_render::glam::Vec2::new(40.0, 40.0),
    );
    assert!(at_water[grass] < 0.1, "{names:?} {at_water:?}");
    assert!(app.terrain.pending_world.is_none());
    assert_eq!(app.history.undo_label(), Some("Generate Tropical Island"));
    let generated = app.world.terrain(terrain).unwrap().heights().to_vec();
    app.undo();
    assert_eq!(children(&app, terrain), before);
    assert_ne!(
        app.world.terrain(terrain).unwrap().heights(),
        generated.as_slice()
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_terrain_saved_as_a_preset_is_listed_and_makes_the_same_setup() {
    let (mut app, folder, terrain) = app_with_terrain("save");
    app.terrain_action(TerrainAction::ApplyWorldPreset(1));
    let setup = children(&app, terrain);
    app.terrain_action(TerrainAction::SaveWorldPreset("My Valley".into()));
    let project = app.project.as_ref().unwrap().folder.clone();
    assert!(project.join("presets/My Valley.axworld").is_file());
    let index = app.terrain.world_preset;
    assert_eq!(app.world_presets.list[index].name, "My Valley");
    assert_eq!(app.world_presets.list.len(), 7);

    app.terrain_action(TerrainAction::ApplyWorldPreset(2));
    assert_ne!(children(&app, terrain), setup);
    app.terrain_action(TerrainAction::ApplyWorldPreset(index));
    assert_eq!(children(&app, terrain), setup);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_desert_thins_the_haze_only_where_it_was_the_default() {
    use crate::terrain_studio::world_presets::DESERT_FOG_DENSITY;
    let fog = |app: &EditorApp| {
        let lighting = app.world.get(app.world.lighting()).unwrap();
        let atmosphere = lighting
            .children()
            .iter()
            .copied()
            .find(|&id| app.world.get(id).unwrap().class() == ClassName::Atmosphere)
            .expect("a new project's Atmosphere");
        (
            atmosphere,
            app.world
                .get(atmosphere)
                .unwrap()
                .property("FogDensity")
                .cloned(),
        )
    };
    let (mut app, folder, _) = app_with_terrain("desert-fog");
    let desert = app
        .world_presets
        .list
        .iter()
        .position(|world| world.name == "Desert")
        .unwrap();
    let alpine = 1;
    let (atmosphere, density) = fog(&app);
    assert_eq!(density, Some(Value::Number(1.0)));
    app.terrain_action(TerrainAction::ApplyWorldPreset(alpine));
    assert_eq!(
        fog(&app).1,
        Some(Value::Number(1.0)),
        "other worlds keep the air"
    );
    app.terrain_action(TerrainAction::ApplyWorldPreset(desert));
    assert_eq!(fog(&app).1, Some(Value::Number(DESERT_FOG_DENSITY)));
    app.undo();
    assert_eq!(
        fog(&app).1,
        Some(Value::Number(1.0)),
        "undone with the world"
    );
    app.world
        .set_property(atmosphere, "FogDensity", Value::Number(2.0))
        .unwrap();
    app.terrain_action(TerrainAction::ApplyWorldPreset(desert));
    assert_eq!(
        fog(&app).1,
        Some(Value::Number(2.0)),
        "a density set by hand stays"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

/// The Desert world is sand on every slope: a bank a brush or a road cut
/// steeper than the dunes' own slip faces stays the biome's sand, never
/// the darker Dune Crest (above 22 degrees) or grey Rock (above 34) that
/// covered it in blotches until 2026-12-29 (Paul's dunes beside a road).
#[test]
fn the_desert_stays_sand_however_steep_the_ground_is_cut() {
    let (mut app, folder, terrain) = app_with_terrain("desert-slopes");
    let desert = app
        .world_presets
        .list
        .iter()
        .position(|world| world.name == "Desert")
        .unwrap();
    app.terrain_action(TerrainAction::ApplyWorldPreset(desert));
    let layers = materials::layers(&app.world, terrain);
    let names: Vec<&str> = layers
        .iter()
        .map(|&id| app.world.get(id).unwrap().name())
        .collect();
    let sand = names.iter().position(|&name| name == "Dune Sand").unwrap();
    let rules = axcenity_terrain::materials::MaterialRules::of(&app.world, terrain);
    for slope in [0.0, 15.0, 22.0, 28.0, 34.0, 40.0, 50.0, 60.0, 75.0] {
        // Across the noise that moves the layers' edges.
        for i in 0..100 {
            let at = axcenity_render::glam::Vec2::new((i % 10) as f32 * 7.3, (i / 10) as f32 * 7.3);
            let weights =
                rules.auto_weights(10.0, slope, axcenity_terrain::shore::FAR_FROM_WATER, at);
            assert!(
                weights[sand] > 0.99,
                "{slope} degrees at {at}: {names:?} {weights:?}"
            );
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}
