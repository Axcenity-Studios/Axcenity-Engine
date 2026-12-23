use super::*;
use crate::app::tests::copy_of_example;
use axcenity_core::FoliageInstance;

fn parts_drawing(app: &EditorApp, mesh_id: &str) -> Vec<InstanceId> {
    let root = app.world.root();
    app.world
        .descendants(root)
        .into_iter()
        .filter(|id| {
            app.world
                .get(*id)
                .and_then(|i| i.property("MeshId"))
                .and_then(Value::as_str)
                == Some(mesh_id)
        })
        .collect()
}

fn mesh_of(app: &EditorApp, id: InstanceId) -> String {
    app.world
        .get(id)
        .and_then(|i| i.property("MeshId"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn every_photograph_decodes_and_the_bark_is_halved() {
    for (set, width, height) in every_photo_decodes() {
        match set.packing() {
            debris::Packing::Orm => assert!(width <= 1024 && height <= 2048, "{set:?}"),
            debris::Packing::HeightRoughAo => assert_eq!((width, height), (1024, 1024), "{set:?}"),
        }
    }
}

#[test]
fn twins_swap_the_environment_in_the_name() {
    use Environment::*;
    assert_eq!(twin_stem("ForestBoulder2", Forest, Snow), "SnowBoulder2");
    assert_eq!(twin_stem("MyRock", Forest, Snow), "MyRockSnow");
    // A twin of a twin swaps the name it was given back.
    assert_eq!(twin_stem("MyRockSnow", Snow, Desert), "MyRockDesert");
    assert_eq!(debris_stem(Kind::Log, Riverbed, 0), "RiverbedLog");
    assert_eq!(debris_stem(Kind::Log, Riverbed, 3), "RiverbedLog4");
    let twins = Twins {
        by_mesh: [(
            "assets/debris/ForestRock.glb".to_owned(),
            ("assets/debris/SnowRock.glb".to_owned(), [1.0; 3], [1.0; 3]),
        )]
        .into(),
    };
    assert_eq!(
        twins
            .swap_list("prop:Crate;assets/debris/ForestRock.glb ; plant:Grass")
            .as_deref(),
        Some("prop:Crate; assets/debris/SnowRock.glb; plant:Grass")
    );
    assert_eq!(twins.swap_list("prop:Crate"), None);
}

#[test]
fn a_piece_writes_its_recipe_model_and_maps_once_and_loads_with_its_levels() {
    let project = crate::character_studio::test_folder("insert-debris");
    let stem = debris_stem(Kind::Stone, Environment::Forest, 0);
    let make = || variant_recipe(Kind::Stone, Environment::Forest, 0);
    let first = debris_files_named(&project, &stem, make).unwrap();
    assert!(first.grown);
    assert_eq!(first.mesh_id, "assets/debris/ForestStone.glb");
    let longest = first.size.x.max(first.size.y).max(first.size.z);
    assert!(
        (longest - Kind::Stone.default_size()).abs() < 0.2,
        "{:?}",
        first.size
    );
    let again = debris_files_named(&project, &stem, make).unwrap();
    assert!(!again.grown);
    assert_eq!(again.size, first.size);

    // The model loads textured, from maps written beside it, with its two
    // simpler copies.
    let folder = project.join(DEBRIS_FOLDER);
    for file in debris::map_files(&stem) {
        assert!(folder.join(&file).is_file(), "{file}");
    }
    let bytes = std::fs::read(project.join(&first.mesh_id)).unwrap();
    let model =
        axcenity_assets::load_model(&bytes, &folder, axcenity_assets::ModelFormat::Gltf).unwrap();
    assert_eq!(model.primitives.len(), 1);
    let stone = &model.primitives[0];
    assert_eq!(stone.material.name, "Stone");
    assert_eq!(stone.lods.len(), 2);
    assert!(stone.material.base_color_texture.is_some());
    assert!(stone.material.normal_texture.is_some());

    // A recipe edited by hand is kept, and makes its model again.
    let recipe_path = folder.join(format!("{stem}.{DEBRIS_EXTENSION}"));
    let mut edited =
        DebrisRecipe::from_json(&std::fs::read_to_string(&recipe_path).unwrap()).unwrap();
    edited.size *= 2.0;
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&recipe_path, edited.to_json()).unwrap();
    let regrown = debris_files_named(&project, &stem, make).unwrap();
    assert!(regrown.grown);
    assert!(regrown.size.y > first.size.y * 1.5);
}

#[test]
fn inserting_takes_the_next_variant_for_the_picked_environment() {
    let folder = copy_of_example("touched", "insert-debris-variants");
    let mut app = EditorApp::new(Some(&folder));
    assert_eq!(app.debris_environment(), Environment::Forest);
    app.debris_choice(DebrisChoice::Environment(Environment::Desert), None);
    app.debris_choice(DebrisChoice::Insert(Kind::Pebble), None);
    app.debris_choice(DebrisChoice::Insert(Kind::Pebble), None);
    let first = parts_drawing(&app, "assets/debris/DesertPebble.glb");
    let second = parts_drawing(&app, "assets/debris/DesertPebble2.glb");
    assert_eq!((first.len(), second.len()), (1, 1));
    let part = app.world.get(first[0]).unwrap();
    assert_eq!(part.class(), ClassName::MeshPart);
    assert_eq!(part.name(), "Pebble");
    assert!(folder.join("assets/debris/DesertPebble.axdebris").is_file());

    // A fresh editor on the same scene guesses its environment from it.
    let mut fresh = EditorApp::new(Some(&folder));
    fresh.world = app.world.clone();
    assert_eq!(fresh.debris_environment(), Environment::Desert);
}

#[test]
fn switching_environment_swaps_parts_foliage_rules_and_palettes_in_one_undo() {
    let folder = copy_of_example("touched", "switch-debris");
    let mut app = EditorApp::new(Some(&folder));
    app.debris_choice(DebrisChoice::Insert(Kind::Rock), None);
    let rock = parts_drawing(&app, "assets/debris/ForestRock.glb")[0];
    // A scatter rule and a terrain place the palette's stones.
    app.debris_choice(DebrisChoice::Palette(Environment::Forest), None);
    let palette = app.scatter.palette().unwrap().clone();
    assert_eq!(palette.name, "Forest Rocks and Wood");
    assert_eq!(palette.items.len(), 10);
    let palette_file = folder.join("presets/Forest Rocks and Wood.axscatter");
    assert!(palette_file.is_file());
    let workspace = app.world.workspace();
    let rule = app.world.create(ClassName::ScatterRule).unwrap();
    app.world.set_parent(rule, Some(workspace)).unwrap();
    app.world
        .set_property(
            rule,
            "Models",
            Value::String("prop:Crate; assets/debris/ForestStone.glb".into()),
        )
        .unwrap();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    app.world
        .set_terrain(terrain, Arc::new(axcenity_core::TerrainData::default()));
    app.world
        .terrain_mut(terrain)
        .unwrap()
        .foliage_mut()
        .push(FoliageInstance {
            source: FoliageSource::Model("assets/debris/ForestPebble2.glb".into()),
            x: 0.0,
            z: 0.0,
            yaw: 0.0,
            scale: 1.0,
            collide: false,
            lean: 1.0,
            sink: 0.0,
            shadow: true,
        });

    app.debris_choice(DebrisChoice::Switch(Environment::Snow), None);
    assert_eq!(mesh_of(&app, rock), "assets/debris/SnowRock.glb");
    assert_eq!(
        app.world.get(rule).unwrap().property("Models"),
        Some(&Value::String(
            "prop:Crate; assets/debris/SnowStone.glb".into()
        ))
    );
    assert_eq!(
        app.world.terrain(terrain).unwrap().foliage()[0].source,
        FoliageSource::Model("assets/debris/SnowPebble2.glb".into())
    );
    assert!(!palette_file.exists());
    let snow_file = folder.join("presets/Snow Rocks and Wood.axscatter");
    let text = std::fs::read_to_string(&snow_file).unwrap();
    assert!(text.contains("assets/debris/SnowBoulder.glb"), "{text}");
    assert!(!text.contains("Forest"), "{text}");
    assert!(
        app.scatter
            .palettes
            .iter()
            .any(|e| e.palette.name == "Snow Rocks and Wood")
    );
    assert!(folder.join("assets/debris/SnowRock_color.jpg").is_file());
    assert_eq!(app.debris_environment(), Environment::Snow);

    // One undo puts everything back.
    app.undo();
    assert_eq!(mesh_of(&app, rock), "assets/debris/ForestRock.glb");
    assert_eq!(
        app.world.terrain(terrain).unwrap().foliage()[0].source,
        FoliageSource::Model("assets/debris/ForestPebble2.glb".into())
    );
    assert!(palette_file.is_file());
    assert!(!snow_file.exists());
    app.refresh_scatter_palettes();
    assert!(
        app.scatter
            .palettes
            .iter()
            .any(|e| e.palette.name == "Forest Rocks and Wood")
    );
}
