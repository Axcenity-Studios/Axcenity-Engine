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
    /// Where the mouse is: every move glides from here in small steps, as
    /// a hand does, so hover and drag-over states get their frames (Paul
    /// 2026-12-29: a jump straight to the spot passed where his click did
    /// nothing).
    pointer: egui::Pos2,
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
            pointer: (SIZE / 2.0).to_pos2(),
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

    /// Moves the mouse from where it is to `at` the way a hand does: a
    /// step of at most 12 points each, a few steps a frame, the last
    /// frames slowing onto the spot.
    fn glide(&mut self, at: egui::Pos2) {
        let from = self.pointer;
        let steps = ((at - from).length() / 12.0).ceil().clamp(1.0, 80.0) as usize;
        let app = &mut *self.app;
        let mut show = |ui: &mut egui::Ui, rs: &_| {
            ui.ctx().set_pixels_per_point(1.0);
            app.frame(ui, Some(rs));
        };
        let point = |k: usize| from + (at - from) * (k as f32 / steps as f32);
        // Most of the way in bunches of eight, the last eight one a frame.
        let fast = steps.saturating_sub(8);
        let mut k = 0;
        while k < fast {
            let end = (k + 8).min(fast);
            let moves = (k + 1..=end)
                .map(|k| egui::Event::PointerMoved(point(k)))
                .collect();
            self.recorder.frame(moves, &mut show);
            k = end;
        }
        for k in fast + 1..=steps {
            self.recorder
                .frame(vec![egui::Event::PointerMoved(point(k))], &mut show);
        }
        self.pointer = at;
    }

    fn click(&mut self, at: egui::Pos2, what: &str) {
        let place = self.place(at);
        self.glide(at);
        let before = self.app.output.lines().len();
        let offer_before = self.app.toasts.offer.as_ref().map(|o| o.text.clone());
        let toasts_before: Vec<String> = self
            .app
            .toasts
            .texts()
            .into_iter()
            .map(str::to_owned)
            .collect();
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
        // What the editor said to the click (the status line, the Console,
        // a new offer), so a refused click that says nothing shows.
        let mut said: Vec<String> = self.app.output.lines()
            [before.min(self.app.output.lines().len())..]
            .iter()
            .map(|line| line.text.clone())
            .collect();
        if let Some(offer) = self.app.toasts.offer.as_ref().map(|o| o.text.clone())
            && Some(&offer) != offer_before.as_ref()
        {
            said.push(offer);
        }
        // And a toast (a refused station click warns in one).
        for text in self.app.toasts.texts() {
            if !toasts_before.iter().any(|t| t == text) && !said.iter().any(|s| s == text) {
                said.push(text.to_owned());
            }
        }
        self.steps
            .push(serde_json::json!({"click": what, "place": place, "said": said}));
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
    /// Clicks the icon `glyph` drawn nearest `near` (a button with no
    /// name under it, as on a road's stretch bar), or notes it missing.
    fn click_glyph(&mut self, glyph: &str, near: egui::Pos2, what: &str) -> bool {
        let found = self
            .recorder
            .texts()
            .iter()
            .filter(|t| t.text.trim() == glyph)
            .map(|t| t.rect.center())
            .min_by(|a, b| a.distance(near).total_cmp(&b.distance(near)));
        let Some(at) = found else {
            self.steps.push(serde_json::json!({"missing": what}));
            return false;
        };
        self.click(at, what);
        true
    }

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
        self.glide(at);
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
        self.glide(from);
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
        // A hand's drag: small steps, one a frame.
        let steps = ((to - from).length() / 10.0).ceil().clamp(8.0, 60.0) as usize;
        for k in 1..=steps {
            let at = from + (to - from) * (k as f32 / steps as f32);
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
        self.pointer = to;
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

/// Where a picked house's ghost stands now, if one is armed.
fn house_ghost(app: &EditorApp) -> Option<axcenity_render::glam::Vec3> {
    app.placing
        .as_ref()
        .and_then(|p| p.at.as_ref())
        .map(|pose| pose.foot.as_vec3())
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

/// The bottom of the Scene view, where the tool bar sits (not the
/// right-hand column).
fn bottom() -> Option<egui::Rect> {
    Some(egui::Rect::from_min_max(
        egui::pos2(0.0, SIZE.y - 120.0),
        egui::pos2(SIZE.x - 420.0, SIZE.y),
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
        let before = count(walk.app, ClassName::FloorPlan);
        walk.click_text(tr("Quick Building"), top());
        // Since 2026-12-29 Quick Building opens a menu of houses; since
        // 2026-12-30 the house picked is a ghost, waiting on open ground
        // in view, put down where it's clicked.
        walk.click_text(tr("Brick Cottage"), None);
        walk.idle(6);
        walk.shoot("its ghost");
        let ghost = house_ghost(walk.app);
        if let Some(at) = ghost {
            let on_it = walk.screen_of(at);
            walk.click(on_it, "on its ghost");
        }
        walk.idle(10);
        walk.shoot("built");
        let made = count(walk.app, ClassName::FloorPlan) - before;
        walk.finish(
            serde_json::json!({"floor plans added": made, "ghost at": ghost.map(|v| v.to_array())}),
        );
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
    // A train line as a beginner makes it (draw a track, add two
    // stations, press Play), then the clicks that failed for Paul: near a
    // track's end, on a short track, and on the second of two tracks side
    // by side (coordinator 2026-12-29, after PR 1989). Each must work or
    // say why not: every station click keeps what the editor said.
    let diagonal: &[(f32, f32)] = &[(-230.0, -230.0), (230.0, 230.0)];
    // Name, track, a second track, stations, then Play or not.
    type Points<'a> = &'a [(f32, f32)];
    let jobs: [(&str, Points, Points, Points, bool); 4] = [
        (
            "3-train",
            diagonal,
            &[],
            &[(-115.0, -115.0), (115.0, 115.0)],
            true,
        ),
        (
            "3b-station-near-the-end",
            diagonal,
            &[],
            &[(-212.0, -212.0)],
            false,
        ),
        (
            "3c-station-on-a-short-track",
            &[(-60.0, 0.0), (60.0, 0.0)],
            &[],
            &[(0.0, 0.0)],
            false,
        ),
        (
            "3d-station-on-the-second-of-two-tracks",
            &[(-230.0, -40.0), (230.0, -40.0)],
            &[(-230.0, 40.0), (230.0, 40.0)],
            &[(0.0, 40.0)],
            false,
        ),
    ];
    for (job, track, second, stations, play) in jobs {
        if !wanted(job) {
            continue;
        }
        // The Terrain of the part sample: 512 units (179 m) a side.
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-train")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, job);
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Trains"), top());
        walk.click_text(tr("Train line"), top());
        if !(walk.app.transit.drawing_track && walk.app.road_tool.is_some()) {
            walk.click_text(tr("Draw track"), below_ribbon());
        }
        // Over the whole Terrain, from above (not a click).
        walk.app.viewport.look_at(
            axcenity_render::glam::Vec3::new(0.0, 700.0, 1.0),
            axcenity_render::glam::Vec3::ZERO,
        );
        walk.idle(4);
        let draw = |walk: &mut Walk, points: &[(f32, f32)], what: &str| {
            for (k, &(x, z)) in points.iter().enumerate() {
                let at = walk.world_point(x, z);
                walk.click(at, &format!("{what} point {}", k + 1));
            }
            walk.key(egui::Key::Enter, "Enter");
            if walk.app.road_tool.is_some() {
                walk.key(egui::Key::Escape, "Escape");
            }
            walk.idle(6);
        };
        draw(&mut walk, track, "track");
        walk.shoot("track drawn");
        if !second.is_empty() {
            walk.click_text(tr("Draw more track"), None);
            draw(&mut walk, second, "second track");
            walk.shoot("second track drawn");
        }
        // Step 2 starts by itself once the track tool is put down.
        if !walk.app.transit.adding {
            walk.click_text(tr("Add stations"), below_ribbon());
        }
        for (k, &(x, z)) in stations.iter().enumerate() {
            let at = walk.world_point(x, z);
            // What the marker says before the click, then the click.
            walk.hover(at);
            walk.shoot(&format!("over station {}", k + 1));
            walk.click(at, &format!("station {}", k + 1));
        }
        let stops = count(walk.app, ClassName::TransitStop);
        if walk.app.transit.adding {
            walk.click_text(tr("Done adding"), bottom());
        }
        walk.idle(6);
        walk.shoot("line");
        let mut played = false;
        if play {
            played = walk.click_text(tr("Play to watch it run"), None);
            walk.idle(10);
            walk.shoot("running");
            walk.idle(10);
            walk.shoot("running on");
            played &= walk.app.playing();
            walk.click_text(tr("Stop"), top());
        }
        let lines = count(walk.app, ClassName::TransitLine);
        let tracks = count(walk.app, ClassName::Spline);
        walk.finish(serde_json::json!({
            "lines": lines,
            "track splines": tracks,
            "stops": stops,
            "played": played,
        }));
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
        walk.click_text("Rolling Hills", None);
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
        // The street drawn on the first day, then picked again. It's drawn
        // on open ground: drawn along the roads sample's road, it now joins
        // that road and no street is made.
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-road-point")));
        app.graphics = low();
        app.viewport
            .look_at(Vec3::new(-70.0, 150.0, 190.0), Vec3::new(-70.0, 0.0, 40.0));
        let mut walk = Walk::new(&mut app, &dir, "8-road-point");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Road"), top());
        let a = walk.world_point(-150.0, 80.0);
        let b = walk.world_point(-40.0, 80.0);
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
        let middle = walk.world_point(-95.0, 80.0);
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
    // And once in an awkward spot: right by the living room's west wall.
    for (job, from_point_light, by_wall) in [
        ("11-lamp", false, false),
        ("11b-lamp-via-point-light", true, false),
        ("11c-lamp-by-a-wall", false, true),
    ] {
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
        let room = if by_wall {
            walk.screen_of(Vec3::new(-14.6, 0.5, -3.0))
        } else {
            walk.screen_of(Vec3::new(-9.0, 0.5, -3.0))
        };
        walk.click_text(tr("World"), rail());
        walk.click_text(tr("Lights"), top());
        if from_point_light {
            walk.click_text(tr("Point Light"), below_ribbon());
            walk.click(room, "in the living room (lands on the roof)");
            walk.idle(4);
            walk.shoot("offered");
            walk.click_text(tr("Ceiling Light"), None);
        } else {
            walk.click_text(tr("Ceiling Light"), below_ribbon());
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

/// Each placing job once more in an awkward spot (coordinator 2026-12-29,
/// after Paul's station click did nothing where the walk's passed: near an
/// end, at the terrain's edge, among trees), and the jobs Paul struggled
/// with most: joining two road ends and moving the joint, and drawing a
/// river into a lake. A refused click must say why: each click's step
/// keeps what the editor said to it.
#[test]
#[ignore]
fn awkward_and_new_jobs() {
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
    // Above the roads sample's tree line beside the road (not a click).
    let over_trees = |app: &mut EditorApp| {
        app.viewport
            .look_at(Vec3::new(-40.0, 45.0, 55.0), Vec3::new(-12.0, 0.0, 25.0));
    };

    if wanted("1b-house-among-trees") {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "walk-house-trees")));
        app.graphics = low();
        over_trees(&mut app);
        let mut walk = Walk::new(&mut app, &dir, "1b-house-among-trees");
        let before = count(walk.app, ClassName::FloorPlan);
        walk.click_text(tr("Quick Building"), top());
        walk.click_text(tr("Brick Cottage"), None);
        walk.idle(6);
        walk.shoot("its ghost");
        let ghost = house_ghost(walk.app);
        // Tried on the road first: refused, saying why.
        let road = walk
            .app
            .world
            .get(walk.app.world.workspace())
            .and_then(|w| {
                w.children()
                    .iter()
                    .copied()
                    .find(|&c| walk.app.world.get(c).is_some_and(|i| i.name() == "Road"))
            })
            .and_then(|road| {
                // The road's point nearest the ghost: in view, as the
                // camera stepped back to show the ghost.
                let near = ghost.unwrap_or(Vec3::ZERO);
                crate::splines::points(&walk.app.world, road)
                    .into_iter()
                    .filter_map(|point| position_of(walk.app, point))
                    .min_by(|a, b| a.distance(near).total_cmp(&b.distance(near)))
            });
        let mut on_the_road = None;
        if let Some(at) = road {
            let over = walk.screen_of(at);
            walk.hover(over);
            walk.shoot("over the road");
            on_the_road = walk
                .app
                .placing
                .as_ref()
                .and_then(|p| p.at.as_ref())
                .and_then(|pose| pose.verdict.reason().map(str::to_owned));
            walk.click(over, "on the road");
        }
        let after_road = count(walk.app, ClassName::FloorPlan) - before;
        if let Some(at) = ghost {
            let on_it = walk.screen_of(at);
            walk.click(on_it, "where its ghost waited");
        }
        walk.idle(10);
        walk.shoot("built");
        let made = count(walk.app, ClassName::FloorPlan) - before;
        walk.finish(serde_json::json!({
            "floor plans added": made,
            "added on the road": after_road,
            "over the road": on_the_road,
            "ghost at": ghost.map(|v| v.to_array()),
        }));
    }
    if wanted("2b-street-off-the-edge") {
        // The part sample's Terrain ends at x = 256: a street drawn out
        // past its edge.
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-street-edge")));
        app.graphics = low();
        app.viewport
            .look_at(Vec3::new(230.0, 120.0, 130.0), Vec3::new(240.0, 0.0, 0.0));
        let mut walk = Walk::new(&mut app, &dir, "2b-street-off-the-edge");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Road"), top());
        for (k, x) in [190.0, 235.0, 285.0].into_iter().enumerate() {
            let at = walk.world_point(x, 0.0);
            walk.click(at, &format!("street point {}", k + 1));
        }
        walk.key(egui::Key::Enter, "Enter");
        walk.key(egui::Key::Escape, "Escape");
        walk.idle(10);
        walk.shoot("drawn");
        let paths = walk.app.world.all_of(ClassName::TerrainPath).count();
        walk.finish(serde_json::json!({"roads": paths}));
    }
    if wanted("5b-character-among-trees") {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "walk-character-trees")));
        app.graphics = low();
        over_trees(&mut app);
        let mut walk = Walk::new(&mut app, &dir, "5b-character-among-trees");
        walk.click_text(tr("Characters"), rail());
        walk.click_text(tr("Character"), top());
        walk.click_text(tr("Character"), below_ribbon());
        walk.idle(10);
        walk.shoot("placed");
        let at = walk.app.selected.and_then(|id| position_of(walk.app, id));
        let seen = at.is_some_and(|at| walk.app.viewport.shows(at, 5.2));
        walk.finish(serde_json::json!({
            "at": at.map(|v| v.to_array()),
            "in view": seen,
        }));
    }
    if wanted("13-join-road-ends") {
        // Two streets in a row with a gap, joined end to end, then the
        // joint moved.
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-join")));
        app.graphics = low();
        app.viewport
            .look_at(Vec3::new(-60.0, 150.0, 220.0), Vec3::new(-60.0, 0.0, 70.0));
        let mut walk = Walk::new(&mut app, &dir, "13-join-road-ends");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Road"), top());
        for (x, what) in [(-160.0, "first street start"), (-100.0, "first street end")] {
            let at = walk.world_point(x, 80.0);
            walk.click(at, what);
        }
        walk.key(egui::Key::Enter, "Enter");
        for (x, what) in [(-20.0, "second street start"), (40.0, "second street end")] {
            let at = walk.world_point(x, 80.0);
            walk.click(at, what);
        }
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(6);
        walk.shoot("two streets");
        let before = walk.app.world.all_of(ClassName::TerrainPath).count();
        walk.steps
            .push(serde_json::json!({"joining": "starts here"}));
        let end = walk.world_point(-100.0, 80.0);
        walk.click(end, "the first street's end");
        let start = walk.world_point(-20.0, 80.0);
        walk.hover(start);
        walk.shoot("about to join");
        walk.click(start, "the second street's start");
        walk.key(egui::Key::Enter, "Enter");
        walk.key(egui::Key::Escape, "Escape");
        walk.idle(10);
        walk.shoot("joined");
        let after = walk.app.world.all_of(ClassName::TerrainPath).count();
        walk.steps
            .push(serde_json::json!({"moving the joint": "starts here"}));
        // The joint: the point where the first street ended.
        let road = walk
            .app
            .world
            .all_of(ClassName::TerrainPath)
            .last()
            .and_then(|path| walk.app.world.get(path)?.parent());
        let joint = road.and_then(|road| {
            crate::splines::points(&walk.app.world, road)
                .into_iter()
                .filter_map(|p| Some((p, position_of(walk.app, p)?)))
                .min_by(|a, b| {
                    let d = |v: Vec3| (v.x + 100.0).abs() + (v.z - 80.0).abs();
                    d(a.1).total_cmp(&d(b.1))
                })
        });
        let middle = walk.world_point(-130.0, 80.0);
        walk.click(middle, "the street");
        if let Some((_, at)) = joint {
            let from = walk.screen_of(at);
            walk.drag(
                from,
                from + egui::vec2(0.0, -50.0),
                egui::Modifiers::NONE,
                "drag the joint",
            );
        }
        walk.idle(10);
        walk.shoot("moved");
        let moved = joint.and_then(|(p, _)| position_of(walk.app, p));
        let roads_at_end = walk.app.world.all_of(ClassName::TerrainPath).count();
        walk.finish(serde_json::json!({
            "roads before joining": before,
            "after": after,
            "joint before": joint.map(|(_, at)| at.to_array()),
            "joint after": moved.map(|v| v.to_array()),
            "roads at the end": roads_at_end,
        }));
    }
    if wanted("15-road-point-buttons") {
        // A street with a bend, then changed with the bar beside each
        // stretch (elevated roads thread, PR 2005): a point added in the
        // first stretch, the second made straight, the new point moved.
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-road-buttons")));
        app.graphics = low();
        app.viewport
            .look_at(Vec3::new(-70.0, 150.0, 190.0), Vec3::new(-70.0, 0.0, 40.0));
        let mut walk = Walk::new(&mut app, &dir, "15-road-point-buttons");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Road"), top());
        let corners = [(-150.0, 80.0), (-60.0, 80.0), (0.0, 20.0)];
        for (k, &(x, z)) in corners.iter().enumerate() {
            let at = walk.world_point(x, z);
            walk.click(at, &format!("street point {}", k + 1));
        }
        walk.key(egui::Key::Enter, "Enter");
        walk.key(egui::Key::Escape, "Escape");
        walk.idle(6);
        walk.steps
            .push(serde_json::json!({"changing it": "starts here"}));
        let spline = walk
            .app
            .world
            .all_of(ClassName::TerrainPath)
            .last()
            .and_then(|path| walk.app.world.get(path)?.parent());
        let points =
            |app: &EditorApp| spline.map_or(0, |s| crate::splines::points(&app.world, s).len());
        let before = points(walk.app);
        // The street, by its asphalt beside the first stretch's middle.
        let first = walk.world_point(-105.0, 82.0);
        walk.click(first, "the street");
        walk.shoot("selected");
        let plus = walk.click_glyph(crate::theme::icons::PLUS_CIRCLE, first, "add a point");
        let added = points(walk.app);
        // The second stretch's toggle: straight.
        let second = walk.world_point(-30.0, 50.0);
        let toggled = walk.click_glyph(
            crate::theme::icons::BEZIER_CURVE,
            second,
            "make it straight",
        ) || walk.click_glyph(
            crate::theme::icons::LINE_SEGMENT,
            second,
            "make it straight",
        );
        walk.idle(4);
        walk.shoot("straight");
        // Drag the added point (the middle of the first stretch) away.
        let new_point = spline.and_then(|s| {
            let ids = crate::splines::points(&walk.app.world, s);
            ids.get(1)
                .and_then(|&p| position_of(walk.app, p).map(|at| (p, at)))
        });
        if let Some((_, at)) = new_point {
            let from = walk.screen_of(at);
            // Far enough for a real bend: about a road's width and more.
            walk.drag(
                from,
                from + egui::vec2(0.0, -120.0),
                egui::Modifiers::NONE,
                "drag the new point",
            );
        }
        let status: Vec<String> = walk
            .app
            .output
            .lines()
            .iter()
            .rev()
            .take(2)
            .map(|line| line.text.clone())
            .collect();
        walk.steps
            .push(serde_json::json!({"said after the drag": status}));
        walk.idle(6);
        walk.shoot("moved");
        let moved = new_point.and_then(|(p, _)| position_of(walk.app, p));
        let selected = walk
            .app
            .selected
            .and_then(|id| walk.app.world.get(id))
            .map(|i| format!("{} {}", i.class().as_str(), i.name()));
        walk.finish(serde_json::json!({
            "points before": before,
            "after the plus": added,
            "plus found": plus,
            "toggle found": toggled,
            "new point before": new_point.map(|(_, at)| at.to_array()),
            "after the drag": moved.map(|v| v.to_array()),
            "moved metres": new_point
                .zip(moved)
                .map(|((_, a), b)| a.distance(b) * 0.35),
            "selected at the end": selected,
        }));
    }
    // Making a track longer, and two tracks end to end made one, from a
    // plain goal (coordinator 2026-12-29: without knowing the button's
    // name). A beginner looks in the line's steps for more track, and joins
    // two tracks the way two roads join: by drawing from one's end to the
    // other's start.
    if wanted("16-make-a-track-longer") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-track-longer")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "16-make-a-track-longer");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Trains"), top());
        walk.click_text(tr("Train line"), top());
        if !(walk.app.transit.drawing_track && walk.app.road_tool.is_some()) {
            walk.click_text(tr("Draw track"), below_ribbon());
        }
        walk.app
            .viewport
            .look_at(Vec3::new(0.0, 700.0, 1.0), Vec3::ZERO);
        walk.idle(4);
        for (k, x) in [-220.0, 0.0].into_iter().enumerate() {
            let at = walk.world_point(x, 0.0);
            walk.click(at, &format!("track point {}", k + 1));
        }
        walk.key(egui::Key::Enter, "Enter");
        if walk.app.road_tool.is_some() {
            walk.key(egui::Key::Escape, "Escape");
        }
        walk.idle(6);
        walk.shoot("short track");
        let length = |app: &EditorApp| -> f32 {
            app.world
                .all_of(ClassName::Spline)
                .map(|s| {
                    let points: Vec<Vec3> = crate::splines::points(&app.world, s)
                        .into_iter()
                        .filter_map(|p| position_of(app, p))
                        .collect();
                    points.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()
                })
                .fold(0.0, f32::max)
                * 0.35
        };
        let before = length(walk.app);
        walk.steps
            .push(serde_json::json!({"longer": "starts here"}));
        walk.click_text(tr("Draw more track"), None);
        let at = walk.world_point(220.0, 0.0);
        walk.click(at, "on to here");
        walk.key(egui::Key::Enter, "Enter");
        if walk.app.road_tool.is_some() {
            walk.key(egui::Key::Escape, "Escape");
        }
        walk.idle(6);
        walk.shoot("longer");
        let after = length(walk.app);
        let tracks = count(walk.app, ClassName::Spline);
        walk.finish(serde_json::json!({
            "metres before": before,
            "longest track after": after,
            "tracks": tracks,
        }));
    }
    if wanted("16b-two-tracks-made-one") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-tracks-one")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "16b-two-tracks-made-one");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Trains"), top());
        walk.click_text(tr("Railway"), top());
        walk.app
            .viewport
            .look_at(Vec3::new(0.0, 700.0, 1.0), Vec3::ZERO);
        walk.idle(4);
        for (what, xs) in [
            ("first track", [-220.0, -40.0]),
            ("second track", [40.0, 220.0]),
        ] {
            for (k, x) in xs.into_iter().enumerate() {
                let at = walk.world_point(x, 0.0);
                walk.click(at, &format!("{what} point {}", k + 1));
            }
            walk.key(egui::Key::Enter, "Enter");
        }
        walk.idle(6);
        walk.shoot("two tracks");
        let before = count(walk.app, ClassName::Spline);
        walk.steps
            .push(serde_json::json!({"make them one track": "starts here"}));
        // As two roads join: from one's end to the other's start.
        let end = walk.world_point(-40.0, 0.0);
        walk.click(end, "the first track's end");
        let start = walk.world_point(40.0, 0.0);
        walk.hover(start);
        walk.shoot("about to join");
        walk.click(start, "the second track's start");
        walk.key(egui::Key::Enter, "Enter");
        walk.key(egui::Key::Escape, "Escape");
        walk.idle(8);
        walk.shoot("joined");
        let after = count(walk.app, ClassName::Spline);
        walk.finish(serde_json::json!({
            "tracks before": before,
            "tracks after": after,
        }));
    }
    if wanted("16c-two-tracks-joined-by-their-button") {
        // The same two tracks, made one as a beginner would without
        // knowing how roads join: click a track, take what it offers
        // (transit thread, PR 2041).
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-tracks-button")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "16c-two-tracks-joined-by-their-button");
        walk.click_text(tr("Transport"), rail());
        walk.click_text(tr("Trains"), top());
        walk.click_text(tr("Railway"), top());
        walk.app
            .viewport
            .look_at(Vec3::new(0.0, 700.0, 1.0), Vec3::ZERO);
        walk.idle(4);
        for (what, xs) in [
            ("first track", [-220.0, -40.0]),
            ("second track", [40.0, 220.0]),
        ] {
            for (k, x) in xs.into_iter().enumerate() {
                let at = walk.world_point(x, 0.0);
                walk.click(at, &format!("{what} point {}", k + 1));
            }
            walk.key(egui::Key::Enter, "Enter");
        }
        walk.key(egui::Key::Escape, "Escape");
        walk.idle(6);
        let before = count(walk.app, ClassName::Spline);
        walk.steps
            .push(serde_json::json!({"make them one track": "starts here"}));
        let first = walk.world_point(-130.0, 0.0);
        walk.click(first, "the first track");
        walk.idle(4);
        walk.shoot("selected");
        let offered = walk.has_text(tr("Join these two tracks"));
        walk.click_text(tr("Join these two tracks"), None);
        walk.idle(8);
        walk.shoot("joined");
        let after = count(walk.app, ClassName::Spline);
        walk.finish(serde_json::json!({
            "offered": offered,
            "tracks before": before,
            "tracks after": after,
        }));
    }
    if wanted("14-river-into-lake") {
        let mut app = EditorApp::new(Some(&copy_of_example("part", "walk-river")));
        app.graphics = low();
        let mut walk = Walk::new(&mut app, &dir, "14-river-into-lake");
        // Hills first, as job 4 makes them.
        walk.click_text(tr("World"), rail());
        walk.click_text(tr("Terrain"), top());
        walk.idle(4);
        walk.click_text(tr("Generate a landscape"), None);
        walk.idle(4);
        walk.click_text("Rolling Hills", None);
        for _ in 0..240 {
            if walk.has_text(tr("Hold to compare")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
            walk.idle(1);
        }
        walk.click_text(tr("Use this landscape"), None);
        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            walk.idle(1);
            if !walk.has_text(tr("Hold to compare")) {
                break;
            }
        }
        // Over the hills from higher up (not a click).
        walk.app
            .viewport
            .look_at(Vec3::new(0.0, 160.0, 200.0), Vec3::new(0.0, 0.0, 20.0));
        walk.idle(10);
        walk.shoot("hills");
        walk.steps.push(serde_json::json!({"water": "starts here"}));
        let terrain = walk.app.world.all_of(ClassName::Terrain).next();
        let painted = |app: &EditorApp| {
            terrain.map_or(0.0, |t| {
                crate::terrain_studio::water_cover(&app.world, t, None).painted
            })
        };
        walk.click_text("Water", None);
        walk.shoot("water step");
        // The Water step arms Lake at once (else its card's row).
        if walk.has_text(tr("Paint a pond or lake")) {
            walk.click_text(tr("Paint a pond or lake"), None);
        }
        // A lake: a few strokes round a spot in front.
        let lake = walk.world_point(30.0, 60.0);
        for (dx, dy) in [(-40.0, 0.0), (0.0, -30.0), (0.0, 30.0)] {
            walk.drag(
                lake + egui::vec2(dx, dy),
                lake + egui::vec2(-dx, -dy) + egui::vec2(40.0, 0.0),
                egui::Modifiers::NONE,
                "paint the lake",
            );
        }
        walk.idle(6);
        walk.shoot("lake");
        let lake_share = painted(walk.app);
        if walk.has_text(tr("Draw a river")) {
            walk.click_text(tr("Draw a river"), None);
        } else {
            walk.click_text("River", bottom());
        }
        walk.idle(2);
        walk.shoot("river tool");
        // From the hills behind, down to the lake.
        for (k, (x, z)) in [(-120.0, -80.0), (-70.0, -30.0), (-20.0, 20.0), (25.0, 55.0)]
            .into_iter()
            .enumerate()
        {
            let at = walk.world_point(x, z);
            walk.click(at, &format!("river point {}", k + 1));
        }
        walk.key(egui::Key::Enter, "Enter");
        walk.idle(10);
        walk.shoot("river");
        let river_share = painted(walk.app);
        walk.key(egui::Key::Escape, "Escape");
        // A lower look along it (not a click).
        walk.app
            .viewport
            .look_at(Vec3::new(-60.0, 50.0, 120.0), Vec3::new(0.0, 0.0, 30.0));
        walk.idle(10);
        walk.shoot("from the bank");
        walk.finish(serde_json::json!({
            "painted share with the lake": lake_share,
            "with the river": river_share,
        }));
    }
}

mod plants;
