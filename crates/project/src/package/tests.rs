use std::path::PathBuf;

use axcenity_core::{ClassName, Value};

use super::*;
use crate::check_assets;

const MACHINE: &str = "assets/animations/noodle/noodle.statemachine.json";
const WALK: &str = "assets/animations/noodle/Walk.anim.json";

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../samples/projects")
        .join(name)
}

/// An empty project folder for `name`.
fn empty_project(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-package-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(crate::MANIFEST_FILE),
        format!(
            r#"{{"name": "T", "format_version": {}}}"#,
            crate::FORMAT_VERSION
        ),
    )
    .unwrap();
    fs::write(folder.join(crate::WORLD_FILE), r#"{"format_version": 1}"#).unwrap();
    folder
}

/// noodle's state machine from animation, written to a package and
/// read back.
fn noodle_package(name: &str) -> Package {
    let source = example("animation");
    let contents = package_contents(&source, &[MACHINE.to_owned()], &[]).unwrap();
    let file = std::env::temp_dir().join(format!(
        "axcenity-{name}-{}.axpkg",
        axcenity_platform::process_id()
    ));
    write_package(&file, "noodle", &[MACHINE.to_owned()], &contents.files).unwrap();
    let package = read_package(&file).unwrap();
    let _ = fs::remove_file(&file);
    package
}

/// Writes the plan's files, as the editor does.
fn apply(folder: &Path, plan: &ImportPlan) {
    for (path, bytes) in &plan.writes {
        let disk = folder.join(path);
        fs::create_dir_all(disk.parent().unwrap()).unwrap();
        fs::write(disk, bytes).unwrap();
    }
}

fn paths(writes: &[(String, Vec<u8>)]) -> Vec<&str> {
    writes.iter().map(|(path, _)| path.as_str()).collect()
}

#[test]
fn a_state_machine_brings_its_clips_and_the_model_they_link_to() {
    let contents = package_contents(&example("animation"), &[MACHINE.to_owned()], &[]).unwrap();
    let files: Vec<&str> = contents.files.keys().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "assets/animations/noodle/Hop.anim.json",
            "assets/animations/noodle/Idle.anim.json",
            "assets/animations/noodle/Run.anim.json",
            WALK,
            "assets/animations/noodle/Wave.anim.json",
            MACHINE,
            "assets/models/noodle.fbx",
        ]
    );
    assert!(contents.missing.is_empty());
}

#[test]
fn a_prefab_brings_every_asset_it_uses_and_a_model_its_whole_folder() {
    let folder = empty_project("prefab-needs");
    for path in [
        "assets/models/crate/crate.gltf",
        "assets/models/crate/crate.bin",
        "assets/models/crate/textures/wood.png",
        "assets/textures/scratches.png",
        "assets/audio/thud.wav",
        "assets/textures/unused.png",
    ] {
        let disk = folder.join(path);
        fs::create_dir_all(disk.parent().unwrap()).unwrap();
        fs::write(disk, path).unwrap();
    }
    let mut world = World::new();
    let crate_part = world.create(ClassName::MeshPart).unwrap();
    let set = |world: &mut World, id, property, path: &str| {
        world
            .set_property(id, property, Value::String(path.to_owned()))
            .unwrap();
    };
    set(
        &mut world,
        crate_part,
        "MeshId",
        "assets/models/crate/crate.gltf#Box",
    );
    world
        .set_parent(crate_part, Some(world.workspace()))
        .unwrap();
    let surface = world.create(ClassName::SurfaceAppearance).unwrap();
    set(
        &mut world,
        surface,
        "ColorMap",
        "assets/textures/scratches.png",
    );
    world.set_parent(surface, Some(crate_part)).unwrap();
    let sound = world.create(ClassName::Sound).unwrap();
    set(&mut world, sound, "SoundId", "assets/audio/thud.wav");
    world.set_parent(sound, Some(crate_part)).unwrap();
    let animator = world.create(ClassName::Animator).unwrap();
    set(
        &mut world,
        animator,
        "StateMachine",
        "assets/animations/gone.statemachine.json",
    );
    world.set_parent(animator, Some(crate_part)).unwrap();
    let prefab = (
        "assets/prefabs/Crate.prefab.json".to_owned(),
        crate::write_prefab(&world, &[crate_part]).into_bytes(),
    );

    let contents = package_contents(&folder, &[], &[prefab]).unwrap();
    let files: Vec<&str> = contents.files.keys().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "assets/audio/thud.wav",
            "assets/models/crate/crate.bin",
            "assets/models/crate/crate.gltf",
            "assets/models/crate/textures/wood.png",
            "assets/prefabs/Crate.prefab.json",
            "assets/textures/scratches.png",
        ]
    );
    assert_eq!(
        contents.missing,
        ["assets/animations/gone.statemachine.json"]
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_prefab_brings_its_base_and_the_prefabs_nested_in_it() {
    let folder = empty_project("nested");
    fs::create_dir_all(folder.join("assets/prefabs")).unwrap();
    let write = |name: &str, text: &str| {
        fs::write(folder.join("assets/prefabs").join(name), text).unwrap();
    };
    write(
        "Wheel.prefab.json",
        r#"{ "format_version": 1, "instances": [ { "class": "Part", "name": "Wheel" } ] }"#,
    );
    write(
        "Car.prefab.json",
        r#"{ "format_version": 1, "instances": [ { "class": "Model", "name": "Car", "children": [
             { "class": "Part", "name": "Wheel", "prefab": "assets/prefabs/Wheel.prefab.json" } ] } ] }"#,
    );
    write(
        "Red Car.prefab.json",
        r#"{ "format_version": 1, "instances": [
             { "class": "Model", "name": "Car", "prefab": "assets/prefabs/Car.prefab.json", "children": [
               { "class": "Part", "name": "Wheel", "prefab": "assets/prefabs/Wheel.prefab.json" } ] } ] }"#,
    );
    let contents = package_contents(
        &folder,
        &["assets/prefabs/Red Car.prefab.json".to_owned()],
        &[],
    )
    .unwrap();
    let files: Vec<&str> = contents.files.keys().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "assets/prefabs/Car.prefab.json",
            "assets/prefabs/Red Car.prefab.json",
            "assets/prefabs/Wheel.prefab.json",
        ]
    );
    assert!(contents.missing.is_empty());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_package_reads_back_as_written_and_refuses_paths_outside_assets() {
    let package = noodle_package("round-trip");
    assert_eq!(package.manifest.name, "noodle");
    assert_eq!(package.manifest.roots, [MACHINE]);
    assert_eq!(package.files.len(), 7);
    let fbx = fs::read(example("animation").join("assets/models/noodle.fbx")).unwrap();
    assert_eq!(package.files["assets/models/noodle.fbx"], fbx);

    let folder = empty_project("unsafe-package");
    for bad in ["../evil.txt", "world.json", "assets/../world.json"] {
        let file = folder.join("bad.axpkg");
        let files = BTreeMap::from([(bad.to_owned(), b"x".to_vec())]);
        write_package(&file, "bad", &[], &files).unwrap();
        assert!(
            matches!(read_package(&file), Err(PackageError::UnsafePath(_))),
            "{bad}"
        );
    }
    assert!(matches!(
        package_contents(&folder, &["assets/nothing.png".to_owned()], &[]),
        Err(PackageError::MissingRoot(_))
    ));
    let _ = fs::remove_dir_all(&folder);
}

/// Hero's state machine (here, noodle's), exported from one project and
/// imported into an empty one, plays the same: its clips and model came
/// with it, so the same world poses the same in both.
#[test]
fn an_imported_state_machine_plays_the_same_as_in_the_project_it_came_from() {
    let source = example("animation");
    let folder = empty_project("plays-the-same");
    let plan = plan_import(
        &folder,
        &noodle_package("plays-the-same"),
        Clashes::KeepBoth,
    );
    assert_eq!(plan.writes.len(), 7);
    assert!(plan.clashes.is_empty() && plan.identical.is_empty());
    apply(&folder, &plan);
    assert!(check_assets(&folder, &World::new()).is_ok());

    // The same object in each: noodle with its Animator.
    let text = fs::read_to_string(source.join(crate::WORLD_FILE)).unwrap();
    let pose = |folder: &Path| {
        let mut world = crate::parse_world(&text).unwrap();
        assert!(check_assets(folder, &world).is_ok());
        let assets = axcenity_assets::Assets::new(folder);
        let mut animators = axcenity_anim::Animators::new();
        let mut poses = Vec::new();
        for _ in 0..30 {
            animators.update(&mut world, &assets, 1.0 / 30.0);
            assert!(animators.take_errors().is_empty());
            let mut frame: Vec<_> = animators
                .poses()
                .iter()
                .map(|(id, posed)| {
                    let model = assets.model_blocking("assets/models/noodle.fbx").unwrap();
                    let corners: Vec<_> = posed.primitives(&model).into_iter().cloned().collect();
                    (*id, corners)
                })
                .collect();
            frame.sort_by_key(|(id, _)| *id);
            poses.push(frame);
        }
        poses
    };
    let there = pose(&source);
    assert!(!there.last().unwrap().is_empty(), "noodle is posed");
    assert_eq!(pose(&folder), there);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn importing_the_same_package_twice_adds_nothing_the_second_time() {
    let folder = empty_project("twice");
    let package = noodle_package("twice");
    apply(&folder, &plan_import(&folder, &package, Clashes::KeepBoth));
    for clashes in [Clashes::KeepBoth, Clashes::Replace, Clashes::SkipExisting] {
        let again = plan_import(&folder, &package, clashes);
        assert!(
            again.writes.is_empty(),
            "{clashes:?}: {:?}",
            paths(&again.writes)
        );
        assert!(again.clashes.is_empty() && again.renamed.is_empty());
        assert_eq!(again.identical.len(), 7);
    }
    let _ = fs::remove_dir_all(&folder);
}

/// After the package is imported, the project's Walk clip is changed.
/// Importing again: Keep both brings a numbered copy of the folder that
/// names its own clips, Replace writes the package's Walk over the
/// project's, and Skip existing leaves it. Asset Check finds nothing
/// broken after any of them.
#[test]
fn keep_both_replace_and_skip_existing_each_do_what_they_say() {
    let package = noodle_package("clashes");
    let ours = package.files[WALK].clone();
    let changed = String::from_utf8(ours.clone())
        .unwrap()
        .replace("\"Walk\"", "\"Walk\"  ")
        .into_bytes();
    assert_ne!(changed, ours);
    let project = |name: &str| {
        let folder = empty_project(name);
        apply(&folder, &plan_import(&folder, &package, Clashes::KeepBoth));
        fs::write(folder.join(WALK), &changed).unwrap();
        folder
    };

    // Replace: the package's Walk over the project's.
    let folder = project("replace");
    let plan = plan_import(&folder, &package, Clashes::Replace);
    assert_eq!(plan.clashes, [WALK]);
    assert_eq!(plan.identical.len(), 6);
    assert_eq!(paths(&plan.writes), [WALK]);
    apply(&folder, &plan);
    assert_eq!(fs::read(folder.join(WALK)).unwrap(), ours);
    assert!(check_assets(&folder, &World::new()).is_ok());
    let _ = fs::remove_dir_all(&folder);

    // Skip existing: the project's Walk stays.
    let folder = project("skip");
    let plan = plan_import(&folder, &package, Clashes::SkipExisting);
    assert_eq!(plan.clashes, [WALK]);
    assert!(plan.writes.is_empty());
    apply(&folder, &plan);
    assert_eq!(fs::read(folder.join(WALK)).unwrap(), changed);
    assert!(check_assets(&folder, &World::new()).is_ok());
    let _ = fs::remove_dir_all(&folder);

    // Keep both: noodle2 beside noodle, its state machine naming its own
    // clips; the model was the same, so it's shared.
    let folder = project("keep-both");
    let plan = plan_import(&folder, &package, Clashes::KeepBoth);
    assert_eq!(plan.clashes, [WALK]);
    assert_eq!(
        plan.renamed,
        [(
            "assets/animations/noodle".to_owned(),
            "assets/animations/noodle2".to_owned()
        )]
    );
    assert_eq!(
        paths(&plan.writes),
        [
            "assets/animations/noodle2/Hop.anim.json",
            "assets/animations/noodle2/Idle.anim.json",
            "assets/animations/noodle2/Run.anim.json",
            "assets/animations/noodle2/Walk.anim.json",
            "assets/animations/noodle2/Wave.anim.json",
            "assets/animations/noodle2/noodle.statemachine.json",
        ]
    );
    apply(&folder, &plan);
    assert_eq!(fs::read(folder.join(WALK)).unwrap(), changed);
    let machine =
        fs::read_to_string(folder.join("assets/animations/noodle2/noodle.statemachine.json"))
            .unwrap();
    assert!(machine.contains("\"assets/animations/noodle2/Walk.anim.json\""));
    assert!(!machine.contains("\"assets/animations/noodle/"));
    assert_eq!(
        fs::read(folder.join("assets/animations/noodle2/Walk.anim.json")).unwrap(),
        ours
    );
    assert!(check_assets(&folder, &World::new()).is_ok());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn keep_both_numbers_a_file_and_rewrites_what_names_it() {
    let folder = empty_project("keep-both-file");
    let incoming = BTreeMap::from([
        ("assets/textures/wood.png".to_owned(), b"new wood".to_vec()),
        (
            "assets/prefabs/Crate.prefab.json".to_owned(),
            br#"{"x": "assets/textures/wood.png", "y": "assets/textures/wood.png2"}"#.to_vec(),
        ),
    ]);
    let package = Package {
        manifest: PackageManifest {
            format: PACKAGE_FORMAT,
            name: "Crate".to_owned(),
            roots: Vec::new(),
            files: incoming.keys().cloned().collect(),
        },
        files: incoming,
    };
    fs::create_dir_all(folder.join("assets/textures")).unwrap();
    fs::write(folder.join("assets/textures/wood.png"), b"old wood").unwrap();
    fs::write(folder.join("assets/textures/wood2.png"), b"taken").unwrap();

    let plan = plan_import(&folder, &package, Clashes::KeepBoth);
    assert_eq!(
        plan.renamed,
        [(
            "assets/textures/wood.png".to_owned(),
            "assets/textures/wood3.png".to_owned()
        )]
    );
    let writes: BTreeMap<_, _> = plan.writes.into_iter().collect();
    assert_eq!(writes["assets/textures/wood3.png"], b"new wood");
    assert_eq!(
        writes["assets/prefabs/Crate.prefab.json"],
        br#"{"x": "assets/textures/wood3.png", "y": "assets/textures/wood.png2"}"#
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_prefabs_scripts_bring_the_tables_they_name_and_list_the_rest_for_a_check() {
    let source = example("data");
    let prefab = (
        "assets/prefabs/Rack.prefab.json".to_owned(),
        br#"{"format_version": 1, "instances": []}"#.to_vec(),
    );
    let scripts = [
        (
            "scripts/rack.server.lua".to_owned(),
            "local weapons = game:GetService(\"DataService\"):GetTable(\"weapons\")\n\
             -- DataService:GetTable(\"commented\")\n\
             local chosen = DataService:GetTable(kind .. \"s\")\n"
                .to_owned(),
        ),
        (
            "scripts/other.server.lua".to_owned(),
            "print(DataService:GetTable( 'weapons' ):Get('bow').Damage)\n".to_owned(),
        ),
    ];
    let contents = package_contents_with_scripts(&source, &[], &[prefab], &scripts).unwrap();
    let files: Vec<&str> = contents.files.keys().map(String::as_str).collect();
    // The table, the table its Ammo column names, and the icons in it.
    assert_eq!(
        files,
        [
            "assets/data/ammo.data.json",
            "assets/data/weapons.data.json",
            "assets/prefabs/Rack.prefab.json",
            "assets/textures/bow.png",
            "assets/textures/sword.png",
        ]
    );
    assert!(contents.missing.is_empty(), "{:?}", contents.missing);
    assert_eq!(contents.unknown_tables, ["scripts/rack.server.lua:3"]);
}

#[test]
fn script_tables_reads_written_out_names_only() {
    let (names, lines) = script_tables(
        "local a = DataService:GetTable(\"weapons\")\n\
         local b = DataService:GetTable('enemies/bosses')\n\
         local c = DataService:GetTable(name)\n\
         local d = DataService:GetTable(\"a\" .. b)\n",
    );
    assert_eq!(names, ["enemies/bosses", "weapons"]);
    assert_eq!(lines, [3, 4]);
}

/// A package of a door prefab whose Script runs `objects/Door/Open.server.lua`.
fn door_package() -> Package {
    let prefab = r#"{ "format_version": 2, "instances": [
        { "class": "Model", "name": "Door", "children": [
            { "class": "Part", "name": "Panel" },
            { "class": "Script", "name": "Open",
              "properties": { "SourceFile": "objects/Door/Open.server.lua" } } ] } ] }"#;
    let files = BTreeMap::from([
        (
            "assets/prefabs/Door.prefab.json".to_owned(),
            prefab.as_bytes().to_vec(),
        ),
        (
            "objects/Door/Open.server.lua".to_owned(),
            b"print('open')".to_vec(),
        ),
    ]);
    Package {
        manifest: PackageManifest {
            format: 1,
            name: "Door".to_owned(),
            roots: vec!["assets/prefabs/Door.prefab.json".to_owned()],
            files: files.keys().cloned().collect(),
        },
        files,
    }
}

#[test]
fn a_package_without_its_scripts_leaves_out_their_files_and_their_script_nodes() {
    let package = door_package();
    assert_eq!(package_scripts(&package), ["objects/Door/Open.server.lua"]);

    let plain = without_scripts(&package);
    assert!(package_scripts(&plain).is_empty());
    assert_eq!(
        plain.manifest.files,
        ["assets/prefabs/Door.prefab.json".to_owned()]
    );
    let prefab = String::from_utf8(plain.files["assets/prefabs/Door.prefab.json"].clone()).unwrap();
    assert!(!prefab.contains("Open"), "{prefab}");
    assert!(prefab.contains("Panel"), "{prefab}");
    // Without a script node it's an ordinary version 1 prefab again.
    assert!(prefab.contains("\"format_version\": 1"), "{prefab}");

    // A package with no scripts is the same without them.
    assert_eq!(without_scripts(&plain), plain);
}

/// A package whose file unpacks past the limit, whose files together do,
/// or that holds a link is refused (REM-P1-02).
#[test]
fn a_zip_bomb_or_a_link_in_a_package_is_refused() {
    use std::io::Write;
    let folder = std::env::temp_dir().join(format!(
        "axcenity-package-bomb-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, files: &[(&str, usize)], link: bool| {
        let path = folder.join(name);
        let mut writer = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut listed: Vec<&str> = files.iter().map(|(name, _)| *name).collect();
        if link {
            listed.push("assets/models/link.glb");
        }
        let manifest = serde_json::json!({"format": PACKAGE_FORMAT, "name": "Bomb", "roots": [], "files": listed});
        writer.start_file(MANIFEST_FILE, options).unwrap();
        writer.write_all(manifest.to_string().as_bytes()).unwrap();
        for (name, size) in files {
            writer.start_file(*name, options).unwrap();
            writer.write_all(&vec![0u8; *size]).unwrap();
        }
        if link {
            writer
                .add_symlink("assets/models/link.glb", "/etc/passwd", options)
                .unwrap();
        }
        writer.finish().unwrap();
        path
    };
    let small = Limits {
        entries: 10,
        file: 1 << 20,
        total: 3 << 20,
    };
    let fine = write("fine.axpkg", &[("assets/models/a.glb", 1 << 20)], false);
    assert!(read_package_within(&fine, small).is_ok());

    let bomb = write(
        "bomb.axpkg",
        &[("assets/models/a.glb", (1 << 20) + 1)],
        false,
    );
    let error = read_package_within(&bomb, small).unwrap_err().to_string();
    assert!(error.contains("MB"), "{error}");

    let many = write(
        "many.axpkg",
        &[
            ("assets/models/a.glb", 1 << 20),
            ("assets/models/b.glb", 1 << 20),
            ("assets/models/c.glb", 1 << 20),
            ("assets/models/d.glb", 1 << 20),
        ],
        false,
    );
    let error = read_package_within(&many, small).unwrap_err().to_string();
    assert!(error.contains("more than 3 MB"), "{error}");

    let linked = write("link.axpkg", &[], true);
    assert!(matches!(
        read_package_within(&linked, small),
        Err(PackageError::UnsafePath(_))
    ));
    let _ = fs::remove_dir_all(&folder);
}

/// A prefab whose MeshPart and Sound name their files by asset ID brings
/// both files and their sidecars, so the IDs still name them in the project
/// the package goes to (EA04-01).
#[test]
fn a_prefab_naming_assets_by_id_brings_the_files_and_their_sidecars() {
    let folder = empty_project("prefab-ids");
    for path in ["assets/models/Barrel.glb", "assets/audio/thud.wav"] {
        let disk = folder.join(path);
        fs::create_dir_all(disk.parent().unwrap()).unwrap();
        fs::write(&disk, path).unwrap();
    }
    let mesh = axcenity_assets::give_asset_id(&folder, "assets/models/Barrel.glb")
        .unwrap()
        .unwrap();
    let sound = axcenity_assets::give_asset_id(&folder, "assets/audio/thud.wav")
        .unwrap()
        .unwrap();
    let mut world = World::new();
    let barrel = world.create(ClassName::MeshPart).unwrap();
    world
        .set_property(barrel, "MeshId", Value::String(format!("{mesh}#Barrel")))
        .unwrap();
    world.set_parent(barrel, Some(world.workspace())).unwrap();
    let thud = world.create(ClassName::Sound).unwrap();
    world
        .set_property(thud, "SoundId", Value::String(sound.to_string()))
        .unwrap();
    world.set_parent(thud, Some(barrel)).unwrap();
    let prefab = (
        "assets/prefabs/Barrel.prefab.json".to_owned(),
        crate::write_prefab(&world, &[barrel]).into_bytes(),
    );

    let contents = package_contents(&folder, &[], &[prefab]).unwrap();
    assert_eq!(contents.missing, Vec::<String>::new());
    let files: Vec<&str> = contents.files.keys().map(String::as_str).collect();
    assert_eq!(
        files,
        [
            "assets/audio/thud.wav",
            "assets/audio/thud.wav.import.json",
            "assets/models/Barrel.glb",
            "assets/models/Barrel.glb.import.json",
            "assets/prefabs/Barrel.prefab.json",
        ]
    );

    // Into an empty project: the IDs name the files there too.
    let package = Package {
        manifest: PackageManifest {
            format: PACKAGE_FORMAT,
            name: "Barrel".to_owned(),
            roots: Vec::new(),
            files: contents.files.keys().cloned().collect(),
        },
        files: contents.files.clone(),
    };
    let other = empty_project("prefab-ids-into");
    apply(&other, &plan_import(&other, &package, Clashes::KeepBoth));
    let index = axcenity_assets::read_asset_index(&other);
    assert_eq!(index[&mesh], "assets/models/Barrel.glb");
    assert_eq!(index[&sound], "assets/audio/thud.wav");

    // Again into the source project, where the model is a different file:
    // the copy gets a new ID, and the prefab names it.
    fs::write(folder.join("assets/models/Barrel.glb"), b"changed").unwrap();
    let plan = plan_import(&folder, &package, Clashes::KeepBoth);
    assert_eq!(
        plan.renamed,
        [(
            "assets/models/Barrel.glb".to_owned(),
            "assets/models/Barrel2.glb".to_owned()
        )]
    );
    apply(&folder, &plan);
    let copy = axcenity_assets::read_asset_id(&folder, "assets/models/Barrel2.glb").unwrap();
    assert_ne!(copy, mesh);
    assert_eq!(
        axcenity_assets::read_asset_id(&folder, "assets/models/Barrel.glb"),
        Some(mesh),
        "the project's own file keeps its ID"
    );
    let prefab = fs::read_to_string(folder.join("assets/prefabs/Barrel.prefab.json")).unwrap();
    assert!(prefab.contains(&format!("{copy}#Barrel")), "{prefab}");
    assert!(!prefab.contains(&mesh.to_string()), "{prefab}");
    // The sound was the same file with the same ID: left alone.
    assert!(prefab.contains(&sound.to_string()), "{prefab}");
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&other);
}
