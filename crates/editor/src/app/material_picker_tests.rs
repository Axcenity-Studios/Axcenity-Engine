//! The material picker: tiles, Favorites and Recent, Add your own.

use std::path::{Path, PathBuf};

use super::*;
use crate::app::tests::copy_of_example;

fn png(path: &Path) {
    image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 100, 50, 255]))
        .save(path)
        .unwrap();
}

fn outside_folder(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-material-picker-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn pictures_of_one_material_go_together_and_any_other_picture_is_its_own() {
    let files = [
        "Bricks_Color.jpg",
        "Bricks_Normal.jpg",
        "Bricks_Roughness.jpg",
        "holiday photo.png",
        "notes.txt",
    ]
    .map(PathBuf::from);
    let groups = picture_groups(&files);
    let names: Vec<(&str, usize)> = groups
        .iter()
        .map(|(name, pictures)| (name.as_str(), pictures.len()))
        .collect();
    assert_eq!(names, [("Bricks", 3), ("holiday photo", 1)]);
}

#[test]
fn recent_puts_the_newest_first_once_and_favorites_toggle() {
    let mut shelf = MaterialShelf::default();
    let brick = PickedMaterial::BuiltIn(Material::Brick);
    let oak = PickedMaterial::File("assets/materials/Oak.material.json".into());
    shelf.used(&brick);
    shelf.used(&oak);
    shelf.used(&brick);
    assert_eq!(shelf.recent, [brick.clone(), oak.clone()]);
    for i in 0..20 {
        shelf.used(&PickedMaterial::File(format!(
            "assets/materials/{i}.material.json"
        )));
    }
    assert_eq!(shelf.recent.len(), RECENT);
    shelf.toggle_favorite(&oak);
    assert!(shelf.favorites.contains(&oak));
    shelf.toggle_favorite(&oak);
    assert!(!shelf.favorites.contains(&oak));
    assert_eq!(brick.name(), "Brick");
    assert_eq!(
        PickedMaterial::BuiltIn(Material::SmoothPlastic).name(),
        "Smooth plastic"
    );
    assert_eq!(oak.name(), "Oak");
}

#[test]
fn a_picture_added_as_your_own_becomes_a_material_and_its_maps_find_each_other() {
    let folder = copy_of_example("touched", "picker-add-own");
    let mut app = EditorApp::new(Some(&folder));
    let outside = outside_folder("add-own");
    let (color, normal, photo) = (
        outside.join("Bricks_Color.png"),
        outside.join("Bricks_Normal.png"),
        outside.join("wood photo.png"),
    );
    for file in [&color, &normal, &photo] {
        png(file);
    }
    let last = app
        .add_own_materials(&[color, normal, photo])
        .expect("made materials");
    assert!(last.ends_with("wood photo.material.json"), "{last}");
    let bricks =
        axcenity_assets::read_material_file(&folder.join("assets/materials/Bricks.material.json"))
            .expect("the bricks material");
    assert!(bricks.maps.color.is_some() && bricks.maps.normal.is_some());
    let wood = axcenity_assets::read_material_file(&folder.join(&last)).unwrap();
    assert!(wood.maps.color.is_some() && wood.maps.normal.is_none());
    let _ = std::fs::remove_dir_all(folder);
    let _ = std::fs::remove_dir_all(outside);
}

#[test]
fn a_wall_finish_tile_is_written_into_the_project_when_picked() {
    let folder = copy_of_example("touched", "picker-finish");
    let mut app = EditorApp::new(Some(&folder));
    let pick = app
        .ready_tile(TileKind::Finish(WallFinish::Brick))
        .expect("a pick");
    let PickedMaterial::File(path) = &pick else {
        panic!("{pick:?}");
    };
    assert!(folder.join(path).is_file(), "{path}");
    let grid = app
        .ready_tile(TileKind::Prototype {
            palette: 2,
            number: 3,
        })
        .unwrap();
    assert_eq!(grid, PickedMaterial::File(prototype::material_path(2, 3)));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_floor_tile_is_written_into_the_project_at_its_real_size_when_picked() {
    let folder = copy_of_example("touched", "picker-floor");
    let mut app = EditorApp::new(Some(&folder));
    let pick = app
        .ready_tile(TileKind::Library("herringbone_parquet"))
        .expect("a pick");
    let PickedMaterial::File(path) = &pick else {
        panic!("{pick:?}");
    };
    assert_eq!(
        path,
        "assets/materials/architecture/Herringbone parquet.material.json"
    );
    let text = std::fs::read_to_string(folder.join(path)).unwrap();
    let file = axcenity_assets::parse_material(&text).unwrap();
    // 3.4 m of parquet a copy: under one copy over a part's 2.8 m tile.
    assert!((file.tiling.unwrap()[0] - 2.8 / 3.4).abs() < 1e-3);
    // Once in the project it's still shown in Floors, not This project.
    assert!(architectural_materials::is_library_file(path));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn names_read_in_sentence_case_like_the_wall_finishes() {
    assert_eq!(
        PickedMaterial::BuiltIn(Material::WoodPlanks).name(),
        "Wood planks"
    );
    assert_eq!(sentence_case("Asphalt Shingles"), "Asphalt shingles");
    assert_eq!(sentence_case("Gravel"), "Gravel");
}

#[test]
fn tiles_share_a_row_evenly_and_never_get_narrower_than_a_tile() {
    // Four fit in 236 points, with three 8-point gaps between them.
    assert_eq!(tile_width(236.0), 53.0);
    assert!(tile_width(TILE * 2.0 + 8.0) == TILE);
    // Too narrow for even one: one tile anyway.
    assert_eq!(tile_width(30.0), TILE);
}

#[test]
fn the_picker_fits_a_260_point_column_and_shows_every_group() {
    let folder = copy_of_example("touched", "picker-draws");
    let mut app = EditorApp::new(Some(&folder));
    app.material_shelf
        .used(&PickedMaterial::BuiltIn(Material::Brick));
    // First, so the pictures are made for its context.
    if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = PathBuf::from(&snapshots).join("material-picker.png");
        crate::snapshot::snapshot(
            &path,
            egui::vec2(290.0, 1340.0),
            vec![Vec::new(); 20],
            |ui| {
                ui.set_max_width(260.0);
                app.material_picker(
                    ui,
                    "test",
                    Some(&PickedMaterial::BuiltIn(Material::Brick)),
                    1290.0,
                );
            },
        );
        // As the floor plan panel shows it: a box that scrolls.
        crate::snapshot::snapshot(
            &PathBuf::from(snapshots).join("material-picker-short.png"),
            egui::vec2(290.0, 300.0),
            vec![Vec::new(); 20],
            |ui| {
                ui.set_max_width(260.0);
                app.material_picker(
                    ui,
                    "test short",
                    Some(&PickedMaterial::BuiltIn(Material::Brick)),
                    220.0,
                );
            },
        );
    }
    let ctx = crate::theme::test_context();
    let mut width = 0.0;
    let mut height = 0.0;
    for _ in 0..3 {
        let _ = crate::theme::run(&ctx, Default::default(), |ui| {
            let ctx = ui.ctx().clone();
            let rect = egui::Area::new(egui::Id::new("picker"))
                .fixed_pos(egui::pos2(10.0, 10.0))
                .show(&ctx, |ui| {
                    ui.set_max_width(260.0);
                    app.material_picker(
                        ui,
                        "test",
                        Some(&PickedMaterial::BuiltIn(Material::Brick)),
                        300.0,
                    );
                })
                .response
                .rect;
            width = rect.width();
            height = rect.height();
        });
    }
    assert!(width <= 262.0, "{width} wide");
    assert!(height <= 380.0, "{height} tall");
    let _ = std::fs::remove_dir_all(folder);
}
