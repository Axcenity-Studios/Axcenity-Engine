//! The editor's one rule for dragging and typing numbers (Character Studio
//! RA1, Paul's drag rule of 2026-11-18; shared by the whole editor since
//! ease-of-use M9). Character Studio's controls use it: the body's
//! and the face's slider rows, the Skin page's values, makeup and
//! markings (`panel/row.rs`), and the handles on the character
//! (`direct.rs`). Paul's rule is **consistency**: the same drag does the
//! same to any of them.
//!
//! - **A whole range takes [`FULL_RANGE`] points of drag** (110, inside
//!   Paul's 100 to 120): horizontally for a slider row or its value,
//!   however wide the row is; along the handle's direction on the screen
//!   for a handle, however far the camera is ([`points_per_unit`]). The
//!   drag is relative: a press on a track doesn't move the value to the
//!   pointer, and the value stops at the range's ends while the pointer
//!   goes on.
//! - **Shift is fine** ([`FINE`], a quarter) and **Ctrl coarse**
//!   ([`COARSE`], double); both held, the product (half). Ctrl is egui's
//!   `command`: Ctrl on Windows and Linux, Cmd on macOS (where Ctrl with a
//!   click is the right button). The studio's own Ctrl shortcuts (Z, Y,
//!   Shift+Z, S) are keys, not drags, so they don't clash. A modifier
//!   pressed partway changes the speed from there on ([`Travel`]): the
//!   value never jumps.
//! - **A drag is one undo step**: the row sends [`Gesture::Drag`] while it
//!   moves and [`Gesture::Commit`] when let go. **Esc cancels it** back to
//!   where it started (the shell's [`Intent::CancelEdit`], and the row's
//!   drag does nothing more until let go).
//! - **Exact values are typed** ([`field`]): a click or a double click on
//!   a row's value opens it for typing; Enter (or clicking away) sets it as
//!   one undo step, Esc leaves it as it was. A value outside the range is
//!   kept to the range and the row says so for a few seconds; text that
//!   isn't a number changes nothing and says so.
//!
//! A control added later (the Expressions page's, a browser's, an item's
//! own parameters) draws its number with [`track`] and [`field`] (or the
//! panel's slider row, which uses them), and a drag elsewhere goes through
//! [`NumberDrag`] or [`Travel`] and [`points_per_unit`].
//!
//! Elsewhere in the editor, [`slider`] is the same rule as one widget, in
//! place of a bare `egui::Slider`.
//!
//! [`Intent::CancelEdit`]: Character Studio's `Intent::CancelEdit`

use std::ops::{Add, Mul};

use eframe::egui;

use axcenity_locale::tr_args;

use crate::theme;

/// What a change of a number is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Part of a drag that goes on: the drag's first change opens one undo
    /// step, and the preview may lag a little (each apply bakes).
    Drag,
    /// The last change of a drag, or a change on its own (a click, a typed
    /// number): closes the step and shows it at once.
    Commit,
}

/// Points of drag for a whole range, at normal speed.
pub const FULL_RANGE: f32 = 110.0;
/// Shift: a quarter of the speed.
pub const FINE: f32 = 0.25;
/// Ctrl (Cmd on macOS): twice the speed.
pub const COARSE: f32 = 2.0;
/// How long a row's note ("kept to the range") stays, in seconds.
const NOTE_SECONDS: f64 = 4.0;
/// How wide a row's value is drawn ([`field`]), shown or typed in.
pub const FIELD_WIDTH: f32 = 48.0;

/// The speed `modifiers` ask for: 1, a quarter with Shift, double with
/// Ctrl (egui's `command`, Cmd on macOS).
pub fn speed(modifiers: egui::Modifiers) -> f32 {
    let mut speed = 1.0;
    if modifiers.shift {
        speed *= FINE;
    }
    if modifiers.command {
        speed *= COARSE;
    }
    speed
}

/// Points of drag per unit of value for a parameter of `range`, so its
/// whole range takes [`FULL_RANGE`] points.
pub fn points_per_unit(range: [f32; 2]) -> f32 {
    FULL_RANGE / span(range).max(1.0e-6)
}

fn span(range: [f32; 2]) -> f32 {
    (range[1] - range[0]).abs()
}

/// `range`'s ends, lower first.
fn ends(range: [f32; 2]) -> [f32; 2] {
    [range[0].min(range[1]), range[0].max(range[1])]
}

fn clamp(value: f32, range: [f32; 2]) -> f32 {
    let [low, high] = ends(range);
    value.clamp(low, high)
}

/// `value` written as a row shows it: two decimals, or three where the
/// range's ends need them (the waist's 1.175), so an end reads as it is.
pub fn shown(value: f32, range: [f32; 2]) -> String {
    let exact = |end: f32| ((end * 100.0).round() / 100.0 - end).abs() < 1.0e-5;
    if range.into_iter().all(exact) {
        format!("{value:.2}")
    } else {
        format!("{value:.3}")
    }
}

/// How far a drag has gone, in points: `raw` as the pointer went (for
/// thresholds such as a handle's dead zone) and `scaled`, each step times
/// the speed its modifiers asked for then (what moves the value).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Travel<V> {
    pub raw: V,
    pub scaled: V,
}

// `V` is a number (a slider's horizontal drag) or a 2D vector (a handle's):
// anything that adds and scales.
impl<V: Copy + Add<Output = V> + Mul<f32, Output = V>> Travel<V> {
    /// The pointer moved `step` points with `modifiers` held.
    pub fn add(&mut self, step: V, modifiers: egui::Modifiers) {
        self.raw = self.raw + step;
        self.scaled = self.scaled + step * speed(modifiers);
    }
}

/// A drag of one number: a slider row's track or value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberDrag {
    start: f32,
    range: [f32; 2],
    /// Points of drag per unit of value, when not [`points_per_unit`]'s.
    rate: Option<f32>,
    travel: Travel<f32>,
    last: f32,
    cancelled: bool,
}

impl NumberDrag {
    pub fn new(start: f32, range: [f32; 2]) -> Self {
        Self {
            start,
            range,
            rate: None,
            travel: Travel::default(),
            last: start,
            cancelled: false,
        }
    }

    /// The same drag at `points_per_unit` points of drag per unit of value,
    /// instead of its whole range in [`FULL_RANGE`] points.
    pub fn at_rate(self, points_per_unit: f32) -> Self {
        Self {
            rate: Some(points_per_unit),
            ..self
        }
    }

    /// Moves it on by `points` with `modifiers` held: the new value when
    /// it changed (nothing once cancelled).
    pub fn step(&mut self, points: f32, modifiers: egui::Modifiers) -> Option<f32> {
        self.travel.add(points, modifiers);
        if self.cancelled {
            return None;
        }
        let value = clamp(
            self.start
                + self.travel.scaled / self.rate.unwrap_or_else(|| points_per_unit(self.range)),
            self.range,
        );
        (value != self.last).then(|| {
            self.last = value;
            value
        })
    }

    /// Esc: the rest of the drag does nothing.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Let go: the value to commit, when the drag changed it and wasn't
    /// cancelled.
    pub fn finish(&self) -> Option<f32> {
        (!self.cancelled && self.last != self.start).then_some(self.last)
    }
}

/// What typed text sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Typed {
    /// `value`, kept to the range (`clamped` when it had to be).
    Value {
        value: f32,
        clamped: bool,
    },
    NotANumber,
}

/// Reads typed `text` for a value in `range`. A comma is read as a
/// decimal point; infinities and NaN aren't numbers here.
pub fn parse_typed(text: &str, range: [f32; 2]) -> Typed {
    match text.trim().replace(',', ".").parse::<f32>() {
        Ok(typed) if typed.is_finite() => {
            let value = clamp(typed, range);
            Typed::Value {
                value,
                clamped: value != typed,
            }
        }
        _ => Typed::NotANumber,
    }
}

/// A drag going on in a track or a value field: the number and where the
/// pointer was last frame.
#[derive(Clone, Copy, Debug)]
struct Held {
    drag: NumberDrag,
    x: f32,
}

/// A value field being typed in.
#[derive(Clone, Debug)]
struct Draft {
    text: String,
    /// The value as the field showed it when opened: left unchanged, it
    /// sets nothing (so a value isn't rounded to what's shown).
    shown: String,
    /// Just opened: the field takes the focus and selects its text.
    opened: bool,
}

/// What a row said last ("kept to the range"), and until when.
#[derive(Clone, Debug)]
struct Note {
    text: String,
    until: f64,
}

fn note_id(row: &str) -> egui::Id {
    egui::Id::new(("numeric note", row))
}

fn draft_id(row: &str) -> egui::Id {
    egui::Id::new(("numeric draft", row))
}

/// Where the shell records the frame Esc cancelled a drag in (it takes
/// the key before the panel is drawn).
fn cancel_id() -> egui::Id {
    egui::Id::new("numeric drag cancelled")
}

/// The shell took Esc to cancel the drag going on: the row's drag does
/// nothing more until it's let go.
pub fn cancelled_by_shell(ctx: &egui::Context) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| data.insert_temp(cancel_id(), pass));
}

/// The drag `response` belongs to, for a number `value` in `range`: its
/// value and gesture when it changes. `id` keeps its state.
fn drag(
    ui: &egui::Ui,
    response: &egui::Response,
    id: egui::Id,
    value: f32,
    range: [f32; 2],
) -> Option<(f32, Gesture)> {
    drag_from(ui, response, id, NumberDrag::new(value, range))
}

/// [`drag`], starting as `start` when a drag starts this frame.
fn drag_from(
    ui: &egui::Ui,
    response: &egui::Response,
    id: egui::Id,
    start: NumberDrag,
) -> Option<(f32, Gesture)> {
    let ctx = ui.ctx();
    let (origin, at, modifiers, escape) = ui.input(|input| {
        (
            input.pointer.press_origin(),
            input.pointer.interact_pos(),
            input.modifiers,
            input.key_pressed(egui::Key::Escape),
        )
    });
    let pass = ctx.cumulative_pass_nr();
    let cancelled = escape || ctx.data(|data| data.get_temp::<u64>(cancel_id())) == Some(pass);
    let mut out = None;
    if response.drag_started_by(egui::PointerButton::Primary) {
        // From where it was pressed: egui starts a drag only past its
        // click distance, which would otherwise be lost.
        let x = origin.or(at).map_or(0.0, |point| point.x);
        ctx.data_mut(|data| data.insert_temp(id, Held { drag: start, x }));
    }
    let mut held = ctx.data(|data| data.get_temp::<Held>(id))?;
    if cancelled {
        held.drag.cancel();
    }
    if let Some(at) = at {
        if let Some(value) = held.drag.step(at.x - held.x, modifiers) {
            out = Some((value, Gesture::Drag));
        }
        held.x = at.x;
    }
    if response.drag_stopped() || !ui.input(|input| input.pointer.primary_down()) {
        ctx.data_mut(|data| data.remove::<Held>(id));
        // Let go: the last value again, closing the undo step.
        return held.drag.finish().map(|value| (value, Gesture::Commit));
    }
    ctx.data_mut(|data| data.insert_temp(id, held));
    out
}

/// A slider's track, `width` points wide (the middle of a one-line row,
/// between its label and its value), for `value` in `range`: a relative
/// drag by this module's rule, the same whatever the width, and the arrow
/// keys while it has the focus (a hundred and tenth of the range a press,
/// with Shift and Ctrl as a drag). Returns the track's response (a double
/// click is the row's reset) and the value asked for.
pub fn track(
    ui: &mut egui::Ui,
    row: &str,
    value: f32,
    range: [f32; 2],
    about: &str,
    width: f32,
) -> (egui::Response, Option<(f32, Gesture)>) {
    let height = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    let size = egui::vec2(width, height);
    // The track's ID is its row's, not egui's next automatic one: a page
    // that shows something above the row once its value changes (the
    // Expressions page) would otherwise give the track a new ID mid-drag,
    // and egui would drop the drag after its first step.
    let (_, rect) = ui.allocate_space(size);
    let id = egui::Id::new(("numeric track", row));
    let response = ui
        .interact(rect, id, egui::Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let mut out = drag(ui, &response, id, value, range);
    if response.has_focus() {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        let (presses, modifiers) = ui.input(|input| {
            (
                input.num_presses(egui::Key::ArrowRight) as f32
                    - input.num_presses(egui::Key::ArrowLeft) as f32,
                input.modifiers,
            )
        });
        if presses != 0.0 {
            let mut keys = NumberDrag::new(value, range);
            out = keys
                .step(presses, modifiers)
                .map(|value| (value, Gesture::Commit));
        }
    }
    let shown = out.map_or(value, |(value, _)| value);
    response.widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), f64::from(shown), about));
    paint_track(ui, &response, rect, shown, range);
    // Where it was drawn, for tests that drag it.
    #[cfg(any(test, feature = "test-support"))]
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::new(("numeric track", row)), rect));
    #[cfg(not(any(test, feature = "test-support")))]
    let _ = row;
    (response, out)
}

/// Draws the track as egui draws a slider (its rail, the trailing fill
/// where the theme has one, the round handle), so the rows look as they
/// did.
fn paint_track(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: egui::Rect,
    value: f32,
    range: [f32; 2],
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let visuals = ui.style().interact(response);
    let widgets = &ui.visuals().widgets;
    let rail = (ui.spacing().slider_rail_height / 2.0).max(0.0);
    let rail = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.center().y - rail),
        egui::pos2(rect.right(), rect.center().y + rail),
    );
    let corner = widgets.inactive.corner_radius;
    ui.painter()
        .rect_filled(rail, corner, widgets.inactive.bg_fill);
    let radius = (rect.height() / 2.5).min(8.0);
    let [low, high] = range;
    let share = if (high - low).abs() > 1.0e-9 {
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let x = egui::lerp(rect.left() + radius..=rect.right() - radius, share);
    let centre = egui::pos2(x, rail.center().y);
    if ui.visuals().slider_trailing_fill {
        let mut fill = rail;
        fill.max.x = centre.x + f32::from(corner.nw);
        ui.painter()
            .rect_filled(fill, corner, ui.visuals().selection.bg_fill);
    }
    ui.painter().add(egui::epaint::CircleShape {
        center: centre,
        radius: radius + visuals.expansion,
        fill: visuals.bg_fill,
        stroke: visuals.fg_stroke,
    });
}

/// A row's value: shown with two decimals; a click or a double click
/// opens it for typing (Enter or clicking away sets it, Esc leaves it), and
/// it drags as the track does. Returns the value asked for. A note the
/// row has ("kept to the range") is drawn by [`note`].
pub fn field(ui: &mut egui::Ui, row: &str, value: f32, range: [f32; 2]) -> Option<(f32, Gesture)> {
    let palette = theme::palette(ui.ctx());
    let id = draft_id(row);
    let draft = ui.data(|data| data.get_temp::<Draft>(id));
    let width = FIELD_WIDTH;
    let mut out = None;
    let rect;
    match draft {
        Some(mut draft) => {
            let text_id = id.with("text");
            // As wide as the value it's typed over, margins and all, so a
            // one-line row keeps its shape while it's typed in.
            let margin = egui::Margin::symmetric(4, 2);
            let response = ui.add(
                egui::TextEdit::singleline(&mut draft.text)
                    .id(text_id)
                    .desired_width(width - f32::from(margin.left + margin.right))
                    .margin(margin)
                    .horizontal_align(egui::Align::RIGHT)
                    .font(egui::TextStyle::Small),
            );
            rect = response.rect;
            if std::mem::take(&mut draft.opened) {
                response.request_focus();
                // Selected, so what's typed replaces it.
                let mut state = egui::TextEdit::load_state(ui.ctx(), text_id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::default(),
                        egui::text::CCursor::new(draft.text.chars().count()),
                    )));
                state.store(ui.ctx(), text_id);
                ui.data_mut(|data| data.insert_temp(id, draft));
            } else if response.lost_focus() || !response.has_focus() {
                ui.data_mut(|data| data.remove::<Draft>(id));
                if !ui.input(|input| input.key_pressed(egui::Key::Escape))
                    && draft.text.trim() != draft.shown
                {
                    out = typed(ui.ctx(), row, &draft.text, value, range);
                }
            } else {
                ui.data_mut(|data| data.insert_temp(id, draft));
            }
        }
        None => {
            let text = shown(value, range);
            let [low, high] = ends(range);
            // Its ID is its row's, as the track's is: what a page draws
            // above the row may change while the value is dragged.
            let height = ui.spacing().interact_size.y;
            let (_, space) = ui.allocate_space(egui::vec2(width, height));
            rect = space;
            let response = ui
                .interact(
                    rect,
                    egui::Id::new(("numeric value", row)),
                    egui::Sense::click_and_drag(),
                )
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                .on_hover_text(tr_args(
                    "Click to type a value ({low} to {high}), or drag. Shift: finer; Ctrl: coarser",
                    &[("low", &shown(low, range)), ("high", &shown(high, range))],
                ));
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &text)
            });
            if ui.is_rect_visible(rect) {
                // Drawn as a button is: the value reads as a field.
                let visuals = ui.style().interact(&response);
                ui.painter().rect(
                    rect.expand(visuals.expansion),
                    visuals.corner_radius,
                    visuals.weak_bg_fill,
                    visuals.bg_stroke,
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &text,
                    egui::TextStyle::Small.resolve(ui.style()),
                    palette.text_secondary,
                );
            }
            out = drag(ui, &response, response.id, value, range);
            if response.clicked() || response.double_clicked() {
                begin_typing(ui.ctx(), row, value, range);
            }
        }
    }
    #[cfg(any(test, feature = "test-support"))]
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::new(("numeric field", row)), rect));
    #[cfg(not(any(test, feature = "test-support")))]
    let _ = rect;
    out
}

/// Opens row `row`'s value for typing, starting from `value` (in
/// `range`).
pub fn begin_typing(ctx: &egui::Context, row: &str, value: f32, range: [f32; 2]) {
    ctx.data_mut(|data| {
        data.insert_temp(
            draft_id(row),
            Draft {
                text: shown(value, range),
                shown: shown(value, range),
                opened: true,
            },
        )
    });
}

/// What typed `text` sets, or nothing; a note says when it was kept to the
/// range or wasn't a number.
fn typed(
    ctx: &egui::Context,
    row: &str,
    text: &str,
    value: f32,
    range: [f32; 2],
) -> Option<(f32, Gesture)> {
    let [low, high] = ends(range).map(|end| shown(end, range));
    let (asked, said) = match parse_typed(text, range) {
        Typed::Value { value, clamped } => (
            Some((value, Gesture::Commit)),
            clamped.then(|| {
                tr_args(
                    "{typed} is outside {low} to {high}: set to {value}",
                    &[
                        ("typed", &text.trim()),
                        ("low", &low),
                        ("high", &high),
                        ("value", &shown(value, range)),
                    ],
                )
            }),
        ),
        Typed::NotANumber => (
            None,
            Some(tr_args(
                "\"{typed}\" isn't a number: kept {value}",
                &[("typed", &text.trim()), ("value", &shown(value, range))],
            )),
        ),
    };
    let now = ctx.input(|input| input.time);
    ctx.data_mut(|data| {
        if let Some(text) = said {
            let until = now + NOTE_SECONDS;
            data.insert_temp(note_id(row), Note { text, until });
        } else {
            data.remove::<Note>(note_id(row));
        }
    });
    asked
}

/// Row `row`'s note, under it, while it lasts.
pub fn note(ui: &mut egui::Ui, row: &str) {
    let Some(note) = ui.data(|data| data.get_temp::<Note>(note_id(row))) else {
        return;
    };
    let now = ui.input(|input| input.time);
    if now >= note.until {
        ui.data_mut(|data| data.remove::<Note>(note_id(row)));
        return;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(note.until - now));
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(note.text)
            .small()
            .color(palette.warning),
    );
}

/// A number in `range` as one widget by this module's rule, for anywhere a
/// bare `egui::Slider` would go (ease-of-use M9): a [`scrub`] box as wide
/// as the room left on the row, with `suffix` (" stops", "°") inside it at
/// the right. A whole range takes [`FULL_RANGE`] points of drag however
/// wide the box is, Shift is finer and Ctrl coarser, a press doesn't jump
/// the value to the pointer, and a click types one, kept to the range (a
/// note under it says so). The response is `changed()` when the value
/// changes. `id_salt` tells it from the other sliders in the same `Ui` (a
/// property's name).
pub fn slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    suffix: &str,
) -> egui::Response {
    scrub(ui, id_salt, value, range, suffix, None)
}

/// [`slider`] that knows its `default`: while the value differs from it, a
/// hover shows ↺ inside the box, which sets it back (inspector overhaul,
/// Paul 2026-12-24).
pub fn scrub<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    unit: &str,
    default: Option<N>,
) -> egui::Response {
    let ends = [range.start().to_f64() as f32, range.end().to_f64() as f32];
    let spec = Scrub {
        range: ends,
        unit: unit.trim(),
        default: default.map(|default| default.to_f64() as f32),
        // A count (octaves, iterations) steps by whole numbers.
        scale: if N::INTEGRAL {
            Scale::Whole
        } else {
            Scale::Linear
        },
    };
    scrub_with(ui, id_salt, value, &spec)
}

/// [`scrub`] as `spec` says: its range, unit, default and [`Scale`].
pub fn scrub_with<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut N,
    spec: &Scrub<'_>,
) -> egui::Response {
    let row = format!("{:?}", ui.id().with(&id_salt));
    let current = value.to_f64() as f32;
    ui.vertical(|ui| {
        let width = row_room(ui);
        let (mut response, asked) = scrub_box(ui, &row, current, spec, width);
        #[cfg(any(test, feature = "test-support"))]
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                egui::Id::new(("numeric slider", format!("{id_salt:?}"))),
                response.rect,
            )
        });
        note(ui, &row);
        if let Some((asked, _)) = asked {
            let asked = N::from_f64(f64::from(asked));
            if asked.to_f64() != value.to_f64() {
                *value = asked;
                response.mark_changed();
            }
        }
        response
    })
    .inner
}

/// How wide a box filling the rest of the row is: to the column's edge as
/// far as it can be seen (in a grid the available width can run past the
/// panel), so every box in an inspector ends on one line.
pub fn row_room(ui: &egui::Ui) -> f32 {
    let visible = (ui.clip_rect().right() - ui.cursor().left()).min(ui.available_width());
    (visible - 2.0).max(MIN_BOX_WIDTH)
}

/// The narrowest a [`scrub_box`] gets.
pub const MIN_BOX_WIDTH: f32 = 56.0;

/// What a [`scrub_box`] shows and allows.
#[derive(Clone, Copy, Debug)]
pub struct Scrub<'a> {
    /// What a drag covers in [`FULL_RANGE`] points, and what a typed value
    /// is kept to.
    pub range: [f32; 2],
    /// Drawn muted inside the box at its right ("stops", "°").
    pub unit: &'a str,
    /// Set back to by ↺, shown on hover while the value differs.
    pub default: Option<f32>,
    /// How its range spreads along the box.
    pub scale: Scale,
}

/// One number as a dark rounded box `width` wide (the inspector overhaul's
/// scrub bar, Paul 2026-12-24): a fill behind the value shows where it is
/// in its range, the value reads at the left and the unit, muted, at the
/// right. A horizontal drag scrubs it by this module's rule, a click opens
/// it for typing, and while the value differs from the spec's default a
/// hover shows ↺ at the right, which sets it back. Returns the box's
/// response and the value asked for.
pub fn scrub_box(
    ui: &mut egui::Ui,
    row: &str,
    value: f32,
    spec: &Scrub<'_>,
    width: f32,
) -> (egui::Response, Option<(f32, Gesture)>) {
    let range = spec.range;
    let height = ui.spacing().interact_size.y;
    if let Some(draft) = ui.data(|data| data.get_temp::<Draft>(draft_id(row))) {
        let (response, out) = type_in(ui, row, draft, value, range, width);
        return (response, out);
    }
    let (_, rect) = ui.allocate_space(egui::vec2(width, height));
    // Its ID is its row's, not egui's next automatic one, as the track's.
    let id = egui::Id::new(("numeric scrub", row));
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    let changed = spec
        .default
        .is_some_and(|default| (default - value).abs() > 1.0e-6);
    // ↺ sits in the box's right end while hovered and changed.
    let reset_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - height, rect.top()),
        egui::vec2(height, height),
    );
    let over_reset = changed
        && response.hovered()
        && ui
            .input(|input| input.pointer.hover_pos())
            .is_some_and(|at| reset_rect.contains(at));
    let response = if over_reset {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
    };
    let [low, high] = ends(range);
    let scale = spec.scale;
    let text = |value: f32| scale.text(value, range);
    let response = response.on_hover_text(match spec.default {
        Some(default) if changed => tr_args(
            "Drag, or click to type a value ({low} to {high}). Shift: finer; Ctrl: coarser. ↺ sets it back to {default}.",
            &[
                ("low", &text(low)),
                ("high", &text(high)),
                ("default", &text(default)),
            ],
        ),
        _ => tr_args(
            "Click to type a value ({low} to {high}), or drag. Shift: finer; Ctrl: coarser",
            &[("low", &text(low)), ("high", &text(high))],
        ),
    });
    // By orders of size, the drag moves along the box's share of the
    // range, then back to a value.
    let mut out = match scale {
        Scale::Linear => drag(ui, &response, id, value, range),
        Scale::Whole => {
            drag(ui, &response, id, value, range).map(|(value, gesture)| (value.round(), gesture))
        }
        Scale::Log | Scale::Open => drag(ui, &response, id, scale.share(value, range), [0.0, 1.0])
            .map(|(share, gesture)| (scale.value(share, range), gesture)),
        // Along the value's logarithm, at its own speed.
        Scale::Times => {
            let [low, high] = times_ends(range);
            let start = NumberDrag::new(value.clamp(low, high).ln(), [low.ln(), high.ln()])
                .at_rate(TIMES_DRAG_POINTS / TIMES_PER_DRAG.ln());
            drag_from(ui, &response, id, start)
                .map(|(log, gesture)| (significant(log.exp(), 3).clamp(low, high), gesture))
        }
    };
    if response.clicked() {
        match spec.default {
            Some(default) if over_reset => out = Some((default, Gesture::Commit)),
            _ => begin_typing(ui.ctx(), row, value, range),
        }
    }
    let shown_value = out.map_or(value, |(value, _)| value);
    response.widget_info(|| {
        egui::WidgetInfo::slider(ui.is_enabled(), f64::from(shown_value), spec.unit)
    });
    if ui.is_rect_visible(rect) {
        paint_box(
            ui,
            &response,
            rect,
            &text(shown_value),
            spec.unit,
            // An open-ended value has no fill: none reads as no maximum.
            [if scale == Scale::Open {
                0.0
            } else {
                scale.share(shown_value, range)
            }],
            changed && response.hovered(),
        );
    }
    // Where it was drawn, for tests that drag it (as a track's).
    #[cfg(any(test, feature = "test-support"))]
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::new(("numeric track", row)), rect));
    (response, out)
}

/// How a [`scrub`] or [`range`] box spreads its range along its width.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scale {
    /// Evenly: the middle of the box is the middle of the range.
    #[default]
    Linear,
    /// By orders of size, for a range from near nothing to a great deal (a
    /// fog's 0 to 100,000 units, the sun's lux): each tenfold step takes
    /// about the same drag, so small values are as easy to set as large
    /// ones. Dragged values keep three significant digits.
    Log,
    /// Evenly, in whole steps without decimals: a count such as octaves
    /// or iterations (what [`scrub`] uses for an integer).
    Whole,
    /// As [`Scale::Log`], for a value with no real top (a lamp's
    /// brightness, an emitter's rate, a melt rate): its range is only how
    /// far a drag reaches, so the box draws no fill, which would read as a
    /// share of a maximum (Paul's 2026-12-24 review).
    Open,
    /// By how many times, for a size (a plant's): equal drags multiply
    /// it by equal amounts, [`TIMES_PER_DRAG`] times each
    /// [`TIMES_DRAG_POINTS`], whatever its range (the plant walk,
    /// 2026-12-29: 60 points took a tree from 1 to 3.7 times its size).
    /// Its range's low end must be above 0.
    Times,
}

/// How many times bigger a [`Scale::Times`] box's value gets for each
/// [`TIMES_DRAG_POINTS`] of drag.
pub const TIMES_PER_DRAG: f32 = 1.5;
/// See [`TIMES_PER_DRAG`].
pub const TIMES_DRAG_POINTS: f32 = 60.0;

impl Scale {
    /// Where `value` is in `range`, 0 to 1, along the box.
    pub fn share(self, value: f32, range: [f32; 2]) -> f32 {
        match self {
            Scale::Linear | Scale::Whole => share(value, range),
            Scale::Log | Scale::Open => {
                let [low, high] = ends(range);
                let knee = log_knee(range);
                let whole = (1.0 + (high - low) / knee).ln();
                ((1.0 + (value.clamp(low, high) - low) / knee).ln() / whole).clamp(0.0, 1.0)
            }
            Scale::Times => {
                let [low, high] = times_ends(range);
                ((value.clamp(low, high) / low).ln() / (high / low).ln()).clamp(0.0, 1.0)
            }
        }
    }

    /// The value `share` of the way along `range` (the inverse of
    /// [`Scale::share`]).
    pub fn value(self, share: f32, range: [f32; 2]) -> f32 {
        let [low, high] = ends(range);
        match self {
            Scale::Linear => low + share.clamp(0.0, 1.0) * (high - low),
            Scale::Whole => (low + share.clamp(0.0, 1.0) * (high - low)).round(),
            Scale::Log | Scale::Open => {
                let knee = log_knee(range);
                let whole = (1.0 + (high - low) / knee).ln();
                let value = low + knee * ((share.clamp(0.0, 1.0) * whole).exp() - 1.0);
                significant(value, 3).clamp(low, high)
            }
            Scale::Times => {
                let [low, high] = times_ends(range);
                let value = low * (high / low).powf(share.clamp(0.0, 1.0));
                significant(value, 3).clamp(low, high)
            }
        }
    }

    /// `value` written as its box shows it: as [`shown`] evenly, but a
    /// whole number over a range a hundred or more wide without decimals
    /// ("30 °", "100 %", "6000 rpm") and with one otherwise; by orders of
    /// size, fewer decimals the larger it is ("150", "2.5", "0.35",
    /// "0.0040").
    pub fn text(self, value: f32, range: [f32; 2]) -> String {
        trimmed(self.padded(value, range))
    }

    /// [`Scale::text`] before its trailing zeros go.
    fn padded(self, value: f32, range: [f32; 2]) -> String {
        match self {
            Scale::Linear if span(range) >= 100.0 => {
                if value.fract() == 0.0 {
                    format!("{value:.0}")
                } else {
                    format!("{value:.1}")
                }
            }
            Scale::Linear => shown(value, range),
            Scale::Whole => format!("{:.0}", value.round()),
            Scale::Log | Scale::Open | Scale::Times => {
                let size = value.abs();
                let decimals = if size >= 100.0 || value == 0.0 {
                    0
                } else if size >= 10.0 {
                    1
                } else if size >= 0.1 {
                    2
                } else {
                    // Two significant digits of a small one ("0.004"),
                    // never more than five decimals.
                    ((-size.log10()).ceil() as usize + 1).min(5)
                };
                format!("{value:.decimals$}")
            }
        }
    }
}

/// `text` (a formatted number) without the zeros after its last
/// significant decimal, and without the point when none is left, so 0 reads
/// "0" in every box and a whole value never shows ".00" (Paul's 2026-12-24
/// review: "0" beside "0.00" looked like two kinds of number). "-0" is "0".
pub fn trimmed(text: String) -> String {
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    };
    if text == "-0" { "0".to_owned() } else { text }
}

/// A [`Scale::Times`] range's ends, lower first, kept above 0.
fn times_ends(range: [f32; 2]) -> [f32; 2] {
    let [low, high] = ends(range);
    let low = low.max(1.0e-6);
    [low, high.max(low * 1.0001)]
}

/// Where a [`Scale::Log`] box turns from even to by orders of size: a ten
/// thousandth of its range, so its first tenth reaches about 0.25% of it.
fn log_knee(range: [f32; 2]) -> f32 {
    (span(range) * 1.0e-4).max(1.0e-6)
}

/// `value` kept to `digits` significant digits.
fn significant(value: f32, digits: i32) -> f32 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    let step = 10f32.powi(value.abs().log10().floor() as i32 - (digits - 1));
    (value / step).round() * step
}

/// Where `value` is in `range`, 0 to 1.
fn share(value: f32, range: [f32; 2]) -> f32 {
    let [low, high] = range;
    if (high - low).abs() > 1.0e-9 {
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Paints a scrub box: its rounded inset, the fill from the left to the
/// first share (or between two shares, for a range), `text` at the left,
/// `unit` muted at the right, and ↺ there instead while `reset` is shown.
fn paint_box(
    ui: &egui::Ui,
    response: &egui::Response,
    rect: egui::Rect,
    text: &str,
    unit: &str,
    shares: impl IntoIterator<Item = f32>,
    reset: bool,
) {
    let palette = theme::palette(ui.ctx());
    let corner = egui::CornerRadius::same(theme::radius::CONTROL);
    let hovered = response.hovered() || response.dragged() || response.has_focus();
    let stroke = if hovered {
        egui::Stroke::new(1.0, palette.border_strong)
    } else {
        egui::Stroke::new(1.0, palette.border)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, corner, palette.inset);
    let shares: Vec<f32> = shares.into_iter().collect();
    let (from, to) = match shares[..] {
        [one] => (0.0, one),
        [low, high, ..] => (low, high),
        [] => (0.0, 0.0),
    };
    if to > from {
        let fill = egui::Rect::from_min_max(
            egui::pos2(egui::lerp(rect.x_range(), from), rect.top()),
            egui::pos2(egui::lerp(rect.x_range(), to), rect.bottom()),
        );
        let alpha = if hovered { 0.34 } else { 0.24 };
        painter
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .rect_filled(fill, corner, palette.accent.gamma_multiply(alpha));
    }
    // A range's two ends: thin marks a drag takes hold of.
    let marks: Vec<f32> = if shares.len() == 2 {
        shares
            .iter()
            .map(|share| {
                egui::lerp(rect.x_range(), *share).clamp(rect.left() + 1.0, rect.right() - 1.0)
            })
            .collect()
    } else {
        Vec::new()
    };
    {
        for &x in &marks {
            painter.line_segment(
                [
                    egui::pos2(x, rect.top() + 3.0),
                    egui::pos2(x, rect.bottom() - 3.0),
                ],
                egui::Stroke::new(2.0, palette.accent),
            );
        }
    }
    painter.rect_stroke(rect, corner, stroke, egui::StrokeKind::Inside);
    let font = egui::TextStyle::Small.resolve(ui.style());
    let pad = 6.0;
    let right = if reset {
        painter.text(
            egui::pos2(rect.right() - pad, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            crate::theme::icons::ARROW_COUNTER_CLOCKWISE,
            font.clone(),
            palette.text_secondary,
        );
        rect.right() - pad - rect.height()
    } else {
        rect.right() - pad
    };
    // A range's end marks can sit under its text: each piece of text gets
    // the box's own dark behind it so a mark never cuts through a digit
    // (Paul's 2026-12-24 review: "800" and "10.0 h" were cut).
    let write = |at: egui::Pos2, align: egui::Align2, text: &str, color: egui::Color32| {
        let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
        let place = align.anchor_size(at, galley.size());
        let span = place.x_range().expand(3.0);
        if marks.iter().any(|x| span.contains(*x)) {
            painter.rect_filled(
                place
                    .expand2(egui::vec2(3.0, 0.0))
                    .intersect(rect.shrink(1.0)),
                egui::CornerRadius::same(2),
                palette.inset,
            );
        }
        painter.galley(place.min, galley, color);
    };
    if !unit.is_empty() {
        write(
            egui::pos2(right, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            unit,
            palette.text_weak,
        );
    }
    write(
        egui::pos2(rect.left() + pad, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        palette.text,
    );
}

/// A value being typed in, over its box `width` wide: Enter (or clicking
/// away) sets it, Esc leaves it.
fn type_in(
    ui: &mut egui::Ui,
    row: &str,
    mut draft: Draft,
    value: f32,
    range: [f32; 2],
    width: f32,
) -> (egui::Response, Option<(f32, Gesture)>) {
    let id = draft_id(row);
    let text_id = id.with("text");
    let margin = egui::Margin::symmetric(6, 2);
    let response = ui.add(
        egui::TextEdit::singleline(&mut draft.text)
            .id(text_id)
            .desired_width(width - f32::from(margin.left + margin.right))
            .margin(margin)
            .font(egui::TextStyle::Small),
    );
    let mut out = None;
    if std::mem::take(&mut draft.opened) {
        response.request_focus();
        // Selected, so what's typed replaces it.
        let mut state = egui::TextEdit::load_state(ui.ctx(), text_id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::default(),
                egui::text::CCursor::new(draft.text.chars().count()),
            )));
        state.store(ui.ctx(), text_id);
        ui.data_mut(|data| data.insert_temp(id, draft));
    } else if response.lost_focus() || !response.has_focus() {
        ui.data_mut(|data| data.remove::<Draft>(id));
        if !ui.input(|input| input.key_pressed(egui::Key::Escape))
            && draft.text.trim() != draft.shown
        {
            out = typed(ui.ctx(), row, &draft.text, value, range);
        }
    } else {
        ui.data_mut(|data| data.insert_temp(id, draft));
    }
    (response, out)
}

/// A pair of numbers in `bounds` as one box (the inspector overhaul's range
/// row: `MinExposure` and `MaxExposure`, a fog's start and end): the fill
/// runs between them, `low` reads at the left and `high` with `unit` at the
/// right. A drag takes hold of the nearer end (between them, the whole
/// span moves), by this module's rule; a click on the left half types
/// `low`, on the right half `high`; the two never cross. The response is
/// `changed()` when either changes.
pub fn range<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    low: &mut N,
    high: &mut N,
    bounds: std::ops::RangeInclusive<N>,
    unit: &str,
) -> egui::Response {
    range_scaled(ui, id_salt, low, high, bounds, unit, Scale::Linear)
}

/// [`range`] spread along its box by `scale` (a fog's distances by orders
/// of size).
pub fn range_scaled<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    low: &mut N,
    high: &mut N,
    bounds: std::ops::RangeInclusive<N>,
    unit: &str,
    scale: Scale,
) -> egui::Response {
    let row = format!("{:?}", ui.id().with(&id_salt));
    let ends = [bounds.start().to_f64() as f32, bounds.end().to_f64() as f32];
    let pair = [low.to_f64() as f32, high.to_f64() as f32];
    ui.vertical(|ui| {
        let width = row_room(ui);
        let (mut response, asked) = range_box(ui, &row, pair, ends, unit.trim(), scale, width);
        #[cfg(any(test, feature = "test-support"))]
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                egui::Id::new(("numeric slider", format!("{id_salt:?}"))),
                response.rect,
            )
        });
        note(ui, &format!("{row} low"));
        note(ui, &format!("{row} high"));
        if let Some([asked_low, asked_high]) = asked {
            let (asked_low, asked_high) = (
                N::from_f64(f64::from(asked_low)),
                N::from_f64(f64::from(asked_high)),
            );
            if asked_low.to_f64() != low.to_f64() || asked_high.to_f64() != high.to_f64() {
                *low = asked_low;
                *high = asked_high;
                response.mark_changed();
            }
        }
        response
    })
    .inner
}

/// Which part of a [`range`] box a drag holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Low,
    High,
    Both,
}

/// A [`range`] drag going on.
#[derive(Clone, Copy, Debug)]
struct RangeHeld {
    grip: Grip,
    start: [f32; 2],
    travel: Travel<f32>,
    x: f32,
}

/// The [`range`] box itself; returns the pair asked for.
fn range_box(
    ui: &mut egui::Ui,
    row: &str,
    pair: [f32; 2],
    bounds: [f32; 2],
    unit: &str,
    scale: Scale,
    width: f32,
) -> (egui::Response, Option<[f32; 2]>) {
    let low_row = format!("{row} low");
    let high_row = format!("{row} high");
    let [lowest, highest] = ends(bounds);
    // Typing one end: that half of the box is a text field.
    for (end, name) in [(0, &low_row), (1, &high_row)] {
        if let Some(draft) = ui.data(|data| data.get_temp::<Draft>(draft_id(name))) {
            let kept = if end == 0 {
                [lowest, pair[1]]
            } else {
                [pair[0], highest]
            };
            let (response, out) = type_in(ui, name, draft, pair[end], kept, width);
            let asked = out.map(|(value, _)| {
                let mut asked = pair;
                asked[end] = value;
                asked
            });
            return (response, asked);
        }
    }
    let height = ui.spacing().interact_size.y;
    let (_, rect) = ui.allocate_space(egui::vec2(width, height));
    let id = egui::Id::new(("numeric range", row));
    let response = ui
        .interact(rect, id, egui::Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text(tr_args(
            "Drag an end, or between them to move both ({low} to {high}). Click a number to type it. Shift: finer; Ctrl: coarser",
            &[
                ("low", &scale.text(lowest, bounds)),
                ("high", &scale.text(highest, bounds)),
            ],
        ));
    let x_of = |value: f32| egui::lerp(rect.x_range(), scale.share(value, bounds));
    let (origin, at, modifiers, escape) = ui.input(|input| {
        (
            input.pointer.press_origin(),
            input.pointer.interact_pos(),
            input.modifiers,
            input.key_pressed(egui::Key::Escape),
        )
    });
    let ctx = ui.ctx().clone();
    if response.drag_started_by(egui::PointerButton::Primary) {
        let x = origin.or(at).map_or(0.0, |point| point.x);
        let (to_low, to_high) = ((x - x_of(pair[0])).abs(), (x - x_of(pair[1])).abs());
        let grip = if to_low.min(to_high) <= 8.0 {
            if to_low <= to_high {
                Grip::Low
            } else {
                Grip::High
            }
        } else if x > x_of(pair[0]) && x < x_of(pair[1]) {
            Grip::Both
        } else if x <= x_of(pair[0]) {
            Grip::Low
        } else {
            Grip::High
        };
        ctx.data_mut(|data| {
            data.insert_temp(
                id,
                RangeHeld {
                    grip,
                    start: pair,
                    travel: Travel::default(),
                    x,
                },
            )
        });
    }
    let mut asked = None;
    if let Some(mut held) = ctx.data(|data| data.get_temp::<RangeHeld>(id)) {
        if escape {
            ctx.data_mut(|data| data.remove::<RangeHeld>(id));
            asked = (pair != held.start).then_some(held.start);
        } else {
            if let Some(at) = at {
                held.travel.add(at.x - held.x, modifiers);
                held.x = at.x;
            }
            // Along the box's share of the range, so a drag by orders of
            // size moves as an even one does.
            let moved = held.travel.scaled / FULL_RANGE;
            let [start_low, start_high] = held.start.map(|end| scale.share(end, bounds));
            let shares = match held.grip {
                Grip::Low => [(start_low + moved).clamp(0.0, start_high), start_high],
                Grip::High => [start_low, (start_high + moved).clamp(start_low, 1.0)],
                Grip::Both => {
                    let moved = moved.clamp(-start_low, 1.0 - start_high);
                    [start_low + moved, start_high + moved]
                }
            };
            // An end the grip doesn't hold stays exactly as it was.
            let next = match held.grip {
                Grip::Low => [scale.value(shares[0], bounds), held.start[1]],
                Grip::High => [held.start[0], scale.value(shares[1], bounds)],
                Grip::Both => shares.map(|share| scale.value(share, bounds)),
            };
            if next != pair {
                asked = Some(next);
            }
            if response.drag_stopped() || !ui.input(|input| input.pointer.primary_down()) {
                ctx.data_mut(|data| data.remove::<RangeHeld>(id));
            } else {
                ctx.data_mut(|data| data.insert_temp(id, held));
            }
        }
    }
    if response.clicked()
        && let Some(at) = ui.input(|input| input.pointer.interact_pos())
    {
        if at.x < rect.center().x {
            begin_typing(&ctx, &low_row, pair[0], bounds);
        } else {
            begin_typing(&ctx, &high_row, pair[1], bounds);
        }
    }
    let now = asked.unwrap_or(pair);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Slider,
            ui.is_enabled(),
            format!(
                "{} to {} {unit}",
                scale.text(now[0], bounds),
                scale.text(now[1], bounds)
            ),
        )
    });
    if ui.is_rect_visible(rect) {
        let high_text = if unit.is_empty() {
            scale.text(now[1], bounds)
        } else {
            format!("{}  {unit}", scale.text(now[1], bounds))
        };
        paint_box(
            ui,
            &response,
            rect,
            &scale.text(now[0], bounds),
            "",
            [scale.share(now[0], bounds), scale.share(now[1], bounds)],
            false,
        );
        let palette = theme::palette(ui.ctx());
        ui.painter().text(
            egui::pos2(rect.right() - 6.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            high_text,
            egui::TextStyle::Small.resolve(ui.style()),
            palette.text,
        );
    }
    #[cfg(any(test, feature = "test-support"))]
    ui.ctx()
        .data_mut(|data| data.insert_temp(egui::Id::new(("numeric track", row)), rect));
    (response, asked)
}

/// Where the [`slider`] named `id_salt` drew its track last.
#[cfg(any(test, feature = "test-support"))]
pub fn slider_track(ctx: &egui::Context, id_salt: impl std::fmt::Debug) -> Option<egui::Rect> {
    ctx.data(|data| data.get_temp(egui::Id::new(("numeric slider", format!("{id_salt:?}")))))
}

/// Where row `row`'s track was drawn last.
#[cfg(any(test, feature = "test-support"))]
pub fn track_rect(ctx: &egui::Context, row: &str) -> Option<egui::Rect> {
    ctx.data(|data| data.get_temp(egui::Id::new(("numeric track", row))))
}

/// Where row `row`'s value was drawn last.
#[cfg(any(test, feature = "test-support"))]
pub fn field_rect(ctx: &egui::Context, row: &str) -> Option<egui::Rect> {
    ctx.data(|data| data.get_temp(egui::Id::new(("numeric field", row))))
}

#[cfg(test)]
mod tests {
    /// By orders of size, each tenfold step takes about the same share of
    /// the box, a value comes back where it went, and dragged values keep
    /// three significant digits.
    #[test]
    fn a_log_box_spreads_its_range_by_orders_of_size() {
        let range = [0.0, 100_000.0];
        let at = |value| Scale::Log.share(value, range);
        assert_eq!(at(0.0), 0.0);
        assert!((at(100_000.0) - 1.0).abs() < 1.0e-6);
        let (hundred, thousand, ten_thousand) = (at(100.0), at(1_000.0), at(10_000.0));
        assert!(((thousand - hundred) - (ten_thousand - thousand)).abs() < 0.03);
        for value in [0.0, 150.0, 2_500.0, 100_000.0] {
            let back = Scale::Log.value(at(value), range);
            assert!(
                (back - value).abs() <= value * 0.005 + 1.0e-3,
                "{value} {back}"
            );
        }
        assert_eq!(Scale::Log.value(0.5, range), 990.0);
        // By how many times: equal shares are equal ratios.
        let sizes = [0.05, 5.0];
        assert!((Scale::Times.value(0.5, sizes) - 0.5).abs() < 1.0e-4);
        assert!((Scale::Times.share(0.5, sizes) - 0.5).abs() < 1.0e-4);
        assert_eq!(Scale::Log.text(39_800.0, range), "39800");
        assert_eq!(Scale::Log.text(0.35, range), "0.35");
        assert_eq!(Scale::Log.text(0.004, range), "0.004");
        // An open-ended box reads like a log one; it only drops the fill.
        assert_eq!(Scale::Open.text(0.004, range), "0.004");
        assert_eq!(
            Scale::Open.share(990.0, range),
            Scale::Log.share(990.0, range)
        );
        // Zero reads "0" and whole values have no decimals in every box.
        assert_eq!(Scale::Linear.text(0.0, [0.0, 1.0]), "0");
        assert_eq!(Scale::Linear.text(0.25, [0.0, 1.0]), "0.25");
        assert_eq!(Scale::Linear.text(16.0, [0.0, 20.0]), "16");
        assert_eq!(Scale::Linear.text(-0.0001, [-1.0, 1.0]), "0");
        // Evenly, the share is plain.
        assert_eq!(Scale::Linear.share(-2.0, [-8.0, 8.0]), 0.375);
        assert_eq!(Scale::Linear.value(0.25, [-8.0, 8.0]), -4.0);
        // A count steps by whole numbers and reads without decimals.
        assert_eq!(Scale::Whole.value(0.33, [1.0, 10.0]), 4.0);
        assert_eq!(Scale::Whole.text(3.0, [1.0, 10.0]), "3");
    }

    use eframe::egui::{Modifiers, Vec2, vec2};

    use super::*;

    const WAIST: [f32; 2] = [0.8, 1.175];
    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1.0e-4
    }

    /// Paul's numbers: a whole range in 110 points (inside his 100 to 120),
    /// Shift a quarter, Ctrl (Cmd on macOS: egui's `command`) double.
    #[test]
    fn the_numbers_are_paul_s() {
        for range in [WAIST, [-1.0, 1.0], [0.0, 1.0], [1.0, 0.0], [0.82, 1.13]] {
            let span = (range[1] - range[0]).abs();
            let whole = points_per_unit(range) * span;
            assert!(close(whole, 110.0), "{range:?}: {whole} points");
            assert!((100.0..=120.0).contains(&whole));
        }
        assert_eq!(speed(Modifiers::NONE), 1.0);
        assert_eq!(speed(Modifiers::SHIFT), 0.25);
        assert_eq!(speed(CTRL), 2.0);
        // macOS: egui reports Cmd as `command` (and `mac_cmd`), not `ctrl`.
        let cmd = Modifiers {
            mac_cmd: true,
            command: true,
            ..Modifiers::NONE
        };
        assert_eq!(speed(cmd), 2.0);
        // Both: the product, half speed.
        assert_eq!(speed(CTRL | Modifiers::SHIFT), 0.5);
    }

    /// A drag of 110 points moves the whole range; Shift a quarter as far,
    /// Ctrl twice; the value stays in the range.
    /// A size dragged by how many times: 60 points is 1.5 times, and
    /// each further 60 points 1.5 times again (the plant walk).
    #[test]
    fn a_times_drag_multiplies_by_the_same_for_the_same_drag() {
        let rate = TIMES_DRAG_POINTS / TIMES_PER_DRAG.ln();
        let mut drag = NumberDrag::new(1.0f32.ln(), [0.05f32.ln(), 5.0f32.ln()]).at_rate(rate);
        let once = drag.step(60.0, egui::Modifiers::NONE).unwrap().exp();
        assert!((once - 1.5).abs() < 1.0e-3, "{once}");
        let twice = drag.step(60.0, egui::Modifiers::NONE).unwrap().exp();
        assert!((twice - 2.25).abs() < 1.0e-3, "{twice}");
        let back = drag.step(-240.0, egui::Modifiers::NONE).unwrap().exp();
        assert!((back - 1.0 / 2.25).abs() < 1.0e-3, "{back}");
    }

    #[test]
    fn a_number_drag_takes_110_points_for_the_range() {
        let mut drag = NumberDrag::new(0.8, WAIST);
        let whole = drag.step(110.0, Modifiers::NONE).unwrap();
        assert!(close(whole, 1.175), "{whole}");
        let mut drag = NumberDrag::new(0.8, WAIST);
        let short = drag.step(100.0, Modifiers::NONE).unwrap();
        assert!(short < 1.175 - 0.03, "100 points is short of it: {short}");
        let mut drag = NumberDrag::new(0.8, WAIST);
        let half = drag.step(55.0, Modifiers::NONE).unwrap();
        assert!(close(half, 0.9875), "{half}");
        let mut drag = NumberDrag::new(1.0, WAIST);
        let fine = drag.step(22.0, Modifiers::SHIFT).unwrap();
        assert!(close(fine, 1.0 + 0.375 / 20.0), "{fine}");
        let mut drag = NumberDrag::new(1.0, WAIST);
        let coarse = drag.step(22.0, CTRL).unwrap();
        assert!(close(coarse, 1.15), "{coarse}");
        // Past the end the value stops; coming back starts from the end
        // only once the pointer is back over it.
        let mut drag = NumberDrag::new(1.0, WAIST);
        assert_eq!(drag.step(200.0, Modifiers::NONE), Some(1.175));
        assert_eq!(drag.step(-30.0, Modifiers::NONE), None, "still past it");
    }

    /// Pressing Shift partway changes the speed from there on: the value
    /// doesn't jump.
    #[test]
    fn a_modifier_pressed_partway_does_not_jump() {
        let mut drag = NumberDrag::new(1.0, WAIST);
        let first = drag.step(11.0, Modifiers::NONE).unwrap();
        let then = drag.step(11.0, Modifiers::SHIFT).unwrap();
        assert!(close(first, 1.0375), "{first}");
        assert!(close(then, 1.0375 + 0.375 / 40.0), "{then}");
        let mut travel = Travel::<Vec2>::default();
        travel.add(vec2(10.0, 4.0), Modifiers::NONE);
        travel.add(vec2(8.0, 0.0), Modifiers::SHIFT);
        assert_eq!(travel.raw, vec2(18.0, 4.0));
        assert_eq!(travel.scaled, vec2(12.0, 4.0));
    }

    /// A drag that ends where it started, or was cancelled (Esc), commits
    /// nothing; otherwise the release commits the last value.
    #[test]
    fn a_cancelled_drag_commits_nothing() {
        let mut drag = NumberDrag::new(1.0, WAIST);
        drag.step(20.0, Modifiers::NONE);
        assert!(drag.finish().is_some());
        drag.cancel();
        assert_eq!(drag.step(20.0, Modifiers::NONE), None);
        assert_eq!(drag.finish(), None);
        let mut drag = NumberDrag::new(1.0, WAIST);
        drag.step(20.0, Modifiers::NONE);
        drag.step(-20.0, Modifiers::NONE);
        assert_eq!(drag.finish(), None, "back where it started");
    }

    /// A typed value is kept to the range and says so; text that isn't a
    /// number changes nothing. A comma is read as a decimal point.
    #[test]
    fn typed_values_clamp_to_the_range() {
        assert_eq!(
            parse_typed(" 1.1 ", WAIST),
            Typed::Value {
                value: 1.1,
                clamped: false
            }
        );
        assert_eq!(
            parse_typed("1,1", WAIST),
            Typed::Value {
                value: 1.1,
                clamped: false
            }
        );
        assert_eq!(
            parse_typed("5", WAIST),
            Typed::Value {
                value: 1.175,
                clamped: true
            }
        );
        assert_eq!(
            parse_typed("-3", WAIST),
            Typed::Value {
                value: 0.8,
                clamped: true
            }
        );
        assert_eq!(parse_typed("abc", WAIST), Typed::NotANumber);
        assert_eq!(parse_typed("", WAIST), Typed::NotANumber);
        assert_eq!(parse_typed("NaN", WAIST), Typed::NotANumber);
        assert_eq!(parse_typed("inf", WAIST), Typed::NotANumber);
    }

    /// The [`slider`] widget, used where a bare egui slider was: a whole
    /// range in 110 points however wide its track, Shift a quarter of that.
    #[test]
    fn the_slider_widget_takes_a_whole_range_in_110_points_however_wide() {
        for (width, shift, expected) in [
            (80.0, false, 0.5),
            (400.0, false, 0.5),
            (400.0, true, 0.125),
        ] {
            let ctx = theme::test_context();
            let mut value = 0.0_f64;
            let mut row = String::new();
            let modifiers = egui::Modifiers {
                shift,
                ..egui::Modifiers::NONE
            };
            let frame = |events: Vec<egui::Event>, value: &mut f64, row: &mut String| {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(800.0, 200.0),
                    )),
                    events: std::iter::once(egui::Event::ModifiersChanged(modifiers))
                        .chain(events)
                        .collect(),
                    ..Default::default()
                };
                theme::run(&ctx, input, |ui| {
                    ui.spacing_mut().slider_width = width;
                    *row = format!("{:?}", ui.id().with("Softness"));
                    slider(ui, "Softness", value, 0.0..=1.0, "");
                });
            };
            frame(Vec::new(), &mut value, &mut row);
            let track = track_rect(&ctx, &row).expect("the track is drawn");
            let start = track.left_center() + vec2(2.0, 0.0);
            let button = |pressed| egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
            };
            frame(
                vec![egui::Event::PointerMoved(start), button(true)],
                &mut value,
                &mut row,
            );
            for step in [10.0, 30.0, 55.0] {
                frame(
                    vec![egui::Event::PointerMoved(start + vec2(step, 0.0))],
                    &mut value,
                    &mut row,
                );
            }
            frame(vec![button(false)], &mut value, &mut row);
            assert!(
                (value - expected).abs() < 1.0e-3,
                "{width} points wide, Shift {shift}: {value}"
            );
        }
    }

    /// Two decimals, or three where the range's ends need them.
    #[test]
    fn values_show_the_decimals_their_range_needs() {
        assert_eq!(shown(1.0, [0.0, 1.0]), "1.00");
        assert_eq!(shown(0.333, [-1.0, 1.0]), "0.33");
        assert_eq!(shown(1.175, WAIST), "1.175");
        assert_eq!(shown(1.0, WAIST), "1.000");
    }
}
