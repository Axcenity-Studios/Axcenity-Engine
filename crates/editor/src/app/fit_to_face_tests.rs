//! Tool comparison stage 7b: prefabs that fit the face they're dropped on,
//! through the Assets panel's tick and a drop, with undo.

use axcenity_render::glam::{Quat, Vec3};

use super::assets::bounds;
use super::fit_to_face::{FIT_TO_FACE, face_of, prefab_fits};
use super::tests::copy_of_example;
use super::*;

fn opened(example: &str, test: &str) -> EditorApp {
    let folder = copy_of_example(example, test);
    let mut app = EditorApp::new(None);
    app.open(&folder);
    app
}

fn part(app: &mut EditorApp, name: &str, position: Vec3, size: Vec3) -> InstanceId {
    let workspace = app.world.workspace();
    let id = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(id, name).unwrap();
    app.world.set_parent(id, Some(workspace)).unwrap();
    let vector = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
    app.world
        .set_property(id, "Position", vector(position))
        .unwrap();
    app.world.set_property(id, "Size", vector(size)).unwrap();
    id
}

fn file(app: &EditorApp, path: &str) -> String {
    std::fs::read_to_string(app.project.as_ref().unwrap().folder.join(path)).unwrap()
}

/// Drops the prefab at `path` on `part`'s face that `normal` comes out of,
/// at `point`; returns what was placed.
fn drop_on(
    app: &mut EditorApp,
    path: &str,
    part: InstanceId,
    point: Vec3,
    normal: Vec3,
) -> InstanceId {
    let entry = crate::asset_browser::AssetEntry {
        kind: crate::asset_browser::AssetKind::Prefab,
        path: path.to_owned(),
        name: crate::asset_browser::display_name(path),
    };
    let target = crate::viewport::DropTarget {
        point,
        normal,
        part: Some(part),
        ui: None,
        released: true,
    };
    app.drop_asset(&entry, Some(target));
    app.selected.expect("what was dropped is selected")
}

fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().max_element() < 1e-3
}

#[test]
fn a_faces_size_and_ways_come_from_its_part_however_it_is_turned() {
    let mut app = opened("part", "fit-face-of");
    let wall = part(
        &mut app,
        "Wall",
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(8.0, 4.0, 0.5),
    );
    // Turned a quarter about Y: its long side runs along Z now.
    let turned = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let orientation = axcenity_scene::orientation_from_rotation(turned);
    app.world
        .set_property(wall, "Orientation", Value::Vector3(orientation))
        .unwrap();
    let face = face_of(&app.world, wall, Vec3::X).unwrap();
    assert!(near(face.normal, Vec3::X), "{face:?}");
    assert!(near(face.centre, Vec3::new(0.25, 2.0, 0.0)), "{face:?}");
    assert!(near(face.up, Vec3::Y), "{face:?}");
    assert!((face.width - 8.0).abs() < 1e-4 && (face.height - 4.0).abs() < 1e-4);
    assert!(face.across.cross(face.up).dot(face.normal) > 0.99);
    // Its top lies flat, its depth the wall's thickness.
    let top = face_of(&app.world, wall, Vec3::Y).unwrap();
    assert!(
        near(top.normal, Vec3::Y) && near(top.across, Vec3::X),
        "{top:?}"
    );
    assert!((top.width - 0.5).abs() < 1e-4 && (top.height - 8.0).abs() < 1e-4);
}

#[test]
fn a_ticked_panel_prefab_dropped_on_a_wall_stands_flat_on_it_at_its_size_in_one_undo_step() {
    let mut app = opened("part", "fit-panel");
    let workspace = app.world.workspace();
    // A panel lying flat: a board with a strip on top, 0.2 thick in all.
    let panel = app.world.create(ClassName::Model).unwrap();
    app.world.set_name(panel, "Panel").unwrap();
    app.world.set_parent(panel, Some(workspace)).unwrap();
    let board = part(
        &mut app,
        "Board",
        Vec3::new(20.0, 0.05, 0.0),
        Vec3::new(2.0, 0.1, 1.0),
    );
    let strip = part(
        &mut app,
        "Strip",
        Vec3::new(20.0, 0.15, 0.0),
        Vec3::new(2.0, 0.1, 0.1),
    );
    for id in [board, strip] {
        app.world.set_parent(id, Some(panel)).unwrap();
    }
    app.selection = vec![panel];
    app.save_prefab();
    let path = app.world.get(panel).unwrap().prefab().unwrap().path.clone();
    let wall = part(
        &mut app,
        "Wall",
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(8.0, 4.0, 0.5),
    );
    app.history.seal();

    // The tile's tick writes FitToFace into the file, as one undo step.
    assert!(!prefab_fits(&file(&app, &path)));
    app.set_prefab_fits(&path, true);
    assert!(prefab_fits(&file(&app, &path)), "{}", file(&app, &path));
    assert_eq!(app.history.undo_label(), Some("Fit Panel to faces"));
    app.history.seal();

    let point = Vec3::new(1.0, 1.0, 0.25);
    let placed = drop_on(&mut app, &path, wall, point, Vec3::Z);
    let attribute = app
        .world
        .get(placed)
        .unwrap()
        .attribute(FIT_TO_FACE)
        .cloned();
    assert_eq!(attribute, Some(Value::Bool(true)));
    let (min, max) = bounds(&app.world, &[placed]).unwrap();
    // The wall's whole front, standing on it, still 0.2 thick.
    assert!(near(min, Vec3::new(-4.0, 0.0, 0.25)), "{min} {max}");
    assert!(near(max, Vec3::new(4.0, 4.0, 0.45)), "{min} {max}");
    assert_eq!(app.history.undo_label(), Some("Place Panel"));
    app.undo();
    assert!(app.world.get(placed).is_none_or(|i| i.parent().is_none()));

    // Unticked, it's placed as it comes, resting on the face.
    app.history.seal();
    app.set_prefab_fits(&path, false);
    assert!(
        !file(&app, &path).contains(FIT_TO_FACE),
        "{}",
        file(&app, &path)
    );
    let placed = drop_on(&mut app, &path, wall, point, Vec3::Z);
    let (min, max) = bounds(&app.world, &[placed]).unwrap();
    assert!(((max - min).x - 2.0).abs() < 1e-3, "{min} {max}");
}

#[test]
fn a_prefab_with_width_and_depth_parameters_takes_a_floors_top_through_them() {
    let mut app = opened("sketches", "fit-planter");
    let planter = app
        .world
        .descendants(app.world.workspace())
        .into_iter()
        .find(|&id| {
            app.world
                .get(id)
                .is_some_and(|i| i.name() == "Planter" && i.class() == ClassName::Model)
        })
        .expect("the sample's planter");
    app.selection = vec![planter];
    app.save_prefab();
    let path = app
        .world
        .get(planter)
        .unwrap()
        .prefab()
        .unwrap()
        .path
        .clone();
    app.set_prefab_fits(&path, true);
    let floor = part(
        &mut app,
        "Deck",
        Vec3::new(0.0, -10.0, 40.0),
        Vec3::new(10.0, 1.0, 5.0),
    );
    app.history.seal();

    let placed = drop_on(&mut app, &path, floor, Vec3::new(2.0, -9.5, 41.0), Vec3::Y);
    let number = |name: &str| {
        app.world
            .get(placed)
            .unwrap()
            .attribute(name)
            .and_then(Value::as_number)
    };
    assert_eq!(number("Width"), Some(10.0));
    assert_eq!(number("Depth"), Some(5.0));
    assert_eq!(
        number("Height"),
        Some(1.5),
        "the height above the floor stays"
    );
    // Made again at that size, it covers the deck's top, standing on it.
    app.generate_frame();
    let (min, max) = bounds(&app.world, &[placed]).unwrap();
    assert!(((max - min).x - 10.0).abs() < 1e-2, "{min} {max}");
    assert!(((max - min).z - 5.0).abs() < 1e-2, "{min} {max}");
    assert!((min.y + 9.5).abs() < 1e-2, "{min} {max}");
    assert!(
        near(
            (min + max) / 2.0 * Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 40.0)
        ),
        "{min} {max}"
    );
}
