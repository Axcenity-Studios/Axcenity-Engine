//! The Clearances overlay (View > Overlays > Clearances;
//! `docs/editor/measure.md`): where floor plans' doors swing, how wide
//! their openings are, and each straight flight of stairs' risers, treads
//! and headroom, in green where they meet the limits and amber where they
//! don't. The app works the marks out (`app/clearances.rs`), only reading
//! the floor plans; this draws them.

use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke, pos2, vec2};

use super::Screen;

const OK_COLOR: Color32 = Color32::from_rgb(90, 210, 120);
const FAIL_COLOR: Color32 = Color32::from_rgb(255, 176, 32);

/// A line drawn in the world: a door's swing, a headroom line.
#[derive(Clone, Debug, PartialEq)]
pub struct ClearanceMark {
    pub points: Vec<Vec3>,
    /// Back to the first point.
    pub closed: bool,
    /// Meets the limit (green) or not (amber).
    pub ok: bool,
}

/// What a check found, written beside what it checked.
#[derive(Clone, Debug, PartialEq)]
pub struct ClearanceNote {
    pub at: Vec3,
    pub text: String,
    pub ok: bool,
}

/// Everything the overlay draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clearances {
    pub marks: Vec<ClearanceMark>,
    pub notes: Vec<ClearanceNote>,
}

fn color(ok: bool) -> Color32 {
    if ok { OK_COLOR } else { FAIL_COLOR }
}

/// Draws `clearances` over the viewport.
pub(super) fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    rect: egui::Rect,
    clearances: &Clearances,
) {
    let shadow = Stroke::new(3.5_f32, Color32::from_black_alpha(130));
    for mark in &clearances.marks {
        let stroke = Stroke::new(1.5_f32, color(mark.ok));
        let count = mark.points.len();
        let segments = if mark.closed {
            count
        } else {
            count.saturating_sub(1)
        };
        for i in 0..segments {
            let (a, b) = (mark.points[i], mark.points[(i + 1) % count]);
            if let Some(line) = screen.line(a, b) {
                painter.line_segment(line, shadow);
                painter.line_segment(line, stroke);
            }
        }
    }
    let font = egui::FontId::proportional(crate::theme::type_scale::SMALL);
    for note in &clearances.notes {
        let Some(at) = screen.point(note.at).filter(|at| rect.contains(*at)) else {
            continue;
        };
        let galley = painter.layout(note.text.clone(), font.clone(), Color32::WHITE, 260.0);
        let back = egui::Rect::from_center_size(at, galley.size() + vec2(10.0, 6.0));
        painter.rect_filled(back, 3.0, crate::theme::overlay::LABEL_BACK);
        painter.rect_stroke(
            back,
            3.0,
            Stroke::new(1.0_f32, color(note.ok)),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            pos2(back.left() + 5.0, back.top() + 3.0),
            galley,
            Color32::WHITE,
        );
    }
}
