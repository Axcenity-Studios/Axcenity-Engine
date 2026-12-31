//! The panel gallery's pictures: every Properties panel, dock panel,
//! Settings page, menu and studio panel, drawn offscreen at twice the size
//! and saved as PNGs with a `<kind>.json` list beside them, for
//! `scripts/panel-gallery/panel-gallery.py` to turn into a page
//! (`docs/editor/panel-gallery.md`). Ignored, since they need a GPU (or
//! lavapipe) and only save pictures:
//!
//! `AXCENITY_GALLERY=<folder> cargo test -p axcenity-editor panel_gallery -- --ignored --test-threads 1`
//!
//! `AXCENITY_GALLERY_ONLY=<part of a name>` draws only the pictures whose
//! names have it.

use super::tests::copy_of_example;
use super::*;
use crate::layout::Pane;
use crate::snapshot::Recorder;
use crate::tree::Insertable;
use axcenity_locale::tr;

const PPP: f32 = 2.0;

struct Shot {
    group: String,
    name: String,
    file: String,
    /// Bottom of the lowest text drawn, in points.
    bottom: f32,
    right: f32,
}

fn folder() -> Option<PathBuf> {
    std::env::var_os("AXCENITY_GALLERY").map(PathBuf::from)
}

fn slug(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn save(
    recorder: &Recorder,
    dir: &Path,
    kind: &str,
    group: &str,
    name: &str,
    shots: &mut Vec<Shot>,
) {
    let file = format!("{kind}-{:03}-{}.png", shots.len(), slug(name));
    recorder.save(&dir.join(&file), &[]);
    let _ = std::fs::remove_file(dir.join(file.replace(".png", ".json")));
    let bottom = recorder
        .texts()
        .iter()
        .map(|t| t.rect.max.y)
        .fold(0.0, f32::max);
    let right = recorder
        .texts()
        .iter()
        .map(|t| t.rect.max.x)
        .fold(0.0, f32::max);
    shots.push(Shot {
        group: group.to_owned(),
        name: name.to_owned(),
        file,
        bottom,
        right,
    });
}

fn write_manifest(dir: &Path, kind: &str, shots: &[Shot]) {
    let rows: Vec<serde_json::Value> = shots
        .iter()
        .map(|s| {
            serde_json::json!({
                "group": s.group, "name": s.name, "file": s.file,
                "bottom": s.bottom, "right": s.right, "ppp": PPP,
            })
        })
        .collect();
    std::fs::write(
        dir.join(format!("{kind}.json")),
        serde_json::to_string_pretty(&rows).unwrap(),
    )
    .unwrap();
}

const INSERT_GROUPS: &[(&str, &[Insertable])] = &[
    ("Parts", &Insertable::PARTS),
    ("Groups", &Insertable::GROUPS),
    ("Constraints", &Insertable::CONSTRAINTS),
    ("Lights", &Insertable::LIGHTS),
    ("Probes", &Insertable::PROBES),
    ("Sky", &Insertable::SKY),
    ("Lens effects", &Insertable::LENS),
    ("Volumes", &Insertable::VOLUMES),
    ("Effects", &Insertable::EFFECTS),
    ("Breaking", &Insertable::BREAKING),
    ("Animation", &Insertable::ANIMATION),
    ("Audio", &Insertable::AUDIO),
    ("Sound effects", &Insertable::SOUND_EFFECTS),
    ("Humanoids", &Insertable::HUMANOIDS),
    ("Characters", &Insertable::CHARACTERS),
    ("Health", &Insertable::HEALTH),
    ("Interaction", &Insertable::INTERACTION),
    ("Seats", &Insertable::SEATS),
    ("Collecting", &Insertable::COLLECTING),
    ("Moving", &Insertable::MOVING),
    ("Spawning", &Insertable::SPAWNING),
    ("Tools", &Insertable::TOOLS),
    ("Vehicles", &Insertable::VEHICLES),
    ("Nature", &Insertable::NATURE),
    ("Agents", &Insertable::AGENTS),
    ("Splines", &Insertable::SPLINES),
    ("Checkpoints", &Insertable::CHECKPOINTS),
    ("Cameras", &Insertable::CAMERAS),
    ("UI", &Insertable::UI),
    ("Values", &Insertable::VALUES),
    ("Events", &Insertable::MESSENGERS),
];

/// Properties for every object: services first, then the Insert menu by
/// group, then every other class.
#[test]
#[ignore]
fn panel_gallery_properties() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    // A new project's world, so Lighting has a new project's values.
    let mut world = EditorApp::new(None).world;
    let assets = axcenity_assets::Assets::default();
    let mut targets: Vec<(String, String, InstanceId)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let root = world.root();
    for &child in world.get(root).unwrap().children().to_vec().iter() {
        let class = world.get(child).unwrap().class();
        seen.insert(class);
        targets.push(("Services".into(), class.as_str().to_owned(), child));
    }
    for (group, items) in INSERT_GROUPS {
        for &what in items.iter() {
            let id =
                crate::tree::create(&mut world, what, axcenity_core::Vector3::new(0.0, 4.0, 0.0));
            if world.get(id).unwrap().parent().is_none() {
                let parent = crate::tree::insert_parent(&world, None, what);
                let _ = world.set_parent(id, Some(parent));
            }
            let class = world.get(id).unwrap().class();
            seen.insert(class);
            let label = what.label();
            let name = if label == class.as_str() {
                label.to_owned()
            } else {
                format!("{label} ({})", class.as_str())
            };
            targets.push((group.to_string(), name, id));
        }
    }
    for class in ClassName::ALL {
        if seen.contains(&class) || class.is_service() {
            continue;
        }
        let Ok(id) = world.create(class) else {
            continue;
        };
        let _ = world.set_parent(id, Some(world.workspace()));
        seen.insert(class);
        targets.push(("Other objects".into(), class.as_str().to_owned(), id));
    }
    let only = std::env::var("AXCENITY_GALLERY_ONLY").unwrap_or_default();
    let mut recorder = Recorder::new(egui::vec2(320.0, 4000.0)).expect("a GPU");
    let mut shots = Vec::new();
    for (group, name, id) in targets {
        if !only.is_empty() && !name.contains(only.as_str()) {
            continue;
        }
        let mut show = |ui: &mut egui::Ui, _: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(PPP);
            crate::properties::open_every_section(ui.ctx());
            egui::CentralPanel::default().show(ui, |ui| {
                let _ = crate::properties::show(ui, &world, &assets, Some(id), false, &[], |_| {});
            });
        };
        recorder.idle(4, &mut show);
        save(&recorder, &dir, "prop", &group, &name, &mut shots);
    }
    write_manifest(&dir, "prop", &shots);
}

fn draw_pane(app: &mut EditorApp, ui: &mut egui::Ui, pane: Pane) {
    match pane {
        Pane::Explorer => app.explorer_pane(ui),
        Pane::Properties => app.properties_pane(ui),
        Pane::Console => app.console_pane(ui),
        Pane::Assets => app.assets_pane(ui),
        Pane::Animation => app.animation_pane(ui, None),
        Pane::UiDesigner => app.ui_designer_pane(ui, None),
        Pane::Terrain => app.terrain_pane(ui),
        Pane::Scatter => app.scatter_pane(ui),
        Pane::Profiler => app.profiler.show(ui),
        Pane::Mixer => app.mixer_pane(ui),
        Pane::Tests => app.tests_pane(ui),
        Pane::AssetCheck => {
            let _ = app.asset_check.show(ui, app.project.is_some(), true);
        }
        Pane::LodInspector => app.lod_inspector_pane(ui),
        Pane::PerformanceAdvisor => app.advisor_pane(ui),
        Pane::Assistant => app.assistant_pane(ui),
        Pane::BehaviorTree => app.behavior_tree_pane(ui),
        Pane::Dialogue => app.dialogue_pane(ui),
        Pane::DataTable => app.data_table_pane(ui),
        Pane::Material => app.material_pane(ui, None),
        Pane::Tags => app.tags_pane(ui),
        Pane::FloorPlan => app.floor_plan_pane(ui),
        Pane::ToolOptions => app.tool_options_pane(ui),
        Pane::Sketch => app.sketch_pane(ui),
        Pane::PhysicsDrop => app.physics_drop_pane(ui),
        Pane::Section => app.section_pane(ui),
        Pane::LaneLines => app.lane_lines_pane(ui),
        Pane::Roads => app.road_pane(ui),
        Pane::Place => app.place_pane(ui),
        Pane::Lines => app.lines_pane(ui),
        Pane::Quantities => app.quantities_pane(ui),
        Pane::Layers => app.layers_pane(ui),
        Pane::Levels => app.levels_pane(ui),
        Pane::Sequencer => app.sequencer_pane(ui),
        Pane::Plugins => app.plugins_pane(ui),
        Pane::ModelStudio => app.model_studio_pane(ui, None),
        Pane::TreeStudio => app.tree_studio_pane(ui, None),
        Pane::DebrisStudio => app.debris_studio_pane(ui, None),
        Pane::ObjectViewer => app.object_viewer.ui(ui, None, &app.assets),
        Pane::Effect => app.effect_pane(ui, None),
        Pane::CharacterStudio => app.character_studio_pane(ui, None),
        Pane::Toolbox => app.depot_pane(ui),
        Pane::VersionExplorer => app
            .version_explorer
            .show(ui, &axcenity_release::BuildInfo::current()),
        Pane::TeamCreate => app.team_create_pane(ui),
        Pane::TeamBoard => app.team_board_pane(ui),
        Pane::Welcome => app.welcome_pane(ui),
        Pane::Scene | Pane::Script(_) | Pane::Plugin(_) => {}
    }
}

fn shoot_pane(
    recorder: &mut Recorder,
    app: &mut EditorApp,
    pane: Pane,
    dir: &Path,
    group: &str,
    name: &str,
    shots: &mut Vec<Shot>,
) {
    let mut show = |ui: &mut egui::Ui, _: &eframe::egui_wgpu::RenderState| {
        ui.ctx().set_pixels_per_point(PPP);
        let palette = theme::palette(ui.ctx());
        let frame = egui::Frame::new()
            .fill(palette.panel)
            .inner_margin(egui::Margin::symmetric(8, 6));
        egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| draw_pane(app, ui, pane));
    };
    let drawn =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| recorder.idle(5, &mut show)));
    if drawn.is_err() {
        eprintln!("panel gallery: {name} could not be drawn, left out");
        return;
    }
    save(recorder, dir, "pane", group, name, shots);
}

/// Every dock panel (as the narrow-column test sets them up), the Terrain
/// panel with each tool, and the building panels in their examples.
#[test]
#[ignore]
fn panel_gallery_panes() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut shots = Vec::new();
    let mut recorder = Recorder::new(egui::vec2(400.0, 3000.0)).expect("a GPU");
    let only = std::env::var("AXCENITY_GALLERY_ONLY").unwrap_or_default();

    let mut app = EditorApp::new(Some(&copy_of_example("touched", "gallery")));
    let pad = app
        .world
        .get(app.world.workspace())
        .and_then(|workspace| workspace.children().last().copied())
        .expect("the example has parts");
    app.select_clicked(Some(pad), egui::Modifiers::NONE, None, false);
    app.behavior.create("assets/ai/Fit.behaviortree.json");
    app.new_data_table("fit", None);
    for edit in crate::data_table::every_column() {
        app.data_tables.edit(edit).unwrap();
    }
    app.data_tables
        .edit(crate::data_table::TableEdit::AddRow)
        .unwrap();
    app.new_material("Fit");
    app.materials.edit("maps", |file| {
        file.base = Some("assets/materials/Other.material.json".to_owned());
        file.maps.roughness = Some(axcenity_assets::MapFile::of("assets/textures/r.png"));
        file.maps.normal = Some(axcenity_assets::MapFile::of("assets/textures/n.png"));
    });
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world
        .set_parent(terrain, Some(app.world.workspace()))
        .unwrap();
    app.profiler.start();
    for _ in 0..3 {
        app.profiler
            .record_game(Default::default(), Default::default());
    }
    for pane in Pane::CLOSABLE.iter().copied() {
        if matches!(
            pane,
            Pane::Terrain | Pane::TreeStudio | Pane::FloorPlan | Pane::Roads
        ) {
            continue;
        }
        let name = pane.label().to_owned();
        if !only.is_empty() && !name.contains(only.as_str()) {
            continue;
        }
        shoot_pane(
            &mut recorder,
            &mut app,
            pane,
            &dir,
            "Panels",
            &name,
            &mut shots,
        );
    }
    for tool in [
        crate::terrain_studio::TerrainTool::Raise,
        crate::terrain_studio::TerrainTool::Smooth,
        crate::terrain_studio::TerrainTool::Flatten,
        crate::terrain_studio::TerrainTool::Sculpt,
        crate::terrain_studio::TerrainTool::Stamp,
        crate::terrain_studio::TerrainTool::Noise,
        crate::terrain_studio::TerrainTool::Holes,
        crate::terrain_studio::TerrainTool::Paint,
        crate::terrain_studio::TerrainTool::Grass,
        crate::terrain_studio::TerrainTool::Water,
        crate::terrain_studio::TerrainTool::Auto,
        crate::terrain_studio::TerrainTool::Generate,
        crate::terrain_studio::TerrainTool::Erode,
        crate::terrain_studio::TerrainTool::Masks,
    ] {
        let name = format!("Terrain: {tool:?}");
        if !only.is_empty() && !name.contains(only.as_str()) {
            continue;
        }
        app.terrain.tool = Some(tool);
        shoot_pane(
            &mut recorder,
            &mut app,
            Pane::Terrain,
            &dir,
            "Terrain tools",
            &name,
            &mut shots,
        );
    }
    if only.is_empty() || "Tree Studio".contains(only.as_str()) {
        app.open_tree_species(axcenity_procedural::tree::Preset::Willow);
        let _ = app.tree_studio.wait();
        shoot_pane(
            &mut recorder,
            &mut app,
            Pane::TreeStudio,
            &dir,
            "Studios",
            "Tree Studio (Willow)",
            &mut shots,
        );
    }
    drop(app);

    if only.is_empty() || "Floor Plan".contains(only.as_str()) {
        let mut app = EditorApp::new(Some(&copy_of_example("floor-plans", "gallery-plans")));
        let plan = app.world.all_of(ClassName::FloorPlan).next();
        if let Some(plan) = plan {
            app.select_clicked(Some(plan), egui::Modifiers::NONE, None, false);
        }
        shoot_pane(
            &mut recorder,
            &mut app,
            Pane::FloorPlan,
            &dir,
            "Building",
            "Floor Plan",
            &mut shots,
        );
        shoot_pane(
            &mut recorder,
            &mut app,
            Pane::Properties,
            &dir,
            "Building",
            "Properties of a Floor Plan",
            &mut shots,
        );
        shoot_pane(
            &mut recorder,
            &mut app,
            Pane::Quantities,
            &dir,
            "Building",
            "Quantities (floor plans)",
            &mut shots,
        );
    }
    if only.is_empty() || "Roads".contains(only.as_str()) {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "gallery-roads")));
        shoot_pane(
            &mut recorder,
            &mut app,
            Pane::Roads,
            &dir,
            "Building",
            "Roads",
            &mut shots,
        );
    }
    write_manifest(&dir, "pane", &shots);
}

/// Every Settings page, drawn in a window tall enough for all of it, with
/// a project open.
#[test]
#[ignore]
fn panel_gallery_settings() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut shots = Vec::new();
    let mut recorder = Recorder::new(egui::vec2(820.0, 3000.0)).expect("a GPU");
    let mut app = EditorApp::new(Some(&copy_of_example("touched", "gallery-settings")));
    app.settings.open = true;
    for &page in super::settings::SettingsPage::ALL {
        app.settings.page = page;
        let mut show = |ui: &mut egui::Ui, _: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(PPP);
            let ctx = &ui.ctx().clone();
            super::settings::tall_settings_window(ctx, 2900.0);
            egui::CentralPanel::default().show(ui, |_| {});
            app.settings_window(ctx);
        };
        recorder.idle(5, &mut show);
        save(
            &recorder,
            &dir,
            "settings",
            "Settings window",
            page.label(),
            &mut shots,
        );
    }
    write_manifest(&dir, "settings", &shots);
}

/// The menu bar's menus, each opened by a click (and View's submenus by
/// hovering).
#[test]
#[ignore]
fn panel_gallery_menus() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut shots = Vec::new();
    let menus: &[(&str, &[&str])] = &[
        ("File", &[]),
        ("Edit", &[]),
        ("View", &[]),
        ("View", &["Layout"]),
        ("Viewport", &[]),
        ("Viewport", &["View Mode"]),
        ("Debug", &[]),
        ("Help", &[]),
    ];
    for (top, path) in menus {
        let mut app = EditorApp::new(Some(&copy_of_example("touched", "gallery-menus")));
        let mut recorder = Recorder::new(egui::vec2(1400.0, 1000.0)).expect("a GPU");
        let mut show = |ui: &mut egui::Ui, _: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(PPP);
            app.frame(ui, None);
        };
        recorder.idle(3, &mut show);
        let Some(at) = recorder.find_in(
            tr(top),
            Some(egui::Rect::from_min_max(
                egui::pos2(0.0, 0.0),
                egui::pos2(1400.0, 40.0),
            )),
        ) else {
            continue;
        };
        recorder.click_at(at.center(), egui::PointerButton::Primary, &mut show);
        for step in path.iter() {
            if let Some(item) = recorder.find_in(
                tr(step),
                Some(egui::Rect::from_min_max(
                    egui::pos2(0.0, 30.0),
                    egui::pos2(1400.0, 1000.0),
                )),
            ) {
                recorder.frame(vec![egui::Event::PointerMoved(item.center())], &mut show);
                recorder.idle(3, &mut show);
            }
        }
        let name = std::iter::once(*top)
            .chain(path.iter().copied())
            .collect::<Vec<_>>()
            .join(" › ");
        save(&recorder, &dir, "menu", "Menu bar", &name, &mut shots);
    }
    write_manifest(&dir, "menu", &shots);
}

/// The Sketch panel over the viewport with a sketch selected, and the
/// Character Studio workspace on each page (no 3D preview).
#[test]
#[ignore]
fn panel_gallery_studios() {
    let Some(dir) = folder() else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let mut shots = Vec::new();
    {
        let mut app = EditorApp::new(Some(&copy_of_example("sketches", "gallery-sketch")));
        let sketch = app.world.all_of(ClassName::Sketch).next();
        if let Some(sketch) = sketch {
            app.select_clicked(Some(sketch), egui::Modifiers::NONE, None, false);
        }
        let mut recorder = Recorder::new(egui::vec2(900.0, 1100.0)).expect("a GPU");
        let mut show = |ui: &mut egui::Ui, _: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(PPP);
            let ctx = ui.ctx().clone();
            let rect = egui::CentralPanel::default().show(ui, |_| {}).response.rect;
            app.sketch_panel(&ctx, rect);
        };
        recorder.idle(6, &mut show);
        save(
            &recorder,
            &dir,
            "studio",
            "Sketch",
            "Sketch panel (a sketch selected)",
            &mut shots,
        );
        if let Some(more) = recorder.find("More options") {
            recorder.click_at(more.center(), egui::PointerButton::Primary, &mut show);
            save(
                &recorder,
                &dir,
                "studio",
                "Sketch",
                "Sketch panel, More options open",
                &mut shots,
            );
        }
    }
    let folder =
        std::env::temp_dir().join(format!("axcenity-gallery-character-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut workspace = crate::character_workspace::CharacterWorkspace::open_new(
        &folder,
        &crate::character_workspace::Start::default(),
    )
    .unwrap();
    workspace.selection.level = crate::character_workspace::selection::Level::Detailed;
    let mut recorder = Recorder::new(egui::vec2(1440.0, 900.0)).expect("a GPU");
    for category in crate::character_workspace::Category::ALL {
        workspace.selection.category = category;
        let mut show = |ui: &mut egui::Ui, _: &eframe::egui_wgpu::RenderState| {
            ui.ctx().set_pixels_per_point(PPP);
            let _ = workspace.ui(ui, None);
        };
        recorder.idle(4, &mut show);
        save(
            &recorder,
            &dir,
            "studio",
            "Character Studio",
            &format!("Character Studio: {category:?}"),
            &mut shots,
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
    write_manifest(&dir, "studio", &shots);
}
