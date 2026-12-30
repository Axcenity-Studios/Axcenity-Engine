//! Splines in the Scene view (Phase 73).
//!
//! While editing (not during Play), every Spline in the Workspace is drawn
//! as its curve with a dot at each SplinePoint; the game never draws them.
//! Clicking a curve selects its Spline and starts point editing
//! ([`hit_curve`]): its points get handles ([`hit_point`]) to drag along
//! the surfaces under the mouse, Alt-drag on one adds a point after it
//! where it's let go, and Delete removes the selected point. A Free
//! point's handles are drawn as lines.

use axcenity_core::spline::{ControlPoint, SplineCurve, TangentMode};
use axcenity_core::{ClassName, InstanceId, Vector3, World};
use axcenity_render::glam::Vec3;
use eframe::egui;

use crate::screen::Screen;

const CURVE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 170, 60);
/// The Spline being edited or selected: the editor's selection blue, so
/// it doesn't read as a road's own yellow lines (2026-12-29).
const EDITING_COLOR: egui::Color32 = crate::theme::overlay::SELECTED;
const POINT_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const SELECTED_POINT_COLOR: egui::Color32 = crate::theme::overlay::SELECTED;
/// A stretch picked by its button, over the blue line.
const PICKED_STRETCH_COLOR: egui::Color32 = crate::theme::overlay::MEASURE;
const HANDLE_COLOR: egui::Color32 = crate::theme::overlay::HANDLE;
/// How near the mouse must be to a point's handle, in points: the points
/// win every click this near them (Paul, 2026-12-29: bigger than the
/// stretches' buttons, and easy to take).
pub const GRAB_POINTS: f32 = 12.0;
/// How near the mouse must be to a curve, in points.
const GRAB_CURVE: f32 = 8.0;
/// How far apart the curve is sampled for drawing and clicking, in units.
const SPACING: f32 = 0.5;
/// A point handle's radius, in points, and under the mouse.
const POINT_RADIUS: f32 = 7.0;
const HOVERED_RADIUS: f32 = 9.0;

fn vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// Every Spline in the Workspace.
pub fn splines(world: &World) -> Vec<InstanceId> {
    world
        .descendants(world.workspace())
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Spline)
        })
        .collect()
}

/// The SplinePoints of `spline`, in order.
pub fn points(world: &World, spline: InstanceId) -> Vec<InstanceId> {
    world
        .get(spline)
        .map(|spline| spline.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::SplinePoint)
        })
        .collect()
}

/// What a click in the Scene view on `id` selects: what the person drew,
/// never a piece made from it. A road's piece selects its road (its
/// TerrainPath, which shows its kinds and points); a piece of a SplineMesh
/// in a Spline (an older road's asphalt, a fence) the Spline it follows,
/// whose points can then be dragged; a piece of any other generator that
/// generator. Anything else is itself.
pub fn drawn_of(world: &World, id: InstanceId) -> InstanceId {
    let Some(maker) = axcenity_core::spline::generator_of(world, id) else {
        return id;
    };
    if let Some(instance) = world.get(maker)
        && instance.class() == ClassName::SplineMesh
        && let Some(spline) = instance.parent()
        && world
            .get(spline)
            .is_some_and(|s| s.class() == ClassName::Spline)
    {
        return spline;
    }
    maker
}

/// Whether `id` is a piece a road or a SplineMesh made, or a transit
/// line's (its trains, buses and signs): a press on it picks what it's
/// part of rather than carrying the piece off (it'd be made again where
/// it was).
pub fn made_by_a_line(world: &World, id: InstanceId) -> bool {
    axcenity_core::spline::generator_of(world, id)
        .and_then(|maker| world.get(maker))
        .is_some_and(|maker| {
            matches!(
                maker.class(),
                ClassName::SplineMesh | ClassName::TerrainPath | ClassName::TransitLine
            )
        })
}

/// The Spline a SplinePoint is in.
pub fn spline_of(world: &World, point: InstanceId) -> Option<InstanceId> {
    let parent = world.get(point)?.parent()?;
    (world.get(parent)?.class() == ClassName::Spline).then_some(parent)
}

/// Whether `spline` lays a road: a TerrainPath is in it.
pub fn is_road(world: &World, spline: InstanceId) -> bool {
    world.get(spline).is_some_and(|s| {
        s.children().iter().any(|&child| {
            world
                .get(child)
                .is_some_and(|c| c.class() == ClassName::TerrainPath)
        })
    })
}

/// The Spline a road (TerrainPath) `id` lies along, when it's one.
pub fn spline_of_road(world: &World, id: InstanceId) -> Option<InstanceId> {
    let road = world.get(id)?;
    let spline = road.parent()?;
    (road.class() == ClassName::TerrainPath && world.get(spline)?.class() == ClassName::Spline)
        .then_some(spline)
}

/// The point handle of `editing` under `pointer`, nearest first.
pub fn hit_point(
    screen: &Screen,
    world: &World,
    editing: InstanceId,
    pointer: egui::Pos2,
) -> Option<InstanceId> {
    points(world, editing)
        .into_iter()
        .filter_map(|id| {
            let at = screen.point(vec3(ControlPoint::of(world, id)?.position))?;
            let away = at.distance(pointer);
            (away <= GRAB_POINTS).then_some((away, id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// The Spline whose curve passes under `pointer`, nearest first.
pub fn hit_curve(screen: &Screen, world: &World, pointer: egui::Pos2) -> Option<InstanceId> {
    splines(world)
        .into_iter()
        .filter_map(|spline| {
            let line = SplineCurve::of(world, spline)?.polyline(SPACING);
            let away = line
                .windows(2)
                .filter_map(|pair| screen.line(vec3(pair[0]), vec3(pair[1])))
                .map(|[a, b]| distance_to_segment(pointer, a, b))
                .chain(
                    // A spline of one point is its dot.
                    line.first()
                        .filter(|_| line.len() == 1)
                        .and_then(|&p| screen.point(vec3(p)))
                        .map(|at| at.distance(pointer)),
                )
                .fold(f32::INFINITY, f32::min);
            (away <= GRAB_CURVE).then_some((away, spline))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

fn distance_to_segment(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let length = ab.length_sq();
    let t = if length > 0.0 {
        ((p - a).dot(ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + ab * t).distance(p)
}

/// Draws every Spline. `editing` is the one being point edited: its
/// points get handles, the selected ones blue; `adding` is where an
/// Alt-drag would add a point, after the point it started on; the point
/// under `pointer` is drawn bigger, lit.
pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    editing: Option<InstanceId>,
    selection: &[InstanceId],
    adding: Option<(InstanceId, Vec3)>,
    pointer: Option<egui::Pos2>,
) {
    let hovered = editing
        .zip(pointer)
        .and_then(|(editing, pointer)| hit_point(screen, world, editing, pointer));
    for spline in splines(world) {
        let edited = editing == Some(spline) || selection.contains(&spline);
        let color = if edited { EDITING_COLOR } else { CURVE_COLOR };
        let width: f32 = if edited { 3.5 } else { 1.5 };
        if let Some(curve) = SplineCurve::of(world, spline) {
            let line = curve.polyline(SPACING);
            for pair in line.windows(2) {
                if let Some(segment) = screen.line(vec3(pair[0]), vec3(pair[1])) {
                    painter.line_segment(segment, egui::Stroke::new(width, color));
                }
            }
        }
        for id in points(world, spline) {
            let Some(point) = ControlPoint::of(world, id) else {
                continue;
            };
            let Some(at) = screen.point(vec3(point.position)) else {
                continue;
            };
            if editing == Some(spline) {
                // White on the blue line; a selected one blue, ringed
                // white. Under the mouse, bigger.
                let (fill, edge) = if selection.contains(&id) {
                    (SELECTED_POINT_COLOR, POINT_COLOR)
                } else {
                    (POINT_COLOR, color)
                };
                let radius = if hovered == Some(id) {
                    HOVERED_RADIUS
                } else {
                    POINT_RADIUS
                };
                // A dark ring first, so a point reads on pale paint too.
                painter.circle_filled(at, radius + 1.5, egui::Color32::from_black_alpha(140));
                painter.circle_filled(at, radius, fill);
                painter.circle_stroke(at, radius, egui::Stroke::new(2.0_f32, edge));
                if point.mode == TangentMode::Free {
                    for handle in [point.in_tangent, point.out_tangent] {
                        let end = vec3(point.position) + vec3(handle);
                        if let Some(line) = screen.line(vec3(point.position), end) {
                            painter.line_segment(line, egui::Stroke::new(1.0_f32, HANDLE_COLOR));
                            painter.circle_filled(line[1], 3.0, HANDLE_COLOR);
                        }
                    }
                }
            } else {
                painter.circle_filled(at, 2.5, color);
            }
        }
    }
    if let Some((after, at)) = adding
        && let Some(from) = ControlPoint::of(world, after)
        && let Some(line) = screen.line(vec3(from.position), at)
    {
        painter.line_segment(line, egui::Stroke::new(1.5_f32, SELECTED_POINT_COLOR));
        painter.circle_filled(line[1], POINT_RADIUS, SELECTED_POINT_COLOR);
    }
}

/// Whether `id` is a piece that a road (TerrainPath) inside `spline`
/// built: dragging the Spline's points slides over the ground under them,
/// not onto them.
pub fn built_by_road_of(world: &World, id: InstanceId, spline: InstanceId) -> bool {
    axcenity_core::spline::generator_of(world, id).is_some_and(|generator| {
        world
            .get(generator)
            .is_some_and(|g| g.class() == ClassName::TerrainPath && g.parent() == Some(spline))
    })
}

/// The points a stretch starting at `start` runs between: `start` and
/// the next point of its Spline (the first, for a closed one's last).
pub fn stretch_ends(world: &World, start: InstanceId) -> Option<(InstanceId, InstanceId)> {
    let spline = spline_of(world, start)?;
    let ids = points(world, spline);
    let i = ids.iter().position(|&id| id == start)?;
    let closed = world.get(spline)?.property("Closed") == Some(&axcenity_core::Value::Bool(true));
    let next = match ids.get(i + 1) {
        Some(&next) => next,
        None if closed && ids.len() > 2 => ids[0],
        None => return None,
    };
    Some((start, next))
}

/// Picks out the selected stretches, each starting at one of `starts`.
pub fn paint_segments(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    starts: &[InstanceId],
) {
    for &start in starts {
        for pair in stretch_line(world, start).windows(2) {
            if let Some(segment) = screen.line(pair[0], pair[1]) {
                painter.line_segment(segment, egui::Stroke::new(5.0, PICKED_STRETCH_COLOR));
            }
        }
    }
}

/// The curve of the stretch starting at `start`, as points about
/// [`SPACING`] apart.
pub fn stretch_line(world: &World, start: InstanceId) -> Vec<Vec3> {
    let Some(spline) = spline_of(world, start) else {
        return Vec::new();
    };
    let Some(curve) = SplineCurve::of(world, spline) else {
        return Vec::new();
    };
    let ids = points(world, spline);
    let Some(i) = ids.iter().position(|&id| id == start) else {
        return Vec::new();
    };
    let starts = curve.stretch_starts();
    let (Some(&from), to) = (starts.get(i), starts.get(i + 1).copied()) else {
        return Vec::new();
    };
    let to = to.unwrap_or(curve.length());
    if to <= from {
        return Vec::new();
    }
    let steps = (((to - from) / SPACING).ceil() as usize).clamp(1, 2048);
    (0..=steps)
        .map(|k| vec3(curve.position_at_distance(from + (to - from) * k as f32 / steps as f32)))
        .collect()
}
