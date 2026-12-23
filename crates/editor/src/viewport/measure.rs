//! The Measure tool in the Scene View (`docs/editor/measure.md`): each
//! click puts a point on the part or ground under the mouse, and the path
//! through them shows each segment's length, with a live one to the mouse.
//! Clicking the first point again closes the path and shows the area it
//! encloses; clicking the last point again ends it. The app keeps the
//! points (`app/measure.rs`); this draws them and reports clicks.
//!
//! A click lands on a snap point (a corner, an edge's or face's middle)
//! near the mouse while Snap Points is on, and on a point of the path
//! itself. Holding Shift keeps the new point straight along X, Y or Z
//! from the last one.

use axcenity_editor_tools::measure;
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke, pos2, vec2};

use super::{Screen, World, move_overlay, snapping};
use crate::gizmo::Pose;

const LINE_COLOR: Color32 = crate::theme::overlay::MEASURE;
const POINT_COLOR: Color32 = crate::theme::overlay::SELECTED;
const AREA_FILL: Color32 = Color32::from_rgba_premultiplied(20, 80, 128, 70);
/// A straight (Shift) segment, in its axis's colour.
const AXIS_COLORS: [Color32; 3] = [
    crate::theme::overlay::AXIS_X,
    crate::theme::overlay::AXIS_Y,
    crate::theme::overlay::AXIS_Z,
];
/// How near (in points) the mouse must be to a path point to land on it.
const POINT_REACH: f32 = 10.0;

/// The path the Measure tool has so far, for the viewport to draw.
#[derive(Clone, Copy, Debug)]
pub struct MeasureView<'a> {
    pub points: &'a [Vec3],
    /// Closed back to its first point: the area shows.
    pub closed: bool,
    /// Ended (closed, or the last point clicked again): the next click
    /// starts a new path, so no live segment follows the mouse.
    pub done: bool,
    /// The lines of the box in the corner: totals, the area, the
    /// selection's volume.
    pub readout: &'a [String],
}

/// A Measure click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MeasureAction {
    /// A new point.
    Add(Vec3),
    /// The first point clicked again: close the path.
    Close,
    /// The last point clicked again: end the path where it is.
    Finish,
}

/// Where a click would land.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Target {
    point: Vec3,
    /// On one of the path's own points: which.
    path_point: Option<usize>,
    /// Kept straight along this axis (Shift).
    axis: Option<usize>,
}

/// `to` moved so it lies straight along X, Y or Z from `from`, whichever
/// it's furthest along, and that axis.
fn straight(from: Vec3, to: Vec3) -> (Vec3, usize) {
    let change = to - from;
    let axis = change.abs().max_position();
    let mut kept = Vec3::ZERO;
    kept[axis] = change[axis];
    (from + kept, axis)
}

impl super::Viewport {
    /// Draws the Measure tool's path, and gives the click, if any. Alt +
    /// left-drag still orbits the camera.
    pub(super) fn measure_input(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        screen: &Screen,
        world: &World,
        (view, points_on): (MeasureView, bool),
    ) -> Option<MeasureAction> {
        let (pointer, alt, shift) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.modifiers.alt,
                input.modifiers.shift,
            )
        });
        let painter = ui.painter_at(rect);
        let pointer = pointer.filter(|_| response.contains_pointer());
        let target = pointer.and_then(|pointer| {
            // The path's own points come first, so closing is easy.
            let path_point = view
                .points
                .iter()
                .enumerate()
                .filter_map(|(i, point)| Some((i, screen.point(*point)?.distance(pointer))))
                .filter(|(_, distance)| *distance <= POINT_REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
                .filter(|_| !view.done);
            if let Some(i) = path_point {
                return Some(Target {
                    point: view.points[i],
                    path_point: Some(i),
                    axis: None,
                });
            }
            let ray = screen.ray(pointer);
            let (mut point, part) =
                match super::section::pick_kept(world, ray, self.section, |_| false) {
                    Some(hit) => (ray.at(hit.distance), Some(hit.part)),
                    // Nothing under the mouse: the ground plane, if it's ahead.
                    None => {
                        let along = -ray.origin.y / ray.direction.y;
                        if !(along.is_finite() && along > 0.0) {
                            return None;
                        }
                        (ray.at(along), None)
                    }
                };
            let obb = part
                .filter(|_| points_on)
                .and_then(|part| world.get(part))
                .filter(|part| part.class().is_base_part())
                .and_then(Pose::of)
                .map(snapping::Obb::of);
            if let Some(obb) = obb {
                let reach = screen.studs_per_point(point) * snapping::SNAP_POINTS;
                point = snapping::points::pull_to_point(&obb, point, reach);
                move_overlay::paint_part_points(&painter, screen, rect, &obb.snap_points());
            }
            let mut axis = None;
            if shift
                && !view.done
                && let Some(&last) = view.points.last()
            {
                let (kept, along) = straight(last, point);
                point = kept;
                axis = Some(along);
            }
            Some(Target {
                point,
                path_point: None,
                axis,
            })
        });

        let line = Stroke::new(2.0_f32, LINE_COLOR);
        let shadow = Stroke::new(4.0_f32, Color32::from_black_alpha(140));
        // The enclosed area, under everything else.
        if view.closed {
            let corners: Option<Vec<egui::Pos2>> = view
                .points
                .iter()
                .map(|point| screen.point(*point))
                .collect();
            // egui fills only convex shapes, and rooms are often L-shaped:
            // the loop is cut into triangles first.
            if let Some(corners) = corners.filter(|corners| corners.len() > 2) {
                let mut mesh = egui::Mesh::default();
                for corner in &corners {
                    mesh.colored_vertex(*corner, AREA_FILL);
                }
                for [a, b, c] in ear_clip(&corners) {
                    mesh.add_triangle(a, b, c);
                }
                painter.add(egui::Shape::mesh(mesh));
            }
        }
        let count = view.points.len();
        let lengths = measure::segments(view.points, view.closed);
        for (i, length) in lengths.iter().enumerate() {
            let (a, b) = (view.points[i], view.points[(i + 1) % count]);
            if let Some([from, to]) = screen.line(a, b) {
                painter.line_segment([from, to], shadow);
                painter.line_segment([from, to], line);
                label(
                    &painter,
                    rect,
                    from,
                    to,
                    axcenity_editor_kit::lengths::text(*length),
                );
            }
        }
        // The live segment to the mouse.
        if let (Some(target), Some(&last)) = (target, view.points.last())
            && !view.done
            && target.path_point != Some(count - 1)
            && let Some([from, to]) = screen.line(last, target.point)
        {
            let color = target.axis.map_or(LINE_COLOR, |axis| AXIS_COLORS[axis]);
            painter.line_segment([from, to], shadow);
            painter.line_segment([from, to], Stroke::new(1.5_f32, color));
            let length = f64::from(last.distance(target.point));
            label(
                &painter,
                rect,
                from,
                to,
                axcenity_editor_kit::lengths::text(length),
            );
        }
        for (i, point) in view.points.iter().enumerate() {
            if let Some(at) = screen.point(*point) {
                let ring = if i == 0 { 5.0 } else { 3.5 };
                painter.circle_filled(at, ring + 1.5, Color32::from_black_alpha(160));
                painter.circle_filled(at, ring, POINT_COLOR);
            }
        }
        if view.closed
            && let Some(middle) = measure::middle(view.points)
            && let Some(at) = screen.point(middle)
        {
            let area = measure::polygon_area(view.points);
            move_overlay::paint_number(
                &painter,
                rect,
                at,
                axcenity_editor_kit::lengths::area_text(area),
            );
        }
        if let Some(target) = target
            && let Some(at) = screen.point(target.point)
        {
            let color = if target.path_point.is_some() {
                crate::theme::overlay::HOVER
            } else {
                POINT_COLOR
            };
            painter.circle_stroke(at, 7.0, Stroke::new(2.0_f32, color));
            painter.circle_filled(at, 2.5, color);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        readout(&painter, rect, view.readout);

        if !response.clicked_by(egui::PointerButton::Primary) || alt {
            return None;
        }
        let target = target?;
        Some(match target.path_point {
            Some(0) if count > 2 && !view.closed => MeasureAction::Close,
            Some(i) if i + 1 == count => MeasureAction::Finish,
            // Another of the path's points: measure on from it.
            _ => MeasureAction::Add(target.point),
        })
    }
}

/// The triangles (as indices into `corners`) that fill the loop
/// `corners`, by cutting off one ear at a time: a corner whose triangle
/// with its neighbours turns the loop's way and holds no other corner.
/// A loop that crosses itself gets as many as can be cut.
fn ear_clip(corners: &[egui::Pos2]) -> Vec<[u32; 3]> {
    let cross = |o: egui::Pos2, a: egui::Pos2, b: egui::Pos2| {
        (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
    };
    // Which way the loop turns: the sign of its area.
    let turn: f32 = (0..corners.len())
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f32>()
        .signum();
    let mut left: Vec<usize> = (0..corners.len()).collect();
    let mut triangles = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&i| {
            let (a, b, c) = (
                corners[left[(i + count - 1) % count]],
                corners[left[i]],
                corners[left[(i + 1) % count]],
            );
            if cross(a, b, c) * turn <= 0.0 {
                return false;
            }
            left.iter().all(|&other| {
                let p = corners[other];
                if p == a || p == b || p == c {
                    return true;
                }
                // On an edge counts as inside: a corner of the loop lying
                // on the ear's long side would leave the rest folded over.
                let inside = cross(a, b, p) * turn >= 0.0
                    && cross(b, c, p) * turn >= 0.0
                    && cross(c, a, p) * turn >= 0.0;
                !inside
            })
        });
        let Some(i) = ear else {
            break;
        };
        triangles.push([
            left[(i + count - 1) % count] as u32,
            left[i] as u32,
            left[(i + 1) % count] as u32,
        ]);
        left.remove(i);
    }
    if left.len() == 3 {
        triangles.push([left[0] as u32, left[1] as u32, left[2] as u32]);
    }
    triangles
}

/// A segment's length, beside its middle.
fn label(
    painter: &egui::Painter,
    rect: egui::Rect,
    from: egui::Pos2,
    to: egui::Pos2,
    text: String,
) {
    // Too short on screen to say anything useful beside it.
    if from.distance(to) < 24.0 {
        return;
    }
    let middle = from + (to - from) / 2.0;
    // Off to one side of the line, so it doesn't cover it.
    let along = (to - from).normalized();
    let side = vec2(-along.y, along.x) * 14.0;
    move_overlay::paint_number(painter, rect, middle + side, text);
}

/// The totals box in the viewport's top-left corner.
fn readout(painter: &egui::Painter, rect: egui::Rect, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galleys: Vec<_> = lines
        .iter()
        .map(|line| painter.layout_no_wrap(line.clone(), font.clone(), Color32::WHITE))
        .collect();
    let width = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let height: f32 = galleys.iter().map(|g| g.size().y + 2.0).sum();
    let back = egui::Rect::from_min_size(
        rect.left_top() + vec2(12.0, 12.0),
        vec2(width + 16.0, height + 10.0),
    );
    painter.rect_filled(back, 4.0, crate::theme::overlay::LABEL_BACK);
    let mut y = back.top() + 5.0;
    for galley in galleys {
        let step = galley.size().y + 2.0;
        painter.galley(pos2(back.left() + 8.0, y), galley, Color32::WHITE);
        y += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_l_shaped_loop_is_filled_with_triangles_that_cover_only_it() {
        // 4 × 4 less a 2 × 2 corner: area 12, in four triangles.
        let corners = [
            pos2(0.0, 0.0),
            pos2(4.0, 0.0),
            pos2(4.0, 2.0),
            pos2(2.0, 2.0),
            pos2(2.0, 4.0),
            pos2(0.0, 4.0),
        ];
        let area = |triangles: &[[u32; 3]]| -> f32 {
            triangles
                .iter()
                .map(|&[a, b, c]| {
                    let (a, b, c) = (
                        corners[a as usize],
                        corners[b as usize],
                        corners[c as usize],
                    );
                    ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() / 2.0
                })
                .sum()
        };
        let triangles = ear_clip(&corners);
        assert_eq!(triangles.len(), 4);
        assert!((area(&triangles) - 12.0).abs() < 1e-4);
        // The other way round too.
        let mut back = corners;
        back.reverse();
        let back_triangles = ear_clip(&back);
        assert_eq!(back_triangles.len(), 4);
    }

    #[test]
    fn shift_keeps_a_point_straight_along_the_axis_it_moves_furthest_on() {
        let from = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(
            straight(from, Vec3::new(6.0, 2.5, 2.0)),
            (Vec3::new(6.0, 2.0, 3.0), 0)
        );
        assert_eq!(
            straight(from, Vec3::new(1.5, -4.0, 3.0)),
            (Vec3::new(1.0, -4.0, 3.0), 1)
        );
        assert_eq!(
            straight(from, Vec3::new(0.0, 2.0, 10.0)),
            (Vec3::new(1.0, 2.0, 10.0), 2)
        );
    }
}
