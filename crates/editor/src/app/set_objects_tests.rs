//! One object of a many-object model file, dropped from its own tile in
//! the Assets panel (`asset_browser/objects.rs`), comes in alone.

use axcenity_core::{ClassName, Value};
use axcenity_render::glam::Vec3;

use super::back_to_wall_tests::{AT, floor_and_wall, opened};
use super::*;
use crate::asset_browser::objects::test_files::{mesh, set_file};
use crate::asset_browser::{AssetEntry, AssetKind};

#[test]
fn an_object_dropped_from_its_own_tile_comes_in_alone_named_for_itself() {
    let mut app = opened("set-object-drop");
    let folder = app.project.as_ref().unwrap().folder.clone();
    std::fs::create_dir_all(folder.join("assets/models")).unwrap();
    // The tall vase three times the squat one's size.
    let tall = r#"{"name":"Tall","mesh":0,"scale":[3,3,3]}"#.to_owned();
    std::fs::write(
        folder.join("assets/models/Vases.glb"),
        set_file(&[tall, mesh("Squat")], &[0, 1]),
    )
    .unwrap();
    let (floor, _) = floor_and_wall(&mut app);
    let drop = |app: &mut EditorApp, path: &str| {
        let entry = AssetEntry {
            kind: AssetKind::Model,
            path: path.to_owned(),
            name: crate::asset_browser::display_name(path),
        };
        let target = crate::viewport::DropTarget {
            point: AT - Vec3::X * 4.0,
            normal: Vec3::Y,
            part: Some(floor),
            ui: None,
            released: true,
        };
        app.drop_asset(&entry, Some(target));
        let part = app.selected.expect("what was dropped is selected");
        let instance = app.world.get(part).unwrap();
        assert_eq!(instance.class(), ClassName::MeshPart);
        let Some(Value::String(mesh_id)) = instance.property("MeshId") else {
            panic!("no MeshId");
        };
        let Some(Value::Vector3(size)) = instance.property("Size") else {
            panic!("no Size");
        };
        (instance.name().to_owned(), mesh_id.clone(), size.y)
    };
    let (name, mesh_id, tall_height) = drop(&mut app, "assets/models/Vases.glb#Tall");
    assert_eq!(name, "Tall");
    assert!(mesh_id.ends_with("#Tall"), "{mesh_id}");
    let (name, _, squat_height) = drop(&mut app, "assets/models/Vases.glb#Squat");
    assert_eq!(name, "Squat");
    assert!(
        (tall_height - 3.0 * squat_height).abs() < 0.01,
        "each alone, at its own size: {tall_height} and {squat_height}"
    );
    let (name, _, whole) = drop(&mut app, "assets/models/Vases.glb");
    assert_eq!(name, "Vases");
    assert!(
        (whole - tall_height).abs() < 0.01,
        "the whole set is as tall as its tallest"
    );
}
