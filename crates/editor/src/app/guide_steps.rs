//! Clicks through the editor the way the beginner guides in `guides/` tell
//! a reader to, and saves a picture at each step with what to click marked.
//! Ignored, since it needs a GPU (lavapipe is enough) and only saves
//! pictures:
//!
//! `AXCENITY_SNAPSHOTS=<folder> cargo test -p axcenity-editor --bin axcenity-editor guide_steps -- --ignored`
//!
//! `TOUR_ONLY=<parts of names, comma-separated>` runs only the flows whose
//! names have one. Each step is `step-<guide>-<name>.png` with a `.json`
//! beside it naming the rectangles to circle; `guides/source/steps.py`
//! crops and marks them for the guides. Buttons are found by the text they
//! draw, so a renamed button shows up as a missing step (listed at the end
//! and in `missing-<name>.txt`), not a wrong picture.

use super::guide_snapshots::{
    copy_example, find, folder_of, house_view, house_weathering, lighting_weather, select, tall,
};
use super::*;
use crate::snapshot::Recorder;
use egui::{PointerButton, Rect, pos2};

mod flows;
mod kept_lines;
mod line_buses;
mod line_signs;
mod lines;
mod voices;

/// The window's size, in points (and pixels).
const SIZE: egui::Vec2 = egui::vec2(1600.0, 900.0);

/// The menu bar, the ribbon tabs and the ribbon.
fn top() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1600.0, 135.0))
}

/// The right-hand column: the Explorer over Properties.
fn side() -> Rect {
    Rect::from_min_max(pos2(1248.0, 140.0), pos2(1600.0, 900.0))
}

/// The Explorer, top right.
fn explorer() -> Rect {
    Rect::from_min_max(pos2(1248.0, 170.0), pos2(1600.0, 470.0))
}

/// Properties, under the Explorer.
fn properties() -> Rect {
    Rect::from_min_max(pos2(1248.0, 500.0), pos2(1600.0, 900.0))
}

/// The document area left of the side column.
fn main_area() -> Rect {
    Rect::from_min_max(pos2(0.0, 140.0), pos2(1248.0, 900.0))
}

/// A thing to circle in a step's picture.
#[derive(Clone, Copy)]
pub(super) enum Mark<'a> {
    /// Text drawn anywhere (the topmost match).
    Text(&'a str),
    /// Text drawn inside an area.
    In(&'a str, Rect),
    /// An area itself.
    Area(Rect),
    /// Text inside an area and what's to its right (a form row's value),
    /// up to `width` points from where the text starts.
    Row(&'a str, Rect, f32),
    /// An icon (a glyph of the icon font) inside an area.
    Glyph(&'a str, Rect),
}

/// One run through a sample, step by step.
pub(super) struct Flow<'a> {
    rec: Recorder,
    app: EditorApp,
    out: &'a std::path::Path,
    guide: &'static str,
    /// Runs before each drawn frame, for state a panel resets as it draws.
    every: Box<dyn Fn(&mut EditorApp)>,
    missing: &'a std::cell::RefCell<Vec<String>>,
    /// The run as a film: each settled picture and what the mouse and
    /// keyboard did between them, for `guides/source/film.py` to animate.
    film: Vec<serde_json::Value>,
    /// The folder the film's pictures go in.
    film_dir: PathBuf,
}

impl<'a> Flow<'a> {
    /// Saves the picture as it is now as the film's next state.
    fn film_state(&mut self) {
        let index = self.film.len();
        let name = format!("{index:04}.png");
        self.rec.save(&self.film_dir.join(&name), &[]);
        self.film.push(serde_json::json!({ "state": name }));
    }

    fn film_event(&mut self, event: serde_json::Value) {
        self.film.push(event);
    }

    fn draw(&mut self, frames: usize) {
        let Self {
            rec, app, every, ..
        } = self;
        rec.idle(frames, &mut |ui, rs| {
            every(app);
            app.frame(ui, Some(rs))
        });
        self.film_state();
    }

    fn input(&mut self, events: Vec<egui::Event>) {
        let Self {
            rec, app, every, ..
        } = self;
        rec.frame(events, &mut |ui, rs| {
            every(app);
            app.frame(ui, Some(rs))
        });
    }

    /// Notes that `what` wasn't drawn, with everything that was.
    fn missed(&self, step: &str, what: &str) {
        let name = format!("{}-{step}", self.guide);
        eprintln!("MISSING in {name}: {what:?}");
        self.missing.borrow_mut().push(format!("{name}: {what}"));
        let name = format!("{name}-{}", self.missing.borrow().len());
        let texts: Vec<String> = self
            .rec
            .texts()
            .iter()
            .map(|t| format!("{:?} at {:?}", t.text, t.rect))
            .collect();
        let _ = std::fs::write(
            self.out.join(format!("missing-{name}.txt")),
            texts.join("\n"),
        );
        self.rec
            .save(&self.out.join(format!("missing-{name}.png")), &[]);
    }

    fn rect(&self, step: &str, mark: Mark) -> Option<Rect> {
        let found = match mark {
            Mark::Text(text) => self.rec.find(text),
            Mark::In(text, area) => self.rec.find_in(text, Some(area)),
            Mark::Area(area) => Some(area),
            Mark::Glyph(..) => None,
            Mark::Row(text, area, width) => self.rec.find_in(text, Some(area)).map(|rect| {
                let right = (rect.min.x + width).min(area.max.x - 4.0).max(rect.max.x);
                Rect::from_min_max(
                    pos2(rect.min.x, rect.min.y - 3.0),
                    pos2(right, rect.max.y + 3.0),
                )
            }),
        };
        let found = match mark {
            Mark::Glyph(glyph, area) => self
                .rec
                .texts()
                .iter()
                .rfind(|t| t.text.trim() == glyph && area.contains(t.rect.center()))
                .map(|t| t.rect),
            _ => found,
        };
        if found.is_none() {
            let what = match mark {
                Mark::Text(text) | Mark::In(text, _) | Mark::Row(text, ..) => text,
                Mark::Glyph(..) => "an icon",
                Mark::Area(_) => "an area",
            };
            self.missed(step, what);
        }
        found
    }

    /// Clicks the middle of what `mark` finds, with `button`.
    fn press(&mut self, mark: Mark, button: PointerButton) -> bool {
        let Some(rect) = self.rect("click", mark) else {
            return false;
        };
        let at = rect.center();
        self.film_event(serde_json::json!({
            "click": [at.x, at.y],
            "right": button == PointerButton::Secondary,
        }));
        let Self {
            rec, app, every, ..
        } = self;
        rec.click_at(at, button, &mut |ui, rs| {
            every(app);
            app.frame(ui, Some(rs))
        });
        self.film_state();
        true
    }

    fn click(&mut self, text: &str) -> bool {
        self.press(Mark::Text(text), PointerButton::Primary)
    }

    fn click_in(&mut self, text: &str, area: Rect) -> bool {
        self.press(Mark::In(text, area), PointerButton::Primary)
    }

    fn right_click_in(&mut self, text: &str, area: Rect) -> bool {
        self.press(Mark::In(text, area), PointerButton::Secondary)
    }

    fn double_click_in(&mut self, text: &str, area: Rect) -> bool {
        let Some(rect) = self.rect("double click", Mark::In(text, area)) else {
            return false;
        };
        let at = rect.center();
        self.film_event(serde_json::json!({ "click": [at.x, at.y], "double": true }));
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.input(vec![egui::Event::PointerMoved(at)]);
        self.input(vec![
            button(true),
            button(false),
            button(true),
            button(false),
        ]);
        self.draw(2);
        true
    }

    /// Clicks at a point, as on a viewport or a timeline.
    fn click_at(&mut self, at: egui::Pos2) {
        self.film_event(serde_json::json!({ "click": [at.x, at.y] }));
        let Self {
            rec, app, every, ..
        } = self;
        rec.click_at(at, PointerButton::Primary, &mut |ui, rs| {
            every(app);
            app.frame(ui, Some(rs))
        });
        self.film_state();
    }

    fn hover_in(&mut self, text: &str, area: Rect) {
        if let Some(rect) = self.rect("hover", Mark::In(text, area)) {
            let at = rect.center();
            self.film_event(serde_json::json!({ "move": [at.x, at.y] }));
            self.input(vec![egui::Event::PointerMoved(at)]);
            self.draw(1);
        }
    }

    fn key(&mut self, key: egui::Key) {
        self.keys(key, egui::Modifiers::NONE);
    }

    fn keys(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        let mut name = key.name().to_owned();
        if modifiers.shift {
            name = format!("Shift+{name}");
        }
        if modifiers.command || modifiers.ctrl {
            name = format!("Ctrl+{name}");
        }
        self.film_event(serde_json::json!({ "key": name }));
        let Self {
            rec, app, every, ..
        } = self;
        rec.key(key, modifiers, &mut |ui, rs| {
            every(app);
            app.frame(ui, Some(rs))
        });
        self.film_state();
    }

    fn type_text(&mut self, text: &str) {
        self.film_event(serde_json::json!({ "type": text }));
        let Self {
            rec, app, every, ..
        } = self;
        rec.type_text(text, &mut |ui, rs| {
            every(app);
            app.frame(ui, Some(rs))
        });
        self.film_state();
    }

    /// Clicks the arrow left of a row in a tree (the Explorer), to open it.
    fn expand_in(&mut self, text: &str, area: Rect) {
        if let Some(rect) = self.rect("expand", Mark::In(text, area)) {
            self.click_at(pos2(rect.min.x - 32.0, rect.center().y));
        }
    }

    /// Turns the mouse wheel over `at`: positive `down` scrolls further
    /// down the content.
    fn scroll_at(&mut self, at: egui::Pos2, down: f32) {
        self.input(vec![egui::Event::PointerMoved(at)]);
        self.input(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -down),
            phase: egui::TouchPhase::Move,
            modifiers: Default::default(),
        }]);
        self.draw(3);
    }

    /// Scrolls the content under `at` until `text` shows (at most `tries`
    /// turns of the wheel).
    fn scroll_until(&mut self, text: &str, at: egui::Pos2, tries: usize) {
        for _ in 0..tries {
            if self.rec.find(text).is_some() {
                return;
            }
            self.scroll_at(at, 400.0);
        }
    }

    /// Draws frames until `text` shows (at most `frames`), for what loads
    /// on another thread.
    fn wait_for(&mut self, text: &str, frames: usize) {
        for _ in 0..frames {
            if self.rec.find(text).is_some() {
                break;
            }
            self.input(Vec::new());
        }
        self.draw(1);
    }

    /// Selects everything in the focused text field.
    fn select_all(&mut self) {
        self.keys(egui::Key::A, egui::Modifiers::COMMAND);
    }

    /// Drags with the left button from what `from` finds to `to`, saving
    /// the film's pictures along the way so the drag plays smoothly.
    fn drag(&mut self, from: Mark, to: egui::Pos2) -> bool {
        let Some(rect) = self.rect("drag", from) else {
            return false;
        };
        self.drag_points(rect.center(), to);
        true
    }

    fn drag_points(&mut self, from: egui::Pos2, to: egui::Pos2) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        self.film_event(serde_json::json!({ "move": [from.x, from.y] }));
        self.input(vec![egui::Event::PointerMoved(from)]);
        self.input(vec![button(from, true)]);
        self.film_event(serde_json::json!({ "press": [from.x, from.y] }));
        let steps = 8;
        for step in 1..=steps {
            let at = from.lerp(to, step as f32 / steps as f32);
            self.input(vec![egui::Event::PointerMoved(at)]);
            self.film_event(serde_json::json!({ "drag": [at.x, at.y] }));
            self.film_state();
        }
        self.input(vec![button(to, false)]);
        self.film_event(serde_json::json!({ "release": [to.x, to.y] }));
        self.draw(2);
    }

    /// Saves the step `name` with `marks` circled, in their order.
    fn shot(&mut self, name: &str, marks: &[Mark]) {
        let rects: Vec<Rect> = marks
            .iter()
            .filter_map(|&mark| self.rect(name, mark))
            .collect();
        let path = self.out.join(format!("step-{}-{name}.png", self.guide));
        self.rec.save(&path, &rects);
        let rects: Vec<[f32; 4]> = rects
            .iter()
            .map(|r| [r.min.x, r.min.y, r.max.x, r.max.y])
            .collect();
        self.film_event(serde_json::json!({ "mark": rects, "step": name }));
    }

    /// Moves the mouse off everything, so no hover text covers the picture.
    fn rest(&mut self) {
        self.input(vec![egui::Event::PointerMoved(pos2(800.0, 895.0))]);
        self.film_state();
    }
}

#[test]
#[ignore]
fn guide_steps() {
    let Ok(out) = std::env::var("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let out = PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let only = std::env::var("TOUR_ONLY").unwrap_or_default();
    let missing = std::cell::RefCell::new(Vec::new());
    let flow = |guide: &'static str,
                name: &str,
                example: Option<&str>,
                setup: &dyn Fn(&mut EditorApp),
                every: Box<dyn Fn(&mut EditorApp)>,
                steps: &dyn Fn(&mut Flow)| {
        let full = format!("{guide}-{name}");
        if !only.is_empty() && !only.split(',').any(|part| full.contains(part)) {
            return;
        }
        let Some(rec) = Recorder::new(SIZE) else {
            eprintln!("skipped: no graphics adapter");
            return;
        };
        let mut app = match example {
            None => EditorApp::new(None),
            Some(example) => EditorApp::new(Some(&copy_example(example))),
        };
        setup(&mut app);
        app.output.clear();
        let film_dir = out.join(format!("film-{full}"));
        let _ = std::fs::remove_dir_all(&film_dir);
        std::fs::create_dir_all(&film_dir).unwrap();
        let mut flow = Flow {
            rec,
            app,
            out: &out,
            guide,
            every,
            missing: &missing,
            film: Vec::new(),
            film_dir,
        };
        flow.draw(6);
        steps(&mut flow);
        std::fs::write(
            flow.film_dir.join("film.json"),
            serde_json::Value::Array(std::mem::take(&mut flow.film)).to_string(),
        )
        .unwrap();
        if let Some(project) = &flow.app.project {
            let _ = std::fs::remove_dir_all(&project.folder);
        }
    };
    let nothing = || -> Box<dyn Fn(&mut EditorApp)> { Box::new(|_| {}) };

    flows::all(&flow, &nothing);
    voices::voices(&flow);
    kept_lines::kept_lines(&flow);
    lines::lines(&flow);
    line_signs::line_signs(&flow);
    line_buses::line_buses(&flow);

    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join(format!("axcenity-guide-{}", std::process::id())),
    );
    let missing = missing.into_inner();
    if !missing.is_empty() {
        eprintln!("{} missing:\n{}", missing.len(), missing.join("\n"));
    }
}

pub(super) type FlowFn<'f> = dyn Fn(
        &'static str,
        &str,
        Option<&str>,
        &dyn Fn(&mut EditorApp),
        Box<dyn Fn(&mut EditorApp)>,
        &dyn Fn(&mut Flow),
    ) + 'f;
