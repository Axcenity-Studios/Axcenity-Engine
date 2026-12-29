//! Quick Building's houses (`quick_houses.rs`): each a whole floor plan
//! house in its style, and pictures of each from the street.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_procedural::floor_plan::{OpeningKind, Plan};

use super::quick_houses::{HOUSES, on_a_lawn, street_camera};
use super::style_pictures::{PreviewAssets, draw, styled_copy};
use super::tests::copy_of_example;

/// `house` made in a world of its own, in its Workspace.
fn made(index: usize) -> (World, InstanceId) {
    let mut world = World::new();
    let plan = HOUSES[index].make(&mut world, Vector3::new(0.0, 0.0, 0.0));
    let workspace = world.workspace();
    world.set_parent(plan, Some(workspace)).unwrap();
    (world, plan)
}

/// Every plan of the house: the ground floor's and each level's.
fn levels(world: &World, root: InstanceId) -> Vec<Plan> {
    std::iter::once(root)
        .chain(world.descendants(root))
        .filter_map(|id| Plan::of(world, id))
        .collect()
}

#[test]
fn every_house_has_doors_front_and_back_windows_rooms_and_one_roof_on_top() {
    for (index, house) in HOUSES.iter().enumerate() {
        let (world, root) = made(index);
        let plans = levels(&world, root);
        let ground = &plans[0];
        let doors = ground
            .openings
            .iter()
            .filter(|o| o.kind == OpeningKind::Door)
            .count();
        assert!(doors >= 2, "{}: a front and a back door", house.name);
        for plan in &plans {
            assert!(plan.walls.len() >= 4, "{}", house.name);
            assert!(!plan.rooms.is_empty(), "{}: rooms", house.name);
            assert!(
                plan.openings.iter().any(|o| o.kind == OpeningKind::Window),
                "{}: windows on every level",
                house.name
            );
        }
        let roofs: Vec<InstanceId> = world
            .descendants(root)
            .into_iter()
            .filter(|&id| world.get(id).unwrap().class() == ClassName::PlanRoof)
            .collect();
        assert_eq!(roofs.len(), 1, "{}: one roof", house.name);
        let top = world.get(roofs[0]).unwrap().parent().unwrap();
        assert!(
            world
                .descendants(top)
                .iter()
                .all(|&id| world.get(id).unwrap().class() != ClassName::FloorPlan),
            "{}: its roof is on its top level",
            house.name
        );
        if plans.len() > 1 {
            assert!(
                world
                    .descendants(root)
                    .iter()
                    .any(|&id| world.get(id).unwrap().class() == ClassName::PlanStair),
                "{}: stairs up",
                house.name
            );
        }
    }
}

#[test]
fn every_house_is_in_its_style_and_named_for_it() {
    for (index, house) in HOUSES.iter().enumerate() {
        let (world, root) = made(index);
        let instance = world.get(root).unwrap();
        assert_eq!(instance.name(), house.name);
        let style = super::style_pictures::current_style(&world, root)
            .map(|style| axcenity_procedural::floor_plan::STYLES[style].name);
        assert_eq!(style, Some(house.style().name), "{}", house.name);
        assert!(
            matches!(instance.property("Position"), Some(Value::Vector3(at)) if at.y == house.floor_up)
        );
    }
}

#[test]
fn every_house_is_made_without_errors() {
    let folder = copy_of_example("floor-plans", "quick-houses-made");
    let mut assets = PreviewAssets::new(Some(folder));
    for (index, house) in HOUSES.iter().enumerate() {
        let (mut copy, _) = on_a_lawn(index);
        let camera = street_camera(&copy, (960, 600));
        let (list, errors) = assets.picture_list(&mut copy, camera);
        assert!(!list.items.is_empty(), "{}", house.name);
        assert!(errors.is_empty(), "{}: {errors:?}", house.name);
    }
}

/// Each house from the street, in daylight, into `AXCENITY_SNAPSHOTS` as
/// `quick-house-<name>.png`. Nothing without a GPU.
#[test]
#[ignore]
fn quick_house_pictures() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let only = std::env::var("QUICK_HOUSE").ok();
    let project = copy_of_example("floor-plans", "quick-house-pictures");
    let size = (960, 600);
    let mut drawn = false;
    crate::snapshot::snapshot_rendered(
        &folder.join("quick-house-sheet.png"),
        eframe::egui::vec2(200.0, 100.0),
        vec![Vec::new()],
        |_ui, render_state| {
            if drawn {
                return;
            }
            drawn = true;
            // QUICK_HOUSE_CHECK, to find what draws a faint patch: "still"
            // draws 60 frames from one still camera, "no-taa" with no
            // temporal anti-aliasing, "no-ssr" with no screen reflections.
            let check = std::env::var("QUICK_HOUSE_CHECK").unwrap_or_default();
            let mut graphics =
                axcenity_render::GraphicsSettings::default().without_ray_traced_effects();
            match check.as_str() {
                "no-taa" => {
                    graphics.anti_aliasing = Some(axcenity_render::AntiAliasing::Fxaa);
                }
                "no-ssr" => graphics.screen_space_reflections = Some(false),
                _ => {}
            }
            let mut renderer = axcenity_render::TextureRenderer::with_graphics(
                &render_state.device,
                &render_state.queue,
                size,
                graphics,
            );
            let mut assets = PreviewAssets::new(Some(project.clone()));
            for (index, house) in HOUSES.iter().enumerate() {
                let slug = house.name.to_lowercase().replace(' ', "-");
                if only.as_deref().is_some_and(|only| only != slug) {
                    continue;
                }
                let (mut copy, _) = on_a_lawn(index);
                let camera = street_camera(&copy, size);
                let (list, errors) = assets.picture_list(&mut copy, camera);
                assert!(errors.is_empty(), "{}: {errors:?}", house.name);
                let pixels = if check == "still" {
                    for _ in 0..60 {
                        renderer.render(&list).unwrap();
                    }
                    renderer.read_pixels()
                } else {
                    draw(&mut renderer, &list).unwrap()
                };
                image::RgbaImage::from_raw(size.0, size.1, pixels)
                    .unwrap()
                    .save(folder.join(format!("quick-house-{slug}{check}.png")))
                    .expect("couldn't write the house's picture");
                eprintln!("drew {}", house.name);
            }
        },
    );
}

/// Style on a two-storey house sets no plinth on its upper level: it
/// stands on the walls below, so a plinth there was a band of brick round
/// the house at the floor (the architecture thread, 2026-12-29).
#[test]
fn a_style_gives_an_upper_level_no_plinth() {
    let folder = copy_of_example("floor-plans", "quick-houses-style-levels");
    let mut app = super::EditorApp::new(Some(&folder));
    let index = HOUSES
        .iter()
        .position(|h| h.name == "Classic House")
        .unwrap();
    let root = HOUSES[index].make(&mut app.world, Vector3::new(0.0, 0.0, 0.0));
    let workspace = app.world.workspace();
    app.world.set_parent(root, Some(workspace)).unwrap();
    let level = app
        .world
        .descendants(root)
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::FloorPlan)
        .unwrap();
    // As an older editor left it: a plinth on the level too.
    app.world
        .set_property(level, "PlinthHeight", Value::Number(2.5))
        .unwrap();
    let classic = axcenity_procedural::floor_plan::STYLES
        .iter()
        .find(|s| s.name == "Classic")
        .unwrap();
    let brick = axcenity_procedural::floor_plan::STYLES
        .iter()
        .find(|s| s.name == "Brick Cottage")
        .unwrap();
    for style in [brick, classic] {
        app.apply_plan_style(level, style);
        let plan = Plan::of(&app.world, level).unwrap();
        assert!(plan.settings.plinth.is_none(), "{}", style.name);
        assert!(plan.settings.foundation.is_none(), "{}", style.name);
        let ground = Plan::of(&app.world, root).unwrap();
        assert!(ground.settings.plinth.is_some(), "{}", style.name);
    }
    // And the Style menu's picture of it.
    let (copy, _) = styled_copy(&app.world, root, classic).unwrap();
    let copied = copy
        .descendants(copy.workspace())
        .into_iter()
        .filter(|&id| copy.get(id).unwrap().class() == ClassName::FloorPlan)
        .filter_map(|id| Plan::of(&copy, id))
        .filter(|plan| plan.on_walls_below)
        .count();
    assert_eq!(copied, 1);
    for id in copy.descendants(copy.workspace()) {
        if let Some(plan) = Plan::of(&copy, id).filter(|plan| plan.on_walls_below) {
            assert!(plan.settings.plinth.is_none());
        }
    }
}

/// A character walks from the lawn up the porch steps and in through
/// each house's front door (left open), onto its floor: the door is full
/// height and the deck is at the floor, its steps down to the grass.
#[test]
fn a_character_walks_from_the_lawn_in_through_each_front_door() {
    use axcenity_character::{Controllers, MoveInput};
    for (index, house) in HOUSES.iter().enumerate() {
        let (mut world, root) = on_a_lawn(index);
        let plan = Plan::of(&world, root).unwrap();
        let depth = plan
            .walls
            .iter()
            .flat_map(|wall| [wall.start.y, wall.end.y])
            .fold(0.0_f32, f32::max);
        // The front door: the door on the front wall (along Y = depth).
        let door = plan
            .openings
            .iter()
            .find(|opening| {
                opening.kind == OpeningKind::Door
                    && opening
                        .wall
                        .and_then(|wall| plan.walls.iter().find(|w| w.id == wall))
                        .is_some_and(|wall| wall.start.y == depth && wall.end.y == depth)
            })
            .unwrap_or_else(|| panic!("{}: a front door", house.name));
        world
            .set_property(door.id, "IsOpen", Value::Bool(true))
            .unwrap();
        let front = plan
            .walls
            .iter()
            .find(|wall| Some(wall.id) == door.wall)
            .unwrap();
        let x = front.start.x + (front.end.x - front.start.x).signum() * door.offset;
        let assets = axcenity_assets::Assets::default();
        let mut generators = axcenity_procedural::Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{}: {problems:?}", house.name);
        // Swung all the way open, as Play swings it.
        generators.swing_doors(&mut world, 10.0);
        let workspace = world.workspace();
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(workspace)).unwrap();
        let body = world.create(ClassName::Part).unwrap();
        world.set_parent(body, Some(model)).unwrap();
        world.set_name(body, "Body").unwrap();
        world
            .set_property(body, "Size", Value::Vector3(Vector3::new(1.6, 2.0, 1.6)))
            .unwrap();
        // On the grass in front of the porch, facing the door.
        let start = depth + 16.0;
        world
            .set_property(
                body,
                "Position",
                Value::Vector3(Vector3::new(x, 1.0, start)),
            )
            .unwrap();
        let controller = world.create(ClassName::ThirdPersonController).unwrap();
        world.set_parent(controller, Some(model)).unwrap();
        let mut controllers = Controllers::default();
        // Towards the camera's front: -Z, into the house.
        let input = MoveInput {
            forward: true,
            ..MoveInput::default()
        };
        let mut at = Vector3::new(x, 1.0, start);
        for _ in 0..600 {
            controllers.step(&mut world, &assets, input, 1.0 / 60.0);
            at = world
                .get(body)
                .unwrap()
                .property("Position")
                .unwrap()
                .as_vector3()
                .unwrap();
            if at.z < depth - 4.0 {
                break;
            }
        }
        assert!(
            at.z < depth - 4.0,
            "{}: stopped at {at:?}, the front wall at Z {depth}",
            house.name
        );
        let floor = house.floor_up;
        assert!(
            (at.y - (floor + 1.0)).abs() < 0.3,
            "{}: inside at {at:?}, its floor at {floor}",
            house.name
        );
    }
}

#[test]
fn a_house_is_turned_to_face_the_camera_a_quarter_turn_at_a_time() {
    use super::quick_house_menu::front_towards;
    use axcenity_render::glam::Vec3;
    assert_eq!(front_towards(Vec3::new(0.0, 3.0, 10.0)), 0.0);
    assert_eq!(front_towards(Vec3::new(10.0, 3.0, 2.0)), 90.0);
    assert_eq!(front_towards(Vec3::new(-10.0, 3.0, -2.0)), -90.0);
    assert_eq!(front_towards(Vec3::new(1.0, 3.0, -10.0)), 180.0);
    assert_eq!(front_towards(Vec3::new(-1.0, 3.0, -10.0)), 180.0);
}

/// Quick Building's house goes in front of the camera, its front door
/// towards it, selected and named for it, in one undo step that takes it
/// all away again, levels and all.
#[test]
fn picking_a_house_puts_it_in_front_of_the_camera_in_one_undo_step() {
    let folder = copy_of_example("floor-plans", "quick-house-insert");
    let mut app = super::EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    // (The example's own house makes its parts when the frame's
    // generators run, so only the Workspace's own children are counted.)
    let children = |app: &super::EditorApp| app.world.get(workspace).unwrap().children().len();
    let before = children(&app);
    let index = HOUSES.iter().position(|h| h.name == "Farmhouse").unwrap();
    app.insert_quick_house(index);
    let root = app.selected.expect("the new house is selected");
    let house = app.world.get(root).unwrap();
    assert_eq!(house.name(), "Farmhouse");
    assert_eq!(house.parent(), Some(workspace));
    assert_eq!(app.history.undo_label(), Some("Insert Farmhouse"));
    assert_eq!(
        super::style_pictures::current_style(&app.world, root),
        super::style_pictures::current_style(&made(index).0, made(index).1),
    );
    // Its front door is the side nearest the camera.
    let plan = Plan::of(&app.world, root).unwrap();
    let eye = app.viewport.fly_camera().position;
    let (width, depth) = HOUSES[index].size();
    let front = plan.to_world(axcenity_render::glam::Vec2::new(width / 2.0, depth), 0.0);
    let back = plan.to_world(axcenity_render::glam::Vec2::new(width / 2.0, 0.0), 0.0);
    assert!(
        front.distance(eye) < back.distance(eye),
        "{front} {back} {eye}"
    );
    app.undo();
    assert!(app.world.get(root).is_none_or(|i| i.parent().is_none()));
    assert_eq!(children(&app), before);
}

/// With `AXCENITY_SNAPSHOTS`, Quick Building's menu open with every
/// house's picture (`quick-building-menu.png`), and the Farmhouse just
/// put in a project, seen from the editor's camera after it
/// (`quick-building-placed.png`). Nothing without a GPU.
#[test]
#[ignore]
fn quick_building_menu_pictures() {
    use super::style_pictures::{HEIGHT, Picture, WIDTH};
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let project = copy_of_example("floor-plans", "quick-building-menu");
    let mut pictures: Option<Vec<Picture>> = None;
    crate::snapshot::snapshot_rendered(
        &folder.join("quick-building-menu.png"),
        eframe::egui::vec2(436.0, 560.0),
        vec![Vec::new(), Vec::new()],
        |ui, render_state| {
            let pictures = pictures.get_or_insert_with(|| {
                let mut renderer = axcenity_render::TextureRenderer::with_graphics(
                    &render_state.device,
                    &render_state.queue,
                    (WIDTH, HEIGHT),
                    axcenity_render::GraphicsSettings::default().without_ray_traced_effects(),
                );
                let mut assets = PreviewAssets::new(Some(project.clone()));
                (0..HOUSES.len())
                    .map(|index| {
                        let (mut world, _) = on_a_lawn(index);
                        let camera = street_camera(&world, (WIDTH, HEIGHT));
                        let (list, _) = assets.picture_list(&mut world, camera);
                        let pixels = draw(&mut renderer, &list).unwrap();
                        let image = eframe::egui::ColorImage::from_rgba_unmultiplied(
                            [WIDTH as usize, HEIGHT as usize],
                            &pixels,
                        );
                        Picture::Ready(ui.ctx().load_texture(
                            format!("house {index}"),
                            image,
                            eframe::egui::TextureOptions::LINEAR,
                        ))
                    })
                    .collect()
            });
            eframe::egui::Frame::popup(ui.style()).show(ui, |ui| {
                super::quick_house_menu::quick_menu(ui, pictures, false);
            });
        },
    );
    let size = (960, 600);
    let mut drawn = false;
    crate::snapshot::snapshot_rendered(
        &folder.join("quick-building-placed-sheet.png"),
        eframe::egui::vec2(200.0, 100.0),
        vec![Vec::new()],
        |_ui, render_state| {
            if drawn {
                return;
            }
            drawn = true;
            let mut app = super::EditorApp::new(Some(&project));
            // The sample's own house stands where the view looks: gone
            // first, as someone would delete it to put another there.
            let workspace = app.world.workspace();
            let old = app.world.get(workspace).unwrap().children().iter().copied();
            let old: Vec<InstanceId> = old
                .filter(|&c| app.world.get(c).unwrap().name() == "House")
                .collect();
            for id in old {
                app.delete(id);
            }
            let index = HOUSES.iter().position(|h| h.name == "Farmhouse").unwrap();
            app.insert_quick_house(index);
            let camera = app.viewport.render_camera();
            let mut renderer = axcenity_render::TextureRenderer::with_graphics(
                &render_state.device,
                &render_state.queue,
                size,
                axcenity_render::GraphicsSettings::default().without_ray_traced_effects(),
            );
            let mut assets = PreviewAssets::new(Some(project.clone()));
            let (list, errors) = assets.picture_list(&mut app.world, camera);
            assert!(errors.is_empty(), "{errors:?}");
            let pixels = draw(&mut renderer, &list).unwrap();
            image::RgbaImage::from_raw(size.0, size.1, pixels)
                .unwrap()
                .save(folder.join("quick-building-placed.png"))
                .expect("couldn't write the picture");
        },
    );
}

/// What a house makes when it's put in a project after another one there
/// is deleted, and when it's made alone, are the same: as many gutters
/// and downspouts, in the same colours (the coordinator saw brown ones
/// on a placed Farmhouse; they were the sample's own house, which stood
/// on the same spot).
#[test]
fn a_house_placed_where_another_was_deleted_is_made_as_on_its_own() {
    let folder = copy_of_example("floor-plans", "quick-house-replace");
    let mut app = super::EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let old = app
        .world
        .get(workspace)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&c| app.world.get(c).unwrap().name() == "House")
        .expect("the sample has a house");
    app.delete(old);
    let index = HOUSES.iter().position(|h| h.name == "Farmhouse").unwrap();
    app.insert_quick_house(index);
    let placed = app.selected.unwrap();
    app.generate_frame();
    let (mut alone, root) = made(index);
    let assets = PreviewAssets::new(Some(folder.clone()));
    axcenity_procedural::Generators::default().update(&mut alone, assets.assets());
    let edges = |world: &World, root: InstanceId| {
        let mut found: Vec<(String, String)> = world
            .descendants(root)
            .into_iter()
            .filter_map(|id| world.get(id))
            .filter(|part| matches!(part.name(), "Gutter" | "Downspout"))
            .map(|part| {
                (
                    part.name().to_owned(),
                    format!("{:?}", part.property("Color")),
                )
            })
            .collect();
        found.sort();
        found
    };
    let (here, there) = (edges(&app.world, placed), edges(&alone, root));
    assert!(!here.is_empty());
    assert_eq!(here, there);
}
