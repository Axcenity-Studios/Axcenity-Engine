//! The Place panel's Furniture: the project's own prefabs and models,
//! whose ghost goes back against a wall as a drop does, and a click puts
//! one where the ghost is.

use axcenity_render::glam::Vec3;
use eframe::egui;

use super::back_to_wall_tests::{AT, bed_prefab, child, floor_and_wall, middle, opened};
use super::place_browser::{Category, Shelf};
use super::place_furniture::furniture;
use super::*;
use crate::asset_browser::{AssetEntry, AssetKind};

fn entry(kind: AssetKind, path: &str) -> AssetEntry {
    AssetEntry {
        kind,
        path: path.to_owned(),
        name: crate::asset_browser::display_name(path),
    }
}

#[test]
fn furniture_lists_the_projects_prefabs_and_models_by_folder_each_once() {
    let listed = furniture(&[
        entry(AssetKind::Model, "assets/models/fixtures/kitchen/Sink.glb"),
        entry(
            AssetKind::Prefab,
            "assets/prefabs/fixtures/kitchen/Sink.prefab.json",
        ),
        entry(
            AssetKind::Model,
            "assets/models/architecture/bedroom/Bed.glb",
        ),
        entry(AssetKind::Prefab, "assets/effects/Sparks.prefab.json"),
        entry(AssetKind::Audio, "assets/audio/Door.ogg"),
        // What a character wears isn't furniture.
        entry(
            AssetKind::Model,
            "assets/characters/human/items/boxer-briefs/BoxerBriefs.glb",
        ),
        entry(AssetKind::Model, "assets/models/Humanoid/Humanoid.glb"),
        entry(AssetKind::Prefab, "assets/prefabs/Character.prefab.json"),
        entry(AssetKind::Prefab, "assets/prefabs/GameMenu.prefab.json"),
    ]);
    let names: Vec<(&str, &str)> = listed
        .iter()
        .map(|item| (item.section, item.label))
        .collect();
    assert_eq!(names, [("Bedroom", "Bed"), ("Kitchen", "Sink")]);
    assert!(
        listed
            .iter()
            .all(|item| item.category == Category::Furniture)
    );
    assert_eq!(
        super::place_furniture::path_of(listed[1].piece),
        Some("assets/prefabs/fixtures/kitchen/Sink.prefab.json"),
        "the prefab, not its model"
    );
}

/// The mouse pointing straight down at `at`.
fn point_at(app: &mut EditorApp, at: Vec3) {
    app.viewport.pointer_ray = Some(axcenity_scene::Ray {
        origin: at + Vec3::Y * 30.0,
        direction: Vec3::NEG_Y,
    });
}

/// The project's bed, listed in the Place panel's Furniture, armed.
fn armed_bed(test: &str) -> EditorApp {
    let mut app = opened(test);
    floor_and_wall(&mut app);
    bed_prefab(&mut app, None, 3.15);
    app.asset_browser.refresh();
    app.refresh_furniture();
    app.place.shelf = Shelf::Category(Category::Furniture);
    let shown = app.place.shown();
    let bed = shown
        .iter()
        .flat_map(|(_, items)| items)
        .find(|item| item.label == "Bed")
        .copied()
        .expect("the project's prefab is listed");
    app.arm_piece(bed.piece);
    app
}

#[test]
fn a_furniture_ghost_goes_back_against_the_wall_and_a_click_puts_it_there() {
    let mut app = armed_bed("furniture-ghost-wall");
    point_at(&mut app, AT + Vec3::X * 8.0);
    app.update_place_ghost();
    let pose = app.placing.as_ref().unwrap().at.clone().expect("a ghost");
    assert!(app.viewport.ghost.ghost().is_some());
    let ctx = egui::Context::default();
    app.place_armed_piece(&ctx);
    let bed = app.selected.expect("what was placed is selected");
    let (min, max) = super::assets::bounds(&app.world, &[bed]).unwrap();
    assert!(
        (max.x - (AT.x + 10.0)).abs() < 0.01,
        "its back on the wall's face: {max}"
    );
    assert!((min.y - AT.y).abs() < 0.01, "on the floor: {min}");
    let head = middle(&app, child(&app, bed, "Headboard"));
    let base = middle(&app, child(&app, bed, "Base"));
    assert!(
        head.x > base.x + 2.0,
        "headboard to the wall: {head} {base}"
    );
    assert!(
        (pose.foot.y as f32 - AT.y).abs() < 0.01 && (pose.yaw.abs() - 90.0).abs() < 0.5,
        "the ghost stood where it went: {pose:?}"
    );
    assert_eq!(app.history.undo_label(), Some("Place Bed"));
    assert!(app.placing.is_some(), "it stays armed for the next");
}

#[test]
fn comma_and_period_turn_a_furniture_ghost_and_it_stays_out_of_the_wall() {
    let mut app = armed_bed("furniture-ghost-turn");
    point_at(&mut app, AT + Vec3::X * 8.0);
    app.update_place_ghost();
    let was = app.placing.as_ref().unwrap().at.clone().unwrap();
    super::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::Period);
    app.update_place_ghost();
    let now = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert!(
        ((now.yaw - was.yaw).rem_euclid(360.0) - 15.0).abs() < 0.5,
        "{was:?} {now:?}"
    );
    let ctx = egui::Context::default();
    app.place_armed_piece(&ctx);
    let bed = app.selected.unwrap();
    let (_, max) = super::assets::bounds(&app.world, &[bed]).unwrap();
    assert!(max.x <= AT.x + 10.0 + 0.01, "not into the wall: {max}");
}

#[test]
fn in_the_open_a_furniture_ghost_faces_the_camera() {
    let mut app = armed_bed("furniture-ghost-open");
    let foot = AT - Vec3::X * 6.0;
    point_at(&mut app, foot);
    app.update_place_ghost();
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    let camera = app.viewport.render_camera().position.as_dvec3();
    let want = super::place_browser::yaw_facing(camera - pose.foot);
    let off = (pose.yaw - want).rem_euclid(360.0);
    assert!(off.min(360.0 - off) <= 7.6, "{pose:?} vs {want}");
}

#[test]
fn a_project_with_no_furniture_of_its_own_says_how_to_get_some_in() {
    let mut app = opened("furniture-none");
    app.refresh_furniture();
    app.place.shelf = Shelf::Category(Category::Furniture);
    assert!(app.place.shown().is_empty());
    let ctx = crate::theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(560.0, 600.0),
        )),
        ..Default::default()
    };
    let output = crate::theme::run(&ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| app.place_pane(ui));
    });
    let texts: Vec<String> = super::tests::drawn_texts(&output)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("This project has no furniture")),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "Import a model…"),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "Save selection as prefab"),
        "{texts:?}"
    );
}

#[test]
fn a_lamp_model_dropped_on_a_nightstand_lights_up_and_undo_takes_its_light_too() {
    use super::bulbs::tests::block;
    let mut app = opened("furniture-lamp");
    let (floor, _) = floor_and_wall(&mut app);
    let lamp = axcenity_assets::Model::from_primitives(vec![
        block(
            Vec3::new(-0.5, 0.0, -0.5),
            Vec3::new(0.5, 2.0, 0.5),
            "Brass",
        ),
        block(Vec3::new(-0.2, 2.3, -0.2), Vec3::new(0.2, 2.7, 0.2), "Bulb"),
        block(
            Vec3::new(-0.5, 2.0, -0.5),
            Vec3::new(0.5, 3.0, 0.5),
            "Shade",
        ),
    ])
    .unwrap();
    app.assets.insert("assets/models/Lamp.glb", lamp);
    let entry = AssetEntry {
        kind: AssetKind::Model,
        path: "assets/models/Lamp.glb".to_owned(),
        name: "Lamp".to_owned(),
    };
    let target = crate::viewport::DropTarget {
        point: AT - Vec3::X * 4.0,
        normal: Vec3::Y,
        part: Some(floor),
        ui: None,
        released: true,
    };
    app.drop_asset(&entry, Some(target));
    let part = app.selected.expect("the lamp is selected");
    let light = app
        .world
        .descendants(part)
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::PointLight)
        .expect("it lights up");
    let mount = axcenity_scene::mount_of(&app.world, app.world.get(light).unwrap()).unwrap();
    let axcenity_scene::Mount::Offset { position, .. } = mount else {
        panic!("it keeps its place in the lamp: {mount:?}");
    };
    assert!(
        (position.y - (AT.y + 2.5)).abs() < 0.01,
        "in its bulb, 2.5 up off the floor: {position}"
    );
    app.undo();
    assert!(
        app.world
            .get(light)
            .and_then(|l| l.parent())
            .is_none_or(|p| p == part)
    );
    assert!(
        app.world.get(part).and_then(|p| p.parent()).is_none(),
        "undo takes it away"
    );
}
