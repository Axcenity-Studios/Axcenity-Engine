//! The Style menu's pictures (`style_pictures.rs`): the building copied
//! into a world of its own in each style, the editor's world untouched,
//! and the style a building has marked.

use axcenity_core::{ClassName, InstanceId, Material, Value, World};

use super::style_pictures::{
    Picture, PreviewAssets, StyleMenu, current_style, draw, sample_house, style_menu, styled_copy,
};
use super::tests::{copy_of_example, inserted};
use super::*;
use axcenity_procedural::floor_plan::STYLES;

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

fn materials(world: &World) -> Vec<Material> {
    world
        .descendants(world.workspace())
        .into_iter()
        .filter_map(|id| match world.get(id)?.property("Material") {
            Some(Value::Material(m)) => Some(*m),
            _ => None,
        })
        .collect()
}

#[test]
fn an_empty_plan_shows_the_styles_on_a_sample_house_that_is_really_built() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    for style in STYLES {
        let (mut world, camera) = styled_copy(&app.world, plan, style).unwrap();
        let problems = axcenity_procedural::Generators::default().update(&mut world, &app.assets);
        assert!(problems.is_empty(), "{}: {problems:?}", style.name);
        let parts = world
            .descendants(world.workspace())
            .into_iter()
            .filter(|&id| world.get(id).unwrap().class().is_base_part())
            .count();
        assert!(parts > 30, "{}: {parts} parts", style.name);
        assert!(camera.position.distance(camera.look_at) > 10.0);
    }
    let (mut brick, _) = styled_copy(&app.world, plan, &STYLES[0]).unwrap();
    axcenity_procedural::Generators::default().update(&mut brick, &app.assets);
    assert_eq!(STYLES[0].name, "Brick Cottage");
    assert!(materials(&brick).contains(&Material::Brick));
    assert!(
        materials(&brick).contains(&Material::Slate),
        "its slate roof"
    );
}

#[test]
fn a_picture_of_your_building_leaves_your_world_as_it_was() {
    let folder = copy_of_example("floor-plans", "style-pictures");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let root = building(&app);
    let before = app.world.descendants(app.world.workspace()).len();
    let name_before = app
        .world
        .get(root)
        .unwrap()
        .property("WallMaterial")
        .cloned();
    let (mut world, _) = styled_copy(&app.world, root, &STYLES[0]).unwrap();
    axcenity_procedural::Generators::default().update(&mut world, &app.assets);
    assert_eq!(app.world.descendants(app.world.workspace()).len(), before);
    assert_eq!(
        app.world
            .get(root)
            .unwrap()
            .property("WallMaterial")
            .cloned(),
        name_before
    );
    // The copy has every level, made again in the style.
    let levels = |w: &World| {
        w.descendants(w.workspace())
            .into_iter()
            .filter(|&id| w.get(id).unwrap().class() == ClassName::FloorPlan)
            .count()
    };
    assert_eq!(levels(&world), levels(&app.world));
    assert!(materials(&world).contains(&Material::Brick));
}

#[test]
fn the_style_a_building_has_is_marked_and_a_change_unmarks_it() {
    let mut app = EditorApp::new(None);
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    let mut world = World::new();
    let house = sample_house(&mut world);
    assert!(world.get(house).is_some());
    assert_eq!(current_style(&app.world, plan), None);
    app.apply_plan_style(plan, &STYLES[2]);
    app.history.seal();
    assert_eq!(current_style(&app.world, plan), Some(2));
    app.change(
        plan,
        Field::Property("WallColor"),
        "Paint".to_owned(),
        vec![crate::properties::Edit::Property(
            "WallColor",
            Value::Color3(axcenity_core::Color3::new(1.0, 0.0, 0.0)),
        )],
    );
    assert_eq!(current_style(&app.world, plan), None);
}

/// Paul (2026-12-25) got "Could not load the model `:runtime/swept786.glb`"
/// over 350 times with the Style menu open: its pictures dropped their
/// generators, and the swept pieces' models with them, before drawing.
/// Every picture, of the sample house and of a real building, is now made
/// with no error, and none reaches the Console. Roof coverings and wall
/// finishes a style uses that the project hasn't got come from the
/// editor's memory, and nothing is written into the project.
#[test]
fn the_style_pictures_leave_no_errors_in_the_console() {
    let folder = copy_of_example("floor-plans", "style-pictures-errors");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let _ = app.assets.take_errors();
    let empty = inserted(&mut app, Insertable::FloorPlan, None);
    let mut pictures = PreviewAssets::new(Some(folder.clone()));
    for root in [building(&app), empty] {
        for style in STYLES {
            let (mut world, camera) = styled_copy(&app.world, root, style).unwrap();
            let (list, errors) = pictures.picture_list(&mut world, camera);
            assert!(!list.items.is_empty(), "{}", style.name);
            assert!(errors.is_empty(), "{}: {errors:?}", style.name);
            // What the Console shows: the editor moves these into it each
            // frame.
            let console = app.assets.take_errors();
            assert!(console.is_empty(), "{}: {console:?}", style.name);
        }
    }
    assert!(
        !folder
            .join("assets/materials/roofing/Slate.material.json")
            .exists(),
        "the pictures write nothing into the project"
    );
}

/// Draws the sample house in every style and the Style menu with those
/// pictures, into `AXCENITY_SNAPSHOTS`, to look at. Nothing without a GPU;
/// a software GPU (the cloud's lavapipe) runs out of memory building the
/// renderer's pipelines, so run it on a real one.
#[test]
fn the_style_menu_shows_each_style_on_the_house() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let examples = copy_of_example("floor-plans", "style-pictures-snapshot");
    let mut app = EditorApp::new(Some(&examples));
    app.generate_frame();
    let root = building(&app);
    let mut textures: Vec<Option<egui::TextureHandle>> = vec![None; STYLES.len()];
    let path = std::path::PathBuf::from(&folder).join("floor-plan-style-menu.png");
    crate::snapshot::snapshot_rendered(
        &path,
        egui::vec2(440.0, 560.0),
        vec![Vec::new(); 2],
        |ui, render_state| {
            if textures[0].is_none() {
                let mut renderer = axcenity_render::TextureRenderer::with_graphics(
                    &render_state.device,
                    &render_state.queue,
                    (super::style_pictures::WIDTH, super::style_pictures::HEIGHT),
                    app.graphics.without_ray_traced_effects(),
                );
                let mut assets = super::style_pictures::PreviewAssets::new(Some(examples.clone()));
                for (index, style) in STYLES.iter().enumerate() {
                    let (mut world, camera) = styled_copy(&app.world, root, style).unwrap();
                    let (list, _) = assets.picture_list(&mut world, camera);
                    let pixels = draw(&mut renderer, &list).unwrap();
                    let size = [
                        super::style_pictures::WIDTH as usize,
                        super::style_pictures::HEIGHT as usize,
                    ];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
                    image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, pixels)
                        .unwrap()
                        .save(std::path::PathBuf::from(&folder).join(format!(
                            "floor-plan-style-{}.png",
                            style.name.to_lowercase().replace(' ', "-")
                        )))
                        .expect("couldn't write the style's picture");
                    textures[index] = Some(ui.ctx().load_texture(
                        style.name,
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            let menu = StyleMenu {
                pictures: textures
                    .iter()
                    .map(|t| t.clone().map_or(Picture::Failed, Picture::Ready))
                    .collect(),
                current: Some(1),
                has_walls: true,
            };
            egui::CentralPanel::default().show(ui, |ui| {
                style_menu(ui, &menu);
            });
        },
    );
}

#[test]
fn the_pictures_show_each_styles_materials_without_adding_them_to_the_project() {
    let folder = copy_of_example("part", "style-pictures-materials");
    let mut app = EditorApp::new(Some(&folder));
    let plan = inserted(&mut app, Insertable::FloorPlan, None);
    // A new plan's white painted trim is added as it's inserted
    // (`floor_plans::NEW_TRIM`); the pictures must add nothing more.
    let files = |folder: &std::path::Path| {
        let mut found = Vec::new();
        let mut todo = vec![
            folder.join("assets/materials"),
            folder.join("assets/textures"),
        ];
        while let Some(dir) = todo.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    todo.push(path);
                } else {
                    found.push(path);
                }
            }
        }
        found.sort();
        found
    };
    let before = files(&folder);
    let mut assets = super::style_pictures::PreviewAssets::new(Some(folder.clone()));
    for style in STYLES {
        let (mut world, camera) = styled_copy(&app.world, plan, style).unwrap();
        let (list, _) = assets.picture_list(&mut world, camera);
        assert!(!list.items.is_empty(), "{}", style.name);
        // Every material file its parts are drawn with reads: the
        // style's own, its roof's covering and its walls' finishes.
        let mut used: Vec<String> = Vec::new();
        for id in world.descendants(world.workspace()) {
            if let Some(Value::String(path)) = world.get(id).unwrap().property("MaterialVariant")
                && !path.is_empty()
                && !used.contains(path)
            {
                used.push(path.clone());
            }
        }
        assert!(
            used.iter().any(|p| p.contains("/roofing/")),
            "{}: no roof covering in {used:?}",
            style.name
        );
        for path in &used {
            assert!(
                assets.assets().material(path).is_some(),
                "{}: {path} isn't there to draw",
                style.name
            );
        }
        // The sample house has a front door and a porch over it.
        let named = |name: &str| {
            world
                .descendants(world.workspace())
                .into_iter()
                .any(|id| world.get(id).unwrap().name() == name)
        };
        assert!(named("Leaf"), "{}: no door leaf", style.name);
        assert!(
            world
                .descendants(world.workspace())
                .into_iter()
                .any(|id| world.get(id).unwrap().class() == ClassName::PlanPorch),
            "{}",
            style.name
        );
    }
    // Nothing more was written into the project.
    assert_eq!(files(&folder), before);
}
