//! Picking and changing a road's painted lines one by one in the Scene
//! View (`docs/architecture/splines.md`, Each line on its own): with a road
//! selected, the painted line under the mouse lights up, a click picks the
//! stretch of it under the mouse (Shift or Ctrl adds another or takes it
//! back), and a bar beside it offers what it can be: no line, passing
//! (dashed), solid, no passing (double), passing from one side only, its
//! colour and wear, Split here and Back to the road's own. A picked
//! stretch's ends are round dots to drag along the road. Delete and
//! Backspace take the line off the picked stretches (`app/lane_lines.rs`).
//! The bar is simple first: Passing, No passing, Solid and No line, with
//! the rest under More options.
//!
//! The road's own handles (its points, and the orange line through them)
//! come first: a press on one of them is the road's.

use axcenity_locale::tr;
use axcenity_procedural::lane_lines::{
    LineShape, LineStyle, Look, WHITE_PAINT as WHITE, YELLOW_PAINT,
};
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke};

use crate::screen::Screen;

/// Points from a line within which the mouse is over it, at least.
const NEAR: f32 = 6.0;
/// Points across a stretch end's dot, and from it within which it's grabbed.
const DOT: f32 = 5.0;
const GRAB: f32 = 8.0;
/// A line under the mouse, before it's picked.
const HOVER: Color32 = Color32::from_rgba_premultiplied(230, 236, 245, 200);

/// The selected road's lines, as the app gives them to the viewport.
pub struct LaneView<'a> {
    /// Each line's middle along the road ([`LineShape`]).
    pub shapes: &'a [LineShape],
    /// Each line's stretches as shares of the road's length, and their
    /// looks (`lane_lines::stretches`), in the order of `shapes`.
    pub stretches: &'a [Vec<(f64, f64, Look)>],
    /// The picked stretches: their line (in `shapes`), and where they start
    /// and end as shares of the road's length.
    pub picked: &'a [(usize, f64, f64)],
    /// The first picked stretch's look, for the bar.
    pub look: Option<Look>,
    /// The road's Spline, whose points come before its lines.
    pub spline: Option<axcenity_core::InstanceId>,
}

/// What the mouse did to the selected road's lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LaneAction {
    /// The stretch of line `line` (in [`LaneView::shapes`]) `at` (a share
    /// of the road's length) was clicked; with `add` (Shift or Ctrl held)
    /// it's added to the picked ones, or taken back if it was one.
    Pick {
        line: usize,
        at: f64,
        add: bool,
    },
    /// Picked stretch `pick`'s start (`end` 0) or end (1) was dragged to
    /// `at`.
    MoveEnd {
        pick: usize,
        end: usize,
        at: f64,
    },
    /// From the bar: the picked stretches become this.
    Style(LineStyle),
    Color(axcenity_core::Color3),
    Wear(f32),
    /// The first picked stretch is cut where it was clicked, and its half
    /// after the cut picked.
    Split,
    /// The picked stretches go back to the road's own lines.
    Reset,
}

/// What the viewport remembers between frames about the lines.
#[derive(Debug, Default)]
pub struct LaneState {
    /// What this frame lights up, drawn over the road's own overlay.
    shapes: Vec<egui::Shape>,
    /// A picked stretch's end being dragged: (pick, end).
    drag: Option<(usize, usize)>,
    /// A press on a line, held until it's let go so nothing else takes it.
    held: bool,
    /// The bar's More options are open.
    more: bool,
}

/// The nearest line to `pointer` on screen within reach, and how far along
/// the road (a share of its length) the mouse is beside it.
fn line_under(screen: &Screen, shapes: &[LineShape], pointer: egui::Pos2) -> Option<(usize, f64)> {
    let mut best: Option<(f32, usize, f64)> = None;
    for (k, shape) in shapes.iter().enumerate() {
        let n = shape.points.len();
        if n < 2 {
            continue;
        }
        for i in 0..n - 1 {
            let (a, b) = (shape.points[i], shape.points[i + 1]);
            let Some([sa, sb]) = screen.line(a, b) else {
                continue;
            };
            let (away, t) = to_segment(pointer, sa, sb);
            // At least NEAR, more where the line is wide on screen.
            let reach = NEAR.max(0.6 / screen.studs_per_point(a.lerp(b, t)).max(1e-4));
            if away <= reach && best.is_none_or(|(d, ..)| away < d) {
                let at = (i as f64 + f64::from(t)) / (n - 1) as f64;
                best = Some((away, k, at));
            }
        }
    }
    best.map(|(_, k, at)| (k, at))
}

/// How far `p` is from the segment `a`-`b`, and how far along it (0 to 1)
/// the nearest point is.
fn to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> (f32, f32) {
    let ab = b - a;
    let long = ab.length_sq();
    let t = if long > 1e-6 {
        ((p - a).dot(ab) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((a + ab * t).distance(p), t)
}

/// The point `at` (a share of the road's length) along `shape`.
fn point_at(shape: &LineShape, at: f64) -> Option<Vec3> {
    let n = shape.points.len();
    if n == 0 {
        return None;
    }
    if n == 1 {
        return shape.points.first().copied();
    }
    let place = at.clamp(0.0, 1.0) * (n - 1) as f64;
    let i = (place.floor() as usize).min(n - 2);
    let t = (place - i as f64) as f32;
    Some(shape.points[i].lerp(shape.points[i + 1], t))
}

/// The stretch of `shape` from `from` to `to` (shares of the road's
/// length) on screen, as runs of points (broken where it goes behind the
/// camera).
fn stretch_on_screen(
    screen: &Screen,
    shape: &LineShape,
    from: f64,
    to: f64,
) -> Vec<Vec<egui::Pos2>> {
    let n = shape.points.len();
    let mut runs: Vec<Vec<egui::Pos2>> = Vec::new();
    if n < 2 || to <= from {
        return runs;
    }
    let mut along: Vec<Vec3> = Vec::new();
    along.extend(point_at(shape, from));
    let first = (from * (n - 1) as f64).ceil() as usize;
    let last = (to * (n - 1) as f64).floor() as usize;
    along.extend(
        shape.points[first.min(n - 1)..=last.min(n - 1)]
            .iter()
            .copied(),
    );
    along.extend(point_at(shape, to));
    let mut run = Vec::new();
    for pair in along.windows(2) {
        match screen.line(pair[0], pair[1]) {
            Some([a, b]) => {
                if run.is_empty() {
                    run.push(a);
                }
                run.push(b);
            }
            None if !run.is_empty() => runs.push(std::mem::take(&mut run)),
            None => {}
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

fn draw_stretch(shapes: &mut Vec<egui::Shape>, runs: &[Vec<egui::Pos2>], stroke: Stroke) {
    for run in runs {
        shapes.push(egui::Shape::line(run.clone(), stroke));
    }
}

impl LaneState {
    /// Lights the line under the mouse and the picked stretches, and takes
    /// a press on a line or on a picked stretch's end. `road_handle` says
    /// whether the road's own handles are under the mouse (they come
    /// first). Returns what was done, and whether the left button is the
    /// lines' this frame.
    #[allow(clippy::too_many_arguments)]
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        view: &LaneView,
        road_handle: impl Fn(egui::Pos2) -> bool,
        selected: Color32,
    ) -> (Option<LaneAction>, bool) {
        let (pressed, down, pointer, modifiers) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers,
            )
        });
        self.shapes.clear();
        // The picked stretches, in the selection's blue, with a dot at
        // each end.
        let mut dots: Vec<(usize, usize, egui::Pos2)> = Vec::new();
        for (p, &(line, from, to)) in view.picked.iter().enumerate() {
            let Some(shape) = view.shapes.get(line) else {
                continue;
            };
            let runs = stretch_on_screen(screen, shape, from, to);
            draw_stretch(
                &mut self.shapes,
                &runs,
                Stroke::new(5.0, Color32::from_black_alpha(120)),
            );
            draw_stretch(&mut self.shapes, &runs, Stroke::new(3.0, selected));
            for (end, at) in [(0, from), (1, to)] {
                if let Some(spot) = point_at(shape, at).and_then(|p| screen.point(p)) {
                    self.shapes
                        .push(egui::Shape::circle_filled(spot, DOT, Color32::WHITE));
                    self.shapes.push(egui::Shape::circle_stroke(
                        spot,
                        DOT,
                        Stroke::new(1.5, selected),
                    ));
                    dots.push((p, end, spot));
                }
            }
        }
        // A picked stretch's end being dragged along its line.
        if let Some((pick, end)) = self.drag {
            if !down {
                self.drag = None;
                return (None, true);
            }
            let action = pointer
                .zip(view.picked.get(pick))
                .and_then(|(pointer, &(line, ..))| {
                    let shape = view.shapes.get(line)?;
                    let (_, at) = line_under(screen, std::slice::from_ref(shape), pointer)
                        .or_else(|| nearest_along(screen, shape, pointer))?;
                    Some(LaneAction::MoveEnd { pick, end, at })
                });
            return (action, true);
        }
        if self.held {
            if !down {
                self.held = false;
            }
            return (None, true);
        }
        let Some(pointer) = pointer.filter(|_| response.contains_pointer()) else {
            return (None, false);
        };
        if modifiers.alt || road_handle(pointer) {
            return (None, false);
        }
        let dot = dots
            .iter()
            .filter(|(.., spot)| spot.distance(pointer) <= GRAB)
            .min_by(|a, b| a.2.distance(pointer).total_cmp(&b.2.distance(pointer)));
        if let Some(&(pick, end, _)) = dot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            if pressed {
                self.drag = Some((pick, end));
                return (None, true);
            }
            return (None, false);
        }
        let Some((line, at)) = line_under(screen, view.shapes, pointer) else {
            return (None, false);
        };
        // The stretch under the mouse lights up.
        if let (Some(shape), Some(stretches)) = (view.shapes.get(line), view.stretches.get(line))
            && let Some(&(from, to, _)) = stretches.iter().find(|(a, b, _)| at >= *a && at <= *b)
        {
            let runs = stretch_on_screen(screen, shape, from, to);
            draw_stretch(&mut self.shapes, &runs, Stroke::new(2.0, HOVER));
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if pressed {
            self.held = true;
            let add = modifiers.shift || modifiers.command || modifiers.ctrl;
            return (Some(LaneAction::Pick { line, at, add }), true);
        }
        (None, false)
    }

    /// Draws what [`LaneState::input`] lit up this frame.
    pub fn paint(&mut self, painter: &egui::Painter) {
        painter.extend(std::mem::take(&mut self.shapes));
    }

    /// Forgets a drag or press, as when the road isn't selected any more.
    pub fn clear(&mut self) {
        self.shapes.clear();
        self.drag = None;
        self.held = false;
    }
}

/// The share of the road's length beside `pointer` along `shape`, however
/// far from it the mouse is (for a dragged end).
fn nearest_along(screen: &Screen, shape: &LineShape, pointer: egui::Pos2) -> Option<(usize, f64)> {
    let n = shape.points.len();
    let mut best: Option<(f32, f64)> = None;
    for i in 0..n.saturating_sub(1) {
        let Some([a, b]) = screen.line(shape.points[i], shape.points[i + 1]) else {
            continue;
        };
        let (away, t) = to_segment(pointer, a, b);
        if best.is_none_or(|(d, _)| away < d) {
            best = Some((away, (i as f64 + f64::from(t)) / (n - 1) as f64));
        }
    }
    best.map(|(_, at)| (0, at))
}

/// The bar's first row, in plain words: what most roads need.
pub const MAIN_STYLES: [LineStyle; 4] = [
    LineStyle::Dashed,
    LineStyle::DoubleSolid,
    LineStyle::Solid,
    LineStyle::None,
];

/// Under More options: passing from one side only.
pub const ONE_SIDE_STYLES: [LineStyle; 2] = [LineStyle::SolidDashed, LineStyle::DashedSolid];

/// A style's name on the bar and what it means for drivers.
pub fn words(style: LineStyle) -> (&'static str, &'static str) {
    match style {
        LineStyle::Dashed => (
            tr("Passing"),
            tr("A dashed line: drivers may pass, or change lanes."),
        ),
        LineStyle::DoubleSolid => (
            tr("No passing"),
            tr("A double solid line: no passing either way."),
        ),
        LineStyle::Solid => (tr("Solid"), tr("One solid line: stay in your lane.")),
        LineStyle::None => (tr("No line"), tr("No paint here.")),
        LineStyle::SolidDashed => (
            tr("Right lane may pass"),
            tr(
                "A solid line beside a dashed one: drivers on the dashed side, the right as the road runs, may pass; the others may not.",
            ),
        ),
        LineStyle::DashedSolid => (
            tr("Left lane may pass"),
            tr(
                "A dashed line beside a solid one: drivers on the dashed side, the left as the road runs, may pass; the others may not.",
            ),
        ),
    }
}

impl LaneState {
    /// The bar beside the first picked stretch. Its first row is the four
    /// lines most roads need, as pictures with their names; More options
    /// opens passing from one side, colour, wear, Split here and Back to
    /// the road's own (simple first, as Paul asked of road tools).
    pub fn bar(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        view: &LaneView,
        selected: Color32,
    ) -> Option<LaneAction> {
        let &(line, from, to) = view.picked.first()?;
        let shape = view.shapes.get(line)?;
        let look = view.look?;
        let middle = point_at(shape, (from + to) / 2.0).and_then(|p| screen.point(p))?;
        let mut action = None;
        let more = &mut self.more;
        egui::Area::new(egui::Id::new("lane-line-bar"))
            .order(egui::Order::Foreground)
            .fixed_pos(middle + egui::vec2(18.0, -96.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        for style in MAIN_STYLES {
                            if style_tile(ui, style, look, selected) {
                                action = Some(LaneAction::Style(style));
                            }
                        }
                    });
                    let label = if *more {
                        tr("Fewer options")
                    } else {
                        tr("More options")
                    };
                    if ui.small_button(label).clicked() {
                        *more = !*more;
                    }
                    if !*more {
                        return;
                    }
                    ui.separator();
                    ui.label(tr("Passing from one side"));
                    ui.horizontal_top(|ui| {
                        for style in ONE_SIDE_STYLES {
                            if style_tile(ui, style, look, selected) {
                                action = Some(LaneAction::Style(style));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr("Color"));
                        for (name, color) in [(tr("Yellow"), YELLOW_PAINT), (tr("White"), WHITE)] {
                            if ui.selectable_label(look.color == color, name).clicked() {
                                action = Some(LaneAction::Color(color));
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr("Wear"))
                            .on_hover_text(tr("How worn the paint is: faded, then chipped, then partly gone."));
                        let mut wear = (look.wear * 100.0).round() as i32;
                        if axcenity_editor_kit::numeric::slider(ui, "lane-line-wear", &mut wear, 0..=100, "%").changed() {
                            action = Some(LaneAction::Wear(wear as f32 / 100.0));
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .button(tr("Split here"))
                            .on_hover_text(tr(
                                "Cut this stretch where you clicked it, and pick the part after the cut.",
                            ))
                            .clicked()
                        {
                            action = Some(LaneAction::Split);
                        }
                        if ui
                            .button(tr("Back to the road's own"))
                            .on_hover_text(tr("Paint this stretch as the road's kind does."))
                            .clicked()
                        {
                            action = Some(LaneAction::Reset);
                        }
                    });
                });
            });
        action
    }
}

/// A style's tile: its picture with its name under it, framed when it's the
/// one in use. Returns whether it was clicked.
fn style_tile(ui: &mut egui::Ui, style: LineStyle, look: Look, selected: Color32) -> bool {
    let (name, hint) = words(style);
    // Top down and centered, so the name sits under the middle of its picture.
    let layout = egui::Layout::top_down(egui::Align::Center);
    ui.allocate_ui_with_layout(egui::vec2(64.0, 0.0), layout, |ui| {
        ui.set_width(64.0);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(64.0, 40.0), egui::Sense::click());
        draw_style(
            ui.painter(),
            rect,
            style,
            look.color,
            look.style == style,
            selected,
        );
        let label =
            ui.add(egui::Label::new(egui::RichText::new(name).small()).sense(egui::Sense::click()));
        let clicked = response.clicked() || label.clicked();
        response.on_hover_text(hint);
        clicked
    })
    .inner
}

/// A style's picture: a strip of asphalt going up with its lines in
/// `color`, framed in the selection's blue when it's the one in use.
fn draw_style(
    painter: &egui::Painter,
    rect: egui::Rect,
    style: LineStyle,
    color: axcenity_core::Color3,
    on: bool,
    selected: Color32,
) {
    let rect = rect.shrink(2.0);
    painter.rect_filled(rect, 4.0, Color32::from_rgb(70, 70, 74));
    if on {
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(2.0, selected),
            egui::StrokeKind::Outside,
        );
    }
    let paint = Color32::from_rgb(
        (color.r * 255.0) as u8,
        (color.g * 255.0) as u8,
        (color.b * 255.0) as u8,
    );
    let (top, bottom) = (rect.top() + 4.0, rect.bottom() - 4.0);
    let middle = rect.center().x;
    let stroke = Stroke::new(3.0, paint);
    let line = |x: f32, dashed: bool| {
        if dashed {
            let mut y = top;
            while y < bottom {
                let end = (y + 8.0).min(bottom);
                painter.line_segment([egui::pos2(x, y), egui::pos2(x, end)], stroke);
                y += 14.0;
            }
        } else {
            painter.line_segment([egui::pos2(x, top), egui::pos2(x, bottom)], stroke);
        }
    };
    for (at, dashed) in style.strokes() {
        line(middle + at as f32 * 8.0, dashed);
    }
    if style == LineStyle::None {
        painter.line_segment(
            [
                egui::pos2(middle - 6.0, top + 10.0),
                egui::pos2(middle + 6.0, bottom - 10.0),
            ],
            Stroke::new(1.5, Color32::from_gray(150)),
        );
    }
}
