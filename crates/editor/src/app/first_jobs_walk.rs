//! The first jobs (and the second day's) walked in the drawn editor, the
//! Scene View rendered, counting each click and the place it was in, and
//! saving a picture a step (coordinator 2026-12-29: keep it as a check to
//! run after each big change; `docs/editor/shell.md`). Needs a GPU, or
//! lavapipe with scene shaders it can run.
//!
//! `AXCENITY_WALK=<folder> cargo test -p axcenity-editor --bin axcenity-editor first_jobs_walk -- --ignored --test-threads 1`
//! (`second_day_walk` the same way; `AXCENITY_WALK_ONLY=2-street` for some).

use super::tests::copy_of_example;
use super::*;
use crate::snapshot::Recorder;
use axcenity_locale::tr;

const SIZE: egui::Vec2 = egui::vec2(1920.0, 1080.0);

struct Walk<'a> {
    recorder: Recorder,
    app: &'a mut EditorApp,
    dir: PathBuf,
    job: &'static str,
    steps: Vec<serde_json::Value>,
    shot: usize,
}

fn rect_of(app: &EditorApp, pane: Pane) -> Option<egui::Rect> {
    app.layout
        .dock
        .iter_leaves()
        .find(|(_, leaf)| leaf.tabs.contains(&pane))
        .map(|(_, leaf)| leaf.rect)
}

impl<'a> Walk<'a> {
    fn new(app: &'a mut EditorApp, dir: &Path, job: &'static str) -> Self {
        let mut walk = Self {
            recorder: Recorder::new(SIZE).expect("a GPU"),
            app,
            dir: dir.to_owned(),
            job,
            steps: Vec::new(),
            shot: 0,
        };
        walk.idle(8);
        walk.shoot("start");
        walk
    }

    fn idle(&mut self, frames: usize) {
        let app = &mut *self.app;
        self.recorder
            .idle(frames, &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            });
    }

    fn place(&self, at: egui::Pos2) -> String {
        if let Some(scene) = rect_of(self.app, Pane::Scene)
            && scene.contains(at)
            && at.y > scene.top() + 30.0
        {
            return "Scene".into();
        }
        for pane in [
            Pane::Properties,
            Pane::Explorer,
            Pane::Roads,
            Pane::Lines,
            Pane::Terrain,
        ] {
            if rect_of(self.app, pane).is_some_and(|r| r.contains(at)) {
                return pane.label().to_owned();
            }
        }
        // A ribbon menu drops over the Scene's tab row.
        if at.y < 175.0 || at.x < crate::ribbon_tabs::modes::RAIL_WIDTH + 2.0 {
            return "Ribbon and rail".into();
        }
        format!("other ({:.0}, {:.0})", at.x, at.y)
    }

    fn click(&mut self, at: egui::Pos2, what: &str) {
        let place = self.place(at);
        let app = &mut *self.app;
        self.recorder.click_at(
            at,
            egui::PointerButton::Primary,
            &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            },
        );
        self.idle(4);
        self.steps
            .push(serde_json::json!({"click": what, "place": place}));
        self.shoot(what);
    }

    /// Clicks the text `label` (within `band`, if given). False when not
    /// drawn.
    fn click_text(&mut self, label: &str, band: Option<egui::Rect>) -> bool {
        // The topmost match: a button's name, not its group's caption;
        // else a text ending in it (a numbered step, "6 Finishes").
        let texts = self.recorder.texts();
        let plain = |text: &str| -> String {
            text.chars()
                .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
                .collect::<String>()
                .trim()
                .to_owned()
        };
        let find = |fits: &dyn Fn(&str) -> bool| {
            texts
                .iter()
                .filter(|t| {
                    fits(&plain(&t.text)) && band.is_none_or(|b| b.contains(t.rect.center()))
                })
                .map(|t| t.rect)
                .min_by(|a, b| a.top().total_cmp(&b.top()))
        };
        let ending = format!(" {label}");
        let found = find(&|text| text == label).or_else(|| find(&|text| text.ends_with(&ending)));
        let Some(rect) = found else {
            self.steps.push(serde_json::json!({"missing": label}));
            return false;
        };
        self.click(rect.center(), label);
        true
    }

    /// Whether `label` is drawn anywhere now.
    fn has_text(&self, label: &str) -> bool {
        self.recorder.texts().iter().any(|t| {
            let plain: String = t
                .text
                .chars()
                .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
                .collect();
            plain.trim() == label
        })
    }

    /// Moves the mouse to `at` without a click (what it shows there).
    fn hover(&mut self, at: egui::Pos2) {
        let app = &mut *self.app;
        let mut show = |ui: &mut egui::Ui, rs: &_| {
            ui.ctx().set_pixels_per_point(1.0);
            app.frame(ui, Some(rs));
        };
        for _ in 0..3 {
            self.recorder
                .frame(vec![egui::Event::PointerMoved(at)], &mut show);
        }
        self.idle(2);
    }

    fn key(&mut self, key: egui::Key, what: &str) {
        self.key_with(key, egui::Modifiers::NONE, what);
    }

    /// Holds `modifiers` down from the next frame (egui reads them from
    /// these events).
    fn hold(&mut self, modifiers: egui::Modifiers) {
        let app = &mut *self.app;
        self.recorder.frame(
            vec![egui::Event::ModifiersChanged(modifiers)],
            &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            },
        );
    }

    fn key_with(&mut self, key: egui::Key, modifiers: egui::Modifiers, what: &str) {
        self.hold(modifiers);
        let app = &mut *self.app;
        self.recorder
            .key(key, modifiers, &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            });
        self.hold(egui::Modifiers::NONE);
        self.idle(4);
        self.steps.push(serde_json::json!({"key": what}));
    }

    fn type_text(&mut self, text: &str) {
        let app = &mut *self.app;
        self.recorder
            .type_text(text, &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            });
        self.idle(3);
        self.steps.push(serde_json::json!({"type": text}));
    }

    fn shoot(&mut self, what: &str) {
        let name = format!(
            "{}-{:02}-{}",
            self.job,
            self.shot,
            what.to_lowercase().replace([' ', '/'], "-")
        );
        self.shot += 1;
        // Errors so far, after each picture: which step brought one.
        let errors = self
            .app
            .output
            .lines()
            .iter()
            .filter(|line| line.kind == crate::output::OutputKind::Error)
            .count();
        if errors > 0 {
            self.steps
                .push(serde_json::json!({"errors by now": errors}));
        }
        self.recorder
            .save(&self.dir.join(format!("{name}.png")), &[]);
    }

    fn scene_point(&self, fx: f32, fy: f32) -> egui::Pos2 {
        let scene = rect_of(self.app, Pane::Scene).expect("the Scene");
        egui::pos2(
            scene.left() + scene.width() * fx,
            scene.top() + scene.height() * fy,
        )
    }

    /// Presses at `from`, moves to `to` in steps and lets go there (with
    /// `modifiers` held), as one click.
    fn drag(&mut self, from: egui::Pos2, to: egui::Pos2, modifiers: egui::Modifiers, what: &str) {
        let place = self.place(from);
        let app = &mut *self.app;
        let mut show = |ui: &mut egui::Ui, rs: &_| {
            ui.ctx().set_pixels_per_point(1.0);
            app.frame(ui, Some(rs));
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        self.recorder.frame(
            vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::PointerMoved(from),
            ],
            &mut show,
        );
        self.recorder.frame(vec![button(from, true)], &mut show);
        for k in 1..=8 {
            let at = from + (to - from) * (k as f32 / 8.0);
            self.recorder
                .frame(vec![egui::Event::PointerMoved(at)], &mut show);
        }
        self.recorder.frame(
            vec![
                button(to, false),
                egui::Event::ModifiersChanged(egui::Modifiers::NONE),
            ],
            &mut show,
        );
        self.idle(4);
        self.steps
            .push(serde_json::json!({"click": what, "drag": true, "place": place}));
        self.shoot(what);
    }

    /// Where the point `at` shows in the Scene view.
    fn screen_of(&self, at: axcenity_render::glam::Vec3) -> egui::Pos2 {
        // The 3D view's own rectangle (under the Scene tab's bar), as
        // the editor projects with it.
        let scene = self
            .app
            .viewport_rect
            .or_else(|| rect_of(self.app, Pane::Scene))
            .expect("the Scene");
        let view = axcenity_scene::CameraView::new(
            self.app.viewport.render_camera(),
            scene.width() / scene.height(),
        );
        let s = view.project_point(at).expect("in front of the camera");
        scene.center() + egui::vec2(s.x * scene.width() * 0.5, -s.y * scene.height() * 0.5)
    }

    /// Where the ground point `x, z` shows in the Scene view.
    fn world_point(&self, x: f32, z: f32) -> egui::Pos2 {
        // The 3D view's own rectangle (under the Scene tab's bar), as
        // the editor projects with it.
        let scene = self
            .app
            .viewport_rect
            .or_else(|| rect_of(self.app, Pane::Scene))
            .expect("the Scene");
        let view = axcenity_scene::CameraView::new(
            self.app.viewport.render_camera(),
            scene.width() / scene.height(),
        );
        let s = view
            .project_point(axcenity_render::glam::Vec3::new(x, 0.0, z))
            .expect("in front of the camera");
        scene.center() + egui::vec2(s.x * scene.width() * 0.5, -s.y * scene.height() * 0.5)
    }

    fn finish(self, result: serde_json::Value) {
        let clicks = self
            .steps
            .iter()
            .filter(|s| s.get("click").is_some())
            .count();
        let mut places: Vec<String> = self
            .steps
            .iter()
            .filter_map(|s| s.get("place").and_then(|p| p.as_str()).map(str::to_owned))
            .collect();
        places.dedup();
        let mut unique = places.clone();
        unique.sort();
        unique.dedup();
        // A first job must leave the Console without errors.
        let errors: Vec<String> = self
            .app
            .output
            .lines()
            .iter()
            .filter(|line| line.kind == crate::output::OutputKind::Error)
            .map(|line| line.text.clone())
            .collect();
        let json = serde_json::json!({
            "job": self.job,
            "console errors": errors,
            "clicks": clicks,
            "places": unique,
            "steps": self.steps,
            "result": result,
        });
        println!("{json}");
        std::fs::write(
            self.dir.join(format!("{}.json", self.job)),
            json.to_string(),
        )
        .unwrap();
    }
}

fn top() -> Option<egui::Rect> {
    Some(egui::Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(SIZE.x, 140.0),
    ))
}

fn rail() -> Option<egui::Rect> {
    Some(egui::Rect::from_min_max(
        egui::pos2(0.0, 60.0),
        egui::pos2(crate::ribbon_tabs::modes::RAIL_WIDTH + 4.0, SIZE.y),
    ))
}

fn below_ribbon() -> Option<egui::Rect> {
    Some(egui::Rect::from_min_max(
        egui::pos2(0.0, 120.0),
        SIZE.to_pos2(),
    ))
}

fn count(app: &EditorApp, class: ClassName) -> usize {
    app.world.all_of(class).count()
}

#[test]
#[ignore]
fn first_jobs_walk() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("AXCENITY_WALK_ONLY").ok();
    let wanted = |job: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|j| j == job))
    };
    let low = || axcenity_render::GraphicsSettings::preset(axcenity_render::Quality::Low);

    if wanted("1-house") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-house")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "1-house");
        walk.click_text(tr("Quick Building"), top());
        walk.idle(10);
        walk.shoot("built");
        let made = count(walk.app, ClassName::BuildingGenerator);
        walk.finish(serde_json::json!({"BuildingGenerators": made}));
    }
    if wanted("2-street") {
        // As a person would (coordinator 2026-12-29): open ground in a new
        // project, a street of about 60 m (171 units) with one bend, then a
        // second street that meets it.
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-street")));
        app.graphics = low();
        // Over open ground west of the block (not a click).
        app.viewport.look_at(
            axcenity_render::glam::Vec3::new(-70.0, 150.0, 190.0),
            axcenity_render::glam::Vec3::new(-70.0, 0.0, 40.0),
        );
        let mut walk = Walk::new(&mut app, &dir, "2-street");
        let before = count(walk.app, ClassName::Spline);
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Road"), top());
        // The first street: 90 units east, then a bend south-east.
        for (k, (x, z)) in [(-150.0, 80.0), (-60.0, 80.0), (0.0, 20.0)]
            .into_iter()
            .enumerate()
        {
            let at = walk.world_point(x, z);
            walk.click(at, &format!("first street point {}", k + 1));
        }
        walk.key(egui::Key::Enter, "Enter");
        // The second: from the south, ending on the first's straight part.
        let start = walk.world_point(-110.0, -20.0);
        walk.click(start, "second street start");
        let join = walk.world_point(-110.0, 80.0);
        walk.hover(join);
        walk.shoot("about to join");
        walk.click(join, "second street end, on the first");
        walk.key(egui::Key::Enter, "Enter");
        walk.key(egui::Key::Escape, "Escape");
        walk.idle(10);
        walk.shoot("drawn");
        // A closer look at where they meet (not a click).
        walk.app.viewport.look_at(
            axcenity_render::glam::Vec3::new(-125.0, 30.0, 115.0),
            axcenity_render::glam::Vec3::new(-110.0, 0.0, 80.0),
        );
        walk.idle(10);
        walk.shoot("the join");
        let made = count(walk.app, ClassName::Spline) - before;
        let paths = walk.app.world.all_of(ClassName::TerrainPath).count();
        walk.finish(serde_json::json!({"new splines": made, "roads": paths}));
    }
    if wanted("3-train") {
        // The Terrain of the part sample: two stations need about 330 m
        // (940 units) of track, more than the roads sample's field.
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-train")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "3-train");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Trains"), top());
        walk.click_text(tr("Train line"), top());
        walk.click_text(tr("Draw track"), below_ribbon());
        // Zoomed out over the whole Terrain first (not a click).
        walk.app.viewport.look_at(
            axcenity_render::glam::Vec3::new(0.0, 700.0, 1.0),
            axcenity_render::glam::Vec3::ZERO,
        );
        walk.idle(4);
        for (k, (x, z)) in [
            (-240.0, 200.0),
            (240.0, 200.0),
            (240.0, -200.0),
            (-240.0, -200.0),
        ]
        .into_iter()
        .enumerate()
        {
            let at = walk.world_point(x, z);
            walk.click(at, &format!("track point {}", k + 1));
        }
        walk.key(egui::Key::Enter, "Enter");
        walk.key(egui::Key::Escape, "Escape (Drawing… Esc to stop)");
        walk.idle(6);
        walk.shoot("track drawn");
        // Step 2 starts by itself once the track tool is put down.
        let adding = walk.app.transit.adding || walk.click_text(tr("Add stations"), below_ribbon());
        if adding {
            let s1 = walk.world_point(0.0, 200.0);
            walk.click(s1, "station 1");
            let s2 = walk.world_point(0.0, -200.0);
            walk.click(s2, "station 2");
            walk.click_text(tr("Done adding"), below_ribbon());
        }
        walk.idle(6);
        walk.shoot("line");
        let lines = count(walk.app, ClassName::TransitLine);
        let stops = count(walk.app, ClassName::TransitStop);
        walk.finish(serde_json::json!({"lines": lines, "stops": stops}));
    }
    if wanted("4-landscape") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-land")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "4-landscape");
        walk.click_text(tr("World"), rail());
        walk.click_text(tr("Terrain"), top());
        walk.idle(6);
        walk.shoot("terrain");
        // Its panel, or the Terrain Studio at the top of Properties.
        let open = walk.app.layout.is_open(Pane::Terrain)
            || walk.recorder.find(tr("Terrain Studio")).is_some();
        // Opening the tool isn't a landscape (coordinator 2026-12-29): on
        // until there are hills, by the flat land's own button.
        walk.click_text(tr("Generate a landscape"), None);
        walk.idle(4);
        walk.click_text(tr("Rolling Hills"), None);
        // The preview grows on a thread: wait for it, in real time.
        let mut previewed = false;
        for _ in 0..240 {
            if walk.has_text(tr("Hold to compare")) {
                previewed = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
            walk.idle(1);
        }
        walk.shoot("preview");
        walk.click_text(tr("Use this landscape"), None);
        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            walk.idle(1);
            if !walk.has_text(tr("Hold to compare")) {
                break;
            }
        }
        walk.idle(10);
        walk.shoot("used");
        // A look across it from higher up (not a click).
        walk.app.viewport.look_at(
            axcenity_render::glam::Vec3::new(0.0, 160.0, 260.0),
            axcenity_render::glam::Vec3::ZERO,
        );
        walk.idle(10);
        walk.shoot("hills");
        let terrains = count(walk.app, ClassName::Terrain);
        walk.finish(serde_json::json!({
            "Terrain panel open": open,
            "terrains": terrains,
            "previewed": previewed,
        }));
    }
    if wanted("5-character") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-character")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "5-character");
        let before = walk.app.world.len();
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Character"), top());
        walk.click_text(tr("Character"), below_ribbon());
        walk.idle(10);
        walk.shoot("placed");
        let selected = walk
            .app
            .selected
            .and_then(|id| walk.app.world.get(id))
            .map(|i| i.class().as_str().to_owned());
        let added = walk.app.world.len() - before;
        walk.finish(serde_json::json!({"selected": selected, "instances added": added}));
    }
    if wanted("6-evening") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-evening")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "6-evening");
        let lighting = walk
            .app
            .world
            .find_first_child(walk.app.world.root(), "Lighting");
        let clock = |app: &EditorApp| {
            lighting
                .and_then(|l| app.world.get(l))
                .and_then(|l| l.property("ClockTime").cloned())
                .map(|v| format!("{v:?}"))
        };
        let before = clock(walk.app);
        walk.click_text("Ctrl+K", top());
        walk.type_text("evening");
        walk.shoot("typed");
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(10);
        walk.shoot("evening");
        let after = clock(walk.app);
        walk.finish(serde_json::json!({"ClockTime before": before, "after": after}));
    }
}

/// Where `id`'s Position is, or the first of its parts'.
fn position_of(app: &EditorApp, id: InstanceId) -> Option<axcenity_render::glam::Vec3> {
    let value = app.world.get(id)?.property("Position")?.as_vector3()?;
    Some(axcenity_render::glam::Vec3::new(value.x, value.y, value.z))
}

/// The six jobs of a second day (coordinator 2026-12-29): change a wall's
/// material, move a road point, delete some trees in an area, set a
/// character's clothes, add a lamp to a room, and undo a mistake then save.
#[test]
#[ignore]
fn second_day_walk() {
    use axcenity_render::glam::Vec3;
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("AXCENITY_WALK_ONLY").ok();
    let wanted = |job: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|j| j == job))
    };
    let low = || axcenity_render::GraphicsSettings::preset(axcenity_render::Quality::Low);
    let ctrl = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;

    if wanted("7-wall-material") {
        let mut app = EditorApp::new(Some(&copy_of_example("floor-plans", "walk-wall")));
        app.graphics = low();
        // Looking at the house's front from outside (not a click).
        app.viewport
            .look_at(Vec3::new(0.0, 14.0, -55.0), Vec3::new(0.0, 4.0, -10.0));
        let mut walk = Walk::new(&mut app, &dir, "7-wall-material");
        // Plain wall between the upstairs windows.
        let wall = walk.scene_point(0.5, 0.34);
        walk.click(wall, "a wall");
        let selected = walk
            .app
            .selected
            .and_then(|id| walk.app.world.get(id))
            .map(|i| format!("{} {}", i.class().as_str(), i.name()));
        // The finish tiles lead a selected wall's Properties; before
        // that they were only the floor plan's last step, in the pill.
        if !walk.has_text("Stucco") {
            walk.click_text("Finishes", below_ribbon());
        }
        walk.idle(4);
        walk.shoot("finish tiles");
        walk.click_text("Stucco", below_ribbon());
        walk.idle(6);
        walk.shoot("changed");
        let finish = walk
            .app
            .selected
            .and_then(|id| walk.app.world.get(id))
            .and_then(|i| i.property("OutsideFinish").cloned())
            .map(|v| format!("{v:?}"));
        walk.finish(serde_json::json!({"selected": selected, "OutsideFinish": finish}));
    }
    if wanted("8-road-point") {
        // The street drawn on the first day, then picked again.
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "walk-road-point")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "8-road-point");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Road"), top());
        let a = walk.scene_point(0.35, 0.7);
        let b = walk.scene_point(0.65, 0.75);
        walk.click(a, "road start");
        walk.click(b, "road end");
        walk.key(egui::Key::Enter, "Enter");
        walk.key(egui::Key::Escape, "Escape");
        walk.key(egui::Key::Escape, "Escape (nothing selected)");
        walk.steps
            .push(serde_json::json!({"second day": "starts here"}));
        let street = walk
            .app
            .world
            .all_of(ClassName::TerrainPath)
            .last()
            .and_then(|path| walk.app.world.get(path)?.parent());
        let point = street.and_then(|s| crate::splines::points(&walk.app.world, s).last().copied());
        let before = point.and_then(|p| position_of(walk.app, p));
        let middle = walk.scene_point(0.5, 0.725);
        walk.click(middle, "the street");
        let selected = walk
            .app
            .selected
            .and_then(|id| walk.app.world.get(id))
            .map(|i| format!("{} {}", i.class().as_str(), i.name()));
        if let Some(at) = before {
            let from = walk.screen_of(at);
            walk.drag(
                from,
                from + egui::vec2(60.0, -40.0),
                egui::Modifiers::NONE,
                "drag its end point",
            );
        }
        let after = point.and_then(|p| position_of(walk.app, p));
        walk.finish(serde_json::json!({
            "selected by the click": selected,
            "point before": before.map(|v| v.to_array()),
            "after": after.map(|v| v.to_array()),
        }));
    }
    if wanted("9-delete-trees") {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "walk-trees")));
        app.graphics = low();
        // Above the tree line beside the road (not a click).
        app.viewport
            .look_at(Vec3::new(-40.0, 45.0, 55.0), Vec3::new(-12.0, 0.0, 25.0));
        let mut walk = Walk::new(&mut app, &dir, "9-delete-trees");
        let before = walk.app.world.len();
        // Ctrl+Alt+drag selects in a box, round part of the tree line.
        let a = walk.scene_point(0.3, 0.3);
        let b = walk.scene_point(0.6, 0.65);
        walk.drag(a, b, ctrl | egui::Modifiers::ALT, "box round some trees");
        let picked = walk.app.selection.len();
        let kinds: std::collections::BTreeSet<String> = walk
            .app
            .selection
            .iter()
            .filter_map(|id| walk.app.world.get(*id))
            .map(|i| i.class().as_str().to_owned())
            .collect();
        walk.steps
            .push(serde_json::json!({"selected kinds": kinds}));
        walk.key(egui::Key::Delete, "Delete");
        walk.idle(6);
        walk.shoot("deleted");
        let after = walk.app.world.len();
        walk.finish(
            serde_json::json!({"selected": picked, "instances before": before, "after": after}),
        );
    }
    if wanted("10-clothes") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-clothes")));
        app.graphics = low();
        // Where the editor keeps Character Studio's files (main sets it).
        app.set_characters_folder(Some(dir.join("characters")));
        let mut walk = Walk::new(&mut app, &dir, "10-clothes");
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Character"), top());
        walk.click_text(tr("Character"), below_ribbon());
        walk.idle(6);
        walk.click_text(tr("Character Studio"), top());
        walk.idle(10);
        walk.shoot("studio");
        walk.click_text("Clothing", None);
        walk.idle(6);
        walk.shoot("clothing page");
        // The first garment tile the page names.
        let garment = ["Fisherman sweater", "Grey T-shirt", "Hoodie", "T-shirt"]
            .into_iter()
            .find(|name| walk.has_text(tr(name)));
        if let Some(name) = garment {
            walk.click_text(tr(name), None);
            walk.idle(8);
            walk.shoot("wearing it");
        }
        walk.click_text(tr("Done"), None);
        walk.idle(8);
        walk.shoot("back in the scene");
        walk.finish(serde_json::json!({"garment": garment}));
    }
    // A lamp in a room, the way a new person starts: World > Lights, where
    // the ceiling lamp sits beside Point Light; then the same from Point
    // Light, which lands on the roof and offers the ceiling lamp.
    for (job, from_point_light) in [("11-lamp", false), ("11b-lamp-via-point-light", true)] {
        if !wanted(job) {
            continue;
        }
        let mut app = EditorApp::new(Some(&copy_of_example("floor-plans", "walk-lamp")));
        app.graphics = low();
        // Over the house, looking down into its rooms (not a click).
        app.viewport
            .look_at(Vec3::new(0.0, 60.0, 5.0), Vec3::new(0.0, 0.0, 0.0));
        let mut walk = Walk::new(&mut app, &dir, job);
        let lamps = |app: &EditorApp| count(app, ClassName::PlanCeilingLight);
        let lights = |app: &EditorApp| count(app, ClassName::PointLight);
        let (lamps_before, lights_before) = (lamps(walk.app), lights(walk.app));
        // The living room: the plan's x 0-12, y 0-14 at (-15, -10).
        let room = walk.screen_of(Vec3::new(-9.0, 0.5, -3.0));
        walk.click_text(tr("World"), rail());
        walk.click_text(tr("Lights"), top());
        if from_point_light {
            walk.click_text(tr("Point Light"), below_ribbon());
            walk.click(room, "in the living room (lands on the roof)");
            walk.idle(4);
            walk.shoot("offered");
            walk.click_text(tr("Ceiling lamp"), None);
        } else {
            walk.click_text(tr("Ceiling lamp"), below_ribbon());
        }
        walk.shoot("tool");
        walk.hover(room);
        walk.click(room, "in the living room");
        walk.idle(6);
        walk.shoot("placed");
        let lamps_after = lamps(walk.app);
        // How it looks at night, from above and from inside the living
        // room (not clicks).
        let lighting = walk.app.world.lighting();
        let _ =
            walk.app
                .world
                .set_property(lighting, "ClockTime", axcenity_core::Value::Number(21.0));
        walk.idle(8);
        walk.shoot("at night from above");
        walk.app.select_from_viewport(None);
        walk.app
            .viewport
            .look_at(Vec3::new(-13.0, 4.0, 2.0), Vec3::new(-6.0, 1.0, -8.0));
        walk.idle(8);
        walk.shoot("at night in the room");
        let lights_after = lights(walk.app);
        walk.finish(serde_json::json!({
            "ceiling lamps before": lamps_before,
            "after": lamps_after,
            "PointLights before": lights_before,
            "PointLights after": lights_after,
        }));
    }
    if wanted("12-undo-save") {
        let folder = copy_of_example("part", "walk-undo");
        let world_file = folder.join("world.json");
        let mut app = EditorApp::new(Some(&folder));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "12-undo-save");
        let block = walk
            .app
            .world
            .find_first_child(walk.app.world.workspace(), "Block");
        if let Some(at) = block.and_then(|b| position_of(walk.app, b)) {
            let on = walk.screen_of(at);
            walk.click(on, "the block");
        }
        walk.key(egui::Key::Delete, "Delete (the mistake)");
        walk.shoot("deleted");
        walk.key_with(egui::Key::Z, ctrl, "Ctrl+Z");
        walk.shoot("undone");
        let modified = || {
            std::fs::metadata(&world_file)
                .and_then(|m| m.modified())
                .ok()
        };
        let saved_before = modified();
        walk.key_with(egui::Key::S, ctrl, "Ctrl+S");
        walk.idle(6);
        walk.shoot("saved");
        let back = walk
            .app
            .world
            .find_first_child(walk.app.world.workspace(), "Block")
            .is_some();
        let saved = modified() != saved_before;
        walk.finish(serde_json::json!({"block back": back, "saved": saved}));
    }
}

mod plants;
