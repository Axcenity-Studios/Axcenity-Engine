//! The angle at a corner, drawn as a drawing would show it: an arc
//! between the two lines, lying on the ground, with its degrees beside
//! it, or a small square in the corner where the lines are square.
//!
//! The floor plan's Wall and Railing tools draw one at the corner a ghost
//! line leaves from, between it and the line before it (or the plan's X
//! axis, drawn dashed, for a first line), so the angle shows where it is
//! and not only as a number.

use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui;

use super::typed_line;
use crate::screen::Screen;

/// How far from the corner the arc runs, in points on screen.
const RADIUS_POINTS: f32 = 44.0;

/// Within this many degrees of 90 the corner is marked square.
const SQUARE_WITHIN: f32 = 0.05;

/// An angle to draw at `corner` (a point on the plan): from the line
/// `before` (pointing away from the corner, along the line before) to the
/// new line `way` (pointing away too).
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub corner: Vec2,
    /// Along the line before, away from the corner, and how long it is.
    /// `None` for a first line: then it's measured from the X axis.
    pub before: Option<Vec2>,
    /// Along the new line, away from the corner (its whole length).
    pub way: Vec2,
    /// How far round from `before` to `way` the arc runs (radians,
    /// anticlockwise positive), where it isn't the short way: a corner's
    /// angle between neighbouring lines, which can be more than a half
    /// turn. `None` is the short way.
    pub sweep: Option<f32>,
}

/// The arc's shape on the plan: how far out it runs and its points from
/// the line before to the new line, or `None` when either line has no
/// length. `units_per_point` is how many plan units one point on screen
/// covers at the corner.
pub fn arc_points(corner: &Corner, units_per_point: f32) -> Option<(f32, Vec<Vec2>)> {
    let reference = corner.before.unwrap_or(Vec2::X).try_normalize()?;
    let way = corner.way.try_normalize()?;
    // A steady size on screen, but never past the middle of either line.
    let mut radius = RADIUS_POINTS * units_per_point;
    radius = radius.min(corner.way.length() * 0.45);
    if let Some(before) = corner.before {
        radius = radius.min(before.length() * 0.45);
    }
    if radius.is_nan() || radius <= 1e-4 {
        return None;
    }
    let turn = corner.sweep.unwrap_or_else(|| reference.angle_to(way));
    let steps = ((turn.abs().to_degrees() / 6.0).ceil() as usize).max(2);
    let points = (0..=steps)
        .map(|i| {
            let along = Vec2::from_angle(turn * i as f32 / steps as f32).rotate(reference);
            corner.corner + along * radius
        })
        .collect();
    Some((radius, points))
}

/// Whether `degrees` is drawn as a square corner.
pub fn is_square(degrees: f32) -> bool {
    (degrees - 90.0).abs() < SQUARE_WITHIN
}

/// Where an angle's pieces go on screen ([`geometry`]).
struct Geometry {
    /// The corner.
    center: egui::Pos2,
    /// The arc's points, or the square mark's three.
    line: Vec<egui::Pos2>,
    /// The middle of the arc (the square mark's corner), the degrees go
    /// just outside it.
    tip: egui::Pos2,
    /// The X axis leg's far end, for a first line.
    axis_leg: Option<egui::Pos2>,
    degrees: f32,
}

fn geometry(
    screen: &Screen,
    to_world: &impl Fn(Vec2, f32) -> Vec3,
    corner: &Corner,
    lift: f32,
) -> Option<Geometry> {
    let at = to_world(corner.corner, lift);
    let center = screen.point(at)?;
    let (radius, points) = arc_points(corner, screen.studs_per_point(at))?;
    let reference = corner.before.unwrap_or(Vec2::X).normalize();
    let way = corner.way.normalize();
    let degrees = corner.sweep.map_or_else(
        || typed_line::degrees_between(reference, way),
        |sweep| sweep.abs().to_degrees(),
    );
    let on_screen = |p: Vec2| screen.point(to_world(p, lift));
    let axis_leg = corner
        .before
        .is_none()
        .then(|| on_screen(corner.corner + reference * radius * 1.6))
        .flatten();
    let square = is_square(degrees);
    let line: Vec<egui::Pos2> = if square {
        let side = radius * 0.55;
        [
            corner.corner + reference * side,
            corner.corner + (reference + way) * side,
            corner.corner + way * side,
        ]
        .iter()
        .filter_map(|&p| on_screen(p))
        .collect()
    } else {
        points.iter().filter_map(|&p| on_screen(p)).collect()
    };
    let wanted = if square { 3 } else { points.len() };
    if line.len() != wanted {
        return None;
    }
    let tip = if square {
        line[1]
    } else {
        line[line.len() / 2]
    };
    Some(Geometry {
        center,
        line,
        tip,
        axis_leg,
        degrees,
    })
}

/// The box the degrees (or `text`) go in, just outside the arc's middle.
fn degree_box(
    painter: &egui::Painter,
    g: &Geometry,
    text: String,
) -> (egui::Rect, std::sync::Arc<egui::Galley>) {
    let out = (g.tip - g.center).normalized();
    let out = if out.is_finite() {
        out
    } else {
        egui::vec2(0.0, -1.0)
    };
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font, egui::Color32::WHITE);
    let size = galley.size() + egui::vec2(8.0, 4.0);
    // Far enough out along the bisector that the box clears the arc.
    let reach = 8.0 + (size.x * out.x.abs() + size.y * out.y.abs()) / 2.0;
    (
        egui::Rect::from_center_size(g.tip + out * reach, size),
        galley,
    )
}

/// How an angle is drawn.
#[derive(Clone, Debug)]
pub struct Look {
    pub color: egui::Color32,
    /// What the box says instead of the degrees (a number being typed).
    pub text: Option<String>,
    /// Drawn heavier, as the one under the mouse or being changed.
    pub strong: bool,
}

impl Look {
    pub fn plain(color: egui::Color32) -> Self {
        Self {
            color,
            text: None,
            strong: false,
        }
    }
}

/// Where [`paint`] would put `corner`'s degrees and its arc (or square
/// mark) on screen, without drawing: for a click or a drag on them.
pub fn hit_area(
    painter: &egui::Painter,
    screen: &Screen,
    to_world: impl Fn(Vec2, f32) -> Vec3,
    corner: &Corner,
    lift: f32,
    text: Option<String>,
) -> Option<(egui::Rect, Vec<egui::Pos2>)> {
    let g = geometry(screen, &to_world, corner, lift)?;
    let text = text.unwrap_or_else(|| typed_line::angle_text(g.degrees));
    let rect = degree_box(painter, &g, text).0;
    Some((rect, g.line))
}

/// Draws `corner`'s angle in `color`: the arc (or square) on the plan,
/// lifted `lift` off it, by `to_world`; a dashed X axis leg for a first
/// line; and the degrees just outside the arc. Gives back where the
/// degrees went, for other labels to keep clear of.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    to_world: impl Fn(Vec2, f32) -> Vec3,
    corner: &Corner,
    lift: f32,
    color: egui::Color32,
) -> Option<egui::Rect> {
    paint_with(painter, screen, to_world, corner, lift, &Look::plain(color))
}

/// [`paint`] drawn as `look` says.
pub fn paint_with(
    painter: &egui::Painter,
    screen: &Screen,
    to_world: impl Fn(Vec2, f32) -> Vec3,
    corner: &Corner,
    lift: f32,
    look: &Look,
) -> Option<egui::Rect> {
    let g = geometry(screen, &to_world, corner, lift)?;
    let color = look.color;
    let stroke = egui::Stroke::new(if look.strong { 3.0 } else { 2.0 }, color);
    // A first line's angle is from the X axis: that leg, dashed.
    if let Some(end) = g.axis_leg {
        painter.extend(egui::Shape::dashed_line(
            &[g.center, end],
            egui::Stroke::new(1.5, color.gamma_multiply(0.8)),
            5.0,
            4.0,
        ));
    }
    // A faint wedge under the arc, where it's convex (at most a half
    // turn); the square mark, as on a drawing.
    if g.degrees <= 180.0 {
        let mut wedge = vec![g.center];
        wedge.extend(&g.line);
        let fill = if look.strong { 0.32 } else { 0.18 };
        painter.add(egui::Shape::convex_polygon(
            wedge,
            color.gamma_multiply(fill),
            egui::Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::line(g.line.clone(), stroke));
    let text = look
        .text
        .clone()
        .unwrap_or_else(|| typed_line::angle_text(g.degrees));
    let (rect, galley) = degree_box(painter, &g, text);
    painter.rect_filled(rect, 3.0, egui::Color32::from_black_alpha(190));
    painter.rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(if look.strong { 2.0 } else { 1.0 }, color),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        rect.min + egui::vec2(4.0, 2.0),
        galley,
        egui::Color32::WHITE,
    );
    Some(rect)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner(before: Option<Vec2>, way: Vec2) -> Corner {
        Corner {
            corner: Vec2::new(5.0, 5.0),
            before,
            way,
            sweep: None,
        }
    }

    #[test]
    fn the_arc_runs_from_the_line_before_to_the_new_line() {
        // The line before runs back along -X; the new line goes +Y.
        let c = corner(Some(Vec2::new(-10.0, 0.0)), Vec2::new(0.0, 10.0));
        let (radius, points) = arc_points(&c, 0.05).unwrap();
        assert!((radius - 44.0 * 0.05).abs() < 1e-4, "{radius}");
        let first = (points[0] - c.corner) / radius;
        let last = (*points.last().unwrap() - c.corner) / radius;
        assert!(first.distance(Vec2::NEG_X) < 1e-4, "{first}");
        assert!(last.distance(Vec2::Y) < 1e-4, "{last}");
        // Every point is on the circle, between the two lines.
        for p in &points {
            assert!((p.distance(c.corner) - radius).abs() < 1e-4);
            let d = *p - c.corner;
            assert!(d.x <= 1e-4 && d.y >= -1e-4, "{d}");
        }
    }

    #[test]
    fn the_arc_turns_the_short_way_either_side() {
        // A sharp 30° turn back the other way (clockwise).
        let back = Vec2::new(-10.0, 0.0);
        let way = Vec2::from_angle(-150f32.to_radians()) * 8.0;
        let (_, points) = arc_points(&corner(Some(back), way), 0.05).unwrap();
        for p in &points {
            let d = *p - Vec2::new(5.0, 5.0);
            assert!(d.x < 0.0 && d.y <= 1e-4, "{d}");
        }
        assert!(typed_line::degrees_between(back, way) - 30.0 < 1e-3);
    }

    #[test]
    fn a_short_line_keeps_the_arc_inside_it() {
        // Zoomed far out: the arc would be 44 units, but the new line is 2.
        let c = corner(Some(Vec2::new(-10.0, 0.0)), Vec2::new(0.0, 2.0));
        let (radius, _) = arc_points(&c, 1.0).unwrap();
        assert!((radius - 0.9).abs() < 1e-4, "{radius}");
        // So does a short line before.
        let c = corner(Some(Vec2::new(-1.0, 0.0)), Vec2::new(0.0, 20.0));
        let (radius, _) = arc_points(&c, 1.0).unwrap();
        assert!((radius - 0.45).abs() < 1e-4, "{radius}");
    }

    #[test]
    fn a_first_line_is_measured_from_the_x_axis() {
        let c = corner(None, Vec2::new(3.0, 3.0));
        let (radius, points) = arc_points(&c, 0.01).unwrap();
        let first = (points[0] - c.corner) / radius;
        assert!(first.distance(Vec2::X) < 1e-4, "{first}");
    }

    #[test]
    fn no_arc_without_a_line() {
        assert!(arc_points(&corner(Some(Vec2::X), Vec2::ZERO), 0.05).is_none());
        assert!(arc_points(&corner(Some(Vec2::ZERO), Vec2::Y), 0.05).is_none());
    }

    #[test]
    fn only_a_right_angle_is_marked_square() {
        assert!(is_square(90.0));
        assert!(is_square(90.04));
        assert!(!is_square(90.1));
        assert!(!is_square(89.0));
    }
}
