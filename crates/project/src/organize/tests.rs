//! Organize and Put back on a project built like Paul's Overgrown Street:
//! terrain layers naming flat maps in `assets/textures/terrain/`, Tree
//! Studio trees whose models and recipes name their bark relative to
//! `assets/trees/`, and a prop model naming its map by a relative path.

use std::path::PathBuf;

use super::*;
use axcenity_core::{ClassName, InstanceId};

const TERRAIN: &str = "assets/textures/terrain";
const ASPHALT: [&str; 4] = ["arm", "color", "height", "normal"];
const BARK: [&str; 3] = ["color", "normal", "orm"];
const OAK_MODEL: &str = "assets/trees/StudioOak1.glb";
const OAK_RECIPE: &str = "assets/trees/StudioOak1.axtree";
const BARREL_MODEL: &str = "assets/props/Barrel.gltf";
const BARREL: [&str; 2] = [
    "assets/textures/props/Barrel_color.jpg",
    "assets/textures/props/Barrel_normal.jpg",
];

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-organize-{name}-{}",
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
    folder
}

fn write(folder: &Path, path: &str, bytes: &[u8]) {
    let disk = folder.join(path);
    fs::create_dir_all(disk.parent().unwrap()).unwrap();
    fs::write(disk, bytes).unwrap();
}

fn add(world: &mut World, class: ClassName, parent: InstanceId, name: &str) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn asphalt(map: &str) -> String {
    format!("{TERRAIN}/Asphalt_{map}.jpg")
}

fn bark(map: &str) -> String {
    format!("assets/trees/textures/bark_oak_{map}.jpg")
}

/// A `.glb` whose JSON names `uris` as its images.
fn glb(uris: &[&str]) -> Vec<u8> {
    let images: Vec<String> = uris
        .iter()
        .map(|uri| format!(r#"{{"uri":"{uri}"}}"#))
        .collect();
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"images":[{}]}}"#,
        images.join(",")
    )
    .into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    out.extend(2u32.to_le_bytes());
    out.extend((12 + 8 + json.len() as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out
}

/// The project, with its world saved, and the world as the editor has it
/// open (the same).
fn overgrown(name: &str) -> (PathBuf, World, InstanceId) {
    let folder = scratch(name);
    for map in ASPHALT {
        write(&folder, &asphalt(map), format!("asphalt {map}").as_bytes());
        // Each map has its asset ID, which must stay.
        axcenity_assets::give_asset_id(&folder, &asphalt(map)).unwrap();
    }
    for map in BARK {
        write(&folder, &bark(map), format!("bark {map}").as_bytes());
    }
    let uris: Vec<String> = BARK
        .iter()
        .map(|map| format!("textures/bark_oak_{map}.jpg"))
        .collect();
    let uris: Vec<&str> = uris.iter().map(String::as_str).collect();
    write(&folder, OAK_MODEL, &glb(&uris));
    write(
        &folder,
        OAK_RECIPE,
        br#"{"bark": {"color": "textures/bark_oak_color.jpg"}}"#,
    );
    for path in BARREL {
        write(&folder, path, b"barrel");
    }
    write(
        &folder,
        BARREL_MODEL,
        br#"{"asset":{"version":"2.0"},"images":[{"uri":"../textures/props/Barrel_color.jpg"}]}"#,
    );
    let mut world = World::new();
    let workspace = world.workspace();
    let terrain = add(&mut world, ClassName::Terrain, workspace, "Terrain");
    let layer = add(&mut world, ClassName::TerrainLayer, terrain, "Asphalt");
    for (property, map) in [
        ("ColorMap", "color"),
        ("NormalMap", "normal"),
        ("HeightMap", "height"),
        ("RoughnessMap", "arm"),
        ("AmbientOcclusionMap", "arm"),
    ] {
        world
            .set_property(layer, property, Value::String(asphalt(map)))
            .unwrap();
    }
    fs::write(folder.join(crate::WORLD_FILE), crate::write_world(&world)).unwrap();
    (folder, world, layer)
}

/// Every loose image, as the Assets panel lists them.
fn images(folder: &Path) -> Vec<String> {
    project_files(folder)
        .into_iter()
        .filter(|file| file.ends_with(".jpg"))
        .collect()
}

#[test]
fn organize_moves_terrain_maps_and_leaves_tree_bark_and_relative_links_alone() {
    let (folder, world, _) = overgrown("plan");
    let plan = plan_organize(&folder, &world, None, &images(&folder));

    // The terrain's maps move into one folder.
    assert_eq!(plan.packs.len(), 1, "{plan:?}");
    assert_eq!(plan.packs[0].folder, format!("{TERRAIN}/Asphalt"));
    assert_eq!(plan.file_count(), 4);
    // Tree Studio's bark isn't offered at all: each tree's model and
    // recipe name it beside them.
    assert!(
        plan.packs
            .iter()
            .chain(std::iter::empty())
            .all(|pack| pack.moves.iter().all(|(from, _)| may_organize(from)))
    );
    assert!(!plan.kept.iter().any(|kept| kept.name.contains("bark")));
    // The barrel's model names its map by a relative path, which a move
    // can't change: that material stays, and says why.
    assert_eq!(plan.kept.len(), 1, "{:?}", plan.kept);
    assert_eq!(plan.kept[0].name, "Barrel");
    assert!(
        plan.kept[0].reason.contains(BARREL_MODEL),
        "{}",
        plan.kept[0].reason
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_move_changes_the_saved_world_file_too_so_closing_without_saving_breaks_nothing() {
    let (folder, world, layer) = overgrown("saved");
    let to = format!("{TERRAIN}/Asphalt/Asphalt_color.jpg");
    let plan = plan_rename(&folder, &world, None, &asphalt("color"), &to).unwrap();

    // The open world's layer is changed (in the editor, until it's saved)…
    assert!(
        plan.properties
            .iter()
            .any(|fix| fix.id == layer && fix.property == "ColorMap" && fix.value == to)
    );
    // …and so is the saved world file, only in that path.
    let saved = plan
        .files
        .iter()
        .find(|write| write.path == crate::WORLD_FILE)
        .expect("world.json is changed too");
    let before = String::from_utf8(saved.before.clone().unwrap()).unwrap();
    let after = String::from_utf8(saved.after.clone().unwrap()).unwrap();
    assert_eq!(after, before.replace(&asphalt("color"), &to));
    // The new copy is written before the old file is removed.
    let new = plan.files.iter().position(|w| w.path == to).unwrap();
    let old = plan
        .files
        .iter()
        .position(|w| w.path == asphalt("color"))
        .unwrap();
    assert!(new < old);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_string_rename_cant_change_keeps_the_material_where_it_is() {
    let (folder, mut world, layer) = overgrown("attribute");
    world
        .set_attribute(layer, "Backup", Some(Value::String(asphalt("normal"))))
        .unwrap();
    let plan = plan_organize(&folder, &world, None, &images(&folder));
    assert!(plan.packs.is_empty(), "{plan:?}");
    let asphalt_kept = plan
        .kept
        .iter()
        .find(|kept| kept.name == "Asphalt")
        .unwrap();
    assert!(
        asphalt_kept.reason.contains("Backup"),
        "{}",
        asphalt_kept.reason
    );
    let _ = fs::remove_dir_all(&folder);
}

/// Overgrown Street as the old Organize left it: each material's maps and
/// sidecars in a folder with a texture set, and nothing else changed.
fn broken(name: &str) -> (PathBuf, Vec<String>) {
    let (folder, _, _) = overgrown(name);
    let mut moved = Vec::new();
    let mut organized = |folder: &Path, pack: &str, files: Vec<String>| {
        let parent = parent(&files[0]).to_owned();
        let mut maps = Vec::new();
        for file in &files {
            let to = format!("{parent}/{pack}/{}", file_name(file));
            for (a, b) in [
                (file.clone(), to.clone()),
                (import_path(file), import_path(&to)),
            ] {
                if folder.join(&a).is_file() {
                    fs::create_dir_all(folder.join(parent_of(&b))).unwrap();
                    fs::rename(folder.join(&a), folder.join(&b)).unwrap();
                }
            }
            maps.push(to.clone());
            moved.push(to);
        }
        let (path, set) =
            axcenity_assets::pack_texture_set(folder, &format!("{parent}/{pack}"), pack, &maps);
        write(
            folder,
            &path,
            axcenity_assets::texture_set_json(&set).as_bytes(),
        );
    };
    organized(&folder, "Asphalt", ASPHALT.map(asphalt).to_vec());
    organized(&folder, "bark_oak", BARK.map(bark).to_vec());
    (folder, moved)
}

fn parent_of(path: &str) -> &str {
    parent(path)
}

#[test]
fn put_back_returns_maps_the_world_and_trees_still_look_for_in_their_old_place() {
    let (folder, moved) = broken("put-back");
    let world_before = fs::read(folder.join(crate::WORLD_FILE)).unwrap();
    let id_before = axcenity_assets::read_asset_id(&folder, &moved[1]);
    assert!(id_before.is_some());

    let found = plan_put_back(&folder, &World::new());
    assert_eq!(
        found.iter().map(|p| p.set.as_str()).collect::<Vec<_>>(),
        [
            "assets/textures/terrain/Asphalt/Asphalt.texture.json",
            "assets/trees/textures/bark_oak/bark_oak.texture.json",
        ]
    );
    put_back_on_disk(&folder).unwrap();

    for map in ASPHALT {
        assert!(folder.join(asphalt(map)).is_file(), "{map} is back");
        assert!(folder.join(import_path(&asphalt(map))).is_file());
    }
    for map in BARK {
        assert!(folder.join(bark(map)).is_file(), "bark {map} is back");
    }
    // The same file, with its asset ID.
    assert_eq!(
        fs::read(folder.join(asphalt("color"))).unwrap(),
        b"asphalt color"
    );
    assert_eq!(
        axcenity_assets::read_asset_id(&folder, &asphalt("color")),
        id_before
    );
    // The sets and their folders are gone; the world file is as it was.
    assert!(!folder.join(format!("{TERRAIN}/Asphalt")).exists());
    assert!(!folder.join("assets/trees/textures/bark_oak").exists());
    assert_eq!(
        fs::read(folder.join(crate::WORLD_FILE)).unwrap(),
        world_before
    );
    // Nothing left to put back.
    assert!(plan_put_back(&folder, &World::new()).is_empty());
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn put_back_leaves_a_set_whose_maps_are_named_where_they_are_but_not_tree_bark() {
    let (folder, _) = broken("organized-right");
    // The world was pointed at the new places (as Organize does now) and
    // the trees grown again: nothing looks in the old places.
    let text = fs::read_to_string(folder.join(crate::WORLD_FILE)).unwrap();
    let text = text.replace(
        &format!("{TERRAIN}/Asphalt_"),
        &format!("{TERRAIN}/Asphalt/Asphalt_"),
    );
    fs::write(folder.join(crate::WORLD_FILE), text).unwrap();
    fs::remove_file(folder.join(OAK_MODEL)).unwrap();
    fs::remove_file(folder.join(OAK_RECIPE)).unwrap();
    // Only the tree bark goes back: Tree Studio looks for it in the old
    // place when a tree is grown, and Organize never moves it now.
    assert_eq!(
        plan_put_back(&folder, &World::new())
            .iter()
            .map(|p| p.set.as_str())
            .collect::<Vec<_>>(),
        ["assets/trees/textures/bark_oak/bark_oak.texture.json"]
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn names_path_reads_relative_and_model_links() {
    assert!(names_path(
        "assets/trees/Oak.glb",
        "\"uri\":\"textures/bark.jpg\"",
        "assets/trees/textures/bark.jpg"
    ));
    assert!(names_path(
        "assets/props/Barrel.gltf",
        "\"uri\":\"../textures/props/b.jpg\"",
        "assets/textures/props/b.jpg"
    ));
    // A model finds a bare name in `textures` beside it.
    assert!(names_path(
        "assets/trees/Oak.glb",
        "\"uri\":\"bark.jpg\"",
        "assets/trees/textures/bark.jpg"
    ));
    // Windows separators, any case.
    assert!(names_path(
        "world.json",
        &normalized("\"Assets\\\\Textures\\\\Terrain\\\\A_Color.jpg\""),
        "assets/textures/terrain/A_color.jpg"
    ));
    // Another file of the same name elsewhere isn't it.
    assert!(!names_path(
        "world.json",
        "\"assets/textures/other/a_color.jpg\"",
        "assets/textures/terrain/A_color.jpg"
    ));
    assert!(!names_path(
        "scripts/Main.server.lua",
        "local x = \"a_color.jpg\"",
        "assets/textures/terrain/A_color.jpg"
    ));
}
