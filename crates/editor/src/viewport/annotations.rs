//! Annotations in the Scene View (`docs/editor/annotations.md`): each pin's
//! label beside its icon (the icon itself is a marker, drawn and picked
//! with the lights), and each Dimension as a measured line with end ticks
//! and its length in the shown unit. Drawn only while editing.

use axcenity_core::annotations::{self, Status};
use axcenity_editor_kit::lengths;
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke};

use super::{Screen, World};

/// How long a dimension's end ticks are, in points.
const TICK: f32 = 6.0;
/// How far right of its pin's middle a label starts, in points.
const LABEL_GAP: f32 = 14.0;

fn color32([r, g, b]: [f32; 3], faded: bool) -> Color32 {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let color = Color32::from_rgb(byte(r), byte(g), byte(b));
    if faded {
        color.gamma_multiply(0.45)
    } else {
        color
    }
}

/// What a dimension says: its own text, or its length.
pub fn dimension_text(line: &annotations::Line) -> String {
    line.text
        .clone()
        .unwrap_or_else(|| lengths::text(f64::from(line.length())))
}

/// Draws every pin's label and every dimension in `world`.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    selection: &[axcenity_core::InstanceId],
) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    for pin in annotations::pins(world) {
        if pin.label.is_empty() {
            continue;
        }
        let Some(at) = screen.point(Vec3::from(pin.position)) else {
            continue;
        };
        let faded = pin.status == Status::Resolved;
        let color = if selection.contains(&pin.id) {
            crate::theme::overlay::SELECTED
        } else {
            color32(pin.color, faded)
        };
        let galley = painter.layout_no_wrap(pin.label.clone(), font.clone(), color);
        let corner = at + egui::vec2(LABEL_GAP, -galley.size().y / 2.0);
        let back = egui::Rect::from_min_size(corner, galley.size()).expand(3.0);
        painter.rect_filled(back, 3.0, Color32::from_black_alpha(160));
        painter.galley(corner, galley, color);
    }
    for line in annotations::lines(world) {
        let offset = Vec3::from(line.offset);
        let (start, end) = (Vec3::from(line.start), Vec3::from(line.end));
        let (Some(a), Some(b)) = (screen.point(start + offset), screen.point(end + offset)) else {
            continue;
        };
        let chosen = selection.contains(&line.id);
        let color = if chosen {
            crate::theme::overlay::SELECTED
        } else {
            color32(line.color, false)
        };
        let stroke = Stroke::new(if chosen { 2.0 } else { 1.5 }, color);
        painter.line_segment([a, b], stroke);
        // Ticks across the line at each end, and thin leaders back to the
        // points measured when the line stands off them.
        let along = (b - a).normalized();
        let across = egui::vec2(-along.y, along.x) * TICK;
        for end_at in [a, b] {
            painter.line_segment([end_at - across, end_at + across], stroke);
        }
        if offset != Vec3::ZERO {
            let leader = Stroke::new(1.0, color.gamma_multiply(0.6));
            for (point, drawn) in [(start, a), (end, b)] {
                if let Some(from) = screen.point(point) {
                    painter.line_segment([from, drawn], leader);
                }
            }
        }
        let middle = a + (b - a) / 2.0;
        let galley = painter.layout_no_wrap(dimension_text(&line), font.clone(), color);
        let corner = middle - galley.size() / 2.0 - across.normalized() * (galley.size().y * 0.8);
        let back = egui::Rect::from_min_size(corner, galley.size()).expand(2.0);
        painter.rect_filled(back, 3.0, Color32::from_black_alpha(160));
        painter.galley(corner, galley, color);
    }
}
