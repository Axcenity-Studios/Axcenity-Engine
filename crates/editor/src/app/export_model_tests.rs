//! Export as Model: the sample house written as a .glb and an .obj that
//! read back at their real size with the Explorer's names, and assets
//! whose licence limits sharing listed before anything is written.

use axcenity_assets::{ModelFormat, list_objects, load_model};
use axcenity_core::{ClassName, InstanceId};

use super::export_model::{ExportSettings, ModelFileFormat};
use super::tests::copy_of_example;
use super::*;

/// The ground floor plan of the open world's first building.
fn building(app: &EditorApp) -> InstanceId {
    app.world
        .descendants(app.world.workspace())
        .into_iter()
        .find(|&id| {
            let instance = app.world.get(id).unwrap();
            instance.class() == ClassName::FloorPlan
                && instance
                    .parent()
                    .and_then(|p| app.world.get(p))
                    .map(|p| p.class())
                    != Some(ClassName::FloorPlan)
        })
        .expect("the sample has a floor plan")
}

fn temp(name: &str) -> std::path::PathBuf {
    let folder =
        std::env::temp_dir().join(format!("axcenity-export-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_floor_plan_house_exports_as_a_glb_at_its_real_size_with_readable_names() {
    let folder = copy_of_example("floor-plans", "export-glb");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    let name = app.world.get(plan).unwrap().name().to_owned();
    app.selection = vec![plan];
    app.selected = Some(plan);
    app.export_model_with_dialog();
    assert!(app.export_model.open);

    let out = temp("glb").join("House.glb");
    let report = app
        .write_model_export(&out, ExportSettings::default())
        .unwrap();
    eprintln!("{report:?}");
    assert!(report.parts > 50, "a real house: {}", report.parts);
    assert!(
        report.materials >= 3,
        "walls, floors, glass…: {}",
        report.materials
    );

    let bytes = std::fs::read(&out).unwrap();
    let objects = list_objects(&bytes, ModelFormat::Gltf).unwrap();
    assert_eq!(objects[0].name, name, "the plan is the file's top object");
    assert!(
        objects.iter().any(|o| o.name.contains("Wall")),
        "the walls keep their names: {:?}",
        objects.iter().map(|o| &o.name).take(20).collect::<Vec<_>>()
    );

    // In metres: the house's size in the file is its size in units times
    // 0.35, standing on the file's ground.
    let (nodes, _, _) = app.export_nodes(&[plan]);
    let (min, max) = axcenity_mesh_edit::scene_export::export_bounds(&nodes).unwrap();
    let units = max - min;
    let model = load_model(&bytes, out.parent().unwrap(), ModelFormat::Gltf).unwrap();
    let size = axcenity_render::glam::Vec3::from(model.size);
    let metres = units * axcenity_core::units::METRES_PER_UNIT as f32;
    assert!(
        (size - metres).abs().max_element() < 0.01,
        "{size} m in the file, {units} units in the world"
    );
    let center = axcenity_render::glam::Vec3::from(model.center);
    assert!(
        (center.y - size.y / 2.0).abs() < 0.01,
        "it stands on the ground: {center}"
    );
    let _ = std::fs::remove_dir_all(out.parent().unwrap());
}

/// The house as a `.usdz` (and a `.usda`), read back by the USD importer
/// at its real size with its names, materials and textures.
#[test]
fn the_usd_export_reads_back_through_the_usd_importer_at_its_real_size() {
    let folder = copy_of_example("floor-plans", "export-usd");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    let name = app.world.get(plan).unwrap().name().to_owned();
    app.selection = vec![plan];
    app.selected = Some(plan);
    app.export_model_with_dialog();
    let settings = ExportSettings {
        format: ModelFileFormat::Usd,
        ..ExportSettings::default()
    };
    let (nodes, _, _) = app.export_nodes(&[plan]);
    let (min, max) = axcenity_mesh_edit::scene_export::export_bounds(&nodes).unwrap();
    let metres = (max - min) * axcenity_core::units::METRES_PER_UNIT as f32;

    let dir = temp("usd");
    for file in ["My House.usdz", "My House.usda"] {
        let out = dir.join(file);
        let report = app.write_model_export(&out, settings).unwrap();
        assert!(report.parts > 50, "{file}: {}", report.parts);
        assert!(report.textures > 0, "{file}: the house has textures");
        let converted = axcenity_convert::convert(&out).unwrap();
        assert!(
            converted.warnings.is_empty(),
            "{file} reads cleanly: {:?}",
            converted.warnings
        );
        assert_eq!(converted.metres_per_file_unit, Some(1.0), "{file}");
        let model = load_model(&converted.glb, &dir, ModelFormat::Gltf).unwrap();
        let size = axcenity_render::glam::Vec3::from(model.size);
        assert!(
            (size - metres).abs().max_element() < 0.01,
            "{file}: {size} m read back, {metres} m exported"
        );
        assert!(
            model
                .primitives
                .iter()
                .any(|p| p.material.base_color_texture.is_some()),
            "{file}: the textures come back"
        );
        let objects = list_objects(&converted.glb, ModelFormat::Gltf).unwrap();
        let names: Vec<&str> = objects.iter().map(|o| o.name.as_str()).collect();
        assert!(
            names.iter().any(|n| n.contains("Wall")),
            "{file}: the walls keep their names: {:?}",
            &names[..names.len().min(20)]
        );
        let root = axcenity_mesh_edit::scene_export::prim_name(&name);
        assert!(
            names.iter().any(|n| *n == root),
            "{file}: the plan is in the tree as {root}"
        );
    }
    assert!(
        dir.join("My_House_textures").is_dir(),
        "the .usda's textures are in a folder beside it"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_obj_export_writes_its_mtl_beside_it_and_reads_back() {
    let folder = copy_of_example("floor-plans", "export-obj");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    app.selection = vec![plan];
    app.selected = Some(plan);
    app.export_model_with_dialog();
    let out = temp("obj").join("My House.obj");
    let settings = ExportSettings {
        format: ModelFileFormat::Obj,
        ..ExportSettings::default()
    };
    let report = app.write_model_export(&out, settings).unwrap();
    assert!(report.parts > 50);
    let mtl = out.parent().unwrap().join("My_House.mtl");
    assert!(mtl.is_file(), "the .mtl is beside it");
    let text = std::fs::read_to_string(&out).unwrap();
    let model = load_model(text.as_bytes(), out.parent().unwrap(), ModelFormat::Obj).unwrap();
    assert!(!model.primitives.is_empty());
    let _ = std::fs::remove_dir_all(out.parent().unwrap());
}

#[test]
fn a_toolbox_asset_with_a_non_commercial_licence_is_listed_and_credited_beside_the_file() {
    use axcenity_toolbox::AssetRecord;
    use axcenity_toolbox::provenance::{Snapshot, SourcedFile};

    let folder = copy_of_example("floor-plans", "export-limits");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    // A part whose texture came from the Toolbox under CC BY-NC.
    let texture = "assets/textures/toolbox/brick-nc/color.png";
    std::fs::create_dir_all(folder.join("assets/textures/toolbox/brick-nc")).unwrap();
    let png =
        axcenity_mesh_edit::EmbeddedImage::from_rgba(2, 2, &[200, 80, 60, 255].repeat(4)).unwrap();
    std::fs::write(folder.join(texture), png.png.as_slice()).unwrap();
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Sign").unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    let look = app.world.create(ClassName::SurfaceAppearance).unwrap();
    app.world
        .set_property(
            look,
            "ColorMap",
            axcenity_core::Value::String(texture.to_owned()),
        )
        .unwrap();
    app.world.set_parent(look, Some(part)).unwrap();
    let mut snapshot = Snapshot::default();
    snapshot.files.push(SourcedFile {
        path: "assets/textures/toolbox/brick-nc".to_owned(),
        key: "test:brick-nc".to_owned(),
        variant: String::new(),
        uid: None,
    });
    let record: AssetRecord = serde_json::from_value(serde_json::json!({
        "provider": "test",
        "id": "brick-nc",
        "name": "Old Brick",
        "authors": ["Someone"],
        "license": "CC BY-NC 4.0",
    }))
    .unwrap();
    snapshot.assets.insert("test:brick-nc".to_owned(), record);
    snapshot.write(&folder).unwrap();

    app.selection = vec![plan, part];
    app.selected = Some(part);
    app.export_model_with_dialog();
    let (nodes, ids, _) = app.export_nodes(&[plan, part]);
    let limits = app.export_limits(&nodes, &ids);
    assert_eq!(limits.len(), 1, "{limits:?}");
    assert_eq!(limits[0].path, texture);
    assert!(
        limits[0].why.contains("not for anything sold"),
        "{}",
        limits[0].why
    );
    assert!(limits[0].credit.is_some(), "CC BY asks for a credit");

    // Kept, it's credited beside the file.
    let out = temp("limits").join("Street.glb");
    let kept = app
        .write_model_export(&out, ExportSettings::default())
        .unwrap();
    let credits =
        std::fs::read_to_string(out.parent().unwrap().join("Street credits.txt")).unwrap();
    assert!(credits.contains("Old Brick"), "{credits}");
    assert!(kept.parts > 1);

    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(snapshots).join("export-as-model.png"),
            egui::vec2(720.0, 560.0),
            vec![Vec::new(); 3],
            |ui| {
                let ctx = ui.ctx().clone();
                egui::CentralPanel::default().show(ui, |_| {});
                app.export_model_frame(&ctx);
            },
        );
    }
    let _ = std::fs::remove_dir_all(out.parent().unwrap());
}

/// The Export as Model window opened while a floor plan is edited is in
/// front of the Floor Plan panel floating over the view, not under it.
#[test]
fn the_export_window_opens_in_front_of_the_floor_plan_panel() {
    let folder = copy_of_example("floor-plans", "export-front");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let plan = building(&app);
    app.selection = vec![plan];
    app.selected = Some(plan);
    let ctx = crate::theme::test_context();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0));
    // The panel sits at the view's top left, so the view starts left of the
    // screen's middle, where the window opens, for the two to overlap.
    let viewport = egui::Rect::from_min_size(egui::pos2(450.0, 300.0), egui::vec2(1100.0, 650.0));
    let frame = |app: &mut EditorApp| {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            app.floor_plan_panel(ui.ctx(), viewport);
            app.export_model_frame(ui.ctx());
        });
        out.textures_delta.clear();
    };
    frame(&mut app);
    app.export_model_with_dialog();
    for _ in 0..3 {
        frame(&mut app);
    }
    let panel_id = super::tool_panel::menu_id(Pane::FloorPlan);
    let (panel, window) = ctx.memory(|memory| {
        let panel = memory
            .area_rect(panel_id)
            .expect("the panel is over the view");
        let window = memory
            .layer_ids()
            .filter(|layer| layer.id != panel_id && layer.order == egui::Order::Middle)
            .filter_map(|layer| Some((layer, memory.area_rect(layer.id)?)))
            .find(|(_, rect)| rect.intersects(panel))
            .expect("the export window overlaps the panel, as it opens in the middle");
        (panel, window)
    });
    let overlap = panel.intersect(window.1);
    assert_eq!(
        ctx.layer_id_at(overlap.center()),
        Some(window.0),
        "the window is in front where the two overlap"
    );
}
