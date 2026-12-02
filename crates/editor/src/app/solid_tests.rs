//! Phase 50 in the editor: the ribbon's Combine group.

use super::solid::SolidAction;
use super::tests::copy_of_example;
use super::*;

/// A Part named `name` in the Workspace with this size and position.
fn part(app: &mut EditorApp, name: &str, size: [f32; 3], at: [f32; 3]) -> InstanceId {
    let id = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(id, name).unwrap();
    let v = |[x, y, z]: [f32; 3]| Value::Vector3(axcenity_core::Vector3::new(x, y, z));
    app.world.set_property(id, "Size", v(size)).unwrap();
    app.world.set_property(id, "Position", v(at)).unwrap();
    app.world
        .set_property(id, "Anchored", Value::Bool(true))
        .unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(id, Some(workspace)).unwrap();
    id
}

fn class_of(app: &EditorApp, id: InstanceId) -> ClassName {
    app.world.get(id).unwrap().class()
}

fn workspace_names(app: &EditorApp) -> Vec<String> {
    let workspace = app.world.get(app.world.workspace()).unwrap();
    workspace
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect()
}

/// A wall and a block through it, with the block negated (one step).
fn wall_and_negated_block(app: &mut EditorApp) -> (InstanceId, InstanceId) {
    let wall = part(app, "Wall", [12.0, 8.0, 1.0], [0.0, 4.0, 0.0]);
    let block = part(app, "Door", [4.0, 6.0, 3.0], [0.0, 3.0, 0.0]);
    app.select_many(vec![block]);
    app.solid_action(SolidAction::Negate);
    assert_eq!(app.history.undo_label(), Some("Negate 1 parts"));
    let door = app.selected.unwrap();
    assert_eq!(class_of(app, door), ClassName::NegateOperation);
    assert_eq!(app.world.get(door).unwrap().name(), "Door");
    (wall, door)
}

#[test]
fn negate_toggles_a_part_as_one_undo_step() {
    let folder = copy_of_example("part", "solid-negate");
    let mut app = EditorApp::new(Some(&folder));
    let (_, door) = wall_and_negated_block(&mut app);
    let size = app.world.get(door).unwrap().property("Size").cloned();
    // Negating again turns it back, keeping its properties.
    app.solid_action(SolidAction::Negate);
    let back = app.selected.unwrap();
    assert_eq!(class_of(&app, back), ClassName::Part);
    assert_eq!(app.world.get(back).unwrap().property("Size").cloned(), size);
    app.undo();
    assert_eq!(class_of(&app, door), ClassName::NegateOperation);
    assert!(app.world.get(door).unwrap().parent().is_some());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn union_cuts_the_negated_block_out_and_separate_gives_the_parts_back_unchanged() {
    let folder = copy_of_example("part", "solid-union");
    let mut app = EditorApp::new(Some(&folder));
    let (wall, door) = wall_and_negated_block(&mut app);
    // A red door, so its cut faces keep a look of their own (parts that
    // look the same share one).
    app.world
        .set_property(
            door,
            "Color",
            Value::Color3(axcenity_core::Color3::new(1.0, 0.0, 0.0)),
        )
        .unwrap();
    let before: Vec<_> = [wall, door]
        .iter()
        .map(|&id| crate::history::snapshot(&app.world, id))
        .collect();
    let names = workspace_names(&app);

    app.select_many(vec![wall, door]);
    app.solid_action(SolidAction::Union);
    assert_eq!(app.history.undo_label(), Some("Union 2 parts"));
    let union = app.selected.unwrap();
    let instance = app.world.get(union).unwrap();
    assert_eq!(instance.class(), ClassName::UnionOperation);
    assert_eq!(instance.name(), "Union");
    // It takes the wall's place; the parts are inside it, out of the world.
    assert_eq!(instance.parent(), Some(app.world.workspace()));
    assert_eq!(instance.children(), [wall, door]);
    assert!(axcenity_core::csg::in_union(&app.world, wall));
    let mesh_id = instance.property("MeshId").and_then(Value::as_str).unwrap();
    assert_eq!(mesh_id, "assets/models/Union.union.glb");
    assert!(folder.join(mesh_id).is_file());
    let size = instance
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    assert_eq!((size.x, size.y, size.z), (12.0, 8.0, 1.0));
    let model = app
        .assets
        .model_blocking(mesh_id)
        .expect("the union's model loads");
    assert_eq!(model.primitives.len(), 2, "the wall's look and the door's");

    // Undo puts the parts back; redo makes the union again.
    app.undo();
    assert_eq!(workspace_names(&app), names);
    app.redo();
    assert_eq!(app.world.get(union).unwrap().children(), [wall, door]);

    // Separate gives back the same parts, as they were.
    app.select_many(vec![union]);
    app.solid_action(SolidAction::Separate);
    assert_eq!(app.history.undo_label(), Some("Separate into 2 parts"));
    assert!(app.world.get(union).unwrap().parent().is_none());
    assert_eq!(app.selection, [wall, door]);
    let after: Vec<_> = [wall, door]
        .iter()
        .map(|&id| crate::history::snapshot(&app.world, id))
        .collect();
    assert_eq!(after, before);
    assert_eq!(workspace_names(&app), names);
    assert!(!axcenity_core::csg::in_union(&app.world, wall));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn intersect_keeps_only_the_overlap() {
    let folder = copy_of_example("part", "solid-intersect");
    let mut app = EditorApp::new(Some(&folder));
    let a = part(&mut app, "A", [4.0, 4.0, 4.0], [0.0, 2.0, 0.0]);
    let b = part(&mut app, "B", [4.0, 4.0, 4.0], [2.0, 2.0, 0.0]);
    app.select_many(vec![a, b]);
    app.solid_action(SolidAction::Intersect);
    assert_eq!(app.history.undo_label(), Some("Intersect 2 parts"));
    let union = app.selected.unwrap();
    let instance = app.world.get(union).unwrap();
    let size = instance
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    assert_eq!((size.x, size.y, size.z), (2.0, 4.0, 4.0));
    let at = instance
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    assert_eq!((at.x, at.y, at.z), (1.0, 2.0, 0.0));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_failed_union_says_why_and_leaves_the_parts_unchanged() {
    let folder = copy_of_example("part", "solid-fails");
    let mut app = EditorApp::new(Some(&folder));
    let a = part(&mut app, "Block", [2.0, 2.0, 2.0], [1.0, 2.0, 0.0]);
    // A MeshPart whose model isn't there.
    let ghost = app.world.create(ClassName::MeshPart).unwrap();
    app.world.set_name(ghost, "Ghost").unwrap();
    app.world
        .set_property(
            ghost,
            "MeshId",
            Value::String("assets/models/missing.glb".into()),
        )
        .unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(ghost, Some(workspace)).unwrap();
    let names = workspace_names(&app);
    let label = app.history.undo_label().map(str::to_owned);
    app.select_many(vec![a, ghost]);
    app.solid_action(SolidAction::Union);
    let last = app.output.lines().last().unwrap().text.clone();
    assert!(
        last.contains("Could not union the parts")
            && last.contains("`Ghost` has no model to combine")
            && last.contains("Nothing was changed"),
        "{last}"
    );
    assert_eq!(workspace_names(&app), names);
    assert_eq!(app.history.undo_label().map(str::to_owned), label);
    assert!(!folder.join("assets/models/Union.union.glb").exists());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn mesh_parts_with_holes_and_capsules_union_with_parts_and_separate_again() {
    use axcenity_mesh_edit::{Mesh, write_glb};
    let folder = copy_of_example("part", "solid-mesh-parts");
    // A cup: a box model with its top open, in its own folder.
    let mut cup = Mesh::block(axcenity_render::glam::Vec3::ONE);
    cup.triangles
        .retain(|t| t.corners.iter().any(|&k| cup.positions[k as usize].y < 0.0));
    let look = axcenity_mesh_edit::GlbMaterial {
        name: "Clay".into(),
        base_color: [0.8, 0.3, 0.1, 1.0],
        metallic: 0.0,
        roughness: 0.8,
        emissive: [0.0; 3],
        blend: false,
        base_color_texture: None,
        surface: None,
        uv_scale: 1.0,
    };
    std::fs::create_dir_all(folder.join("assets/models/props")).unwrap();
    std::fs::write(
        folder.join("assets/models/props/cup.glb"),
        write_glb(&[cup], std::slice::from_ref(&look), &look),
    )
    .unwrap();

    let mut app = EditorApp::new(Some(&folder));
    let table = part(&mut app, "Table", [6.0, 1.0, 4.0], [0.0, 3.0, 0.0]);
    let cup = app.world.create(ClassName::MeshPart).unwrap();
    app.world.set_name(cup, "Cup").unwrap();
    let v = |[x, y, z]: [f32; 3]| Value::Vector3(axcenity_core::Vector3::new(x, y, z));
    for (name, value) in [
        (
            "MeshId",
            Value::String("assets/models/props/cup.glb".into()),
        ),
        ("Size", v([1.0, 2.0, 1.0])),
        ("Position", v([1.0, 4.0, 0.0])),
        ("Anchored", Value::Bool(true)),
    ] {
        app.world.set_property(cup, name, value).unwrap();
    }
    let workspace = app.world.workspace();
    app.world.set_parent(cup, Some(workspace)).unwrap();
    let pill = part(&mut app, "Pill", [4.0, 1.0, 1.0], [-1.0, 3.5, 0.0]);
    app.world
        .set_property(
            pill,
            "Shape",
            Value::PartType(axcenity_core::PartType::Capsule),
        )
        .unwrap();
    let parts = [table, cup, pill];
    let before: Vec<_> = parts
        .iter()
        .map(|&id| crate::history::snapshot(&app.world, id))
        .collect();
    let names = workspace_names(&app);

    app.select_many(parts.to_vec());
    app.solid_action(SolidAction::Union);
    assert_eq!(app.history.undo_label(), Some("Union 3 parts"));
    let union = app.selected.unwrap();
    let instance = app.world.get(union).unwrap();
    assert_eq!(instance.class(), ClassName::UnionOperation);
    assert_eq!(instance.children(), parts);
    let mesh_id = instance.property("MeshId").and_then(Value::as_str).unwrap();
    let model = app.assets.model_blocking(mesh_id).expect("it loads");
    // The table's grey and the cup's clay.
    assert_eq!(model.primitives.len(), 2);
    assert!(
        model.primitives.iter().any(|p| p.material.name == "Clay"),
        "{:?}",
        model
            .primitives
            .iter()
            .map(|p| &p.material.name)
            .collect::<Vec<_>>()
    );
    let size = instance
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    assert_eq!((size.x, size.y, size.z), (6.0, 2.5, 4.0));

    // Separate gives the three back as they were.
    app.select_many(vec![union]);
    app.solid_action(SolidAction::Separate);
    assert_eq!(app.selection, parts);
    let after: Vec<_> = parts
        .iter()
        .map(|&id| crate::history::snapshot(&app.world, id))
        .collect();
    assert_eq!(after, before);
    assert_eq!(workspace_names(&app), names);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_explorer_hides_the_parts_kept_inside_a_union() {
    let folder = copy_of_example("csg", "solid-explorer");
    let mut app = EditorApp::new(Some(&folder));
    let doorway = app
        .world
        .find_first_child(app.world.workspace(), "Doorway")
        .unwrap();
    // Even opened down to one of its parts, the union shows none of them.
    let wall = app.world.find_first_child(doorway, "Wall").unwrap();
    app.explorer.reveal(&app.world, wall);
    let rows = app.explorer.rows(&app.world);
    let row = rows.iter().find(|row| row.id == doorway).unwrap();
    assert!(!row.has_children);
    assert!(
        !rows
            .iter()
            .any(|row| row.name == "Wall" || row.name == "Door")
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn to_terrain_raises_the_ground_to_a_part_s_top_and_removes_it_as_one_step() {
    // part has a 512-unit Terrain from y = -32 to 96, with Grass,
    // Dirt and Rock layers.
    let folder = copy_of_example("part", "solid-to-terrain");
    let mut app = EditorApp::new(Some(&folder));
    let terrain = app
        .world
        .descendants(app.world.workspace())
        .into_iter()
        .find(|&id| class_of(&app, id) == ClassName::Terrain)
        .unwrap();
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let ground = |app: &EditorApp, x: f32, z: f32| {
        placement
            .ground_y(app.world.terrain(terrain).unwrap(), x, z)
            .unwrap()
    };
    let before = ground(&app, 100.0, 100.0);
    // A hill, as a block well above the ground.
    let hill = part(
        &mut app,
        "Hill",
        [24.0, 4.0, 24.0],
        [100.0, before + 20.0, 100.0],
    );
    app.select_many(vec![hill]);
    assert!(SolidAction::ToTerrain.usable(&app.world, &app.solid_parts()));
    app.solid_action(SolidAction::ToTerrain);
    assert_eq!(app.history.undo_label(), Some("Convert 1 part to terrain"));
    assert!(
        app.world.get(hill).unwrap().parent().is_none(),
        "the part is gone"
    );
    let top = before + 22.0;
    assert!(
        (ground(&app, 100.0, 100.0) - top).abs() < 0.6,
        "{}",
        ground(&app, 100.0, 100.0)
    );
    assert!(
        (ground(&app, 150.0, 150.0) - before).abs() < 1.0,
        "elsewhere as it was"
    );

    app.undo();
    assert!(app.world.get(hill).unwrap().parent().is_some());
    assert!((ground(&app, 100.0, 100.0) - before).abs() < 1e-3);

    // A part off the terrain changes nothing, and says why.
    let away = part(&mut app, "Away", [4.0, 4.0, 4.0], [2000.0, 0.0, 0.0]);
    app.select_many(vec![away]);
    app.solid_action(SolidAction::ToTerrain);
    assert!(app.world.get(away).unwrap().parent().is_some());
    assert!(
        super::tests::last_line(&app)
            .text
            .contains("over the Terrain")
    );
}

#[test]
fn mesh_parts_and_unions_negate_cut_and_turn_back_as_they_were() {
    use axcenity_mesh_edit::{Mesh, write_glb};
    let folder = copy_of_example("part", "solid-negate-mesh");
    // A closed ball model, as a MeshPart.
    let look = axcenity_mesh_edit::GlbMaterial {
        name: "Stone".into(),
        base_color: [0.5, 0.5, 0.5, 1.0],
        metallic: 0.0,
        roughness: 0.8,
        emissive: [0.0; 3],
        blend: false,
        base_color_texture: None,
        surface: None,
        uv_scale: 1.0,
    };
    std::fs::create_dir_all(folder.join("assets/models")).unwrap();
    std::fs::write(
        folder.join("assets/models/ball.glb"),
        write_glb(
            &[Mesh::ball(axcenity_render::glam::Vec3::ONE)],
            std::slice::from_ref(&look),
            &look,
        ),
    )
    .unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let block = part(&mut app, "Block", [8.0, 4.0, 8.0], [0.0, 2.0, 0.0]);
    let ball = app.world.create(ClassName::MeshPart).unwrap();
    app.world.set_name(ball, "Ball").unwrap();
    let v = |[x, y, z]: [f32; 3]| Value::Vector3(axcenity_core::Vector3::new(x, y, z));
    for (name, value) in [
        ("MeshId", Value::String("assets/models/ball.glb".into())),
        ("Size", v([4.0, 4.0, 4.0])),
        ("Position", v([0.0, 4.0, 0.0])),
        ("Anchored", Value::Bool(true)),
        (
            "CollisionFidelity",
            app.world
                .get(ball)
                .unwrap()
                .property("CollisionFidelity")
                .cloned()
                .unwrap(),
        ),
    ] {
        app.world.set_property(ball, name, value).unwrap();
    }
    let workspace = app.world.workspace();
    app.world.set_parent(ball, Some(workspace)).unwrap();
    let before = crate::history::snapshot(&app.world, ball);

    // Negated, it's a NegateOperation cut as the ball's model, with the
    // MeshPart kept inside it.
    app.select_many(vec![ball]);
    app.solid_action(SolidAction::Negate);
    assert_eq!(app.history.undo_label(), Some("Negate 1 parts"));
    let negate = app.selected.unwrap();
    let instance = app.world.get(negate).unwrap();
    assert_eq!(instance.class(), ClassName::NegateOperation);
    assert_eq!(instance.name(), "Ball");
    assert_eq!(
        axcenity_core::csg::negated_model(instance),
        Some("assets/models/ball.glb")
    );
    assert_eq!(instance.children(), [ball]);
    assert!(axcenity_core::csg::in_union(&app.world, ball));

    // It cuts a crater out of the block.
    app.select_many(vec![block, negate]);
    app.solid_action(SolidAction::Union);
    assert_eq!(app.history.undo_label(), Some("Union 2 parts"));
    let union = app.selected.unwrap();
    let mesh_id = app
        .world
        .get(union)
        .unwrap()
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let solid = axcenity_mesh_edit::solid_of(&app.world, &app.assets, union).unwrap();
    let half_ball = 4.0 / 3.0 * std::f32::consts::PI * 8.0 / 2.0;
    let volume = solid.mesh.volume();
    assert!(
        volume < 256.0 - 0.9 * half_ball && volume > 256.0 - half_ball,
        "{volume} ({mesh_id})"
    );

    // Separate, then negating again gives the very same MeshPart back,
    // moved where the negated one was moved to.
    app.select_many(vec![union]);
    app.solid_action(SolidAction::Separate);
    app.world
        .set_property(negate, "Position", v([1.0, 4.0, 0.0]))
        .unwrap();
    app.select_many(vec![negate]);
    app.solid_action(SolidAction::Negate);
    assert_eq!(app.selected, Some(ball));
    assert!(app.world.get(negate).unwrap().parent().is_none());
    assert_eq!(app.world.get(ball).unwrap().parent(), Some(workspace));
    app.world
        .set_property(ball, "Position", v([0.0, 4.0, 0.0]))
        .unwrap();
    assert_eq!(crate::history::snapshot(&app.world, ball), before);

    // A union negates the same way, keeping its parts.
    let a = part(&mut app, "A", [2.0, 2.0, 2.0], [10.0, 1.0, 0.0]);
    let b = part(&mut app, "B", [2.0, 2.0, 2.0], [11.0, 1.0, 0.0]);
    app.select_many(vec![a, b]);
    app.solid_action(SolidAction::Union);
    let pair = app.selected.unwrap();
    app.solid_action(SolidAction::Negate);
    let negated = app.selected.unwrap();
    assert_eq!(app.world.get(negated).unwrap().children(), [pair]);
    assert!(axcenity_core::csg::in_union(&app.world, a));
    app.solid_action(SolidAction::Negate);
    assert_eq!(app.selected, Some(pair));
    assert_eq!(app.world.get(pair).unwrap().children(), [a, b]);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Draws `app`'s world from `camera` until the picture stops changing
/// (models and textures load in the background).
fn draw(
    renderer: &mut axcenity_render::TextureRenderer,
    app: &EditorApp,
    camera: axcenity_render::Camera,
) -> Vec<u8> {
    let mut last: Vec<u8> = Vec::new();
    for frame in 0..200 {
        let list = axcenity_scene::build_draw_list(&app.world, &app.assets, camera);
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        if frame >= 4 && pixels == last {
            break;
        }
        last = pixels;
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    last
}

#[test]
fn a_textured_mesh_part_looks_the_same_unioned_and_can_be_cut() {
    use axcenity_render::glam::Vec3;
    let instance = axcenity_render::adapters::instance();
    let Ok(adapter) = pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
    else {
        return;
    };
    let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
    else {
        return;
    };
    let folder = copy_of_example("pbr", "solid-helmet");
    let mut app = EditorApp::new(Some(&folder));
    let helmet = app
        .world
        .find_first_child(app.world.workspace(), "DamagedHelmet")
        .unwrap();
    // Out of sight behind the camera, touching nothing.
    let away = part(&mut app, "Away", [1.0, 1.0, 1.0], [-6.0, 2.5, 30.0]);
    let camera = axcenity_render::Camera {
        position: Vec3::new(-6.0, 3.5, 7.0),
        look_at: Vec3::new(-6.0, 2.5, 0.0),
        fov_y_degrees: 45.0,
    };
    let (width, height) = (640, 480);
    let mut renderer = axcenity_render::TextureRenderer::new(&device, &queue, width, height);
    let before = draw(&mut renderer, &app, camera);
    app.select_many(vec![helmet, away]);
    app.solid_action(SolidAction::Union);
    let union = app.selected.unwrap();
    assert_eq!(
        app.world.get(union).unwrap().class(),
        ClassName::UnionOperation
    );
    let after = draw(&mut renderer, &app, camera);

    // Then a corner cut out of it, and it sunk into the floor.
    app.select_many(vec![union]);
    app.solid_action(SolidAction::Separate);
    let cutter = part(&mut app, "Cut", [2.5, 2.5, 2.5], [-4.8, 3.8, 1.2]);
    app.select_many(vec![cutter]);
    app.solid_action(SolidAction::Negate);
    let cutter = app.selected.unwrap();
    let floor = app
        .world
        .find_first_child(app.world.workspace(), "Floor")
        .unwrap();
    app.world
        .set_property(
            helmet,
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(-6.0, 1.5, 0.0)),
        )
        .unwrap();
    app.select_many(vec![helmet, floor, cutter]);
    app.solid_action(SolidAction::Union);
    assert_eq!(
        app.world.get(app.selected.unwrap()).unwrap().class(),
        ClassName::UnionOperation,
        "{:?}",
        app.output.lines().last().map(|line| &line.text)
    );
    let cut = draw(&mut renderer, &app, camera);

    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) {
        for (name, pixels) in [("before", &before), ("after", &after), ("cut", &cut)] {
            let file =
                std::fs::File::create(snapshots.join(format!("union-helmet-{name}.png"))).unwrap();
            let mut encoder = png::Encoder::new(file, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(pixels)
                .unwrap();
        }
    }
    // Its textures came along: hardly any pixel differs.
    let differing = before
        .chunks(4)
        .zip(after.chunks(4))
        .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 24))
        .count();
    let total: u64 = before
        .iter()
        .zip(&after)
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    let mean = total as f64 / before.len() as f64;
    println!("{differing} pixels differ by more than 24; mean difference {mean:.3}");
    assert!(
        differing * 100 < before.len() / 4,
        "{differing} pixels differ"
    );
    assert!(mean < 2.0, "{mean}");
    let _ = std::fs::remove_dir_all(&folder);
}
