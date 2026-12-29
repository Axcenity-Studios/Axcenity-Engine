use super::*;
use axcenity_core::{ClassName, Material, PartType, ToneMapping, Value, World};

fn examples_folder() -> PathBuf {
    // CARGO_MANIFEST_DIR is this crate's folder: crates/project.
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects")
}

#[test]
fn hello_part_example_loads() {
    let project = load(&examples_folder().join("part")).unwrap();
    assert_eq!(project.manifest.name, "Hello Part");
    assert!(project.problems.is_empty() && project.world_loaded);

    let world = &project.world;
    let parts: Vec<_> = world
        .descendants(world.workspace())
        .into_iter()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::Part)
        .collect();
    assert_eq!(parts.len(), 1);
}

#[test]
fn hello_ui_example_loads_with_client_script_and_stylesheet() {
    let project = load(&examples_folder().join("ui")).unwrap();
    assert!(project.problems.is_empty() && project.world_loaded);
    assert_eq!(project.scripts.len(), 1);
    assert_eq!(project.scripts[0].path, "scripts/menu.client.lua");
    assert_eq!(project.stylesheets.len(), 1);
    assert!(
        project
            .world
            .descendants(project.world.workspace())
            .into_iter()
            .filter_map(|id| project.world.get(id))
            .any(|instance| instance.class() == ClassName::TextButton)
    );
}

#[test]
fn splash_defaults_on_and_can_be_changed_in_the_manifest() {
    let folder = project_with_scripts("splash-setting", &[]);
    assert!(load(&folder).unwrap().manifest.show_splash);

    set_show_splash(&folder, false).unwrap();
    assert!(!load(&folder).unwrap().manifest.show_splash);

    set_show_splash(&folder, true).unwrap();
    assert!(load(&folder).unwrap().manifest.show_splash);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_developer_console_defaults_off_and_can_be_turned_on_in_the_manifest() {
    let folder = project_with_scripts("developer-console-setting", &[]);
    assert!(!load(&folder).unwrap().manifest.developer_console);

    set_developer_console(&folder, true).unwrap();
    assert!(load(&folder).unwrap().manifest.developer_console);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_loading_screen_defaults_to_the_splash_and_keeps_a_chosen_screen_gui() {
    let folder = project_with_scripts("loading-screen-setting", &[]);
    assert_eq!(
        load(&folder).unwrap().manifest.loading_screen,
        LoadingScreen::default()
    );

    let chosen = LoadingScreen {
        screen_gui: "Loading".to_owned(),
        min_seconds: 1.5,
        wait_for_script: true,
    };
    set_loading_screen(&folder, &chosen).unwrap();
    let manifest = load(&folder).unwrap().manifest;
    assert_eq!(manifest.loading_screen, chosen);
    assert!(manifest.show_splash, "other settings are kept");
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn project_without_a_scripts_folder_has_no_scripts() {
    let folder = project_with_scripts("no-scripts", &[]);
    let project = load(&folder).unwrap();
    fs::remove_dir_all(folder).unwrap();
    assert!(project.scripts.is_empty());
}

#[test]
fn new_stylesheets_never_replace_a_file() {
    let folder = project_with_scripts("new-stylesheet", &[]);
    let path = create_stylesheet(&folder, "Stylesheet", NEW_STYLESHEET_SOURCE).unwrap();
    assert_eq!(path, "Stylesheet.css");
    assert!(is_stylesheet(&path));
    assert!(
        create_stylesheet(&folder, "Stylesheet", "")
            .unwrap_err()
            .already_exists()
    );
    write_stylesheet(&folder, &path, ".hud { width: 10px }").unwrap();
    assert_eq!(
        load(&folder).unwrap().stylesheets[0].source,
        ".hud { width: 10px }"
    );
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn project_loads_nested_css_files_in_stable_order() {
    let folder = project_with_scripts("stylesheets", &[]);
    fs::write(folder.join("base.css"), ".root { opacity: 1 }").unwrap();
    fs::create_dir_all(folder.join("styles")).unwrap();
    fs::write(folder.join("styles/hud.CSS"), ".hud { display: flex }").unwrap();

    let project = load(&folder).unwrap();
    assert_eq!(
        project
            .stylesheets
            .iter()
            .map(|sheet| sheet.path.as_str())
            .collect::<Vec<_>>(),
        ["base.css", "styles/hud.CSS"]
    );
    assert_eq!(project.stylesheets[1].source, ".hud { display: flex }");
    fs::remove_dir_all(folder).unwrap();
}

/// A project with a manifest, an empty world and these script files.
fn project_with_scripts(name: &str, scripts: &[(&str, &[u8])]) -> PathBuf {
    let folder = temp_folder(name);
    fs::write(
        folder.join(MANIFEST_FILE),
        format!(r#"{{"name": "T", "format_version": {FORMAT_VERSION}}}"#),
    )
    .unwrap();
    fs::write(folder.join(WORLD_FILE), r#"{"format_version": 1}"#).unwrap();
    for (path, text) in scripts {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    folder
}

#[test]
fn server_scripts_become_scripts_and_client_scripts_local_scripts() {
    let folder = project_with_scripts(
        "scripts",
        &[
            ("scripts/main.server.lua", b"print('main')"),
            ("scripts/doors/open.server.lua", b"print('door')"),
            ("scripts/notes.txt", b"not a script"),
            ("scripts/camera.client.lua", b"print('camera')"),
            ("scripts/a/keys.client.lua", b"print('keys')"),
        ],
    );
    let scripts = folder.join(SCRIPTS_FOLDER);

    let project = load(&folder);
    // Edited after loading: `read_script` gets the new text by its path.
    fs::write(scripts.join("main.server.lua"), "print('edited')").unwrap();
    let reread = read_script(&folder, "scripts/main.server.lua");
    fs::remove_dir_all(&folder).unwrap();
    let project = project.unwrap();

    // Server scripts start first, then client scripts, each by path.
    let paths: Vec<&str> = project.scripts.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "scripts/doors/open.server.lua",
            "scripts/main.server.lua",
            "scripts/a/keys.client.lua",
            "scripts/camera.client.lua",
        ]
    );
    assert_eq!(project.scripts[1].source, "print('main')");
    assert_eq!(reread.unwrap(), "print('edited')");

    let world = &project.world;
    let names = |service| -> Vec<&str> {
        world
            .get(service)
            .unwrap()
            .children()
            .iter()
            .map(|&id| world.get(id).unwrap().name())
            .collect()
    };
    assert_eq!(names(world.server_script_service()), ["open", "main"]);
    assert_eq!(names(world.starter_player_scripts()), ["keys", "camera"]);
    for script in &project.scripts {
        let instance = world.get(script.instance).unwrap();
        let class = script_class(&script.path);
        assert_eq!(instance.class(), class);
        assert_eq!(instance.parent(), Some(script_service(world, class)));
    }
}

#[test]
fn module_files_become_module_scripts_in_replicated_storage_and_load_first() {
    let folder = project_with_scripts(
        "modules",
        &[
            ("scripts/main.server.lua", b"print('main')"),
            ("scripts/shared/utils.module.lua", b"return {}"),
            ("scripts/keys.client.lua", b"print('keys')"),
        ],
    );
    let project = load(&folder);
    fs::remove_dir_all(&folder).unwrap();
    let project = project.unwrap();

    let paths: Vec<&str> = project.scripts.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "scripts/shared/utils.module.lua",
            "scripts/main.server.lua",
            "scripts/keys.client.lua",
        ]
    );
    let world = &project.world;
    let utils = world.get(project.scripts[0].instance).unwrap();
    assert_eq!(utils.class(), ClassName::ModuleScript);
    assert_eq!(utils.name(), "utils");
    assert_eq!(utils.parent(), Some(world.replicated_storage()));
    // ModuleScripts are files, so the world file doesn't save them.
    assert!(!write_world(world).contains("utils"));
    assert_eq!(
        script_path("utils", ClassName::ModuleScript),
        "scripts/utils.module.lua"
    );
}

#[test]
fn every_template_makes_a_project_that_loads_cleanly() {
    let parent = temp_folder("templates");
    for template in Template::ALL {
        let folder = create_project_from(&parent, template.name(), template).unwrap();
        let project = load(&folder).unwrap();
        assert!(
            project.problems.is_empty(),
            "{template:?}: {:?}",
            project.problems
        );
        assert!(project.world_loaded, "{template:?}");
        assert_eq!(
            tone_mapping(&project.world),
            ToneMapping::Neutral,
            "{template:?}"
        );
        assert!(
            auto_exposure(&project.world),
            "{template:?}: no automatic exposure"
        );
        // Every template has the game menu kit: its placed prefab, filled
        // in from the shared file, and its scripts.
        let menu = project
            .world
            .find_first_child(project.world.workspace(), "GameMenu")
            .unwrap_or_else(|| panic!("{template:?} has the game menu"));
        assert!(project.world.find_first_child(menu, "Pause").is_some());
        assert!(project.world.find_first_child(menu, "Settings").is_some());
        assert!(project.world.find_first_child(menu, "Players").is_some());
        let paths: Vec<_> = project.scripts.iter().map(|s| s.path.as_str()).collect();
        for shared in [
            "scripts/GameMenu.client.lua",
            "scripts/GameMenu.server.lua",
            "scripts/GameSaves.server.lua",
            "scripts/LocalGui.module.lua",
            "scripts/MenuSettings.module.lua",
        ] {
            assert!(paths.contains(&shared), "{template:?}: {paths:?}");
        }
        assert!(folder.join("tests/menu.spec.lua").exists());
        let workspace = project.world.workspace();
        let parts = project
            .world
            .descendants(workspace)
            .into_iter()
            .filter(|&id| id != menu && !project.world.is_descendant_of(id, menu))
            .count();
        match template {
            Template::Empty => assert_eq!(parts, 0),
            Template::Ground => {
                // The ground plate and the pad the character spawns on.
                assert_eq!(parts, 2);
                assert!(
                    project
                        .world
                        .find_first_child(project.world.workspace(), "SpawnPoint")
                        .is_some()
                );
                let plate = project
                    .world
                    .find_first_child(project.world.workspace(), "Ground")
                    .unwrap();
                assert!(
                    project.world.is_locked(plate),
                    "a new ground plate is locked"
                );
            }
        }
    }
    fs::remove_dir_all(parent).unwrap();
}

/// Ground and Empty start under the engine's own sky: no sky picture, an
/// Atmosphere and fair-weather Clouds in Lighting, and a sun about as high
/// as the HDRI they had until 2026-12-23. No template writes a sky file.
#[test]
fn blank_projects_start_under_the_engines_own_sky() {
    let parent = temp_folder("engine-sky");
    for template in Template::ALL {
        let folder = create_project_from(&parent, template.name(), template).unwrap();
        let project = load(&folder).unwrap();
        let world = &project.world;
        let lighting = world.get(world.lighting()).unwrap();
        let sky = lighting.property("SkyImage").and_then(Value::as_str);
        assert_eq!(sky, Some(""), "{template:?}");
        assert!(!folder.join("assets/sky").exists(), "{template:?}");
        let number = |name| match lighting.property(name) {
            Some(Value::Number(value)) => *value,
            _ => f64::NAN,
        };
        let classes: Vec<ClassName> = lighting
            .children()
            .iter()
            .filter_map(|&child| world.get(child).map(|child| child.class()))
            .collect();
        assert_eq!(
            classes,
            [ClassName::Atmosphere, ClassName::Clouds],
            "{template:?}"
        );
        let [_, up, _] =
            axcenity_core::sun::sun_direction(number("ClockTime"), number("GeographicLatitude"));
        let height = up.asin().to_degrees();
        assert!((40.0..55.0).contains(&height), "{template:?}: {height}°");
    }
    fs::remove_dir_all(parent).unwrap();
}

/// A world saved under the old built-in HDRI (Ground and Empty until
/// 2026-12-23) keeps it: the picture is the project's own file, so it opens
/// with the same sky and sun, and saves them back unchanged.
#[test]
fn a_world_saved_under_the_old_default_sky_keeps_it() {
    let old = r#"{
  "format_version": 1,
  "lighting": {
    "properties": {
      "ToneMapping": "Neutral",
      "AutoExposure": true,
      "SkyImage": "assets/sky/partly-cloudy-sky.hdr",
      "ClockTime": 10.52,
      "GeographicLatitude": -36.77
    }
  }
}"#;
    let world = parse_world(old).unwrap();
    let lighting = world.get(world.lighting()).unwrap();
    assert_eq!(
        lighting.property("SkyImage").and_then(Value::as_str),
        Some("assets/sky/partly-cloudy-sky.hdr")
    );
    assert!(lighting.children().is_empty(), "no Atmosphere is added");
    let again = parse_world(&write_world(&world)).unwrap();
    let lighting = again.get(again.lighting()).unwrap();
    for (name, value) in [
        (
            "SkyImage",
            Value::String("assets/sky/partly-cloudy-sky.hdr".into()),
        ),
        ("ClockTime", Value::Number(10.52)),
        ("GeographicLatitude", Value::Number(-36.77)),
    ] {
        assert_eq!(lighting.property(name), Some(&value), "{name}");
    }
}

/// A project from the Arena sample has the sample's files, under its own
/// name, with the default game character the sample leaves out, and loads
/// cleanly. The Arena's Save keeps players' stats, not a world slot.
#[test]
fn a_project_from_the_arena_sample_gets_its_files_and_the_default_character() {
    let parent = temp_folder("from-sample");
    let sample = axcenity_samples::project("arena");
    let arena = crate::create_project_from_sample(&parent, "My Arena", &sample).unwrap();
    let saves = fs::read_to_string(arena.join("scripts/GameSaves.server.lua")).unwrap();
    assert!(saves.contains("stats.save(player)"));
    assert!(arena.join(crate::DEFAULT_CHARACTER_PREFAB_PATH).is_file());
    assert!(arena.join(crate::DEFAULT_HUMANOID_MODEL_PATH).is_file());
    assert!(!arena.join(".axcenity").exists());
    let manifest = read_manifest(&arena).unwrap();
    assert_eq!(manifest.name, "My Arena");
    let project = load(&arena).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    assert!(
        project
            .world
            .find_first_child(project.world.workspace(), "GameMenu")
            .is_some()
    );
    // A second copy of the same name isn't made over the first.
    let again = crate::create_project_from_sample(&parent, "My Arena", &sample).unwrap_err();
    assert!(again.already_exists(), "{again}");
    // Nothing more is added to a project that has its character.
    assert!(!crate::add_missing_game_character(&arena).unwrap());
    fs::remove_dir_all(parent).unwrap();
}

/// A sample whose world keeps looks (the combat sample's two fighters'
/// T-shirts) gets their clothes from the engine's library too, though the
/// default character doesn't wear them.
#[test]
fn a_project_from_a_sample_gets_what_the_looks_in_its_world_wear() {
    let parent = temp_folder("from-sample-looks");
    let sample = axcenity_samples::project("combat");
    let combat = crate::create_project_from_sample(&parent, "My Fight", &sample).unwrap();
    let shirt = combat.join("assets/characters/human/wardrobe/male-casualsuit06-tshirt");
    assert!(shirt.join("MaleCasualsuit06Tshirt.item.json").is_file());
    let project = load(&combat).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    fs::remove_dir_all(parent).unwrap();
}

/// Every template starts with the game menu kit's files and no others.
#[test]
fn every_template_starts_with_only_the_game_menu_kit() {
    for template in Template::ALL {
        assert_eq!(template.files(), game_menu_files(), "{template:?}");
    }
}

/// `create_project` is a plain ground plate (for tools and tests), and
/// `add_game_menu` gives any project the kit's files, minus its game test,
/// keeping what's there.
#[test]
fn the_game_menu_kit_goes_into_a_plain_project_without_touching_its_files() {
    let parent = temp_folder("add-game-menu");
    let folder = create_project(&parent, "Plain").unwrap();
    assert!(!folder.join(GAME_MENU_PREFAB).exists());
    let project = load(&folder).unwrap();
    assert!(
        project
            .world
            .find_first_child(project.world.workspace(), "GameMenu")
            .is_none()
    );
    fs::write(folder.join("menu.css"), "/* mine */").unwrap();
    let written = add_game_menu(&folder).unwrap();
    assert!(written.contains(&GAME_MENU_PREFAB), "{written:?}");
    assert!(written.contains(&"scripts/GameMenu.client.lua"));
    assert!(!written.contains(&"menu.css"), "kept the project's own");
    assert_eq!(
        fs::read_to_string(folder.join("menu.css")).unwrap(),
        "/* mine */"
    );
    assert!(!folder.join("tests/menu.spec.lua").exists());
    assert!(
        add_game_menu(&folder).unwrap().is_empty(),
        "nothing new twice"
    );
    fs::remove_dir_all(parent).unwrap();
}

/// `add_review_kit` (engineering toolkit M9) gives any project the review
/// panel's files and the LocalGui module it claims its Screen with,
/// keeping what's there, and no template carries it.
#[test]
fn the_review_kit_goes_into_any_project_without_touching_its_files() {
    let parent = temp_folder("add-review-kit");
    let folder = create_project(&parent, "Plain").unwrap();
    fs::create_dir_all(folder.join("scripts")).unwrap();
    fs::write(folder.join("scripts/LocalGui.module.lua"), "-- mine").unwrap();
    let written = add_review_kit(&folder).unwrap();
    assert!(written.contains(&REVIEW_PREFAB), "{written:?}");
    for path in [
        "scripts/Review.server.lua",
        "scripts/Review.client.lua",
        "review.css",
    ] {
        assert!(written.contains(&path), "{path} in {written:?}");
        assert!(folder.join(path).exists());
    }
    assert!(!written.contains(&"scripts/LocalGui.module.lua"));
    assert_eq!(
        fs::read_to_string(folder.join("scripts/LocalGui.module.lua")).unwrap(),
        "-- mine",
        "kept the project's own"
    );
    assert!(
        add_review_kit(&folder).unwrap().is_empty(),
        "nothing new twice"
    );
    for template in Template::ALL {
        assert!(
            template
                .files()
                .iter()
                .all(|(path, _)| *path != REVIEW_PREFAB),
            "{template:?}"
        );
    }
    fs::remove_dir_all(parent).unwrap();
}

fn tone_mapping(world: &World) -> ToneMapping {
    world
        .get(world.lighting())
        .and_then(|lighting| lighting.property("ToneMapping"))
        .and_then(Value::as_tone_mapping)
        .unwrap()
}

fn auto_exposure(world: &World) -> bool {
    world
        .get(world.lighting())
        .and_then(|lighting| lighting.property("AutoExposure"))
        .and_then(Value::as_bool)
        .unwrap()
}

/// Worlds saved before automatic exposure have no `AutoExposure` and keep
/// the fixed exposure they were made with, through a save too.
#[test]
fn a_world_saved_without_auto_exposure_keeps_a_fixed_exposure() {
    let parent = temp_folder("fixed-exposure");
    let folder = create_project(&parent, "Old").unwrap();
    fs::write(
        folder.join(WORLD_FILE),
        r#"{"format_version": 1, "lighting": {"properties": {"Exposure": 1.5}}}"#,
    )
    .unwrap();
    let project = load(&folder).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    assert!(!auto_exposure(&project.world));
    save_world(&folder, &project.world).unwrap();
    assert!(!auto_exposure(&load(&folder).unwrap().world));
    fs::remove_dir_all(parent).unwrap();
}

/// Worlds saved before tone mapping could be chosen have no `ToneMapping`,
/// and keep the Classic curve they were made with, through a save too.
#[test]
fn a_world_saved_without_tone_mapping_opens_with_classic() {
    let parent = temp_folder("classic-tone-mapping");
    let folder = create_project(&parent, "Old").unwrap();
    fs::write(
        folder.join(WORLD_FILE),
        r#"{"format_version": 1, "lighting": {"properties": {"Exposure": 1.5}}}"#,
    )
    .unwrap();
    let project = load(&folder).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    assert_eq!(tone_mapping(&project.world), ToneMapping::Classic);
    save_world(&folder, &project.world).unwrap();
    assert_eq!(
        tone_mapping(&load(&folder).unwrap().world),
        ToneMapping::Classic
    );
    fs::remove_dir_all(parent).unwrap();
}

/// Lighting's time of day and an Atmosphere inside it are saved with the
/// world and come back when it's opened. A world without them is written
/// as before: no `lighting` at all.
#[test]
fn the_time_of_day_and_an_atmosphere_save_with_the_world() {
    let mut world = World::new();
    assert!(!write_world(&world).contains("lighting"));
    let lighting = world.lighting();
    world
        .set_property(lighting, "ClockTime", Value::Number(17.5))
        .unwrap();
    let atmosphere = world.create(ClassName::Atmosphere).unwrap();
    world.set_parent(atmosphere, Some(lighting)).unwrap();
    world
        .set_property(atmosphere, "Haze", Value::Number(2.5))
        .unwrap();

    let parent = temp_folder("atmosphere");
    let folder = create_project(&parent, "Dusk").unwrap();
    save_world(&folder, &world).unwrap();
    let project = load(&folder).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let world = &project.world;
    let lighting = world.get(world.lighting()).unwrap();
    assert_eq!(lighting.property("ClockTime"), Some(&Value::Number(17.5)));
    let atmosphere = world
        .find_first_child(world.lighting(), "Atmosphere")
        .and_then(|id| world.get(id))
        .expect("the Atmosphere comes back");
    assert_eq!(atmosphere.class(), ClassName::Atmosphere);
    assert_eq!(atmosphere.property("Haze"), Some(&Value::Number(2.5)));

    // An Atmosphere alone (every setting its default) is saved too.
    let mut only = World::new();
    let air = only.create(ClassName::Atmosphere).unwrap();
    only.set_parent(air, Some(only.lighting())).unwrap();
    let text = write_world(&only);
    let back = parse_world(&text).unwrap();
    assert!(
        back.find_first_child(back.lighting(), "Atmosphere")
            .is_some(),
        "{text}"
    );
    fs::remove_dir_all(parent).unwrap();
}

/// QA-002: New Project offers "Axcenity Projects", which isn't there on a
/// first run, and a typed location may not be there either.
#[test]
fn a_new_project_makes_the_folder_it_goes_in() {
    let parent = temp_folder("new-project-parent");
    let missing = parent.join("Axcenity Projects").join("Games");
    let folder = create_project(&missing, "First").unwrap();
    assert_eq!(folder, missing.join("First"));
    load(&folder).unwrap();
    // A file where the folder should be is still refused.
    let file = parent.join("a file");
    fs::write(&file, "").unwrap();
    assert!(create_project(&file, "Second").is_err());
    fs::remove_dir_all(parent).unwrap();
}

#[test]
fn a_new_project_loads_and_its_settings_can_change() {
    let parent = temp_folder("new-project");
    let folder = create_project(&parent, "My: Game").unwrap();
    assert_eq!(folder.file_name().unwrap(), "My- Game");
    assert!(
        create_project(&parent, "My: Game")
            .unwrap_err()
            .already_exists()
    );
    assert!(create_project(&parent, "  ").is_err());

    set_name(&folder, "Renamed").unwrap();
    set_description(&folder, "A test").unwrap();
    set_show_splash(&folder, false).unwrap();
    let manifest = read_manifest(&folder).unwrap();
    assert_eq!(manifest.name, "Renamed");
    assert_eq!(manifest.description, "A test");
    assert!(!manifest.show_splash);
    assert_eq!(manifest.format_version, FORMAT_VERSION);
    let project = load(&folder).unwrap();
    assert!(project.migrated_from.is_none());
    assert!(project.migration_backup.is_none());
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    assert!(project.world_loaded);
    let _ = fs::remove_dir_all(&parent);
}

/// An empty folder in the system's temporary folder, unique to this test run.
fn temp_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-{name}-test-{}",
        axcenity_platform::process_id()
    ));
    // Left over from an earlier run that failed partway, if it exists.
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn missing_folder_names_the_manifest() {
    let err = load(&examples_folder().join("does-not-exist"))
        .err()
        .unwrap();
    assert!(matches!(err, LoadError::Read { .. }));
    assert!(err.to_string().contains(MANIFEST_FILE));
}

#[test]
fn project_names_come_from_the_manifest() {
    let examples = examples_folder();
    assert_eq!(
        project_name(&examples.join("touched")).as_deref(),
        Some("Hello Touched")
    );
    assert_eq!(project_name(&examples.join("does-not-exist")), None);
}

#[test]
fn a_corrupted_world_file_is_reported_and_the_scripts_still_load() {
    let folder = project_with_scripts("broken-world", &[("scripts/a.server.lua", b"print('a')")]);
    fs::write(
        folder.join(WORLD_FILE),
        "{\n  \"format_version\": 1,\n  oops\n}",
    )
    .unwrap();
    let project = load(&folder);
    fs::remove_dir_all(&folder).unwrap();
    let project = project.unwrap();

    assert!(!project.world_loaded);
    assert_eq!(project.problems.len(), 1);
    let problem = format!("{:#}", anyhow_chain(&project.problems[0]));
    assert!(
        problem.contains("world.json") && problem.contains("line 3"),
        "{problem}"
    );
    // The Workspace is empty, and the script is there as usual.
    let world = &project.world;
    assert!(world.get(world.workspace()).unwrap().children().is_empty());
    assert_eq!(project.scripts.len(), 1);
    assert_eq!(project.scripts[0].source, "print('a')");
}

#[test]
fn a_corrupted_script_is_reported_and_skipped_and_the_rest_still_load() {
    // 0xFF never appears in UTF-8 text, so this file can't be read as text.
    let folder = project_with_scripts(
        "broken-script",
        &[
            ("scripts/a.server.lua", b"print('a')"),
            ("scripts/broken.server.lua", b"print('\xFF\xFE')"),
            ("scripts/c.server.lua", b"print('c')"),
        ],
    );
    let project = load(&folder);
    fs::remove_dir_all(&folder).unwrap();
    let project = project.unwrap();

    assert!(project.world_loaded);
    let paths: Vec<&str> = project.scripts.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, ["scripts/a.server.lua", "scripts/c.server.lua"]);
    assert_eq!(project.problems.len(), 1);
    let problem = format!("{:#}", anyhow_chain(&project.problems[0]));
    assert!(problem.contains("broken.server.lua"), "{problem}");
    let service = project.world.server_script_service();
    assert_eq!(project.world.get(service).unwrap().children().len(), 2);
}

#[test]
fn a_corrupted_manifest_is_reported_and_the_project_takes_its_folders_name() {
    let folder = project_with_scripts("broken-manifest", &[]);
    fs::write(folder.join(MANIFEST_FILE), "{ \"name\": ").unwrap();
    let project = load(&folder);
    fs::remove_dir_all(&folder).unwrap();
    let project = project.unwrap();
    assert_eq!(
        project.manifest.name,
        folder.file_name().unwrap().to_string_lossy()
    );
    assert!(matches!(project.problems[..], [LoadError::Manifest { .. }]));
    assert!(project.world_loaded);
}

#[test]
fn a_newer_project_still_refuses_to_load() {
    let folder = project_with_scripts("too-new", &[]);
    fs::write(
        folder.join(MANIFEST_FILE),
        r#"{"name": "T", "format_version": 99}"#,
    )
    .unwrap();
    let result = load(&folder);
    fs::remove_dir_all(&folder).unwrap();
    assert!(matches!(result, Err(LoadError::TooNew { found: 99, .. })));
}

/// The error with its causes, the way the editor and player print them.
fn anyhow_chain(err: &LoadError) -> String {
    let mut text = err.to_string();
    let mut source = std::error::Error::source(err);
    while let Some(cause) = source {
        text.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    text
}

#[test]
fn scripts_are_created_renamed_and_deleted_as_files() {
    let folder = project_with_scripts("script-files", &[]);
    let server = ClassName::Script;
    let path = create_script(&folder, "Script", server, "print('hi')").unwrap();
    assert_eq!(path, "scripts/Script.server.lua");
    // Never replaces a file that's already there.
    let again = create_script(&folder, "Script", server, "print('other')").unwrap_err();
    assert!(again.already_exists());

    write_script(&folder, &path, "print('edited')").unwrap();
    assert_eq!(read_script(&folder, &path).unwrap(), "print('edited')");

    // A LocalScript's file keeps its `.client.lua` when renamed.
    let client = create_script(&folder, "Keys", ClassName::LocalScript, "").unwrap();
    assert_eq!(client, "scripts/Keys.client.lua");
    let client = rename_script(&folder, &client, "Input").unwrap();
    assert_eq!(client, "scripts/Input.client.lua");
    delete_script(&folder, &client).unwrap();

    let other = create_script(&folder, "Other", server, "").unwrap();
    assert!(
        rename_script(&folder, &path, "Other")
            .unwrap_err()
            .already_exists()
    );
    let renamed = rename_script(&folder, &path, "Door").unwrap();
    assert_eq!(renamed, "scripts/Door.server.lua");
    // Only the capitals change: that's the same file, so it's allowed.
    let capitals = rename_script(&folder, &renamed, "DOOR").unwrap();
    assert_eq!(capitals, "scripts/DOOR.server.lua");

    delete_script(&folder, &other).unwrap();
    let mut problems = Vec::new();
    let found = find_scripts(&folder, &mut problems);
    let text = read_script(&folder, &capitals);
    let leftover = folder.join("scripts/DOOR.server.lua.saving").exists();
    fs::remove_dir_all(&folder).unwrap();

    assert_eq!(found, ["scripts/DOOR.server.lua"]);
    assert_eq!(text.unwrap(), "print('edited')");
    assert!(problems.is_empty() && !leftover);
}

#[test]
fn block_scripts_load_as_lua_scripts_and_keep_their_class_when_renamed() {
    let folder = project_with_scripts("block-script-files", &[]);
    let script = BlockScript {
        blocks: vec![Block::new(BlockKind::WhenStarted {
            body: vec![Block::new(BlockKind::PlaySound {
                target: axcenity_blocks_runtime::ObjectRef::path("Music"),
                pitch: None,
                wait_until_done: false,
            })],
        })],
        ..Default::default()
    };
    let path = create_block_script(&folder, "Music", ClassName::LocalScript, &script).unwrap();
    assert_eq!(path, "scripts/Music.client.blocks.json");

    let loaded = load(&folder).unwrap();
    assert_eq!(loaded.block_scripts.len(), 1);
    assert_eq!(loaded.scripts.len(), 1);
    assert_eq!(
        loaded
            .world
            .get(loaded.scripts[0].instance)
            .unwrap()
            .class(),
        ClassName::LocalScript
    );
    assert!(loaded.scripts[0].source.contains("world.Music:Play()"));

    let renamed = rename_block_script(&folder, &path, "Background").unwrap();
    assert_eq!(renamed, "scripts/Background.client.blocks.json");
    assert!(!folder.join(&path).exists());
    assert_eq!(read_block_script(&folder, &renamed).unwrap(), script);
    delete_script(&folder, &renamed).unwrap();
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn script_names_must_work_as_file_names_on_every_os() {
    for good in ["Script", "door opener", "Pad2", "über", "a.b"] {
        assert_eq!(check_script_name(good), Ok(()), "{good}");
    }
    for bad in [
        "",
        "  ",
        "a/b",
        r"a\b",
        "what?",
        "x:y",
        "end.",
        "end ",
        " start",
        "CON",
        "com1",
        "Lpt9.txt",
        "tab\there",
    ] {
        assert!(check_script_name(bad).is_err(), "{bad:?}");
    }
    assert_eq!(script_name("scripts/doors/open.server.lua"), "open");
    assert_eq!(script_name("scripts/keys.client.lua"), "keys");
    assert_eq!(
        script_path("open", ClassName::Script),
        "scripts/open.server.lua"
    );
    assert_eq!(
        script_path("keys", ClassName::LocalScript),
        "scripts/keys.client.lua"
    );
}

#[test]
fn the_world_file_is_kept_under_a_free_name() {
    let folder = temp_folder("damaged-world");
    assert_eq!(keep_world_file(&folder).unwrap(), None);
    fs::write(folder.join(WORLD_FILE), "broken one").unwrap();
    let first = keep_world_file(&folder).unwrap();
    fs::write(folder.join(WORLD_FILE), "broken two").unwrap();
    let second = keep_world_file(&folder).unwrap();
    let texts = (
        fs::read_to_string(folder.join(KEPT_WORLD_FILE)),
        fs::read_to_string(folder.join("world.backup2.json")),
    );
    let world_left = folder.join(WORLD_FILE).exists();
    fs::remove_dir_all(&folder).unwrap();

    assert_eq!(first.as_deref(), Some(KEPT_WORLD_FILE));
    assert_eq!(second.as_deref(), Some("world.backup2.json"));
    assert_eq!(texts.0.unwrap(), "broken one");
    assert_eq!(texts.1.unwrap(), "broken two");
    assert!(!world_left);
}

/// Every folder in `crates/samples/projects/` must load.
fn every_example() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(examples_folder())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    assert!(!folders.is_empty());
    folders
}

#[test]
fn every_example_loads_without_problems() {
    for folder in every_example() {
        let project = load(&folder).unwrap();
        assert!(
            project.problems.is_empty(),
            "{}: {:?}",
            folder.display(),
            project.problems
        );
    }
}

#[test]
fn every_example_round_trips_through_saving() {
    for folder in every_example() {
        let first = write_world(&load(&folder).unwrap().world);
        let second = write_world(&parse_world(&first).unwrap());
        assert_eq!(first, second, "{} changed when saved", folder.display());
    }
}

/// The primitives example doubles as a reference for the saved layout.
#[test]
fn primitives_example_is_already_in_saved_form() {
    let folder = examples_folder().join("primitives");
    // Git may check text files out with Windows line endings.
    let text = fs::read_to_string(folder.join(WORLD_FILE))
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(
        write_world(&load(&folder).unwrap().world),
        text,
        "re-save crates/samples/projects/primitives/world.json with `project::save_world`"
    );
}

#[test]
fn primitives_example_has_every_shape_and_material() {
    let world = load(&examples_folder().join("primitives")).unwrap().world;
    let parts: Vec<_> = world
        .descendants(world.workspace())
        .into_iter()
        .map(|id| world.get(id).unwrap())
        .collect();
    for shape in PartType::ALL {
        let value = Value::PartType(shape);
        assert!(parts.iter().any(|p| p.property("Shape") == Some(&value)));
    }
    for material in Material::ALL {
        let value = Value::Material(material);
        assert!(parts.iter().any(|p| p.property("Material") == Some(&value)));
    }
}

#[test]
fn save_then_load_gives_the_same_world_file() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-save-test-{}",
        axcenity_platform::process_id()
    ));
    fs::create_dir_all(&folder).unwrap();
    let world = load(&examples_folder().join("primitives")).unwrap().world;

    save_world(&folder, &world).unwrap();
    let saved = fs::read_to_string(folder.join(WORLD_FILE)).unwrap();
    let leftover = folder.join(format!("{WORLD_FILE}.saving")).exists();
    fs::remove_dir_all(&folder).unwrap();

    assert_eq!(saved, write_world(&world));
    assert_eq!(write_world(&parse_world(&saved).unwrap()), saved);
    assert!(!leftover, "the temporary file was left behind");
}

#[test]
fn the_string_table_loads_into_the_world_and_survives_save_and_reload() {
    let folder = project_with_scripts("string-table", &[]);
    // No file: an empty table, and saving doesn't make one.
    let project = load(&folder).unwrap();
    assert!(project.world.strings().is_empty());
    save_strings(&folder, project.world.strings()).unwrap();
    assert!(!folder.join(STRINGS_FILE).exists());

    let mut table = axcenity_core::StringTable::default();
    table.add_language("English");
    table.add_language("Deutsch");
    table.set("menu.play", "English", "Play");
    table.set("menu.play", "Deutsch", "Spielen");
    table.set("menu.quit", "English", "Quit");
    save_strings(&folder, &table).unwrap();
    let text = fs::read_to_string(folder.join(STRINGS_FILE)).unwrap();
    assert_eq!(text, write_strings(&table));

    let reloaded = load(&folder).unwrap();
    assert!(reloaded.problems.is_empty());
    assert_eq!(**reloaded.world.strings(), table);
    assert_eq!(reloaded.world.language(), "English");
    // Its own file: the manifest's format doesn't change.
    assert_eq!(reloaded.manifest.format_version, FORMAT_VERSION);
    assert_eq!(
        read_manifest(&folder).unwrap().format_version,
        FORMAT_VERSION
    );

    // Emptied, the file stays, empty, so the emptying is saved too.
    save_strings(&folder, &axcenity_core::StringTable::default()).unwrap();
    assert!(load(&folder).unwrap().world.strings().is_empty());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_damaged_string_table_is_reported_and_the_rest_loads() {
    let folder = project_with_scripts("damaged-string-table", &[]);
    fs::write(folder.join(STRINGS_FILE), "{ \"languages\": [").unwrap();
    let project = load(&folder).unwrap();
    assert!(project.world_loaded);
    assert!(project.world.strings().is_empty());
    assert!(
        matches!(project.problems.as_slice(), [LoadError::Strings { .. }]),
        "{:?}",
        project.problems
    );
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn hello_strings_loads_its_table_and_a_built_game_keeps_it() {
    let example = examples_folder().join("strings");
    let project = load(&example).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let world = &project.world;
    assert_eq!(
        world.strings().languages,
        ["English", "Français", "Español"]
    );
    assert_eq!(world.translate("menu.play"), Some("Play"));

    let built = temp_folder("strings-built");
    unpack_game(&pack_game(&example).unwrap(), &built).unwrap();
    assert!(built.join(STRINGS_FILE).is_file());
    assert_eq!(load(&built).unwrap().world.strings(), world.strings());
    fs::remove_dir_all(built).unwrap();
}

/// SoundGroups in SoundService, with their effects, save with the world,
/// and a Sound's `SoundGroup` points at the same group when it's opened
/// (Phase 52). A world without groups has no `sound_service` at all.
#[test]
fn sound_groups_and_their_effects_save_with_the_world() {
    let mut world = World::new();
    assert!(!write_world(&world).contains("sound_service"));
    let service = world.sound_service();
    let master = world.create(ClassName::SoundGroup).unwrap();
    world.set_name(master, "Master").unwrap();
    world.set_parent(master, Some(service)).unwrap();
    let music = world.create(ClassName::SoundGroup).unwrap();
    world.set_name(music, "Music").unwrap();
    world.set_parent(music, Some(master)).unwrap();
    world
        .set_property(music, "Volume", Value::Number(0.4))
        .unwrap();
    let muffle = world.create(ClassName::LowPassSoundEffect).unwrap();
    world.set_parent(muffle, Some(music)).unwrap();
    world
        .set_property(muffle, "Enabled", Value::Bool(false))
        .unwrap();
    let theme = world.create(ClassName::Sound).unwrap();
    world.set_parent(theme, Some(world.workspace())).unwrap();
    world
        .set_property(theme, "SoundGroup", Value::Instance(Some(music)))
        .unwrap();

    let text = write_world(&world);
    let back = parse_world(&text).unwrap();
    let master = back
        .find_first_child(back.sound_service(), "Master")
        .expect("Master comes back");
    let music = back.find_first_child(master, "Music").unwrap();
    assert_eq!(
        back.get(music).unwrap().property("Volume"),
        Some(&Value::Number(0.4))
    );
    let muffle = back
        .find_first_child(music, "LowPassSoundEffect")
        .and_then(|id| back.get(id))
        .unwrap();
    assert_eq!(muffle.property("Enabled"), Some(&Value::Bool(false)));
    let theme = back.find_first_child(back.workspace(), "Sound").unwrap();
    assert_eq!(
        back.get(theme).unwrap().property("SoundGroup"),
        Some(&Value::Instance(Some(music))),
        "{text}"
    );
}

/// The editor's plugins (`plugins/`, Phase 54) never reach the game: a
/// built game has none of their files, and their stylesheets don't style
/// the game.
#[test]
fn built_games_and_the_game_ui_have_no_plugin_files() {
    let example = examples_folder().join("plugins");
    assert!(example.join("plugins/part-tools/widget.css").is_file());
    let project = load(&example).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let mut problems = Vec::new();
    let stylesheets = find_stylesheets(&example, &mut problems);
    assert!(
        stylesheets.iter().all(|path| !path.starts_with("plugins/")),
        "{stylesheets:?}"
    );

    let built = temp_folder("plugins-built");
    unpack_game(&pack_game(&example).unwrap(), &built).unwrap();
    assert!(built.join(WORLD_FILE).is_file());
    assert!(!built.join(PLUGINS_FOLDER).exists());
    fs::remove_dir_all(built).unwrap();
}

/// World streaming's settings (Phase 80) are saved with the world, and a
/// world from before them has streaming off.
#[test]
fn streaming_settings_save_with_the_world_and_old_worlds_have_it_off() {
    let old = parse_world(r#"{"format_version": 1}"#).unwrap();
    assert_eq!(axcenity_core::streaming::Settings::of(&old), None);

    let mut world = World::new();
    assert!(!write_world(&world).contains("Streaming"));
    let workspace = world.workspace();
    world
        .set_property(workspace, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    world
        .set_property(workspace, "StreamingTargetRadius", Value::Number(500.0))
        .unwrap();
    let model = world.create(ClassName::Model).unwrap();
    world
        .set_property(
            model,
            "ModelStreamingMode",
            axcenity_core::streaming::streaming_mode("Persistent"),
        )
        .unwrap();
    world.set_parent(model, Some(workspace)).unwrap();

    let text = write_world(&world);
    let back = parse_world(&text).unwrap();
    let settings = axcenity_core::streaming::Settings::of(&back).unwrap();
    assert_eq!(settings.target_radius, 500.0);
    let model = back.get(back.workspace()).unwrap().children()[0];
    assert_eq!(
        back.get(model).unwrap().property("ModelStreamingMode"),
        Some(&axcenity_core::streaming::streaming_mode("Persistent"))
    );
}

#[test]
fn hello_streaming_example_loads_with_streaming_on() {
    let project = load(&examples_folder().join("streaming")).unwrap();
    assert!(
        project.problems.is_empty() && project.world_loaded,
        "{:?}",
        project.problems
    );
    let settings = axcenity_core::streaming::Settings::of(&project.world).unwrap();
    assert_eq!(settings.target_radius, 400.0);
}

#[test]
fn a_chosen_picture_is_noted_in_the_manifest_and_taken_out_again() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-chosen-picture-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&parent);
    fs::create_dir_all(&parent).unwrap();
    let folder = create_project(&parent, "Pictured").unwrap();
    assert!(!read_manifest(&folder).unwrap().chosen_picture);
    set_chosen_picture(&folder, true).unwrap();
    assert!(read_manifest(&folder).unwrap().chosen_picture);
    set_chosen_picture(&folder, false).unwrap();
    assert!(!read_manifest(&folder).unwrap().chosen_picture);
    // Taken out, not left as false: older editors read the manifest.
    let text = fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap();
    assert!(!text.contains("chosen_picture"), "{text}");
    let _ = fs::remove_dir_all(&parent);
}

/// A project fresh from each template passes Asset Check, so its first
/// Build Game doesn't list problems the user didn't make. The default
/// character's clips play takes from an animations-only `.glb`, which once
/// gave 84 "it has no triangles to draw" findings (QA-022).
#[test]
fn every_template_passes_asset_check() {
    let parent = temp_folder("templates-asset-check");
    for template in Template::ALL {
        let folder = create_project_from(&parent, template.name(), template).unwrap();
        let project = load(&folder).unwrap();
        let report = crate::check_assets(&folder, &project.world);
        assert!(
            report.findings.is_empty(),
            "{template:?}: {:#?}",
            report.findings.iter().take(5).collect::<Vec<_>>()
        );
    }
    let _ = fs::remove_dir_all(parent);
}

#[test]
fn a_manifest_names_its_relay_and_steam_app() {
    let manifest: Manifest = serde_json::from_str(
        r#"{"format_version": 1, "name": "Castle", "multiplayer": {"relay": "relay.example:47900"},
            "steam": {"app_id": 480, "also_direct": true}}"#,
    )
    .unwrap();
    assert_eq!(
        manifest.multiplayer.relay.as_deref(),
        Some("relay.example:47900")
    );
    assert_eq!(
        manifest.steam,
        Some(SteamApp {
            app_id: 480,
            also_direct: true
        })
    );
    // A typo is an error, not Steam quietly off.
    assert!(
        serde_json::from_str::<Manifest>(
            r#"{"format_version": 1, "name": "Castle", "steam": {"appid": 480}}"#
        )
        .is_err()
    );
    let plain: Manifest =
        serde_json::from_str(r#"{"format_version": 1, "name": "Castle"}"#).unwrap();
    assert_eq!(plain.multiplayer, Multiplayer::default());
    assert_eq!(plain.steam, None);
}

#[test]
fn the_relay_and_steam_are_saved_in_the_manifest_and_taken_out_when_unset() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-multiplayer-manifest-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&parent);
    fs::create_dir_all(&parent).unwrap();
    let folder = create_project(&parent, "Castle").unwrap();
    let steam = SteamApp {
        app_id: 480,
        also_direct: true,
    };
    set_steam(&folder, Some(&steam)).unwrap();
    let relay = Multiplayer {
        relay: Some("relay.example:47810".to_owned()),
        http_allow: vec![
            "api.example.com".to_owned(),
            "*.hooks.example.org".to_owned(),
        ],
    };
    set_multiplayer(&folder, &relay).unwrap();
    let manifest = read_manifest(&folder).unwrap();
    assert_eq!(manifest.steam, Some(steam));
    assert_eq!(manifest.multiplayer, relay);
    set_steam(&folder, None).unwrap();
    set_multiplayer(&folder, &Multiplayer::default()).unwrap();
    let text = fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap();
    assert!(
        !text.contains("steam") && !text.contains("multiplayer"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&parent);
}

/// Asset Check reads a table's kind: a factions table with a relation it
/// doesn't know, and a condition column that can't be read, are findings
/// at their cells that Clear can empty, and a column of the wrong type is
/// one at the file that Delete isn't offered for.
#[test]
fn asset_check_finds_tables_wrong_for_their_kind() {
    let parent = temp_folder("table-kinds-check");
    let folder = create_project_from(&parent, "Kinds", Template::Empty).unwrap();
    let data = folder.join("assets/data");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join("factions.data.json"),
        r#"{"kind": "factions",
            "columns": [{"name": "Bandits", "type": "string"}, {"name": "Gold", "type": "number"}],
            "rows": [{"key": "Bandits", "cells": {"Bandits": "Angry"}}]}"#,
    )
    .unwrap();
    fs::write(
        data.join("quests.data.json"),
        r#"{"columns": [{"name": "Needs", "type": "condition"}],
            "rows": [{"key": "intro", "cells": {"Needs": "{\"level\": 2}"}},
                     {"key": "outro", "cells": {"Needs": ""}}]}"#,
    )
    .unwrap();
    let project = load(&folder).unwrap();
    let report = crate::check_assets(&folder, &project.world);
    let tables: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.kind == crate::FindingKind::BadTable)
        .collect();
    assert_eq!(tables.len(), 3, "{:#?}", report.findings);
    let cells: Vec<_> = tables
        .iter()
        .filter_map(|finding| match &finding.site {
            crate::Site::TableCell { row, column, .. } => Some((row.as_str(), column.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(cells, [("Bandits", "Bandits"), ("intro", "Needs")]);
    assert!(tables.iter().all(|finding| !finding.can_delete()));
    assert!(
        tables
            .iter()
            .filter(|finding| matches!(finding.site, crate::Site::TableCell { .. }))
            .all(|finding| finding.can_clear())
    );
    let _ = fs::remove_dir_all(parent);
}

/// Asset Check reads the items the world names: a container's
/// `StartingItems` and a Tool's `Item` must be rows of an items table. A
/// list that can't be read is a finding too, and Clear isn't offered for a
/// list (it names other items).
/// The items sample names only items its tables have.
#[test]
fn the_items_sample_names_only_items_it_has() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/items");
    let project = load(&folder).unwrap();
    let report = crate::check_assets(&folder, &project.world);
    let broken: Vec<&str> = report
        .findings
        .iter()
        .filter(|f| {
            f.kind == crate::FindingKind::BrokenDependency
                || f.kind == crate::FindingKind::InvalidReference
        })
        .map(|f| f.message.as_str())
        .collect();
    assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn asset_check_finds_items_the_world_names_that_arent_there() {
    use axcenity_core::{ClassName, Value};
    let parent = temp_folder("item-names-check");
    let folder = create_project_from(&parent, "Items", Template::Empty).unwrap();
    let data = folder.join("assets/data");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join("weapons.data.json"),
        r#"{"kind": "items", "columns": [{"name": "MaxStack", "type": "integer"}],
            "rows": [{"key": "sword", "cells": {}}]}"#,
    )
    .unwrap();
    let mut project = load(&folder).unwrap();
    let world = &mut project.world;
    let workspace = world.workspace();
    for (name, list) in [
        ("Chest", "weapons:sword, weapons:axe*2, potions:heal"),
        ("Odd", "weapons:sword*0"),
        ("Fine", "weapons:sword"),
    ] {
        let id = world.create(ClassName::ItemContainer).unwrap();
        world.set_name(id, name).unwrap();
        world
            .set_property(id, "StartingItems", Value::String(list.into()))
            .unwrap();
        world.set_parent(id, Some(workspace)).unwrap();
    }
    let tool = world.create(ClassName::Tool).unwrap();
    world.set_name(tool, "Bow").unwrap();
    world
        .set_property(tool, "Item", Value::String("bow".into()))
        .unwrap();
    world.set_parent(tool, Some(workspace)).unwrap();
    let report = crate::check_assets(&folder, &project.world);
    let found: Vec<(String, String)> = report
        .findings
        .iter()
        .filter(|f| {
            f.kind == crate::FindingKind::BrokenDependency
                || f.kind == crate::FindingKind::InvalidReference
        })
        .map(|f| (f.owner.clone(), f.message.clone()))
        .collect();
    assert_eq!(found.len(), 4, "{found:#?}");
    let says = |owner: &str, part: &str| {
        found
            .iter()
            .any(|(o, m)| o.contains(owner) && m.contains(part))
    };
    assert!(
        says("Chest", "the table `weapons` has no row `axe`"),
        "{found:#?}"
    );
    assert!(
        says("Chest", "there's no data table `potions`"),
        "{found:#?}"
    );
    assert!(says("Odd", "StartingItems can't be read"), "{found:#?}");
    assert!(says("Bow", "an item is named \"table:key\""), "{found:#?}");
    assert!(
        report
            .findings
            .iter()
            .filter(|f| f.owner.contains("Chest"))
            .all(|f| !f.can_clear())
    );
    let _ = fs::remove_dir_all(parent);
}

#[test]
fn the_vr_setting_is_kept_in_the_manifest_and_off_takes_it_out_again() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-vr-support-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&parent);
    fs::create_dir_all(&parent).unwrap();
    let folder = create_project(&parent, "Headset").unwrap();
    // A project says nothing of VR until asked: its games play on a monitor.
    assert_eq!(read_manifest(&folder).unwrap().vr, VrSupport::Off);
    for vr in [VrSupport::Optional, VrSupport::Required] {
        set_vr_support(&folder, vr).unwrap();
        assert_eq!(read_manifest(&folder).unwrap().vr, vr);
        // The opened project carries it to the player and the build.
        assert_eq!(load(&folder).unwrap().manifest.vr, vr);
    }
    let text = fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap();
    assert!(text.contains(r#""vr": "required""#), "{text}");
    set_vr_support(&folder, VrSupport::Off).unwrap();
    assert_eq!(read_manifest(&folder).unwrap().vr, VrSupport::Off);
    // Taken out, not left as "off": older editors read the manifest.
    let text = fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap();
    assert!(!text.contains("\"vr\""), "{text}");
    // Each setting says what it means for a built game.
    for vr in VrSupport::ALL {
        assert!(!vr.label().is_empty() && vr.meaning().contains("monitor"));
    }
    let _ = fs::remove_dir_all(&parent);
}

#[test]
fn every_template_has_a_command_line_name_that_finds_it() {
    for template in Template::ALL {
        let name = template.command_name();
        assert_eq!(Template::from_command_name(name), Some(template), "{name}");
    }
    // The genre templates were removed on 2026-12-23 (the Arena is a
    // sample now).
    assert_eq!(Template::from_command_name("arena"), None);
    assert_eq!(Template::from_command_name("Multiplayer Arena"), None);
}

#[test]
fn a_floor_plan_walls_paint_is_saved_and_what_it_made_isnt() {
    let mut world = World::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let wall = world.create(ClassName::PlanWall).unwrap();
    world.set_parent(wall, Some(plan)).unwrap();
    // A piece it made, and paint brushed on it with one layer.
    let piece = world.create(ClassName::Part).unwrap();
    world.set_parent(piece, Some(wall)).unwrap();
    let paint = world.create(ClassName::SurfacePaint).unwrap();
    world
        .set_property(paint, "Data", Value::String("SP1:painted".into()))
        .unwrap();
    world.set_parent(paint, Some(wall)).unwrap();
    let layer = world.create(ClassName::PaintLayer).unwrap();
    world.set_parent(layer, Some(paint)).unwrap();
    let again = parse_world(&write_world(&world)).unwrap();
    let plan = again.get(again.workspace()).unwrap().children()[0];
    let wall = again.get(plan).unwrap().children()[0];
    let kept = again.get(wall).unwrap().children().to_vec();
    assert_eq!(kept.len(), 1, "only the paint");
    let paint = again.get(kept[0]).unwrap();
    assert_eq!(paint.class(), ClassName::SurfacePaint);
    assert_eq!(
        paint.property("Data").and_then(Value::as_str),
        Some("SP1:painted")
    );
    assert_eq!(paint.children().len(), 1, "with its layer");
}
