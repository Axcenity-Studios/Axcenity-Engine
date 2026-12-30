use super::*;

#[test]
fn the_target_follows_the_selection_and_falls_back_to_the_first_terrain() {
    let mut world = World::new();
    let make = |world: &mut World| {
        let id = world.create(ClassName::Terrain).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        id
    };
    let a = make(&mut world);
    let b = make(&mut world);
    let layer = world.create(ClassName::TerrainLayer).unwrap();
    world.set_parent(layer, Some(b)).unwrap();
    let mut studio = TerrainStudio::default();
    assert_eq!(studio.resolve_target(&world, None), Some(a));
    // Selecting a layer edits its terrain, and it stays picked after.
    assert_eq!(studio.resolve_target(&world, Some(layer)), Some(b));
    assert_eq!(studio.resolve_target(&world, None), Some(b));
    world.destroy(b).unwrap();
    assert_eq!(studio.resolve_target(&world, None), Some(a));
}

#[test]
fn only_sculpting_and_painting_tools_brush_the_viewport() {
    let brushes: Vec<TerrainTool> = TerrainTool::all().filter(|t| t.is_brush()).collect();
    assert_eq!(brushes.len(), 14);
    assert!(!TerrainTool::Generate.is_brush());
    let keys: Vec<_> = TerrainTool::all().filter_map(TerrainTool::key).collect();
    let mut unique = keys.clone();
    unique.dedup();
    assert_eq!(keys, unique);
}

#[test]
fn the_panel_draws_with_and_without_a_terrain() {
    let ctx = crate::theme::test_context();
    let mut world = World::new();
    let mut studio = TerrainStudio::default();
    let draw = |studio: &mut TerrainStudio, world: &World| {
        let mut actions = Vec::new();
        let _ = crate::theme::run(&ctx, Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                actions = studio.show(
                    ui,
                    &StudioContext {
                        world,
                        selected: None,
                        editing: true,
                        time: 0.0,
                        textures: &[],
                        pictures: &HashMap::new(),
                        world_presets: &[],
                        area_holds: None,
                    },
                );
            });
        });
        actions
    };
    assert!(draw(&mut studio, &world).is_empty());
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    let layer = world.create(ClassName::TerrainLayer).unwrap();
    world.set_parent(layer, Some(terrain)).unwrap();
    studio.open_layer = Some(layer);
    for tool in TerrainTool::all() {
        studio.tool = Some(tool);
        draw(&mut studio, &world);
    }
}

/// With `AXCENITY_SNAPSHOTS` set, saves the panel with each of a few
/// tools picked, to look at.
#[test]
fn the_panel_snapshots_with_its_main_tools() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    for preset in layers_for(Preset::MountainRange) {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        for (name, value) in preset.properties(128.0) {
            world.set_property(layer, name, value).unwrap();
        }
        world.set_name(layer, preset.name).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
    }
    // A painted grass type, as the Grass brush adds them.
    let lawn = world.create(ClassName::GrassLayer).unwrap();
    world.set_name(lawn, "Lawn").unwrap();
    world
        .set_property(lawn, "PaintSlot", Value::Number(1.0))
        .unwrap();
    world.set_parent(lawn, Some(terrain)).unwrap();
    // Each tab wide (the tools' names shown) and in a 260-point column.
    let mut shots = vec![
        (None, "terrain-none.png".to_owned(), 340.0),
        (
            Some(TerrainTool::Grass),
            "terrain-grass.png".to_owned(),
            340.0,
        ),
        (
            Some(TerrainTool::Grass),
            "terrain-grass-narrow.png".to_owned(),
            280.0,
        ),
        (
            Some(TerrainTool::Erode),
            "terrain-erode.png".to_owned(),
            340.0,
        ),
        // Short settings, so the Terrain tab's Water and data show.
        (
            Some(TerrainTool::Masks),
            "terrain-tab-terrain-masks.png".to_owned(),
            340.0,
        ),
    ];
    for (tool, tab) in [
        (TerrainTool::Raise, "sculpt"),
        (TerrainTool::Paint, "materials"),
        (TerrainTool::Generate, "terrain"),
    ] {
        shots.push((Some(tool), format!("terrain-tab-{tab}-wide.png"), 520.0));
        shots.push((Some(tool), format!("terrain-tab-{tab}-narrow.png"), 280.0));
    }
    for (tool, file, width) in shots {
        let mut studio = TerrainStudio::default();
        studio.pick(tool);
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(&folder).join(file),
            egui::vec2(width, 900.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::Panel::right("terrain")
                    .default_size(width - 20.0)
                    .show(ui, |ui| {
                        studio.show(
                            ui,
                            &StudioContext {
                                world: &world,
                                selected: None,
                                editing: true,
                                time: 0.0,
                                textures: &[],
                                pictures: &HashMap::new(),
                                world_presets: &[],
                                area_holds: None,
                            },
                        );
                    });
            },
        );
    }
}

/// With `AXCENITY_SNAPSHOTS` set, saves an open layer and the menu its
/// texture pickers show, to look at.
#[test]
fn an_open_layer_and_its_texture_menu_snapshot() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    let mut first = None;
    for preset in layers_for(Preset::MountainRange) {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        for (name, value) in preset.properties(128.0) {
            world.set_property(layer, name, value).unwrap();
        }
        world.set_name(layer, preset.name).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        first.get_or_insert(layer);
    }
    // A layer with a roughness map, whose slider then scales it.
    world
        .set_property(
            first.unwrap(),
            "RoughnessMap",
            Value::String("assets/textures/Ground108/Ground108_Roughness.jpg".into()),
        )
        .unwrap();
    let pick = |kind, path: &str| TexturePick {
        entry: AssetEntry {
            kind,
            path: path.to_owned(),
            name: crate::asset_browser::display_name(path),
        },
        thumbnail: None,
    };
    let textures = [
        pick(
            AssetKind::TextureSet,
            "assets/textures/Grass001/Grass001.texture.json",
        ),
        pick(
            AssetKind::TextureSet,
            "assets/textures/Ground108/Ground108.texture.json",
        ),
        pick(AssetKind::Texture, "assets/textures/checker.png"),
    ];
    let mut studio = TerrainStudio {
        open_layer: first,
        ..TerrainStudio::default()
    };
    crate::snapshot::snapshot(
        &folder.join("terrain-layer.png"),
        egui::vec2(300.0, 900.0),
        vec![Vec::new(); 3],
        |ui| {
            egui::Panel::right("terrain")
                .default_size(280.0)
                .show(ui, |ui| {
                    studio.show(
                        ui,
                        &StudioContext {
                            world: &world,
                            selected: None,
                            editing: true,
                            time: 0.0,
                            textures: &textures,
                            pictures: &HashMap::new(),
                            world_presets: &[],
                            area_holds: None,
                        },
                    );
                });
        },
    );
    let sets: Vec<&TexturePick> = textures.iter().take(2).collect();
    let mut search = String::new();
    crate::snapshot::snapshot(
        &folder.join("terrain-texture-menu.png"),
        egui::vec2(280.0, 160.0),
        vec![Vec::new(); 3],
        |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = layers::texture_menu(ui, &sets, &mut search, "None");
            });
        },
    );
}

/// The panel shows the step and the held tool's name over its options,
/// but not the steps or a row of tools: those are in the Scene View's bar
/// only (2026-12-29: everything was in both, "too many places to look").
#[test]
fn the_panel_is_the_held_tools_options_without_a_second_row_of_tools() {
    let (world, _) = layered_terrain();
    let ctx = crate::theme::test_context();
    let mut studio = TerrainStudio::default();
    studio.pick(Some(TerrainTool::Smooth));
    let mut texts = Vec::new();
    for _ in 0..2 {
        texts = frame(&ctx, &world, None, &mut studio, 600.0, Vec::new());
    }
    let count = |name: &str| texts.iter().filter(|(t, _)| t.ends_with(name)).count();
    assert_eq!(count(" Land"), 1, "the step, once: {texts:?}");
    assert_eq!(count("Smooth"), 1, "the held tool's name");
    for other in ["Raise / Lower", "Holes", "Generate", " Ground", " Water"] {
        assert_eq!(count(other), 0, "{other} isn't in the panel");
    }
    assert!(count("Strength") > 0, "its options");
}

/// The texts drawn by the panel at 260 points wide with `selected`.
fn texts_drawn(
    world: &World,
    selected: Option<InstanceId>,
    studio: &mut TerrainStudio,
) -> Vec<String> {
    let ctx = crate::theme::test_context();
    let mut texts = Vec::new();
    for _ in 0..2 {
        texts = frame(&ctx, world, selected, studio, 260.0, Vec::new());
    }
    texts.into_iter().map(|(text, _)| text).collect()
}

/// Draws the panel `width` points wide (and very tall, so nothing scrolls)
/// with `events`, and returns the texts drawn and where.
fn frame(
    ctx: &egui::Context,
    world: &World,
    selected: Option<InstanceId>,
    studio: &mut TerrainStudio,
    width: f32,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Rect)> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, 2400.0),
        )),
        events,
        ..Default::default()
    };
    let output = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            studio.show(
                ui,
                &StudioContext {
                    world,
                    selected,
                    editing: true,
                    time: 0.0,
                    textures: &[],
                    pictures: &HashMap::new(),
                    world_presets: &[],
                    area_holds: None,
                },
            );
        });
    });
    fn walk(shape: &egui::Shape, found: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => found.push((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut found);
    }
    found
}

#[test]
fn a_selected_biome_shows_its_settings_and_paint_and_its_rules_say_where_they_are() {
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    for name in ["Grass", "Forest Floor"] {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        world.set_name(layer, name).unwrap();
    }
    let biome = world.create(ClassName::Biome).unwrap();
    world.set_parent(biome, Some(terrain)).unwrap();
    world.set_name(biome, "Lowland Forest").unwrap();
    world
        .set_property(biome, "GroundLayer", Value::String("Forest Floor".into()))
        .unwrap();
    let rule = world.create(ClassName::ScatterRule).unwrap();
    world.set_parent(rule, Some(biome)).unwrap();
    world.set_name(rule, "Trees").unwrap();
    let mut studio = TerrainStudio::default();
    let found = texts_drawn(&world, Some(biome), &mut studio);
    for text in [
        "Biomes",
        "Lowland Forest",
        "Paint this biome",
        "1. Trees (in Lowland Forest)",
    ] {
        assert!(
            found.iter().any(|t| t.contains(text)),
            "{text} in {found:?}"
        );
    }
    assert!(
        found
            .iter()
            .any(|t| t.contains("Forest Floor · any height · 1 rule")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|t| t.contains("Add rule to Lowland Forest"))
    );
    assert_eq!(studio.target, Some(terrain), "a biome selects its terrain");
}

/// A terrain with the mountain range's layers, for the tab tests.
fn layered_terrain() -> (World, InstanceId) {
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    // Not "Terrain", which the target picker would show above the tabs.
    world.set_name(terrain, "Island").unwrap();
    for preset in layers_for(Preset::MountainRange) {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_name(layer, preset.name).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
    }
    (world, terrain)
}

#[test]
fn each_tool_is_on_exactly_one_tab() {
    for tool in TerrainTool::all() {
        let tabs: Vec<StudioTab> = StudioTab::ALL
            .into_iter()
            .filter(|tab| tab.tools().contains(&tool))
            .collect();
        assert_eq!(tabs, vec![StudioTab::of(tool)], "{tool:?}");
    }
    let on_tabs: usize = StudioTab::ALL.iter().map(|tab| tab.tools().len()).sum();
    assert_eq!(on_tabs, TerrainTool::all().count());
    assert_eq!(StudioTab::of(TerrainTool::Holes), StudioTab::Land);
    assert_eq!(StudioTab::of(TerrainTool::Masks), StudioTab::Land);
    assert_eq!(StudioTab::of(TerrainTool::Paint), StudioTab::Ground);
    assert_eq!(StudioTab::of(TerrainTool::Grass), StudioTab::Plants);
    assert_eq!(StudioTab::of(TerrainTool::River), StudioTab::Water);
    // A new landscape comes first, before the brushes that shape it.
    assert_eq!(StudioTab::Land.tools()[0], TerrainTool::Generate);
    let numbers: Vec<usize> = StudioTab::ALL.iter().map(|s| s.number()).collect();
    assert_eq!(numbers, [1, 2, 3, 4]);
}

#[test]
fn a_picked_tool_shows_its_tab_and_a_tab_puts_the_tool_down() {
    let mut studio = TerrainStudio::default();
    assert_eq!(studio.tab(), StudioTab::Land);
    // No tool held: switching steps picks nothing.
    studio.switch_tab(StudioTab::Water);
    assert_eq!((studio.tab(), studio.tool), (StudioTab::Water, None));
    studio.pick(Some(TerrainTool::Auto));
    studio.pick(Some(TerrainTool::Paint));
    assert_eq!(studio.tab(), StudioTab::Ground);
    studio.pick(Some(TerrainTool::Flatten));
    assert_eq!(studio.tab(), StudioTab::Land);
    // With a tool held, a step is shown with the tool put down, so its own
    // buttons show (2026-12-29 beginner's pass).
    studio.switch_tab(StudioTab::Ground);
    assert_eq!((studio.tab(), studio.tool), (StudioTab::Ground, None));
    // Its own step again keeps the tool.
    studio.pick(Some(TerrainTool::Flatten));
    studio.switch_tab(StudioTab::Land);
    assert_eq!(studio.tool, Some(TerrainTool::Flatten));
    // Putting the tool down keeps its step.
    studio.pick(None);
    assert_eq!((studio.tab(), studio.tool), (StudioTab::Land, None));
    // A tool set directly shows its step at once.
    let (world, _) = layered_terrain();
    studio.tool = Some(TerrainTool::River);
    assert_eq!(studio.tab(), StudioTab::Water);
    texts_drawn(&world, None, &mut studio);
    studio.switch_tab(StudioTab::Plants);
    assert_eq!((studio.tab(), studio.tool), (StudioTab::Plants, None));
}

#[test]
fn each_section_is_drawn_under_its_tab_only() {
    let (world, _) = layered_terrain();
    // Each step's own sections' titles (and Layers' buttons).

    let sections: [(StudioTab, &[&str]); 4] = [
        (StudioTab::Land, &["Tiles", "Terrain data"]),
        (StudioTab::Ground, &["Add layer", "Clear painted"]),
        (
            StudioTab::Plants,
            &[
                "Plant a tree or bush",
                "Plants already there",
                "Remove an area",
                "Plant automatically",
            ],
        ),
        (
            StudioTab::Water,
            &[
                "Add water",
                "Fill the low ground",
                "Draw a river",
                "Water already there",
                "How the water looks",
                "Roads are in Transport",
            ],
        ),
    ];
    for (tab, own) in sections {
        let mut studio = TerrainStudio::default();
        studio.switch_tab(tab);
        let ctx = crate::theme::test_context();
        let mut texts = Vec::new();
        for _ in 0..2 {
            texts = frame(&ctx, &world, None, &mut studio, 600.0, Vec::new());
        }
        let drawn = |name: &str| texts.iter().any(|(text, _)| text.contains(name));
        for (other, names) in sections {
            for name in names {
                assert_eq!(drawn(name), other == tab, "{name} on {tab:?}");
            }
        }
        assert!(own.iter().all(|name| drawn(name)));
        // The view is on every tab.
        assert!(drawn("Slope"), "View on {tab:?}");
    }
}

#[test]
fn a_tools_settings_are_under_its_tab() {
    let (world, _) = layered_terrain();
    for (tool, setting) in [
        (TerrainTool::Raise, "Strength"),
        (TerrainTool::Paint, "Strength"),
        (TerrainTool::Grass, "Shift erases"),
        (TerrainTool::Water, "Above where the stroke starts"),
        (TerrainTool::Auto, "Rules"),
        (TerrainTool::Generate, "Hill height"),
        (TerrainTool::Erode, "Erosion"),
        (TerrainTool::Masks, "Only between heights"),
    ] {
        let mut studio = TerrainStudio::default();
        studio.pick(Some(tool));
        let texts = texts_drawn(&world, None, &mut studio);
        assert!(
            texts.iter().any(|t| t.ends_with(setting)),
            "{tool:?}: {texts:?}"
        );
    }
}

/// Draws the panel 260 points wide with `events` and returns its actions
/// and the texts drawn, with where.
fn frame_actions(
    ctx: &egui::Context,
    world: &World,
    studio: &mut TerrainStudio,
    events: Vec<egui::Event>,
) -> (Vec<TerrainAction>, Vec<(String, egui::Rect)>) {
    frame_actions_at(260.0, ctx, world, studio, events)
}

/// [`frame_actions`] in a panel `width` points wide.
fn frame_actions_at(
    width: f32,
    ctx: &egui::Context,
    world: &World,
    studio: &mut TerrainStudio,
    events: Vec<egui::Event>,
) -> (Vec<TerrainAction>, Vec<(String, egui::Rect)>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, 2400.0),
        )),
        events,
        ..Default::default()
    };
    let mut actions = Vec::new();
    let output = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            actions = studio.show(
                ui,
                &StudioContext {
                    world,
                    selected: None,
                    editing: true,
                    time: 0.0,
                    textures: &[],
                    pictures: &HashMap::new(),
                    world_presets: &[],
                    area_holds: None,
                },
            );
        });
    });
    fn walk(shape: &egui::Shape, found: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => found.push((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut found);
    }
    (actions, found)
}

#[test]
fn the_tiles_section_adds_a_tile_on_a_free_side_only() {
    use axcenity_terrain::tiles::Side;
    let (mut world, terrain) = layered_terrain();
    let mut studio = TerrainStudio::default();
    studio.switch_tab(StudioTab::Land);
    let ctx = crate::theme::test_context();
    let click = |ctx: &egui::Context, world: &World, studio: &mut TerrainStudio, label: &str| {
        let (_, texts) = frame_actions(ctx, world, studio, Vec::new());
        let (_, texts) = if texts.is_empty() {
            frame_actions(ctx, world, studio, Vec::new())
        } else {
            (Vec::new(), texts)
        };
        let at = texts
            .iter()
            .find(|(text, _)| text.ends_with(label))
            .unwrap_or_else(|| panic!("{label} in {texts:?}"))
            .1
            .center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut actions = Vec::new();
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
        ] {
            actions.extend(frame_actions(ctx, world, studio, events).0);
        }
        (actions, texts)
    };
    // Tiles starts folded: open it, and let it finish opening (each frame
    // is a sixtieth of a second, and its grid is measured on the first).
    click(&ctx, &world, &mut studio, "Tiles");
    for _ in 0..10 {
        frame_actions(&ctx, &world, &mut studio, Vec::new());
    }
    let (actions, texts) = click(&ctx, &world, &mut studio, "+X");
    assert!(
        texts.iter().any(|(text, _)| text.contains("One tile")),
        "{texts:?}"
    );
    assert!(
        actions.contains(&TerrainAction::AddTile(Side::PosX)),
        "{actions:?}"
    );
    // With a tile on +X, its button does nothing.
    let east = world.duplicate(terrain).unwrap();
    world.set_parent(east, Some(world.workspace())).unwrap();
    let size = world
        .get(terrain)
        .unwrap()
        .property("Size")
        .unwrap()
        .as_vector3()
        .unwrap();
    let mut position = world
        .get(terrain)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap();
    position.x += size.x;
    world
        .set_property(east, "Position", Value::Vector3(position))
        .unwrap();
    studio.target = Some(terrain);
    let (actions, texts) = click(&ctx, &world, &mut studio, "+X");
    assert!(
        texts.iter().any(|(text, _)| text.contains("2 tiles")),
        "{texts:?}"
    );
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, TerrainAction::AddTile(_))),
        "{actions:?}"
    );
    let (actions, _) = click(&ctx, &world, &mut studio, "−Z");
    assert!(
        actions.contains(&TerrainAction::AddTile(Side::NegZ)),
        "{actions:?}"
    );
}

/// Paul 2026-12-25 ("for each setting ... a reset option"): a changed
/// brush setting gets ↺ after its name, and a click sets it back to how
/// the brush starts.
#[test]
fn a_changed_brush_setting_resets_to_how_the_brush_starts() {
    let (world, _) = layered_terrain();
    let mut studio = TerrainStudio::default();
    studio.pick(Some(TerrainTool::Raise));
    studio.brush.strength = 0.9;
    let ctx = crate::theme::test_context();
    let resets = |texts: &[(String, egui::Rect)]| -> Vec<egui::Rect> {
        texts
            .iter()
            .filter(|(text, _)| text == crate::theme::icons::ARROW_COUNTER_CLOCKWISE)
            .map(|(_, rect)| *rect)
            .collect()
    };
    frame(&ctx, &world, None, &mut studio, 260.0, Vec::new());
    let texts = frame(&ctx, &world, None, &mut studio, 260.0, Vec::new());
    let shown = resets(&texts);
    assert_eq!(shown.len(), 1, "only Strength changed: {texts:?}");
    let at = shown[0].center();
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        &ctx,
        &world,
        None,
        &mut studio,
        260.0,
        vec![egui::Event::PointerMoved(at), press(true)],
    );
    frame(&ctx, &world, None, &mut studio, 260.0, vec![press(false)]);
    assert_eq!(studio.brush.strength, Brush::default().strength);
    let texts = frame(&ctx, &world, None, &mut studio, 260.0, Vec::new());
    assert!(resets(&texts).is_empty(), "no ↺ once it's back");
}

#[test]
fn tree_rules_are_spaced_by_their_trees_crowns() {
    use scatter::{BOULDERS, FOREST_TREES};
    // Crowns as they were when its spacing was set: as it was.
    assert_eq!(FOREST_TREES.spacing_for(&|_| Some(24.0)), 16.0);
    // Twice as wide, twice as far apart; not trees, or not known, as set.
    assert_eq!(FOREST_TREES.spacing_for(&|_| Some(48.0)), 32.0);
    assert_eq!(FOREST_TREES.spacing_for(&|_| None), 16.0);
    assert_eq!(BOULDERS.spacing_for(&|_| Some(48.0)), BOULDERS.spacing);
    // The Maple at its real 20 m (2026-12-29) spreads the broadleaves out.
    let spacing = FOREST_TREES
        .properties(128.0)
        .into_iter()
        .find(|(name, _)| *name == "Spacing")
        .and_then(|(_, value)| value.as_number())
        .unwrap();
    assert!(spacing > 20.0, "{spacing}");
}

/// Clicks the text ending in `label` in the panel (drawn first, twice if
/// it wasn't yet), returning the actions and what was drawn before.
fn click_in(
    ctx: &egui::Context,
    world: &World,
    studio: &mut TerrainStudio,
    label: &str,
) -> (Vec<TerrainAction>, Vec<(String, egui::Rect)>) {
    let mut texts = frame_actions(ctx, world, studio, Vec::new()).1;
    if !texts.iter().any(|(text, _)| text.ends_with(label)) {
        texts = frame_actions(ctx, world, studio, Vec::new()).1;
    }
    let at = texts
        .iter()
        .find(|(text, _)| text.ends_with(label))
        .unwrap_or_else(|| panic!("{label} in {texts:?}"))
        .1
        .center();
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut actions = Vec::new();
    for events in [
        vec![egui::Event::PointerMoved(at)],
        vec![button(true)],
        vec![button(false)],
    ] {
        actions.extend(frame_actions(ctx, world, studio, events).0);
    }
    (actions, texts)
}

/// The Plants step in the order people work (coordinator 2026-12-29):
/// adding plants, then grass, then the plants already there, then the
/// automatic planting folded away; its buttons lead to the Place panel
/// and the Scatter brush.
#[test]
fn the_plants_step_puts_adding_first_and_automatic_planting_last() {
    let (world, _) = layered_terrain();
    let mut studio = TerrainStudio::default();
    studio.switch_tab(StudioTab::Plants);
    let ctx = crate::theme::test_context();
    let (actions, texts) = click_in(&ctx, &world, &mut studio, "Plant a tree or bush");
    assert_eq!(actions, vec![TerrainAction::PlantOne]);
    let y = |name: &str| {
        texts
            .iter()
            .find(|(text, _)| text.ends_with(name))
            .unwrap_or_else(|| panic!("{name} in {texts:?}"))
            .1
            .top()
    };
    let order = [
        "Add plants",
        "Paint grass",
        "Plants already there",
        "Plant automatically",
    ];
    for pair in order.windows(2) {
        assert!(y(pair[0]) < y(pair[1]), "{} over {}", pair[0], pair[1]);
    }
    assert!(
        !texts
            .iter()
            .any(|(text, _)| text.contains("bar along the bottom"))
    );
    let (actions, _) = click_in(&ctx, &world, &mut studio, "Paint many plants");
    assert_eq!(actions, vec![TerrainAction::PaintPlants]);
    // Plant automatically opens on Biomes and Scatter Rules, a line each.
    click_in(&ctx, &world, &mut studio, "Plant automatically");
    let mut texts = Vec::new();
    for _ in 0..10 {
        texts = frame_actions(&ctx, &world, &mut studio, Vec::new()).1;
    }
    for name in ["Biomes", "Scatter Rules", "Add biome", "Add rule"] {
        assert!(
            texts.iter().any(|(text, _)| text.contains(name)),
            "{name} in {texts:?}"
        );
    }
}

/// On flat land the Land step has its own Generate a landscape button
/// (layout thread, 2026-12-29), not only the bar's Generate.
#[test]
fn flat_land_has_a_generate_button_in_the_panel() {
    let (mut world, terrain) = layered_terrain();
    world.set_terrain(terrain, Arc::new(TerrainData::flat(33, 33, 0.3).unwrap()));
    let ctx = crate::theme::test_context();
    let mut studio = TerrainStudio::default();
    studio.switch_tab(StudioTab::Land);
    click_in(&ctx, &world, &mut studio, "Generate a landscape");
    assert_eq!(studio.tool, Some(TerrainTool::Generate));
    // Land with a shape: the usual line, no button.
    let mut shaped = TerrainData::flat(33, 33, 0.3).unwrap();
    let all = shaped.bounds();
    shaped.heights_mut_in(all)[40] = 0.6;
    world.set_terrain(terrain, Arc::new(shaped));
    let mut studio = TerrainStudio::default();
    studio.switch_tab(StudioTab::Land);
    let mut texts = Vec::new();
    for _ in 0..2 {
        texts = frame_actions(&ctx, &world, &mut studio, Vec::new()).1;
    }
    assert!(
        !texts
            .iter()
            .any(|(text, _)| text.ends_with("Generate a landscape"))
    );
    assert!(texts.iter().any(|(text, _)| text.contains("Pick Generate")));
}

/// Rivers, lakes and the coast in one place (2026-12-29 review): the
/// Water step's Add water card fills the low ground or picks the tool for
/// a pond, a river or a coast, and a coast waits for water to shape.
#[test]
fn the_water_step_adds_each_kind_of_water_from_one_card() {
    let (mut world, terrain) = layered_terrain();
    let ctx = crate::theme::test_context();
    let mut studio = TerrainStudio::default();
    studio.switch_tab(StudioTab::Water);
    let (actions, texts) = click_in(&ctx, &world, &mut studio, "Fill the low ground");
    assert!(
        actions.contains(&TerrainAction::FillLowGround(terrain)),
        "{actions:?}"
    );
    assert!(texts.iter().any(|(text, _)| text.ends_with("None yet.")));
    click_in(&ctx, &world, &mut studio, "Draw a river");
    assert_eq!(studio.tool, Some(TerrainTool::River));
    // While it's held its options are the panel: the ways to add water
    // come back once it's put down (coordinator 17:10Z).
    let texts = frame_actions(&ctx, &world, &mut studio, Vec::new()).1;
    assert!(
        !texts.iter().any(|(text, _)| text.ends_with("Paint a pond or lake")),
        "{texts:?}"
    );
    studio.pick(None);
    click_in(&ctx, &world, &mut studio, "Paint a pond or lake");
    assert_eq!(studio.tool, Some(TerrainTool::Water));
    studio.pick(None);
    // No sea yet: Shape a coast makes one (2026-12-30 beginner's walk; it
    // was greyed). With the flood on under all of the ground that's no
    // water either, and still says so.
    click_in(&ctx, &world, &mut studio, "Shape a coast");
    assert_eq!(studio.tool, Some(TerrainTool::Coast));
    let texts = frame_actions(&ctx, &world, &mut studio, Vec::new()).1;
    assert!(
        texts
            .iter()
            .any(|(text, _)| text.starts_with("There's no sea yet")),
        "{texts:?}"
    );
    studio.pick(None);
    world
        .set_property(terrain, "Water", Value::Bool(true))
        .unwrap();
    world
        .set_property(terrain, "WaterLevel", Value::Number(-1000.0))
        .unwrap();
    // Past the half second the panel keeps what's under water for.
    studio.water_cover = None;
    let (_, texts) = frame_actions(&ctx, &world, &mut studio, Vec::new());
    assert!(
        texts.iter().any(|(text, _)| text.ends_with("None yet.")),
        "{texts:?}"
    );
    assert!(no_sea(&world, terrain));
    studio.pick(None);
    // Over its ground: some under water.
    let placement = axcenity_terrain::Placement::of(world.get(terrain).unwrap()).unwrap();
    let data = world.terrain(terrain).unwrap();
    let (low, high) = data.heights().iter().fold((f32::MAX, f32::MIN), |(a, b), &h| {
        (a.min(h), b.max(h))
    });
    let middle = placement.world_y((low + high) / 2.0) + 0.5;
    world
        .set_property(terrain, "WaterLevel", Value::Number(f64::from(middle)))
        .unwrap();
    studio.water_cover = None;
    let (_, texts) = click_in(&ctx, &world, &mut studio, "Shape a coast");
    assert_eq!(studio.tool, Some(TerrainTool::Coast));
    assert!(
        texts
            .iter()
            .any(|(text, _)| text.contains("The low ground is under water up to Y")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|(text, _)| text.ends_with("Drain it")));
}

/// The Ground step's panel has its own buttons for its two ways to paint,
/// as Plants and Water do, rather than a hint pointing at the bar.
#[test]
fn the_ground_step_paints_by_hand_or_automatically_from_the_panel() {
    let (world, _) = layered_terrain();
    let ctx = crate::theme::test_context();
    let mut studio = TerrainStudio::default();
    studio.switch_tab(StudioTab::Ground);
    let (_, texts) = click_in(&ctx, &world, &mut studio, "Paint by hand");
    assert_eq!(studio.tool, Some(TerrainTool::Paint));
    assert!(
        !texts.iter().any(|(text, _)| text.contains("bar along the bottom")),
        "{texts:?}"
    );
    studio.pick(None);
    click_in(&ctx, &world, &mut studio, "Paint automatically by slope and height");
    assert_eq!(studio.tool, Some(TerrainTool::Auto));
}

/// At the narrowest panel (the tests' 260 points), every tool of every
/// step keeps its words inside the panel: choices wrap onto a second row
/// rather than running off the right (2026-12-29 review: Quay, "units"
/// and "Beach Sand (adds the layer)" were cut away).
#[test]
fn every_tools_panel_fits_the_narrowest_column() {
    let (mut world, terrain) = layered_terrain();
    world
        .set_property(terrain, "Water", Value::Bool(true))
        .unwrap();
    let ctx = crate::theme::test_context();
    let mut wide = Vec::new();
    // The narrowest column, and widths where a form keeps its labels
    // beside the values.
    for width in [240.0, 280.0, 320.0, 360.0] {
        for tab in StudioTab::ALL {
            for tool in std::iter::once(None).chain(tab.tools().iter().copied().map(Some)) {
                let mut studio = TerrainStudio::default();
                // Its first frame brings back the step it was last on.
                frame_actions_at(width, &ctx, &world, &mut studio, Vec::new());
                studio.switch_tab(tab);
                studio.pick(tool);
                for _ in 0..3 {
                    frame_actions_at(width, &ctx, &world, &mut studio, Vec::new());
                }
                assert_eq!(studio.tab(), tab);
                // Every widget as laid out, before the panel clips it.
                ctx.viewport(|viewport| {
                    for (_, rects) in viewport.prev_pass.widgets.layers() {
                        for widget in rects {
                            if widget.rect.right() > width + 0.5
                                && widget.rect.width() < width - 5.0
                            {
                                wide.push(format!(
                                    "{width} {tab:?} {tool:?}: {:?} at {:?}",
                                    widget.id, widget.rect
                                ));
                            }
                        }
                    }
                });
            }
        }
    }
    assert!(wide.is_empty(), "{}", wide.join("\n"));
}

#[test]
fn a_coast_on_a_lakes_pond_look_says_so_and_offers_the_sea_look() {
    use axcenity_core::water::presets::water_preset;
    let (mut world, terrain) = layered_terrain();
    let ctx = crate::theme::test_context();
    let mut studio = TerrainStudio::default();
    studio.switch_tab(StudioTab::Water);
    let look = |world: &mut World, name: &str| {
        for (property, value) in water_preset(name).unwrap().look() {
            world.set_property(terrain, property, value).unwrap();
        }
    };
    let says =
        |texts: &[(String, egui::Rect)], text: &str| texts.iter().any(|(t, _)| t.starts_with(text));
    // The default look: nothing to say.
    studio.pick(Some(TerrainTool::Coast));
    let texts = frame_actions(&ctx, &world, &mut studio, Vec::new()).1;
    assert!(!says(&texts, "The sea has the Pond look"), "{texts:?}");
    // A lake gave the water a pond's look: the coast says so, and one
    // click asks for the sea's.
    look(&mut world, "Pond");
    let (actions, texts) = click_in(&ctx, &world, &mut studio, "Use the sea look");
    assert!(says(&texts, "The sea has the Pond look"), "{texts:?}");
    assert!(
        actions.contains(&TerrainAction::WaterLook(terrain, "Coastal Sea")),
        "{actions:?}"
    );
    // The other way round for the Lake brush and the River tool.
    look(&mut world, "Coastal Sea");
    for tool in [TerrainTool::Water, TerrainTool::River] {
        studio.pick(Some(tool));
        let (actions, _) = click_in(&ctx, &world, &mut studio, "Use the pond look");
        assert!(
            actions.contains(&TerrainAction::WaterLook(terrain, "Pond")),
            "{tool:?} {actions:?}"
        );
    }
}

#[test]
fn each_step_keeps_its_own_brush_size() {
    let mut studio = TerrainStudio::default();
    studio.pick(Some(TerrainTool::Raise));
    studio.brush.radius = 27.8;
    // Smooth is in the same step: the same brush.
    studio.pick(Some(TerrainTool::Smooth));
    assert_eq!(studio.brush.radius, 27.8);
    // The Lake brush starts at its own size, not at Raise's.
    studio.pick(Some(TerrainTool::Water));
    assert_eq!(studio.brush.radius, tabs::LAKE_BRUSH);
    studio.brush.radius = 9.0;
    studio.pick(None);
    studio.pick(Some(TerrainTool::Raise));
    assert_eq!(studio.brush.radius, 27.8);
    studio.pick(Some(TerrainTool::Water));
    assert_eq!(studio.brush.radius, 9.0);
    // A size set before any brush is held is Land's, not the Lake's.
    let mut studio = TerrainStudio::default();
    studio.brush.radius = 27.8;
    studio.pick(Some(TerrainTool::Water));
    assert_eq!(studio.brush.radius, tabs::LAKE_BRUSH);
    studio.pick(Some(TerrainTool::Raise));
    assert_eq!(studio.brush.radius, 27.8);
}
