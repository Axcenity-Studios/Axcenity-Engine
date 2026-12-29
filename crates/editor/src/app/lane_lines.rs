//! The selected road's painted lines picked and changed one by one
//! (`viewport/lane_lines.rs` draws them and takes the mouse;
//! `docs/architecture/splines.md`, Each line on its own). What's picked is
//! kept as places along the road's Spline (a point's number and how far on
//! to the next), so it stays put as the road is reshaped. Each change
//! rewrites the road's `LineMarkings` in one undo step, "Change Lane Line".

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_procedural::lane_lines::{self, LineMark, LineName, LineShape, LineStyle, Look};

use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::EditorApp;
use crate::history::Field;
use crate::layout::Pane;
use crate::properties::Edit;
use crate::theme::icons;
use crate::viewport::lane_lines::{LaneAction, LaneView};

/// Units between the points a line is picked and drawn by.
const SPACING: f32 = 1.0;
/// The shortest picked stretch, as a share of the road's length.
const SHORTEST: f64 = 1e-3;

/// One picked stretch: its line and where it starts and ends, as places
/// along the road's Spline.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pick {
    line: LineName,
    from: f64,
    to: f64,
}

/// The selected road's lines, and which stretches of them are picked.
#[derive(Default)]
pub(super) struct LanePicker {
    /// The road (its TerrainPath) these are of.
    road: Option<InstanceId>,
    /// The world's revision they were read at.
    revision: Option<u64>,
    shapes: Vec<LineShape>,
    stretches: Vec<Vec<(f64, f64, Look)>>,
    /// Where the road's Spline points lie, as shares of its length.
    points: Vec<f64>,
    /// The road's Spline.
    spline: Option<InstanceId>,
    picks: Vec<Pick>,
    /// The picks as the viewport takes them: their line in `shapes` and
    /// their ends as shares of the road's length.
    shown: Vec<(usize, f64, f64)>,
    /// Where the first pick was clicked, as a place, for Split here.
    clicked: Option<f64>,
    /// The last change was the wear slider's, so the next one joins its
    /// undo step.
    wearing: bool,
    /// The Lane Lines menu's More options are open.
    pub(super) more: bool,
}

/// The road whose lines can be picked: the selected TerrainPath, or the
/// one in the selected Spline (or the Spline of a selected point).
pub(super) fn road_of(world: &World, selected: InstanceId) -> Option<InstanceId> {
    let instance = world.get(selected)?;
    let spline = match instance.class() {
        ClassName::TerrainPath => return Some(selected),
        ClassName::Spline => selected,
        ClassName::SplinePoint => crate::splines::spline_of(world, selected)?,
        _ => return None,
    };
    world
        .get(spline)?
        .children()
        .iter()
        .copied()
        .find(|&child| {
            world
                .get(child)
                .is_some_and(|i| i.class() == ClassName::TerrainPath)
        })
}

impl LanePicker {
    /// Reads `road`'s lines again if it or the world changed, and forgets
    /// the picks when the road isn't the one they were of.
    pub(super) fn refresh(&mut self, world: &World, road: Option<InstanceId>) {
        if road != self.road {
            *self = LanePicker {
                road,
                more: self.more,
                ..LanePicker::default()
            };
        }
        let Some(road) = road else {
            return;
        };
        let revision = world.revision_version();
        if self.revision == Some(revision) {
            return;
        }
        self.revision = Some(revision);
        self.shapes = lane_lines::shapes(world, road, SPACING);
        self.points = lane_lines::point_fractions(world, road);
        self.spline = axcenity_procedural::paths::spline_of(world, road);
        let marks = marks_of(world, road);
        self.stretches = self
            .shapes
            .iter()
            .map(|shape| lane_lines::stretches(&shape.line, &marks, &self.points))
            .collect();
        self.picks
            .retain(|pick| self.shapes.iter().any(|shape| shape.line.name == pick.line));
        self.show();
    }

    /// The picks as shares of the road's length, for the viewport.
    fn show(&mut self) {
        self.shown = self
            .picks
            .iter()
            .filter_map(|pick| {
                let line = self.shapes.iter().position(|s| s.line.name == pick.line)?;
                let from = lane_lines::fraction_at(&self.points, pick.from);
                let to = lane_lines::fraction_at(&self.points, pick.to);
                Some((line, from, to))
            })
            .collect();
    }

    /// What the viewport draws and picks from, while a road is selected.
    pub(super) fn view(&self) -> Option<LaneView<'_>> {
        if self.road.is_none() || self.shapes.is_empty() {
            return None;
        }
        let look = self.shown.first().and_then(|&(line, from, to)| {
            let middle = (from + to) / 2.0;
            self.stretches
                .get(line)?
                .iter()
                .find(|(a, b, _)| middle >= *a && middle <= *b)
                .map(|s| s.2)
        });
        Some(LaneView {
            shapes: &self.shapes,
            stretches: &self.stretches,
            picked: &self.shown,
            look,
            spline: self.spline,
        })
    }

    /// Whether any stretch is picked (so Delete takes their lines off).
    pub(super) fn has_picks(&self) -> bool {
        self.road.is_some() && !self.picks.is_empty()
    }

    /// Lets go of the picks (Esc).
    pub(super) fn drop_picks(&mut self) -> bool {
        let had = !self.picks.is_empty();
        self.picks.clear();
        self.shown.clear();
        self.clicked = None;
        had
    }

    /// Picks the stretch of line `line` (in `shapes`) at `at` (a share of
    /// the road's length), or adds it to the picks (or takes it back).
    fn pick(&mut self, line: usize, at: f64, add: bool) {
        let (Some(shape), Some(stretches)) = (self.shapes.get(line), self.stretches.get(line))
        else {
            return;
        };
        let Some(&(from, to, _)) = stretches.iter().find(|(a, b, _)| at >= *a && at <= *b) else {
            return;
        };
        let place = |f: f64| lane_lines::place_at(&self.points, f);
        let pick = Pick {
            line: shape.line.name,
            from: place(from),
            to: place(to),
        };
        let clicked = place(at);
        if add {
            let inside = |p: &Pick| p.line == pick.line && clicked >= p.from && clicked <= p.to;
            if let Some(k) = self.picks.iter().position(inside) {
                self.picks.remove(k);
            } else {
                self.picks.push(pick);
            }
        } else {
            self.picks = vec![pick];
        }
        if self.picks.len() <= 1 || !add {
            self.clicked = Some(clicked);
        }
        self.show();
    }

    /// Moves pick `pick`'s start (`end` 0) or end to `at` (a share of the
    /// road's length), keeping it longer than nothing.
    fn move_end(&mut self, pick: usize, end: usize, at: f64) {
        let place = lane_lines::place_at(&self.points, at.clamp(0.0, 1.0));
        let Some(p) = self.picks.get_mut(pick) else {
            return;
        };
        let gap = SHORTEST * (self.points.len().saturating_sub(1).max(1)) as f64;
        if end == 0 {
            p.from = place.min(p.to - gap).max(0.0);
        } else {
            p.to = place.max(p.from + gap);
        }
        self.show();
    }

    /// The last place along the road (its last point's number).
    fn last_place(&self) -> f64 {
        self.points.len().saturating_sub(1).max(1) as f64
    }

    /// A pick's ends as a mark's: `None` at the road's own ends, so a
    /// change along all of it stays a whole-line change.
    fn ends(&self, pick: &Pick) -> (Option<f64>, Option<f64>) {
        let tiny = 1e-6;
        let from = (pick.from > tiny).then_some(pick.from);
        let to = (pick.to < self.last_place() - tiny).then_some(pick.to);
        (from, to)
    }
}

/// `road`'s LineMarkings, read.
fn marks_of(world: &World, road: InstanceId) -> Vec<LineMark> {
    match world
        .get(road)
        .and_then(|i| i.property("LineMarkings").cloned())
    {
        Some(Value::String(text)) => lane_lines::parse(&text),
        _ => Vec::new(),
    }
}

/// What a picked line is, in words, for the menu.
fn line_words(name: LineName) -> String {
    match name {
        LineName::Center => tr("Center line").to_owned(),
        LineName::Edge { left: true } => tr("Left edge line").to_owned(),
        LineName::Edge { left: false } => tr("Right edge line").to_owned(),
        LineName::Lane { left: true, number } => {
            tr_args("Lane line {number} on the left", &[("number", &number)])
        }
        LineName::Lane {
            left: false,
            number,
        } => tr_args("Lane line {number} on the right", &[("number", &number)]),
    }
}

fn lane_lines_heading(ui: &mut egui::Ui) {
    super::tool_panel::heading(ui, icons::ROAD_HORIZON, tr("Lane Lines"));
}

impl EditorApp {
    /// The Lane Lines menu over the Scene view while stretches of the
    /// selected road's lines are picked, unless it's docked as a tab
    /// ([`Pane::LaneLines`]); the shared tool menu (`app/tool_panel.rs`).
    pub(super) fn lane_lines_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        if !self.lane_lines.has_picks() || self.lane_lines.view().is_none() {
            return;
        }
        let menu = super::tool_panel::ToolMenu {
            pane: Pane::LaneLines,
            width: 300.0,
            start: super::tool_panel::Start::TopCenter,
        };
        let action = self.tool_menu(
            ctx,
            viewport,
            menu,
            |_, ui| lane_lines_heading(ui),
            |app, ui| app.lane_line_rows(ui),
        );
        if let Some(action) = action.flatten() {
            self.lane_line_action(action);
            ctx.request_repaint();
        }
    }

    /// The Lane Lines tab: the menu, docked.
    pub(super) fn lane_lines_pane(&mut self, ui: &mut egui::Ui) {
        if !self.lane_lines.has_picks() || self.lane_lines.view().is_none() {
            Self::tool_menu_waiting(
                ui,
                tr("Select a road and click one of its painted lines to change it here."),
            );
            return;
        }
        lane_lines_heading(ui);
        ui.separator();
        if let Some(action) = self.lane_line_rows(ui) {
            self.lane_line_action(action);
        }
    }

    /// The menu's rows for the picked stretches: what's picked, then what
    /// it can be (`viewport::lane_lines::rows`).
    fn lane_line_rows(&mut self, ui: &mut egui::Ui) -> Option<LaneAction> {
        let look = self.lane_lines.view()?.look?;
        let picks = self.lane_lines.picks.len();
        let what = match self.lane_lines.picks.first() {
            Some(pick) if picks == 1 => line_words(pick.line),
            _ => tr_args("{count} stretches picked", &[("count", &picks)]),
        };
        ui.weak(what);
        let selected = crate::theme::overlay::SELECTED;
        crate::viewport::lane_lines::rows(ui, look, &mut self.lane_lines.more, selected)
    }

    /// Reads the selected road's lines for the viewport, when one is
    /// selected outside Play.
    pub(super) fn refresh_lane_lines(&mut self) {
        let road = if self.playing() {
            None
        } else {
            self.selected.and_then(|id| road_of(&self.world, id))
        };
        self.lane_lines.refresh(&self.world, road);
    }

    /// Does what the mouse or the bar did to the selected road's lines.
    pub(super) fn lane_line_action(&mut self, action: LaneAction) {
        let Some(road) = self.lane_lines.road else {
            return;
        };
        let wearing = matches!(action, LaneAction::Wear(_));
        if !(wearing && self.lane_lines.wearing) {
            self.history.seal();
        }
        self.lane_lines.wearing = wearing;
        match action {
            LaneAction::Pick { line, at, add } => self.lane_lines.pick(line, at, add),
            LaneAction::MoveEnd { pick, end, at } => self.lane_lines.move_end(pick, end, at),
            LaneAction::Style(style) => self.change_lane_lines(road, |m| m.style = Some(style)),
            LaneAction::Color(color) => self.change_lane_lines(road, |m| m.color = Some(color)),
            LaneAction::Wear(wear) => self.change_lane_lines(road, |m| m.wear = Some(wear)),
            LaneAction::Split => {
                let picker = &mut self.lane_lines;
                if let (Some(first), Some(at)) = (picker.picks.first_mut(), picker.clicked)
                    && at > first.from
                    && at < first.to
                {
                    first.from = at;
                    picker.show();
                }
            }
            LaneAction::Reset => {
                let mut marks = marks_of(&self.world, road);
                for pick in self.lane_lines.picks.clone() {
                    let (from, to) = self.lane_lines.ends(&pick);
                    marks = lane_lines::reset(&marks, pick.line, from, to);
                }
                self.write_lane_marks(road, &marks);
            }
        }
    }

    /// Delete or Backspace with stretches picked: their lines come off.
    /// Returns whether it took the key.
    pub(super) fn delete_lane_lines(&mut self) -> bool {
        let selected_road = self.selected.and_then(|id| road_of(&self.world, id));
        if self.playing()
            || !self.lane_lines.has_picks()
            || selected_road != self.lane_lines.road
            || self.lane_lines.view().is_none()
        {
            return false;
        }
        self.lane_line_action(LaneAction::Style(LineStyle::None));
        true
    }

    /// Each picked stretch changed by `change`, in one undo step.
    fn change_lane_lines(&mut self, road: InstanceId, change: impl Fn(&mut LineMark)) {
        let mut marks = marks_of(&self.world, road);
        for pick in self.lane_lines.picks.clone() {
            let (from, to) = self.lane_lines.ends(&pick);
            let mut mark = LineMark {
                line: Some(pick.line),
                from,
                to,
                ..LineMark::default()
            };
            change(&mut mark);
            marks = lane_lines::set(&marks, mark);
        }
        self.write_lane_marks(road, &marks);
    }

    fn write_lane_marks(&mut self, road: InstanceId, marks: &[LineMark]) {
        let text = lane_lines::write(marks);
        self.change(
            road,
            Field::Property("LineMarkings"),
            axcenity_locale::tr("Change Lane Line").to_owned(),
            vec![Edit::Property("LineMarkings", Value::String(text))],
        );
    }
}
