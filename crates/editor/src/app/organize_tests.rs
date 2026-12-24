//! Move into Folders… and Put Back… on a project built like Paul's
//! Overgrown Street (2026-12-23): terrain layers naming flat maps in
//! `assets/textures/terrain/`, a saved world, and Tree Studio trees whose
//! models name their bark beside them.

use std::fs;

use super::organize::MapsPrompt;
use super::tests::copy_of_example;
use super::*;

const TERRAIN: &str = "assets/textures/terrain";
const MAPS: [&str; 4] = ["arm", "color", "height", "normal"];
const BARK: [&str; 3] = ["color", "normal", "orm"];
const OAK: &str = "assets/trees/StudioOak1.glb";

fn asphalt(map: &str) -> String {
    format!("{TERRAIN}/Asphalt_{map}.jpg")
}

fn moved(map: &str) -> String {
    format!("{TERRAIN}/Asphalt/Asphalt_{map}.jpg")
}

fn bark(map: &str) -> String {
    format!("assets/trees/textures/bark_oak_{map}.jpg")
}

/// A `.glb` whose JSON names `uris` as its images, as Tree Studio writes.
fn glb(uris: &[String]) -> Vec<u8> {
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
    out.extend((20 + json.len() as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out
}

/// The project, saved, open in an editor, with its terrain layer.
fn overgrown(test: &str) -> (EditorApp, PathBuf, InstanceId) {
    let folder = copy_of_example("touched", test);
    let picture = fs::read(super::tests::example("data/assets/textures/sword.png")).unwrap();
    let put = |path: &str| {
        let disk = folder.join(path);
        fs::create_dir_all(disk.parent().unwrap()).unwrap();
        fs::write(disk, &picture).unwrap();
    };
    for map in MAPS {
        put(&asphalt(map));
    }
    for map in BARK {
        put(&bark(map));
    }
    let uris: Vec<String> = BARK
        .iter()
        .map(|map| format!("textures/bark_oak_{map}.jpg"))
        .collect();
    fs::write(folder.join(OAK), glb(&uris)).unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    let layer = app.world.create(ClassName::TerrainLayer).unwrap();
    app.world.set_name(layer, "Asphalt").unwrap();
    app.world.set_parent(layer, Some(terrain)).unwrap();
    for (property, map) in [
        ("ColorMap", "color"),
        ("NormalMap", "normal"),
        ("HeightMap", "height"),
        ("RoughnessMap", "arm"),
    ] {
        app.world
            .set_property(layer, property, Value::String(asphalt(map)))
            .unwrap();
    }
    assert!(app.save());
    (app, folder, layer)
}

/// Draws `prompt` as the editor shows it (to `file` in the folder
/// `AXCENITY_SNAPSHOTS` names, if it names one); drawing it moves nothing.
fn draw_prompt(app: &mut EditorApp, prompt: MapsPrompt, file: &str) {
    app.maps_prompt = Some(prompt);
    let mut draw = |ui: &mut egui::Ui| {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |_| {});
        app.maps_prompt(&ctx);
    };
    match std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) {
        Some(folder) => crate::snapshot::snapshot(
            &folder.join(file),
            egui::vec2(760.0, 560.0),
            vec![Vec::new(); 3],
            &mut draw,
        ),
        None => {
            let ctx = theme::test_context();
            let _ = theme::run(&ctx, egui::RawInput::default(), |ui| draw(ui));
        }
    }
    assert!(app.maps_prompt.is_some(), "still asking");
    app.maps_prompt = None;
}

fn saved_world(folder: &Path) -> String {
    fs::read_to_string(folder.join(axcenity_project::WORLD_FILE)).unwrap()
}

#[test]
fn organize_asks_first_then_keeps_the_saved_world_whole_and_leaves_tree_bark_alone() {
    let (mut app, folder, layer) = overgrown("organize-overgrown");

    // The panel offers only the terrain's maps: the trees name their bark.
    let loose = crate::asset_browser::loose_images(&crate::asset_browser::scan(&folder));
    assert!(loose.iter().all(|path| !path.starts_with("assets/trees/")));

    app.organize_texture_packs();
    let Some(MapsPrompt::Organize(plan)) = app.maps_prompt.take() else {
        panic!("it asks first, listing what goes where");
    };
    assert_eq!(plan.packs.len(), 1);
    assert_eq!(plan.packs[0].folder, format!("{TERRAIN}/Asphalt"));
    assert_eq!(plan.file_count(), 4);
    assert!(folder.join(asphalt("color")).is_file(), "nothing moved yet");
    draw_prompt(
        &mut app,
        MapsPrompt::Organize(plan.clone()),
        "maps-organize.png",
    );

    app.organize(&plan);

    for map in MAPS {
        assert!(folder.join(moved(map)).is_file());
        assert!(!folder.join(asphalt(map)).exists());
    }
    for map in BARK {
        assert!(
            folder.join(bark(map)).is_file(),
            "bark stays beside the trees"
        );
    }
    assert_eq!(
        app.world.get(layer).unwrap().property("ColorMap"),
        Some(&Value::String(moved("color")))
    );
    // The saved world names the new places too, though it wasn't saved
    // again: closing without saving leaves nothing missing.
    let saved = saved_world(&folder);
    assert!(saved.contains(&moved("color")) && !saved.contains(&asphalt("color")));
    let reopened = EditorApp::new(Some(&folder));
    let layer_again = reopened
        .world
        .descendants(reopened.world.workspace())
        .into_iter()
        .find(|&id| reopened.world.get(id).unwrap().name() == "Asphalt")
        .unwrap();
    for (property, map) in [("ColorMap", "color"), ("RoughnessMap", "arm")] {
        let Some(Value::String(path)) = reopened.world.get(layer_again).unwrap().property(property)
        else {
            panic!("{property} is a path");
        };
        assert_eq!(*path, moved(map));
        assert!(folder.join(path).is_file(), "{path} is there");
    }
    // The editor's own write isn't mistaken for a change from outside.
    app.world_file_changed();
    assert!(
        !app.output
            .lines()
            .iter()
            .any(|line| line.text.contains("changed outside the editor")),
    );

    // One undo puts the files and the saved world back.
    assert_eq!(
        app.history.undo_label(),
        Some("Move Texture Maps into Folders")
    );
    app.undo();
    for map in MAPS {
        assert!(folder.join(asphalt(map)).is_file(), "{map} is back");
    }
    let saved = saved_world(&folder);
    assert!(saved.contains(&asphalt("color")) && !saved.contains(&moved("color")));
    assert_eq!(
        app.world.get(layer).unwrap().property("ColorMap"),
        Some(&Value::String(asphalt("color")))
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn put_back_mends_a_project_the_old_organize_broke() {
    let (mut app, folder, layer) = overgrown("put-back-overgrown");
    // As the old Organize left it: the maps and sidecars moved into a
    // folder with a texture set; the saved world (and this one) not changed.
    for map in MAPS {
        let to = folder.join(moved(map));
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::rename(folder.join(asphalt(map)), to).unwrap();
    }
    let maps: Vec<String> = MAPS.iter().map(|map| moved(map)).collect();
    let (set_path, set) =
        axcenity_assets::pack_texture_set(&folder, &format!("{TERRAIN}/Asphalt"), "Asphalt", &maps);
    fs::write(
        folder.join(&set_path),
        axcenity_assets::texture_set_json(&set),
    )
    .unwrap();
    let world_before = saved_world(&folder);

    // The Assets panel notices, and Put Back… asks first.
    app.put_back_checked = None;
    app.asset_browser.refresh();
    app.asset_browser.poll();
    app.check_put_back();
    assert_eq!(app.asset_browser.put_back_count(), 4);
    app.put_back_texture_maps();
    let Some(MapsPrompt::PutBack(found)) = app.maps_prompt.take() else {
        panic!("it asks first");
    };
    assert_eq!(found.len(), 1);
    draw_prompt(
        &mut app,
        MapsPrompt::PutBack(found.clone()),
        "maps-put-back.png",
    );

    app.put_back(&found);

    for map in MAPS {
        assert!(folder.join(asphalt(map)).is_file(), "{map} is back");
    }
    assert!(!folder.join(&set_path).exists());
    assert!(!folder.join(format!("{TERRAIN}/Asphalt")).exists());
    assert_eq!(saved_world(&folder), world_before);
    assert_eq!(
        app.world.get(layer).unwrap().property("ColorMap"),
        Some(&Value::String(asphalt("color")))
    );
    app.put_back_checked = None;
    app.asset_browser.refresh();
    app.asset_browser.poll();
    app.check_put_back();
    assert_eq!(app.asset_browser.put_back_count(), 0);

    // One undo step.
    assert_eq!(app.history.undo_label(), Some("Put Back Texture Maps"));
    app.undo();
    assert!(folder.join(moved("color")).is_file());
    assert!(folder.join(&set_path).is_file());
    let _ = fs::remove_dir_all(&folder);
}
