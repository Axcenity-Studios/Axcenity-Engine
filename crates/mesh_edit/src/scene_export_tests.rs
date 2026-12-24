//! Export as Model: what's written reads back, in the engine's own loader,
//! with its names, places, real-world size, materials and textures.

use std::sync::Arc;

use axcenity_assets::{ModelFormat, ModelMaterial, list_objects, load_model};
use glam::{Quat, Vec3};

use crate::scene_export::{
    ExportNode, ExportOptions, Scale, export_bounds, export_glb, export_obj, ground_middle,
};
use crate::{EmbeddedImage, GroupLook, GroupSource, MaterialMaps, Mesh};

const METRES: Scale = Scale::Metres {
    metres_per_unit: 0.35,
};

fn look(name: &str, color: [f32; 4]) -> GroupLook {
    let material = ModelMaterial {
        name: name.to_owned(),
        base_color: color,
        ..ModelMaterial::default()
    };
    GroupLook::new(&material, MaterialMaps::default())
}

fn part(name: &str, size: [f32; 3], at: [f32; 3], look: GroupLook) -> GroupSource {
    GroupSource {
        name: name.to_owned(),
        mesh: Mesh::block(Vec3::from(size)),
        looks: vec![look],
        position: Vec3::from(at),
        rotation: Quat::IDENTITY,
        drawn: true,
        collision: Vec::new(),
    }
}

fn group(name: &str, parent: Option<usize>) -> ExportNode {
    ExportNode {
        name: name.to_owned(),
        parent,
        part: None,
    }
}

fn node(parent: Option<usize>, source: GroupSource) -> ExportNode {
    ExportNode {
        name: source.name.clone(),
        parent,
        part: Some(source),
    }
}

/// A small house: a Model holding a level with a wall, a door and a floor.
fn house() -> Vec<ExportNode> {
    let brick = look("Brick", [0.6, 0.2, 0.1, 1.0]);
    let wood = look("Wood", [0.4, 0.25, 0.1, 1.0]);
    vec![
        group("House", None),
        group("Level 1", Some(0)),
        node(
            Some(1),
            part("Wall", [10.0, 8.0, 0.5], [0.0, 4.0, 0.0], brick.clone()),
        ),
        node(
            Some(1),
            part("Door", [3.0, 6.0, 0.2], [2.0, 3.0, 0.4], wood),
        ),
        node(
            Some(1),
            part("Floor", [10.0, 0.5, 10.0], [0.0, -0.25, 5.0], brick),
        ),
    ]
}

fn options(nodes: &[ExportNode]) -> ExportOptions {
    ExportOptions {
        scale: METRES,
        origin: ground_middle(export_bounds(nodes).unwrap()),
    }
}

#[test]
fn a_building_exports_as_a_glb_that_reads_back_with_its_tree_and_names() {
    let nodes = house();
    let (glb, report) = export_glb(&nodes, &options(&nodes), |_| None);
    assert_eq!(report.parts, 3);
    assert_eq!(report.triangles, 36);
    assert_eq!(report.materials, 2, "the wall and floor share Brick");

    let objects = list_objects(&glb, ModelFormat::Gltf).unwrap();
    let names: Vec<(&str, usize)> = objects
        .iter()
        .map(|object| (object.name.as_str(), object.depth))
        .collect();
    assert_eq!(
        names,
        [
            ("House", 0),
            ("Level 1", 1),
            ("Wall", 2),
            ("Door", 2),
            ("Floor", 2)
        ]
    );
    let wall = objects.iter().find(|o| o.name == "Wall").unwrap();
    assert_eq!(wall.materials, ["Brick"]);
}

#[test]
fn lengths_are_written_in_metres_so_the_building_is_its_real_size() {
    let nodes = house();
    let (glb, _) = export_glb(&nodes, &options(&nodes), |_| None);
    let model = load_model(&glb, &std::env::temp_dir(), ModelFormat::Gltf).unwrap();
    // The house is 10 units wide (3.5 m), 8.5 units tall from the floor's
    // bottom to the wall's top (2.975 m) and 10.25 deep (3.5875 m).
    let size = Vec3::from(model.size);
    assert!(
        (size - Vec3::new(3.5, 2.975, 3.5875)).abs().max_element() < 1e-4,
        "{size}"
    );
    // It stands on the file's ground, centred on it.
    let center = Vec3::from(model.center);
    assert!((center.y - size.y / 2.0).abs() < 1e-5, "{center}");
    assert!(center.x.abs() < 1e-5 && center.z.abs() < 1e-5, "{center}");

    let units = ExportOptions {
        scale: Scale::Units,
        origin: Vec3::ZERO,
    };
    let (glb, _) = export_glb(&nodes, &units, |_| None);
    let model = load_model(&glb, &std::env::temp_dir(), ModelFormat::Gltf).unwrap();
    assert!(
        (Vec3::from(model.size) - Vec3::new(10.0, 8.5, 10.25))
            .abs()
            .max_element()
            < 1e-4
    );
}

#[test]
fn a_turned_part_inside_a_turned_part_keeps_its_place() {
    let grey = look("Grey", [0.5; 4]);
    let mut outer = part("Outer", [2.0, 1.0, 1.0], [5.0, 0.5, 0.0], grey.clone());
    outer.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let mut inner = part("Inner", [4.0, 1.0, 1.0], [5.0, 3.0, 2.0], grey);
    inner.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let nodes = vec![node(None, outer), node(Some(0), inner)];
    let units = ExportOptions {
        scale: Scale::Units,
        origin: Vec3::ZERO,
    };
    let (glb, _) = export_glb(&nodes, &units, |_| None);
    let model = load_model(&glb, &std::env::temp_dir(), ModelFormat::Gltf).unwrap();
    // Outer lies along Z (1 x 1 x 2 at x 5); Inner stands up 4 tall at
    // x 5, from y 1 to 5, at z 2.
    let center = Vec3::from(model.center);
    let size = Vec3::from(model.size);
    let (min, max) = (center - size / 2.0, center + size / 2.0);
    assert!(
        (min - Vec3::new(4.5, 0.0, -1.0)).abs().max_element() < 1e-4,
        "{min}"
    );
    assert!(
        (max - Vec3::new(5.5, 5.0, 2.5)).abs().max_element() < 1e-4,
        "{max}"
    );
}

/// A 2 x 2 PNG, red.
fn red_png() -> Vec<u8> {
    let image = EmbeddedImage::from_rgba(2, 2, &[255, 0, 0, 255].repeat(4)).unwrap();
    image.png.to_vec()
}

#[test]
fn textures_go_inside_the_glb_once_and_a_missing_one_is_said() {
    let mut textured = look("Painted", [1.0; 4]);
    textured.maps.base_color = Some("assets/textures/red.png".to_owned());
    let mut broken = look("Broken", [1.0; 4]);
    broken.maps.base_color = Some("assets/textures/gone.png".to_owned());
    let nodes = vec![
        node(None, part("A", [1.0; 3], [0.0; 3], textured.clone())),
        node(None, part("B", [1.0; 3], [3.0, 0.0, 0.0], textured)),
        node(None, part("C", [1.0; 3], [6.0, 0.0, 0.0], broken)),
    ];
    let mut reads = Vec::new();
    let (glb, report) = export_glb(&nodes, &options(&nodes), |path| {
        reads.push(path.to_owned());
        (path == "assets/textures/red.png").then(red_png)
    });
    assert_eq!(reads.len(), 2, "each file is read once: {reads:?}");
    assert_eq!(report.textures, 1);
    assert_eq!(
        report.notes,
        ["The texture `assets/textures/gone.png` couldn't be read, so it was left out."]
    );
    // It loads from anywhere: nothing points outside the file.
    let elsewhere = std::env::temp_dir().join("axcenity-export-elsewhere");
    let model = load_model(&glb, &elsewhere, ModelFormat::Gltf).unwrap();
    let painted = model
        .primitives
        .iter()
        .find(|p| p.material.name == "Painted")
        .unwrap();
    let image: &Arc<_> = painted.material.base_color_texture.as_ref().unwrap();
    assert_eq!((image.width, image.height), (2, 2));
}

#[test]
fn an_obj_export_reads_back_with_its_objects_materials_and_textures() {
    let mut textured = look("Painted wood", [0.8, 0.8, 0.8, 1.0]);
    textured.maps.base_color = Some("assets/textures/red.png".to_owned());
    let mut nodes = house();
    nodes.push(node(
        Some(1),
        part("Sign", [1.0; 3], [0.0, 9.0, 0.0], textured),
    ));
    let files = export_obj(&nodes, &options(&nodes), "My House", |path| {
        (path == "assets/textures/red.png").then(red_png)
    });
    assert_eq!(files.report.parts, 4);
    assert_eq!(files.report.materials, 3);
    assert!(files.obj.contains("mtllib My_House.mtl"));
    assert!(
        files.obj.contains("o House/Level 1/Wall\n"),
        "{}",
        &files.obj[..200]
    );
    assert!(files.mtl.contains("newmtl Painted_wood"));
    assert_eq!(files.textures.len(), 1);
    assert_eq!(
        files.textures[0].0,
        "My_House_textures/Painted_wood_color.png"
    );
    // Its 0.8 grey tint is in the texture, which Blender and SketchUp
    // show without `Kd`: red 255 times 0.8 in linear light is 231.
    let painted = files.mtl.split("newmtl Painted_wood").nth(1).unwrap();
    assert!(painted.starts_with("\nKd 1 1 1\n"), "{painted}");
    let pixels = image::load_from_memory(&files.textures[0].1)
        .unwrap()
        .into_rgba8();
    assert_eq!(pixels.get_pixel(0, 0).0, [231, 0, 0, 255]);
    // An untinted look keeps its colour in Kd.
    assert!(
        files.mtl.contains("newmtl Brick\nKd 0.6 0.2 0.1\n"),
        "{}",
        files.mtl
    );

    let folder = std::env::temp_dir().join(format!("axcenity-obj-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("My_House_textures")).unwrap();
    std::fs::write(folder.join("My_House.mtl"), &files.mtl).unwrap();
    for (file, bytes) in &files.textures {
        std::fs::write(folder.join(file), bytes).unwrap();
    }
    let model = load_model(files.obj.as_bytes(), &folder, ModelFormat::Obj).unwrap();
    let size = Vec3::from(model.size);
    // The sign raises the house to 9.5 units, 10 from the floor's bottom
    // (3.5 m), and reaches 0.5 in front of the wall: 10.5 deep (3.675 m).
    assert!(
        (size - Vec3::new(3.5, 3.5, 3.675)).abs().max_element() < 1e-3,
        "{size}"
    );
    let painted = model
        .primitives
        .iter()
        .find(|p| p.material.name == "Painted_wood")
        .expect("the .mtl material is read");
    assert!(
        painted.material.base_color_texture.is_some(),
        "its texture is found"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn nothing_drawn_is_nothing_written() {
    let mut hidden = part("Hidden", [1.0; 3], [0.0; 3], look("Grey", [0.5; 4]));
    hidden.drawn = false;
    let nodes = vec![node(None, hidden)];
    let (glb, report) = export_glb(
        &nodes,
        &ExportOptions {
            scale: METRES,
            origin: Vec3::ZERO,
        },
        |_| None,
    );
    assert_eq!(report.parts, 0);
    assert!(export_bounds(&nodes).is_none());
    // An empty object isn't listed as something to import.
    let objects = list_objects(&glb, ModelFormat::Gltf).unwrap();
    assert!(objects.is_empty(), "{objects:?}");
}

#[test]
fn prim_names_are_usd_identifiers() {
    use crate::scene_export::prim_name;
    assert_eq!(prim_name("Level 1"), "Level_1");
    assert_eq!(prim_name("1st floor"), "_1st_floor");
    assert_eq!(prim_name("Küche"), "K_che");
    assert_eq!(prim_name("???"), "Object");
    assert_eq!(prim_name(""), "Object");
}

#[test]
fn a_usd_export_is_in_metres_with_its_tree_and_shared_looks() {
    use crate::scene_export::export_usda;
    let nodes = house();
    let files = export_usda(&nodes, &options(&nodes), "My House", |_| None);
    let usda = &files.usda;
    assert!(usda.starts_with("#usda 1.0"), "{}", &usda[..40]);
    assert!(usda.contains("defaultPrim = \"My_House\""), "{usda}");
    assert!(usda.contains("metersPerUnit = 1"));
    assert!(usda.contains("upAxis = \"Y\""));
    for prim in [
        "def Xform \"House\"",
        "def Xform \"Level_1\"",
        "def Mesh \"Wall\"",
        "def Mesh \"Door\"",
        "def Mesh \"Floor\"",
    ] {
        assert!(usda.contains(prim), "{prim} in\n{usda}");
    }
    assert_eq!(files.report.parts, 3);
    assert_eq!(files.report.materials, 2, "the wall and floor share Brick");
    assert_eq!(usda.matches("def Material ").count(), 2);
    assert_eq!(usda.matches("rel material:binding").count(), 3);
    assert!(files.textures.is_empty());

    // In engine units the stage says how long a unit is.
    let units = ExportOptions {
        scale: Scale::Units,
        ..options(&nodes)
    };
    let files = export_usda(&nodes, &units, "House", |_| None);
    assert!(
        files.usda.contains("metersPerUnit = 0.35"),
        "{}",
        &files.usda[..300]
    );
}

#[test]
fn a_part_with_two_looks_gets_a_subset_for_each() {
    use crate::scene_export::export_usda;
    let mut wall = part(
        "Wall",
        [4.0, 3.0, 0.5],
        [0.0; 3],
        look("Brick", [0.6, 0.2, 0.1, 1.0]),
    );
    wall.looks.push(look("Paint", [0.9, 0.9, 0.85, 1.0]));
    for triangle in wall.mesh.triangles.iter_mut().take(2) {
        triangle.surface = crate::Surface::Outer(1);
    }
    let nodes = vec![node(None, wall)];
    let files = export_usda(&nodes, &options(&nodes), "Wall", |_| None);
    let usda = &files.usda;
    assert_eq!(usda.matches("def GeomSubset ").count(), 2, "{usda}");
    assert!(usda.contains("uniform token subsetFamily:materialBind:familyType = \"partition\""));
    assert_eq!(files.report.materials, 2);
}

/// Four looks whose names clash once spelled for a file: a built-in Wood
/// in two colours (as a baked plan names them), a Wood and a "Wood 2".
fn clashing_looks() -> Vec<ExportNode> {
    let looks = [
        look(":built-in/Wood", [0.5, 0.3, 0.1, 1.0]),
        look(":built-in/Wood", [0.6, 0.4, 0.2, 1.0]),
        look("Wood", [0.7, 0.5, 0.3, 1.0]),
        look("Wood 2", [0.8, 0.6, 0.4, 1.0]),
    ];
    let mut nodes = vec![group("House", None)];
    for (i, look) in looks.into_iter().enumerate() {
        let at = [i as f32 * 2.0, 0.5, 0.0];
        nodes.push(node(Some(0), part("Post", [1.0; 3], at, look)));
    }
    nodes
}

#[test]
fn every_material_has_its_own_name_as_each_file_spells_it() {
    use std::collections::HashSet;
    let nodes = clashing_looks();
    let options = options(&nodes);

    let files = export_obj(&nodes, &options, "House", |_| None);
    let mtl: Vec<&str> = files
        .mtl
        .lines()
        .filter_map(|line| line.strip_prefix("newmtl "))
        .collect();
    assert_eq!(mtl.len(), 4, "{mtl:?}");
    assert_eq!(
        mtl.iter().collect::<HashSet<_>>().len(),
        4,
        "unique: {mtl:?}"
    );
    assert!(mtl.iter().all(|n| !n.contains("built")), "{mtl:?}");
    assert_eq!(mtl[0], "Wood");

    let usda = crate::scene_export::export_usda(&nodes, &options, "House", |_| None).usda;
    let looks: Vec<&str> = usda
        .lines()
        .filter_map(|line| line.trim().strip_prefix("def Material \""))
        .collect();
    assert_eq!(looks.len(), 4, "{looks:?}");
    assert_eq!(
        looks.iter().collect::<HashSet<_>>().len(),
        4,
        "unique: {looks:?}"
    );
    assert!(looks.iter().all(|n| !n.contains("built")), "{looks:?}");

    let (glb, _) = export_glb(&nodes, &options, |_| None);
    let objects = list_objects(&glb, ModelFormat::Gltf).unwrap();
    let names: HashSet<&str> = objects
        .iter()
        .flat_map(|o| o.materials.iter().map(String::as_str))
        .collect();
    assert_eq!(names.len(), 4, "{names:?}");
    assert!(
        names.contains("Wood"),
        "a built-in Wood is called Wood: {names:?}"
    );
}
