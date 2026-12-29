//! The Generate tool as it's used, by clicks and drags in the panel
//! (Paul 2026-12-29: presets that changed nothing, a landscape setting that
//! sprang back, no way to generate again, a terrain resized by surprise),
//! and what a new landscape does with the roads, paint and plants on the
//! old ground.

use std::sync::Arc;

use axcenity_core::{FoliageInstance, FoliageSource};

use super::*;
use crate::app::tests::inserted;

fn app_with_terrain(name: &str) -> (EditorApp, PathBuf, InstanceId) {
    let parent =
        std::env::temp_dir().join(format!("axcenity-generate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Generate").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 128.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.unwrap();
    app.pick_terrain_tool(TerrainTool::Generate);
    app.history.seal();
    (app, parent, terrain)
}

/// Draws the Terrain panel frame by frame, as the app does.
struct Driver {
    ctx: egui::Context,
    time: f64,
    /// The panel's size in points.
    size: egui::Vec2,
}

impl Driver {
    fn frame(
        &mut self,
        app: &mut EditorApp,
        events: Vec<egui::Event>,
    ) -> Vec<(String, egui::Rect)> {
        self.time += 1.0 / 30.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let output = crate::theme::run(&self.ctx, input, |ui| {
            let ctx = ui.ctx().clone();
            app.terrain_frame(&ctx);
            egui::CentralPanel::default().show(ui, |ui| app.terrain_pane(ui));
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

    fn idle(&mut self, app: &mut EditorApp, frames: usize) {
        for _ in 0..frames {
            self.frame(app, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn click(&mut self, app: &mut EditorApp, at: egui::Pos2) {
        let p = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(app, vec![egui::Event::PointerMoved(at)]);
        self.frame(app, vec![p(true)]);
        self.frame(app, vec![p(false)]);
        self.frame(app, Vec::new());
    }

    fn click_text(&mut self, app: &mut EditorApp, text: &str) -> bool {
        let texts = self.frame(app, Vec::new());
        let Some((_, rect)) = texts
            .iter()
            .rev()
            .find(|(t, _)| t == text || (t.ends_with(text) && t.contains("  ")))
        else {
            eprintln!("no text {text:?}");
            return false;
        };
        self.click(app, rect.center());
        true
    }

    fn drag(&mut self, app: &mut EditorApp, from: egui::Pos2, to: egui::Pos2) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(app, vec![egui::Event::PointerMoved(from)]);
        self.frame(app, vec![button(from, true)]);
        for k in 1..=10 {
            let at = from + (to - from) * (k as f32 / 10.0);
            self.frame(app, vec![egui::Event::PointerMoved(at)]);
        }
        self.frame(app, vec![button(to, false)]);
        self.frame(app, Vec::new());
    }

    /// Turns the mouse wheel `down` points over `at`.
    fn wheel(&mut self, app: &mut EditorApp, at: egui::Pos2, down: f32) {
        self.frame(app, vec![egui::Event::PointerMoved(at)]);
        self.frame(
            app,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -down),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        self.idle(app, 3);
    }

    fn slider(&self, salt: &str) -> egui::Rect {
        self.ctx
            .data(|d| {
                d.get_temp::<egui::Rect>(egui::Id::new(("numeric slider", format!("{salt:?}"))))
            })
            .unwrap_or_else(|| panic!("no slider {salt}"))
    }
}

/// Frames until the running job is done and no new preview waits to start.
fn settle(app: &mut EditorApp, driver: &mut Driver) {
    for _ in 0..1000 {
        driver.frame(app, Vec::new());
        if app.terrain.job.is_none() && app.terrain.changed_at.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the landscape never finished");
}

fn driver() -> Driver {
    Driver {
        ctx: crate::theme::test_context(),
        time: 1.0,
        size: egui::vec2(420.0, 3000.0),
    }
}

#[test]
fn a_moved_setting_or_a_picked_preset_shows_a_preview_with_no_button() {
    let (mut app, parent, _) = app_with_terrain("live");
    let mut d = driver();
    d.idle(&mut app, 3);
    assert!(app.terrain.preview.is_none());
    let rect = d.slider("settings.amplitude");
    d.drag(
        &mut app,
        rect.left_center() + egui::vec2(5.0, 0.0),
        rect.left_center() + egui::vec2(60.0, 0.0),
    );
    settle(&mut app, &mut d);
    let preview = app
        .terrain
        .preview
        .as_ref()
        .expect("a preview of the moved setting");
    assert_eq!(preview.label, "Generate Custom");
    // A landscape's picture: Island is previewed as soon as it's picked.
    assert!(d.click_text(&mut app, "Island"));
    settle(&mut app, &mut d);
    assert_eq!(app.terrain.generator.preset, Preset::Island);
    assert_eq!(
        app.terrain.preview.as_ref().unwrap().label,
        "Generate Island"
    );
    // After Use this landscape, a changed setting makes the next one: it
    // can be generated again and again.
    assert!(d.click_text(&mut app, "  Use this landscape"));
    assert!(app.terrain.preview.is_none());
    assert_eq!(app.history.undo_label(), Some("Generate Island"));
    let rect = d.slider("settings.amplitude");
    d.drag(
        &mut app,
        rect.center(),
        rect.center() + egui::vec2(30.0, 0.0),
    );
    settle(&mut app, &mut d);
    assert!(
        app.terrain.preview.is_some(),
        "generated again after applying"
    );
    let _ = std::fs::remove_dir_all(parent);
}

#[test]
fn a_landscape_is_generated_at_the_terrains_own_size() {
    let (mut app, parent, terrain) = app_with_terrain("size");
    let mut d = driver();
    d.idle(&mut app, 3);
    assert!(d.click_text(&mut app, "Crater"));
    settle(&mut app, &mut d);
    assert!(d.click_text(&mut app, "  Use this landscape"));
    // It was 128 × 32 × 128 with 65 samples, and is still (the studio's
    // 512 × 128 × 512 for a new terrain used to replace it).
    let size = app.world.get(terrain).unwrap().property("Size").cloned();
    assert_eq!(size, Some(Value::Vector3(Vector3::new(128.0, 32.0, 128.0))));
    assert_eq!(app.world.terrain(terrain).unwrap().size(), (65, 65));
    let _ = std::fs::remove_dir_all(parent);
}

#[test]
fn a_picked_world_fills_the_landscape_settings_once_and_changes_to_them_stay() {
    let (mut app, parent, terrain) = app_with_terrain("world");
    let mut d = driver();
    d.idle(&mut app, 3);
    // The worlds' pictures are after the shapes', further down the grid.
    let (_, island) = d
        .frame(&mut app, Vec::new())
        .into_iter()
        .find(|(t, _)| t == "Island")
        .expect("the pictures are drawn");
    d.wheel(&mut app, island.center(), 400.0);
    assert!(d.click_text(&mut app, "Alpine"));
    settle(&mut app, &mut d);
    assert_eq!(app.terrain.generator.preset, Preset::AlpineValley);
    assert_eq!(
        app.terrain.pending_world.as_ref().map(|w| w.name.as_str()),
        Some("Alpine")
    );
    // A setting changed after it isn't put back.
    let rect = d.slider("settings.amplitude");
    d.drag(
        &mut app,
        rect.center(),
        rect.center() + egui::vec2(-30.0, 0.0),
    );
    let changed = app.terrain.generator.amplitude;
    assert_ne!(changed, Preset::AlpineValley.settings().amplitude);
    settle(&mut app, &mut d);
    d.idle(&mut app, 20);
    assert_eq!(app.terrain.generator.amplitude, changed);
    // Use this landscape puts in the world's layers with the changed
    // landscape.
    assert!(d.click_text(&mut app, "  Use this landscape"));
    assert_eq!(app.history.undo_label(), Some("Generate Alpine"));
    let layers = materials::layers(&app.world, terrain);
    assert!(
        layers
            .iter()
            .any(|&l| app.world.get(l).unwrap().name() == "Snow")
    );
    let _ = std::fs::remove_dir_all(parent);
}

/// The test terrain with paint, a painted tree, and a road laid across it.
fn dressed(app: &mut EditorApp, terrain: InstanceId) -> InstanceId {
    let mut data = TerrainData::clone(app.world.terrain(terrain).unwrap());
    let all = data.bounds();
    data.paint_mut_in(all)[0] = [0, 255, 0, 0, 0, 0, 0, 0];
    data.foliage_mut().push(FoliageInstance {
        source: FoliageSource::Model("assets/trees/Oak.glb".into()),
        x: 50.0,
        z: 50.0,
        yaw: 0.0,
        scale: 1.0,
        collide: true,
        lean: 0.0,
        sink: 0.0,
        shadow: true,
    });
    app.world.set_terrain(terrain, Arc::new(data));
    let spline = inserted(app, Insertable::Spline, None);
    let points = crate::splines::points(&app.world, spline);
    for (point, x) in points.iter().zip([-50.0, 50.0]) {
        let _ = app.world.set_property(
            *point,
            "Position",
            Value::Vector3(Vector3::new(x, 4.0, 0.0)),
        );
    }
    let path = inserted(app, Insertable::TerrainPath, Some(spline));
    app.apply_terrain_path(path);
    app.history.seal();
    path
}

/// The ground's height (units) at world (`x`, `z`).
fn ground(app: &EditorApp, terrain: InstanceId, x: f32, z: f32) -> f32 {
    let placement = Placement::of(app.world.get(terrain).unwrap()).unwrap();
    placement
        .ground_y(app.world.terrain(terrain).unwrap(), x, z)
        .unwrap()
}

#[test]
fn a_new_landscape_keeps_the_roads_paint_and_plants_or_clears_them_in_one_step() {
    for keep in [true, false] {
        let (mut app, parent, terrain) = app_with_terrain(&format!("keep-{keep}"));
        dressed(&mut app, terrain);
        let road = ground(&app, terrain, 0.0, 0.0);
        assert!(
            (road - 4.0).abs() < 0.6,
            "the road is laid at 4, got {road}"
        );
        let kept_before = app
            .world
            .terrain(terrain)
            .unwrap()
            .kept_ground()
            .samples
            .len();
        assert!(kept_before > 0);
        let old = app.world.terrain(terrain).unwrap().clone();
        app.terrain.keep_on_ground = keep;
        app.terrain.generator = GeneratorSettings {
            amplitude: 0.9,
            ..Preset::MountainRange.settings()
        };
        // With live previews off, the Preview button makes one.
        app.terrain.live_preview = false;
        let mut d = driver();
        d.idle(&mut app, 3);
        assert!(d.click_text(&mut app, "  Preview"));
        settle(&mut app, &mut d);
        assert!(d.click_text(&mut app, "  Use this landscape"));
        let data = app.world.terrain(terrain).unwrap().clone();
        assert_ne!(data.heights(), old.heights(), "a new landscape");
        if keep {
            assert_eq!(data.paint()[0][1], 255, "the paint stays");
            assert_eq!(data.foliage().len(), 1, "the tree stays");
            // The road is laid on the new ground again, at its own height.
            let laid = ground(&app, terrain, 0.0, 0.0);
            assert!(
                (laid - 4.0).abs() < 0.6,
                "the road laid again at 4, got {laid}"
            );
            // What's kept under it is the new ground, not the old.
            assert!(!data.kept_ground().is_empty());
            for (index, sample) in &data.kept_ground().samples {
                assert_ne!(
                    sample.before.height,
                    old.heights()[*index as usize],
                    "kept from the new landscape"
                );
            }
        } else {
            assert_eq!(data.paint()[0], [0; 8], "bare ground");
            assert!(data.foliage().is_empty());
            assert!(data.kept_ground().is_empty());
        }
        // One undo step puts the old ground, its road and tree back.
        app.undo();
        let back = app.world.terrain(terrain).unwrap();
        assert_eq!(back.heights(), old.heights());
        assert_eq!(back.foliage().len(), 1);
        assert_eq!(back.kept_ground().samples.len(), kept_before);
        let _ = std::fs::remove_dir_all(parent);
    }
}

#[test]
fn the_brushes_wait_while_a_new_landscape_is_previewed_and_its_buttons_fit_a_laptop() {
    let (mut app, parent, _) = app_with_terrain("wait");
    let mut d = driver();
    // A small laptop's panel: about 700 points of screen under the menus.
    d.size = egui::vec2(300.0, 560.0);
    d.idle(&mut app, 3);
    assert!(d.click_text(&mut app, "Mountain Range"));
    settle(&mut app, &mut d);
    assert!(app.terrain.preview.is_some());
    // Use this landscape and Cancel are on the screen, under the pictures
    // and sliders, however much more the panel holds.
    let texts = d.frame(&mut app, Vec::new());
    for button in ["Use this landscape", "Cancel"] {
        let (_, rect) = texts
            .iter()
            .find(|(t, _)| t.ends_with(button))
            .unwrap_or_else(|| panic!("{button} is drawn"));
        assert!(rect.bottom() <= d.size.y, "{button} at {rect:?}");
    }
    // A brush can't be picked yet, by a key or a button, and says why.
    let reason = app.terrain.blocked(TerrainTool::Raise).expect("a reason");
    assert!(reason.contains("Use this landscape"));
    app.terrain.pick(Some(TerrainTool::Raise));
    assert_eq!(app.terrain.tool, Some(TerrainTool::Generate));
    assert!(
        app.terrain.blocked(TerrainTool::Paint).is_none(),
        "other steps work"
    );
    // Once it's used, the brushes work again.
    assert!(d.click_text(&mut app, "  Use this landscape"));
    assert!(app.terrain.preview.is_none());
    app.terrain.pick(Some(TerrainTool::Raise));
    assert_eq!(app.terrain.tool, Some(TerrainTool::Raise));
    let _ = std::fs::remove_dir_all(parent);
}

#[test]
fn the_scene_views_terrain_bar_shows_the_steps_and_their_tools() {
    use crate::ribbon_tabs::modes::Mode;
    use crate::terrain_studio::StudioTab;
    let (mut app, parent, _) = app_with_terrain("bar");
    let ctx = crate::theme::test_context();
    let scene = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut time = 1.0;
    let mut frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        time += 1.0 / 30.0;
        let input = egui::RawInput {
            screen_rect: Some(scene),
            time: Some(time),
            events,
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            let ctx = ui.ctx().clone();
            app.terrain_frame(&ctx);
            app.terrain_pill(&ctx, scene);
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
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut texts);
        }
        texts
    };
    let mut click = |app: &mut EditorApp, name: &str| {
        // A new area isn't drawn on its first frame, while it's measured.
        frame(app, Vec::new());
        let texts = frame(app, Vec::new());
        let (_, rect) = texts
            .iter()
            .find(|(t, _)| t == name || t.ends_with(&format!(" {name}")))
            .unwrap_or_else(|| panic!("{name} in {texts:?}"));
        let at = rect.center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(app, vec![egui::Event::PointerMoved(at)]);
        frame(app, vec![button(true)]);
        frame(app, vec![button(false)]);
        texts
    };
    // The rail said Build while the terrain was shaped: as the bar comes
    // up it goes to World, and a mode picked after that stays.
    app.ribbon_tabs.set_mode(Mode::Build);
    // Land: the four steps, a new landscape first, then the brushes.
    let texts = click(&mut app, "Raise / Lower");
    assert_eq!(app.ribbon_tabs.mode(), Some(Mode::World));
    for name in [
        "Land", "Ground", "Plants", "Water", "Generate", "Holes", "More",
    ] {
        assert!(
            texts.iter().any(|(t, _)| t.ends_with(name)),
            "{name} in the bar"
        );
    }
    assert_eq!(app.terrain.tool, Some(TerrainTool::Raise));
    // A step's chip shows its tools.
    click(&mut app, "Ground");
    assert_eq!(app.terrain.tab(), StudioTab::Ground);
    // Plants has the ways to the plants already there.
    click(&mut app, "Plants");
    assert_eq!(app.terrain.tab(), StudioTab::Plants);
    let texts = click(&mut app, "Select plants");
    assert_eq!(app.terrain.tool, None, "Select plants puts the tool down");
    assert_eq!(app.terrain.tab(), StudioTab::Plants);
    for name in ["Grass", "Select plants", "Remove an area"] {
        assert!(
            texts.iter().any(|(t, _)| t.ends_with(name)),
            "{name} in the Plants bar"
        );
    }
    let texts = click(&mut app, "Water");
    assert_eq!(app.terrain.tab(), StudioTab::Water);
    assert!(!texts.iter().any(|(t, _)| t.ends_with("Holes")));
    // Water says where roads are, and takes you there.
    click(&mut app, "Roads are in Transport");
    assert_eq!(app.ribbon_tabs.mode(), Some(Mode::Transport));
    frame(&mut app, Vec::new());
    assert_eq!(app.ribbon_tabs.mode(), Some(Mode::Transport));
    let _ = std::fs::remove_dir_all(parent);
}

/// The 2026-12-29 review's real picture: as the editor starts, the Terrain
/// panel is under the Explorer, too short for two rows of pictures and the
/// four sliders. The pictures are one row that scrolls sideways, and Hold
/// to compare shares Cancel's row, so the sliders show above the buttons.
#[test]
fn in_the_short_panel_the_editor_starts_with_the_sliders_show_over_the_buttons() {
    let (mut app, parent, _) = app_with_terrain("short");
    let mut d = driver();
    // At the top of Properties, under the Explorer, it has about 330
    // points (2026-12-29 render; 380 as its own tab before).
    d.size = egui::vec2(320.0, 330.0);
    d.idle(&mut app, 3);
    assert!(d.click_text(&mut app, "Mountain Range"));
    settle(&mut app, &mut d);
    assert!(app.terrain.preview.is_some());
    let texts = d.frame(&mut app, Vec::new());
    let find = |name: &str| {
        texts
            .iter()
            .find(|(t, _)| t == name || t.ends_with(&format!(" {name}")))
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("{name} in {texts:?}"))
    };
    let buttons = find("Use this landscape");
    assert!(buttons.bottom() <= d.size.y, "{buttons:?}");
    for slider in ["Hill height", "Hill size", "Roughness", "Valleys"] {
        let rect = find(slider);
        assert!(
            rect.bottom() <= buttons.top(),
            "{slider} at {rect:?}, buttons {buttons:?}"
        );
    }
    let cancel = find("Cancel");
    // Hold to compare (said shorter, or its icon) is beside Cancel.
    assert!(
        texts.iter().any(|(_, rect)| rect.left() > cancel.right()
            && (rect.center().y - cancel.center().y).abs() < 2.0),
        "Compare beside {cancel:?} in {texts:?}"
    );
    // The pictures are one row: the third is beside the first, not under it.
    let first = find("Rolling Hills");
    let third = find("Alpine Valley");
    assert!((third.center().y - first.center().y).abs() < 2.0);
    let _ = std::fs::remove_dir_all(parent);
}
