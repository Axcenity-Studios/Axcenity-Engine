//! LOCAL ONLY (not committed): the six first jobs walked in the drawn
//! editor, with the Scene View rendered (PR 1910's per-kind shaders let
//! lavapipe draw it), counting each click and the place it was in.
//!
//! `AXCENITY_WALK=<folder> cargo test -p axcenity-editor first_jobs_walk -- --ignored --test-threads 1`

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
        if at.y < 140.0 || at.x < crate::ribbon_tabs::modes::RAIL_WIDTH + 2.0 {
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
        // The topmost match: a button's name, not its group's caption.
        let found = self
            .recorder
            .texts()
            .iter()
            .filter(|t| {
                let plain: String = t
                    .text
                    .chars()
                    .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
                    .collect();
                plain.trim() == label && band.is_none_or(|b| b.contains(t.rect.center()))
            })
            .map(|t| t.rect)
            .min_by(|a, b| a.top().total_cmp(&b.top()));
        let Some(rect) = found else {
            self.steps.push(serde_json::json!({"missing": label}));
            return false;
        };
        self.click(rect.center(), label);
        true
    }

    fn key(&mut self, key: egui::Key, what: &str) {
        let app = &mut *self.app;
        self.recorder.key(
            key,
            egui::Modifiers::NONE,
            &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            },
        );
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

    /// Where the ground point `x, z` shows in the Scene view.
    fn world_point(&self, x: f32, z: f32) -> egui::Pos2 {
        let scene = rect_of(self.app, Pane::Scene).expect("the Scene");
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
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "walk-street")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "2-street");
        let before = count(walk.app, ClassName::Spline);
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Road"), top());
        let a = walk.scene_point(0.35, 0.7);
        let b = walk.scene_point(0.65, 0.75);
        walk.click(a, "road start");
        walk.click(b, "road end");
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(10);
        walk.shoot("drawn");
        let made = count(walk.app, ClassName::Spline) - before;
        walk.finish(serde_json::json!({"new splines": made}));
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
        let open = walk.app.layout.is_open(Pane::Terrain);
        let terrains = count(walk.app, ClassName::Terrain);
        walk.finish(serde_json::json!({"Terrain panel open": open, "terrains": terrains}));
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
