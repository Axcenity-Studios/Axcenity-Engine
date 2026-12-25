//! Biomes in the editor (procedural worlds PW2).

use super::*;
use crate::terrain_studio::biomes::{LOWLAND_FOREST, MEADOW, biomes};
use crate::terrain_studio::{scatter_rules, terrain_of};

fn app_with_terrain(name: &str) -> (EditorApp, PathBuf, InstanceId) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-biomes-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Biome Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 128.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.expect("the new terrain is the target");
    (app, parent, terrain)
}

fn layer_names(app: &EditorApp, terrain: InstanceId) -> Vec<String> {
    materials::layers(&app.world, terrain)
        .iter()
        .map(|&l| app.world.get(l).unwrap().name().to_owned())
        .collect()
}

#[test]
fn a_biome_preset_brings_its_ground_layer_and_rules_as_one_step() {
    // An EditorApp is over half a megabyte, too big for a 2 MiB test thread
    // in a debug build once a few frames hold one.
    crate::app::tests::with_big_stack(
        a_biome_preset_brings_its_ground_layer_and_rules_as_one_step_test,
    );
}

fn a_biome_preset_brings_its_ground_layer_and_rules_as_one_step_test() {
    let (mut app, folder, terrain) = app_with_terrain("preset");
    let layers_before = layer_names(&app, terrain);
    app.terrain_action(TerrainAction::AddBiome(LOWLAND_FOREST));
    let biome = biomes(&app.world, terrain)[0];
    let instance = app.world.get(biome).unwrap();
    assert_eq!(instance.name(), "Lowland Forest");
    assert_eq!(
        instance.property("GroundLayer"),
        Some(&Value::String("Forest Floor".into()))
    );
    assert_eq!(app.selected, Some(biome));
    assert!(layer_names(&app, terrain).contains(&"Forest Floor".to_owned()));
    let rules = scatter_rules(&app.world, terrain);
    assert_eq!(rules.len(), 2);
    for &rule in &rules {
        let rule = app.world.get(rule).unwrap();
        assert_eq!(rule.parent(), Some(biome), "inside the biome");
        // The biome says where they go: no tree line of their own.
        assert_eq!(rule.property("MaxHeight"), Some(&Value::Number(10000.0)));
        assert_eq!(terrain_of(&app.world, rules[0]), Some(terrain));
    }
    // Its grass grows on its ground, in the terrain (grass is a
    // GrassLayer, not cards a rule places).
    let grass = crate::terrain_studio::grass::grass_layers(&app.world, terrain);
    assert_eq!(grass.len(), 1);
    assert_eq!(
        app.world.get(grass[0]).unwrap().property("Layer"),
        Some(&Value::String("Forest Floor".into()))
    );
    assert_eq!(app.history.undo_label(), Some("Add Lowland Forest Biome"));

    // Lowland and meadow split the flat ground by moisture: the forest's
    // rules place, the meadow is grass and flowers only.
    app.terrain_action(TerrainAction::AddBiome(MEADOW));
    app.generate_frame();
    let placed = app.world.terrain(terrain).unwrap().generated_count();
    assert!(placed > 10, "{placed} placed");
    assert_eq!(
        crate::terrain_studio::grass::grass_layers(&app.world, terrain).len(),
        2
    );

    // A second forest reuses the Forest Floor layer.
    let layers = layer_names(&app, terrain).len();
    app.terrain_action(TerrainAction::AddBiome(LOWLAND_FOREST));
    assert_eq!(layer_names(&app, terrain).len(), layers);

    app.undo();
    app.undo();
    app.undo();
    assert!(biomes(&app.world, terrain).is_empty());
    assert_eq!(layer_names(&app, terrain), layers_before);
    app.generate_frame();
    assert_eq!(app.world.terrain(terrain).unwrap().generated_count(), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_rule_added_with_a_biome_selected_goes_inside_it() {
    // An EditorApp is over half a megabyte, too big for a 2 MiB test thread
    // in a debug build once a few frames hold one.
    crate::app::tests::with_big_stack(a_rule_added_with_a_biome_selected_goes_inside_it_test);
}

fn a_rule_added_with_a_biome_selected_goes_inside_it_test() {
    let (mut app, folder, terrain) = app_with_terrain("rules");
    app.terrain_action(TerrainAction::AddBiome(
        crate::terrain_studio::biomes::EMPTY_BIOME,
    ));
    let biome = biomes(&app.world, terrain)[0];
    let flowers = vec![crate::terrain_studio::scatter::BOULDERS];
    app.terrain_action(TerrainAction::AddScatterRules(
        flowers.clone(),
        None,
        "Add Boulders".into(),
    ));
    let inside = app.selected.unwrap();
    assert_eq!(app.world.get(inside).unwrap().parent(), Some(biome));
    // With the rule inside it selected, the next one goes in too.
    app.terrain_action(TerrainAction::AddScatterRules(
        flowers.clone(),
        None,
        "Add Boulders".into(),
    ));
    assert_eq!(
        app.world.get(app.selected.unwrap()).unwrap().parent(),
        Some(biome)
    );
    // With the terrain selected, on the terrain itself.
    app.select_from_viewport(Some(terrain));
    app.terrain_action(TerrainAction::AddScatterRules(
        flowers,
        None,
        "Add Boulders".into(),
    ));
    let outside = app.world.get(app.selected.unwrap()).unwrap();
    assert_eq!(outside.parent(), Some(terrain));
    assert_eq!(scatter_rules(&app.world, terrain).len(), 3);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_deciduous_forest_writes_its_ground_plants_and_forest_pieces() {
    // Making the Rocks and wood pieces under an unoptimized editor needs
    // more than a test thread's 2 MiB of stack.
    crate::app::tests::with_big_stack(deciduous_forest_files);
}

fn deciduous_forest_files() {
    use crate::terrain_studio::biomes::DECIDUOUS_FOREST;
    let (mut app, parent, terrain) = app_with_terrain("deciduous");
    app.terrain_action(TerrainAction::AddBiome(DECIDUOUS_FOREST));
    let biome = biomes(&app.world, terrain)[0];
    assert_eq!(
        app.world.get(biome).unwrap().property("GroundLayer"),
        Some(&Value::String("Leaf Litter".into()))
    );
    let rules = scatter_rules(&app.world, terrain);
    assert_eq!(rules.len(), 7);
    let grass = crate::terrain_studio::grass::grass_layers(&app.world, terrain);
    assert_eq!(app.world.get(grass[0]).unwrap().name(), "Woodland Grass");
    // Every model a rule names is in the project: Tree Studio's trees, the
    // built-in plants and the Rocks and wood generator's pieces, and the
    // ground's textures.
    let folder = app.project.as_ref().unwrap().folder.clone();
    for &rule in &rules {
        let models = app.world.get(rule).unwrap().property("Models").cloned();
        let Some(Value::String(models)) = models else {
            panic!("a rule without models");
        };
        for entry in models.split(';') {
            let path = folder.join(entry.trim());
            assert!(path.is_file(), "{} is missing", path.display());
        }
    }
    for file in crate::terrain_studio::ground_texture_files("leaf_litter") {
        assert!(folder.join(&file).is_file(), "{file}");
    }
    app.generate_frame();
    assert!(app.world.terrain(terrain).unwrap().generated_count() > 10);
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn only_built_in_entries_name_plants_and_forest_pieces() {
    use crate::app::debris::built_in_debris;
    use axcenity_procedural::debris::{Environment, Kind};
    assert!(super::plants::built_in_plant("assets/plants/Fern.glb").is_some());
    assert!(super::plants::built_in_plant(" assets/plants/MossPatch.glb ").is_some());
    assert!(super::plants::built_in_plant("assets/plants/Cactus.glb").is_none());
    assert_eq!(
        built_in_debris("assets/debris/ForestStick2.glb"),
        Some((Kind::Stick, Environment::Forest, 1))
    );
    assert_eq!(
        built_in_debris("assets/debris/DesertPebble.glb"),
        Some((Kind::Pebble, Environment::Desert, 0))
    );
    // A user's own piece, and variants the palettes never make.
    assert_eq!(built_in_debris("assets/debris/MyRock.glb"), None);
    assert_eq!(built_in_debris("assets/debris/ForestStick1.glb"), None);
    assert_eq!(built_in_debris("assets/debris/ForestStick9.glb"), None);
    assert_eq!(built_in_debris("assets/models/ForestStick.glb"), None);
}

#[test]
fn the_taiga_swamp_and_dunes_write_their_ground_and_plants() {
    crate::app::tests::with_big_stack(taiga_swamp_and_dunes_files);
}

fn taiga_swamp_and_dunes_files() {
    use crate::terrain_studio::biomes::{DESERT_DUNES, SWAMP, TAIGA_FOREST};
    for (preset, ground, textures) in [
        (TAIGA_FOREST, "Needle Litter", "needle_litter"),
        (SWAMP, "Swamp Mud", "swamp_mud"),
        (DESERT_DUNES, "Dune Sand", "dune_sand"),
    ] {
        let (mut app, parent, terrain) = app_with_terrain(textures);
        app.terrain_action(TerrainAction::AddBiome(preset));
        let biome = biomes(&app.world, terrain)[0];
        assert_eq!(
            app.world.get(biome).unwrap().property("GroundLayer"),
            Some(&Value::String(ground.into())),
            "{}",
            preset.name
        );
        let rules = scatter_rules(&app.world, terrain);
        assert_eq!(rules.len(), preset.rules.len(), "{}", preset.name);
        let folder = app.project.as_ref().unwrap().folder.clone();
        for &rule in &rules {
            let Some(Value::String(models)) =
                app.world.get(rule).unwrap().property("Models").cloned()
            else {
                panic!("a rule without models");
            };
            for entry in models.split(';') {
                let path = folder.join(entry.trim());
                assert!(
                    path.is_file(),
                    "{}: {} is missing",
                    preset.name,
                    path.display()
                );
            }
        }
        for file in crate::terrain_studio::ground_texture_files(textures) {
            assert!(folder.join(&file).is_file(), "{file}");
        }
        // The dunes' sand brings its wind ripples, square to the generated
        // dunes; the forest floor and the mud none.
        let ground_layer = app
            .world
            .get(terrain)
            .unwrap()
            .children()
            .iter()
            .copied()
            .find(|&child| {
                app.world.get(child).is_some_and(|layer| {
                    layer.class() == ClassName::TerrainLayer && layer.name() == ground
                })
            })
            .unwrap();
        let ripples = app
            .world
            .get(ground_layer)
            .unwrap()
            .property("RippleStrength")
            .and_then(Value::as_number);
        if preset.name == DESERT_DUNES.name {
            assert_eq!(ripples, Some(0.5));
            assert_eq!(
                app.world
                    .get(ground_layer)
                    .unwrap()
                    .property("RippleDirection"),
                Some(&Value::Number(crate::terrain_studio::DUNE_WIND))
            );
        } else {
            assert_eq!(ripples, Some(0.0), "{}", preset.name);
        }
        // The taiga and the swamp lay moss in patches through their ground.
        let patch = app
            .world
            .get(biome)
            .unwrap()
            .property("PatchLayer")
            .cloned();
        if let Some(patches) = preset.patches {
            assert_eq!(
                patch,
                Some(Value::String("Forest Moss".into())),
                "{}",
                preset.name
            );
            assert_eq!(
                app.world.get(biome).unwrap().property("PatchAmount"),
                Some(&Value::Number(patches.amount))
            );
            for file in crate::terrain_studio::ground_texture_files("forest_moss") {
                assert!(folder.join(&file).is_file(), "{file}");
            }
        } else {
            assert_eq!(patch, Some(Value::String(String::new())), "{}", preset.name);
        }
        if preset.name == TAIGA_FOREST.name {
            // The taiga's pines are its own variant, grown with darker,
            // greyer bark than the Pine species'.
            let text =
                std::fs::read_to_string(folder.join("assets/trees/TaigaPine.axtree")).unwrap();
            let taiga = axcenity_procedural::tree::TreeRecipe::from_json(&text).unwrap();
            let pine = axcenity_procedural::tree::TreeRecipe::preset(
                axcenity_procedural::tree::Preset::Pine,
            );
            let [r, g, b] = taiga.bark.color;
            let [pr, pg, pb] = pine.bark.color;
            assert!(r < pr * 0.6 && g < pg && b <= pb, "{:?}", taiga.bark.color);
            assert_eq!(taiga.trunk.length, pine.trunk.length, "otherwise a pine");
        }
        std::fs::remove_dir_all(parent).unwrap();
    }
}

#[test]
fn the_swamp_mud_is_wet_round_its_pools_and_other_ground_stays_dry() {
    use crate::terrain_studio::biomes::{DESERT_DUNES, SWAMP};
    let property = |preset: &crate::terrain_studio::biomes::BiomePreset, name: &str| {
        let ground = preset.ground.unwrap().properties(16.0);
        ground
            .into_iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value)
    };
    assert_eq!(property(&SWAMP, "ShoreWetness"), Some(Value::Number(1.5)));
    assert!(matches!(
        property(&SWAMP, "SubmergedColor"),
        Some(Value::Color3(_))
    ));
    assert_eq!(property(&DESERT_DUNES, "ShoreWetness"), None);
}

/// Writes a project with one biome over its whole terrain (the Deciduous
/// Forest, or the one `AXCENITY_BIOME` names), its rules baked into
/// painted foliage so the player's `shoot_project` draws them, for looking
/// at by eye. `AXCENITY_BIOME_PROJECT` is the folder it goes in (`cargo
/// test -p axcenity-editor --bin axcenity-editor deciduous_forest_project
/// -- --ignored`).
#[test]
#[ignore = "writes a project to look at"]
fn deciduous_forest_project() {
    crate::app::tests::with_big_stack(write_biome_project);
}

fn write_biome_project() {
    use crate::terrain_studio::biomes::{BIOME_PRESETS, BiomePreset};
    let Some(parent) = std::env::var_os("AXCENITY_BIOME_PROJECT").map(PathBuf::from) else {
        eprintln!("skipped: set AXCENITY_BIOME_PROJECT");
        return;
    };
    let name = std::env::var("AXCENITY_BIOME").unwrap_or_else(|_| "Deciduous Forest".into());
    let preset = BIOME_PRESETS
        .into_iter()
        .find(|preset| preset.name == name)
        .unwrap_or_else(|| panic!("no biome preset {name}"));
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, &name).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    // Dunes are a landscape's shape, not the biome's: their project is the
    // Desert world preset's, its generated dunes (on 1200 units, so crests
    // rise one behind another to the horizon, 120 tall) with its layers
    // and biome.
    let dunes = name == "Desert Dunes";
    let (size, samples) = if dunes { (1200.0, 601) } else { (160.0, 81) };
    app.terrain_action(TerrainAction::Create {
        width: size,
        length: size,
        height: if dunes { 120.0 } else { 16.0 },
        samples,
    });
    let terrain = app.terrain.target.unwrap();
    if dunes {
        use axcenity_terrain::generate::{Preset, Target, generate};
        let target = Target {
            size_x: samples,
            size_z: samples,
            world_size: Vec2::splat(size),
        };
        let control = axcenity_terrain::job::JobControl::new();
        let heights = generate(&Preset::DesertDunes.settings(), target, &control)
            .unwrap()
            .unwrap();
        let data = app.world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        data.heights_mut_in(all).copy_from_slice(&heights);
    }
    if dunes {
        app.refresh_world_presets();
        let desert = app
            .world_presets
            .list
            .iter()
            .position(|world| world.name == "Desert")
            .expect("the Desert world preset");
        app.terrain_action(TerrainAction::ApplyWorldPreset(desert));
    } else {
        // Over the whole terrain from the start, so a swamp digs its pools
        // everywhere it covers.
        app.terrain_action(TerrainAction::AddBiome(BiomePreset {
            low: 0.0,
            high: 1.0,
            moisture: (0.0, 1.0),
            ..preset
        }));
    }
    let biome = biomes(&app.world, terrain)[0];
    for (name, value) in [
        ("MinHeight", 0.0),
        ("MaxHeight", 10000.0),
        ("MinMoisture", 0.0),
        ("MaxMoisture", 1.0),
    ] {
        app.world
            .set_property(biome, name, Value::Number(value))
            .unwrap();
    }
    app.generate_frame();
    app.terrain_action(TerrainAction::BakeScatter);
    assert!(app.save());
    eprintln!("wrote {}", folder.display());
}

#[test]
fn a_swamp_digs_pools_with_duckweed_on_them_in_its_one_undo_step() {
    crate::app::tests::with_big_stack(swamp_pools);
}

fn swamp_pools() {
    use crate::terrain_studio::biomes::SWAMP;
    let (mut app, parent, terrain) = app_with_terrain("pools");
    let flat = app.world.terrain(terrain).unwrap().heights().to_vec();
    app.terrain_action(TerrainAction::AddBiome(SWAMP));
    let data = app.world.terrain(terrain).unwrap();
    assert!(data.has_water(), "the swamp's pools are painted water");
    assert_ne!(data.heights(), flat.as_slice(), "and dug into the ground");
    let clarity = app.world.get(terrain).unwrap().property("WaterClarity");
    assert_eq!(
        clarity,
        Some(&Value::Number(1.5)),
        "dark, still swamp water"
    );
    app.generate_frame();
    let data = app.world.terrain(terrain).unwrap();
    let duckweed: Vec<_> = data
        .generated_chunks()
        .flat_map(|chunk| chunk.iter())
        .filter(|i| matches!(&i.source, axcenity_core::FoliageSource::Model(path) if path.ends_with("Duckweed.glb")))
        .collect();
    assert!(!duckweed.is_empty(), "duckweed floats on the pools");
    assert!(
        duckweed.iter().all(|i| i.sink < 0.0),
        "lifted to the water's surface"
    );
    assert_eq!(app.history.undo_label(), Some("Add Swamp Biome"));
    app.undo();
    let data = app.world.terrain(terrain).unwrap();
    assert!(!data.has_water(), "undo takes the pools away");
    let clarity = app.world.get(terrain).unwrap().property("WaterClarity");
    assert_ne!(clarity, Some(&Value::Number(1.5)), "and the water's look");
    assert_eq!(data.heights(), flat.as_slice());
    assert!(biomes(&app.world, terrain).is_empty());
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_forest_biome_starts_the_fog_further_out_only_where_it_was_the_default() {
    crate::app::tests::with_big_stack(forest_fog_start);
}

fn forest_fog_start() {
    use crate::terrain_studio::biomes::{FOREST_FOG_START, SWAMP, TAIGA_FOREST};
    let fog_start = |app: &EditorApp| {
        let lighting = app.world.get(app.world.lighting()).unwrap();
        let atmosphere = lighting
            .children()
            .iter()
            .find(|&&id| app.world.get(id).unwrap().class() == ClassName::Atmosphere)
            .copied()
            .expect("a new project's Atmosphere");
        (
            atmosphere,
            app.world
                .get(atmosphere)
                .unwrap()
                .property("FogStart")
                .cloned(),
        )
    };
    let (mut app, parent, _) = app_with_terrain("forest-fog");
    let (atmosphere, start) = fog_start(&app);
    assert_eq!(start, Some(Value::Number(0.0)));
    // A swamp is open ground: its air is left as it is.
    app.terrain_action(TerrainAction::AddBiome(SWAMP));
    assert_eq!(fog_start(&app).1, Some(Value::Number(0.0)));
    app.terrain_action(TerrainAction::AddBiome(TAIGA_FOREST));
    assert_eq!(fog_start(&app).1, Some(Value::Number(FOREST_FOG_START)));
    assert_eq!(app.history.undo_label(), Some("Add Taiga Forest Biome"));
    app.undo();
    assert_eq!(
        fog_start(&app).1,
        Some(Value::Number(0.0)),
        "undo puts the fog back with the biome"
    );
    // A world whose fog start was set by hand keeps it.
    app.world
        .set_property(atmosphere, "FogStart", Value::Number(5.0))
        .unwrap();
    app.terrain_action(TerrainAction::AddBiome(TAIGA_FOREST));
    assert_eq!(fog_start(&app).1, Some(Value::Number(5.0)));
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_swamp_hazes_the_air_only_where_it_was_clear() {
    crate::app::tests::with_big_stack(swamp_haze);
}

fn swamp_haze() {
    use crate::terrain_studio::biomes::{SWAMP, SWAMP_HAZE, TAIGA_FOREST};
    let atmosphere_of = |app: &EditorApp| {
        let lighting = app.world.get(app.world.lighting()).unwrap();
        lighting
            .children()
            .iter()
            .copied()
            .find(|&id| app.world.get(id).unwrap().class() == ClassName::Atmosphere)
            .expect("a new project's Atmosphere")
    };
    let haze = |app: &EditorApp| {
        app.world
            .get(atmosphere_of(app))
            .unwrap()
            .property("Haze")
            .cloned()
    };
    let (mut app, parent, _) = app_with_terrain("swamp-haze");
    assert_eq!(haze(&app), Some(Value::Number(0.0)));
    // A forest leaves the haze as it is.
    app.terrain_action(TerrainAction::AddBiome(TAIGA_FOREST));
    assert_eq!(haze(&app), Some(Value::Number(0.0)));
    app.terrain_action(TerrainAction::AddBiome(SWAMP));
    assert_eq!(haze(&app), Some(Value::Number(SWAMP_HAZE)));
    app.undo();
    assert_eq!(
        haze(&app),
        Some(Value::Number(0.0)),
        "undo clears the air again"
    );
    // A haze set by hand is kept.
    let atmosphere = atmosphere_of(&app);
    app.world
        .set_property(atmosphere, "Haze", Value::Number(0.3))
        .unwrap();
    app.terrain_action(TerrainAction::AddBiome(SWAMP));
    assert_eq!(haze(&app), Some(Value::Number(0.3)));
    std::fs::remove_dir_all(parent).unwrap();
}
