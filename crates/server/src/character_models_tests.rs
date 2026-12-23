//! The models of a player's character load as the server starts, not in
//! the first player's join frame (production readiness P5).

use std::collections::BTreeMap;

use axcenity_assets::Assets;

use super::template::{WorldTemplate, from_project};

fn template_of(folder: &std::path::Path) -> WorldTemplate {
    let project = axcenity_project::load(folder).unwrap();
    let start = project.manifest.start_level.clone();
    let mut world = project.world.clone();
    axcenity_core::data_layers::start(&mut world);
    from_project(
        &project.folder,
        &project.scripts,
        project.input_map.clone(),
        world,
        BTreeMap::from([(start.clone(), project.world.clone())]),
        start,
        Assets::new(&project.folder),
    )
}

#[test]
fn the_arenas_character_models_are_loaded_before_anyone_joins() {
    let folder =
        std::env::temp_dir().join(format!("axcenity-character-models-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let project = axcenity_project::create_project_from_sample(
        &folder,
        "Arena",
        &axcenity_samples::project("arena"),
    )
    .unwrap();
    let template = template_of(&project);
    let models = template.load_character_models().unwrap().join().unwrap();

    // The look's body, clothes and hair, not only the StarterCharacter's
    // stand-in body.
    let has = |file: &str| models.iter().any(|mesh_id| mesh_id.contains(file));
    assert!(has("HumanParts.glb#"), "{models:?}");
    assert!(has("/wardrobe/"), "{models:?}");
    assert!(has("/hair/"), "{models:?}");
    for mesh_id in &models {
        assert!(
            template.assets.model_ready(mesh_id).is_some(),
            "{mesh_id} is loaded"
        );
    }
    // The template's own world is as it was.
    let starter = template.world.find_first_child(
        template.world.starter_player(),
        axcenity_core::STARTER_CHARACTER,
    );
    assert!(
        starter.is_some(),
        "the StarterCharacter stays in StarterPlayer"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_game_without_a_starter_character_loads_none() {
    let folder = format!("{}/../samples/projects/part", env!("CARGO_MANIFEST_DIR"));
    let template = template_of(std::path::Path::new(&folder));
    let models = template.load_character_models().unwrap().join().unwrap();
    assert_eq!(models, Vec::<String>::new());
}
