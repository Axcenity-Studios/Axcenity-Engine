//! Exact numbers for a move, a turn or a resize, as SketchUp's
//! Measurements box takes them.
//!
//! - **While dragging.** With a Move, Resize or Rotate handle (or a part's
//!   body) held, type a number: `2.5`, `3m`, `12ft 6in`, `2*4`. The part
//!   goes exactly that far (the way it's being dragged; `-` goes back), to
//!   that size along the pulled axis, that many times bigger, or turns that
//!   many degrees. What's typed shows by the cursor; Enter (or letting go)
//!   keeps it, Backspace takes a character back, Escape forgets the typing
//!   (a second Escape stops the drag). Typing takes only what a number
//!   needs (see [`typed_line::takes_char`]), so W, A, S, D, Q and E still
//!   fly the camera, and the tools' number keys wait until the drag ends.
//! - **Straight after.** The status bar's Measurements box shows the last
//!   drag's distance, size or angle. Typing a new one there and pressing
//!   Enter changes that drag, in the same undo step. Anything else changed
//!   first ends it.
//! - **Units.** A bare number is in the unit lengths are shown in
//!   (Settings > Units); angles are in degrees.

use axcenity_core::InstanceId;
use axcenity_locale::tr;
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::DragKind;
use super::typed_line;
use crate::gizmo::{Drag, Measure, PartValues};

/// What's typed while a drag is under way, and the drag just let go.
#[derive(Default)]
pub struct ExactEntry {
    /// What's being typed over the drag under way.
    pub typed: String,
    /// The drag let go last, which the status bar's box can still change.
    pub last: Option<Finished>,
}

/// What the Measurements box shows (see `Viewport::measurements`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading<'a> {
    pub measure: Measure,
    pub amount: f32,
    /// What's being typed over the drag under way.
    pub typed: Option<&'a str>,
    /// A drag is under way (else it's the one let go last).
    pub live: bool,
}

/// A drag that was let go, kept so a typed number can redo it exactly.
#[derive(Clone, Debug)]
pub struct Finished {
    pub redo: Redo,
    /// The undo step it made, once the app has noted it
    /// (`History::last_number`). Another step on top ends it.
    pub step: Option<u64>,
}

/// How to redo a finished drag for a new amount.
#[derive(Clone, Debug)]
pub enum Redo {
    /// A handle's drag, as it was let go.
    Handle(Box<Drag>),
    /// A part or an icon dragged by its body, and what came with it: each
    /// with where it started, moved along `way` (one unit long).
    Line {
        way: Vec3,
        parts: Vec<(InstanceId, Vec3)>,
        amount: f32,
    },
}

impl Redo {
    pub fn measure(&self) -> Measure {
        match self {
            Redo::Handle(drag) => drag.handle.measure(),
            Redo::Line { .. } => Measure::Distance,
        }
    }

    /// The amount it went, as [`amount_of`] reads one.
    pub fn amount(&self) -> f32 {
        match self {
            Redo::Handle(drag) => drag.amount(),
            Redo::Line { amount, .. } => *amount,
        }
    }

    /// The drag again, for `amount` instead: what kind of change it is and
    /// each part's new values. `None` if `amount` doesn't fit (a size of 0).
    pub fn values(&mut self, amount: f32) -> Option<(DragKind, PartValues)> {
        match self {
            Redo::Handle(drag) => {
                let values = drag.exact(amount)?;
                Some((DragKind::of(drag.handle), values))
            }
            Redo::Line {
                way,
                parts,
                amount: was,
            } => {
                *was = amount.abs();
                let by = *way * amount;
                let values = parts
                    .iter()
                    .map(|&(id, from)| (id, vec![("Position", vector(from + by))]))
                    .collect();
                Some((DragKind::Move, values))
            }
        }
    }
}

/// The drag being let go, kept for the Measurements box, if it changed
/// anything a number can say.
pub(super) fn finished(dragging: &super::Dragging) -> Option<Finished> {
    use super::Dragging;
    let redo = match dragging {
        Dragging::Handle(drag) => {
            drag.report().filter(|report| report.is_moving())?;
            Redo::Handle(Box::new(drag.clone()))
        }
        Dragging::Body(place, others) => {
            line(place.report.as_deref()?, (place.part, place.start), others)?
        }
        Dragging::Icon(drag, others) => {
            line(drag.report.as_deref()?, (drag.id, drag.start), others)?
        }
        Dragging::Pivot(_) | Dragging::Ui(_) => return None,
    };
    Some(Finished { redo, step: None })
}

/// A body's move: `part` and `others` from where they started, the way
/// `report` says it went.
fn line(
    report: &crate::snapping::points::DragReport,
    part: (InstanceId, Vec3),
    others: &[(InstanceId, Vec3)],
) -> Option<Redo> {
    let amount = report.moved.length();
    let way = report.moved.try_normalize().filter(|_| amount > 1e-4)?;
    let mut parts = others.to_vec();
    parts.push(part);
    Some(Redo::Line { way, parts, amount })
}

/// `moved` made `amount` long, the same way (back the other way when
/// `amount` is negative). Left as it is when it hasn't gone anywhere yet.
pub fn along(moved: Vec3, amount: f32) -> Vec3 {
    moved.try_normalize().map_or(moved, |way| way * amount)
}

fn vector(at: Vec3) -> axcenity_core::Value {
    axcenity_core::Value::Vector3(axcenity_core::Vector3::new(at.x, at.y, at.z))
}

/// A typed `text` as an amount of `measure`: a length (in the shown unit
/// when bare) for a distance or a size, a plain number of times for a
/// scale, degrees for an angle. A distance or an angle may be negative,
/// to go the other way; a size or a scale must be more than 0.
pub fn amount_of(measure: Measure, text: &str) -> Option<f32> {
    let text = text.trim();
    match measure {
        Measure::Distance => match text.strip_prefix('-') {
            Some(back) => typed_line::length_of(back).map(|length| -length),
            None => typed_line::length_of(text),
        },
        Measure::Size => typed_line::length_of(text),
        Measure::Scale => {
            let times = axcenity_core::formula::evaluate(text.trim_end_matches(['x', '×']))?;
            (times > 0.0 && times < 10_000.0).then_some(times as f32)
        }
        Measure::Angle => {
            let degrees = axcenity_core::formula::evaluate(text.trim_end_matches('°'))?;
            degrees.is_finite().then_some(degrees as f32)
        }
    }
}

/// `amount` as the Measurements box shows it.
pub fn amount_text(measure: Measure, amount: f32) -> String {
    match measure {
        Measure::Distance | Measure::Size => axcenity_editor_kit::lengths::text(f64::from(amount)),
        Measure::Scale => format!("×{}", super::move_overlay::units(amount)),
        Measure::Angle => typed_line::angle_text(amount),
    }
}

/// The Measurements box's name for `measure`.
pub fn name(measure: Measure) -> &'static str {
    match measure {
        Measure::Distance => tr("Distance"),
        Measure::Size => tr("Size"),
        Measure::Scale => tr("Scale"),
        Measure::Angle => tr("Angle"),
    }
}

/// Whether `c` goes into the box after `typed`, for `measure`: what a
/// length takes (see [`typed_line::takes_char`]), and `x` after a scale.
pub fn takes_char(measure: Measure, typed: &str, c: char) -> bool {
    match measure {
        Measure::Scale if !typed.is_empty() && matches!(c, 'x' | 'X' | '×') => true,
        Measure::Angle if !typed.is_empty() && c.is_alphabetic() => false,
        _ => typed_line::takes_char(typed, c),
    }
}

/// Takes this frame's typing for `measure` into `typed`: the characters
/// [`takes_char`] lets in, and Backspace while there's text. The rest is
/// left for the camera and the editor; nothing is taken while the right
/// mouse button looks round.
pub fn take_typing(ui: &egui::Ui, measure: Measure, typed: &mut String) {
    if ui.input(|input| input.pointer.secondary_down()) {
        return;
    }
    ui.input_mut(|input| {
        input.events.retain(|event| match event {
            egui::Event::Text(text) => {
                let before = typed.len();
                for c in text.chars().filter(|c| !c.is_control()) {
                    if takes_char(measure, typed, c) {
                        typed.push(c);
                    }
                }
                typed.len() == before
            }
            egui::Event::Key {
                key: egui::Key::Backspace,
                pressed: true,
                ..
            } if !typed.is_empty() => {
                typed.pop();
                false
            }
            _ => true,
        })
    });
}

/// What shows by the cursor while a number is typed: "Distance 2.5m",
/// then a caret and ⏎, dimmed while it isn't a number yet.
pub fn label(measure: Measure, typed: &str) -> (String, bool) {
    let ok = amount_of(measure, typed).is_some();
    (format!("{} {typed}", name(measure)), ok)
}

/// Draws [`label`] just below and right of the cursor at `at`, kept inside
/// `rect`, with a drawn caret (the UI font has no caret glyph) and ⏎.
pub fn paint_label(
    painter: &egui::Painter,
    rect: egui::Rect,
    at: egui::Pos2,
    measure: Measure,
    typed: &str,
) {
    let (text, ok) = label(measure, typed);
    let color = if ok {
        egui::Color32::WHITE
    } else {
        egui::Color32::from_gray(170)
    };
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font.clone(), color);
    let enter = painter.layout_no_wrap("⏎".to_owned(), font, color);
    const CARET: f32 = 3.0;
    const GAP: f32 = 6.0;
    let inner = egui::vec2(
        galley.size().x + CARET + GAP + enter.size().x,
        galley.size().y.max(enter.size().y),
    );
    let size = inner + egui::vec2(12.0, 8.0);
    let wanted = egui::Rect::from_min_size(at + egui::vec2(18.0, 18.0), size);
    let shift = egui::vec2(
        (rect.right() - 6.0 - wanted.right()).min(0.0),
        (rect.bottom() - 6.0 - wanted.bottom()).min(0.0),
    );
    let back = wanted.translate(shift);
    painter.rect_filled(back, 4.0, crate::theme::overlay::LABEL_BACK);
    painter.rect_stroke(
        back,
        4.0,
        egui::Stroke::new(1.0, crate::theme::overlay::MEASURE),
        egui::StrokeKind::Inside,
    );
    let start = back.min + egui::vec2(6.0, 4.0);
    let caret_x = start.x + galley.size().x + 1.5;
    painter.line_segment(
        [
            egui::pos2(caret_x, start.y + 2.0),
            egui::pos2(caret_x, start.y + galley.size().y - 2.0),
        ],
        egui::Stroke::new(1.0, color),
    );
    let enter_at = egui::pos2(caret_x + 1.5 + GAP, start.y);
    painter.galley(start, galley, color);
    painter.galley(enter_at, enter, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(measure: Measure, keys: &str) -> String {
        let mut out = String::new();
        for c in keys.chars() {
            if takes_char(measure, &out, c) {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn typing_takes_numbers_and_units_and_leaves_the_camera_keys() {
        assert_eq!(typed(Measure::Distance, "wasd2.5mqe"), "2.5m");
        assert_eq!(typed(Measure::Distance, "-12ft 6in"), "-12ft 6in");
        assert_eq!(typed(Measure::Size, "3*2"), "3*2");
        assert_eq!(typed(Measure::Scale, "2x"), "2x");
        // An angle takes no letters at all.
        assert_eq!(typed(Measure::Angle, "45mft°"), "45°");
    }

    #[test]
    fn amounts_read_lengths_times_and_degrees() {
        let unit = axcenity_editor_kit::lengths::shown().in_units() as f32;
        assert_eq!(amount_of(Measure::Distance, "2"), Some(2.0 * unit));
        assert_eq!(amount_of(Measure::Distance, "-2"), Some(-2.0 * unit));
        assert!(amount_of(Measure::Distance, "3m").is_some());
        assert_eq!(amount_of(Measure::Size, "-3"), None);
        assert_eq!(amount_of(Measure::Size, "0"), None);
        assert_eq!(amount_of(Measure::Scale, "2"), Some(2.0));
        assert_eq!(amount_of(Measure::Scale, "1.5x"), Some(1.5));
        assert_eq!(amount_of(Measure::Scale, "0"), None);
        assert_eq!(amount_of(Measure::Angle, "45"), Some(45.0));
        assert_eq!(amount_of(Measure::Angle, "-90°"), Some(-90.0));
        assert_eq!(amount_of(Measure::Angle, "180/4"), Some(45.0));
        assert_eq!(amount_of(Measure::Angle, ""), None);
    }

    #[test]
    fn a_body_drag_is_redone_along_the_way_it_went() {
        let id = axcenity_core::World::new().root();
        let mut redo = Redo::Line {
            way: Vec3::X,
            parts: vec![(id, Vec3::new(1.0, 2.0, 3.0))],
            amount: 0.7,
        };
        assert_eq!(redo.amount(), 0.7);
        let (kind, values) = redo.values(-4.0).unwrap();
        assert_eq!(kind, DragKind::Move);
        assert_eq!(values[0].1[0].1, vector(Vec3::new(-3.0, 2.0, 3.0)));
        assert_eq!(redo.amount(), 4.0);
    }
}
