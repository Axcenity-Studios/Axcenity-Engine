//! The Utility line tool in the Scene View (`docs/architecture/splines.md`,
//! A road's separate poles): point at one side of a road and click, or
//! drag along roads, and each road the mouse passed gets a run of utility
//! poles on the side it was on. The side shows as a line along that edge
//! while the mouse is near it. Each road whose poles stand on one side
//! has a flip handle beside its middle, on their side: a click puts them
//! on the other side. Escape puts the tool away. The app sets the roads'
//! pole settings, all of one stroke as one undo step
//! (`app/utility_line.rs`).

use axcenity_core::InstanceId;
use axcenity_render::glam::{DVec3, Vec3};
use eframe::egui::{self, Color32, Stroke};

use crate::screen::Screen;

/// The side a run goes along, and the flip handles.
const LINE_COLOR: Color32 = Color32::from_rgb(255, 214, 90);
/// How far past a road's edge, in units, the mouse still points at it.
const REACH: f64 = 25.0;
/// How near the mouse must be to a flip handle, in points.
const HANDLE_REACH: f32 = 14.0;
/// How far apart the marks along a run's line are drawn, in units: about
/// a pole spacing.
const MARK_STEP: f32 = 115.0;

/// A road the tool can lay a run along.
#[derive(Clone, Debug, PartialEq)]
pub struct RoadSide {
    pub road: InstanceId,
    /// Its middle line, from its first point.
    pub line: Vec<Vec3>,
    /// From its middle to the outside of its sidewalks, in units.
    pub half_width: f32,
    /// The side (0 right, 1 left, from its first point) its poles stand
    /// on now, when they stand on one: where its flip handle is.
    pub poles: Option<usize>,
}

/// What the tool did this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum UtilityLineAction {
    /// Runs along these roads, each on its side (0 right, 1 left).
    Run(Vec<(InstanceId, usize)>),
    /// A road's poles to its other side.
    Flip(InstanceId),
    /// Escape: put the tool away.
    Stop,
}

/// The tool's state between frames.
#[derive(Default)]
pub struct UtilityLineInput {
    /// The road and side the mouse points at.
    hover: Option<(InstanceId, usize)>,
    /// The flip handle the mouse is over.
    handle: Option<InstanceId>,
    /// The roads passed in the drag so far, each with its side.
    stroke: Vec<(InstanceId, usize)>,
    pointer: Option<egui::Pos2>,
}

impl UtilityLineInput {
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        roads: &[RoadSide],
    ) -> Option<UtilityLineAction> {
        let escape = !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|input| input.key_pressed(egui::Key::Escape));
        if escape {
            self.stop();
            return Some(UtilityLineAction::Stop);
        }
        let (pointer, alt) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.alt));
        self.pointer = pointer.filter(|_| response.contains_pointer());
        if alt {
            return None;
        }
        self.handle = self.pointer.and_then(|p| handle_at(screen, roads, p));
        self.hover = match self.handle {
            Some(_) => None,
            None => self.pointer.and_then(|p| side_at(screen, roads, p)),
        };
        let primary = egui::PointerButton::Primary;
        if let Some(road) = self.handle
            && self.stroke.is_empty()
            && response.clicked_by(primary)
        {
            return Some(UtilityLineAction::Flip(road));
        }
        let down = response.dragged_by(primary) || response.drag_started_by(primary);
        if (down || response.clicked_by(primary))
            && let Some((road, side)) = self.hover
            && !self.stroke.iter().any(|&(r, _)| r == road)
        {
            self.stroke.push((road, side));
        }
        if response.clicked_by(primary) || response.drag_stopped_by(primary) {
            let stroke = std::mem::take(&mut self.stroke);
            return (!stroke.is_empty()).then_some(UtilityLineAction::Run(stroke));
        }
        None
    }
}

/// The road and side under the screen point `at`: the nearest road whose
/// middle line is within its half width and [`REACH`] of where the mouse
/// meets the ground at that road's height.
pub fn side_at(screen: &Screen, roads: &[RoadSide], at: egui::Pos2) -> Option<(InstanceId, usize)> {
    let ray = screen.ray(at);
    roads
        .iter()
        .filter_map(|road| {
            let height = road.line.iter().map(|p| p.y).sum::<f32>() / road.line.len().max(1) as f32;
            if ray.direction.y.abs() < 1e-4 {
                return None;
            }
            let t = (height - ray.origin.y) / ray.direction.y;
            if t <= 0.0 {
                return None;
            }
            let ground = (ray.origin + ray.direction * t).as_dvec3();
            let line: Vec<DVec3> = road.line.iter().map(|p| p.as_dvec3()).collect();
            let near = axcenity_procedural::road_poles::side_of_line(&line, ground)?;
            (near.distance <= f64::from(road.half_width) + REACH).then_some((
                road.road,
                near.side,
                near.distance,
            ))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(road, side, _)| (road, side))
}

/// Where `road`'s flip handle stands: beside its middle, past its edge on
/// its poles' side. `None` with no poles on one side.
pub fn handle_spot(road: &RoadSide) -> Option<Vec3> {
    let side = road.poles?;
    let line = &road.line;
    let length: f32 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
    let mut left = length / 2.0;
    for pair in line.windows(2) {
        let step = pair[0].distance(pair[1]);
        if step >= left && step > 0.0 {
            let at = pair[0].lerp(pair[1], left / step);
            let way = (pair[1] - pair[0]).with_y(0.0).normalize_or_zero();
            let out = offset_way(way, side);
            return Some(at + out * (road.half_width + 10.0) + Vec3::Y);
        }
        left -= step;
    }
    None
}

/// Out from a road going `way` toward `side` (0 right, 1 left).
fn offset_way(way: Vec3, side: usize) -> Vec3 {
    let right = Vec3::new(-way.z, 0.0, way.x);
    if side == 0 { right } else { -right }
}

fn handle_at(screen: &Screen, roads: &[RoadSide], at: egui::Pos2) -> Option<InstanceId> {
    roads
        .iter()
        .filter_map(|road| {
            let spot = screen.point(handle_spot(road)?)?;
            let distance = spot.distance(at);
            (distance <= HANDLE_REACH).then_some((road.road, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(road, _)| road)
}

/// `road`'s line along `side`, just past its edge.
fn side_line(road: &RoadSide, side: usize) -> Vec<Vec3> {
    let n = road.line.len();
    (0..n)
        .map(|i| {
            let before = road.line[i.saturating_sub(1)];
            let after = road.line[(i + 1).min(n - 1)];
            let way = (after - before).with_y(0.0).normalize_or_zero();
            road.line[i] + offset_way(way, side) * (road.half_width + 4.0) + Vec3::Y * 0.3
        })
        .collect()
}

pub fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    input: &UtilityLineInput,
    roads: &[RoadSide],
) {
    let shown: Vec<(InstanceId, usize)> = input.stroke.iter().copied().chain(input.hover).collect();
    for &(id, side) in &shown {
        let Some(road) = roads.iter().find(|r| r.road == id) else {
            continue;
        };
        let line = side_line(road, side);
        let points: Vec<egui::Pos2> = line.iter().filter_map(|&p| screen.point(p)).collect();
        painter.add(egui::Shape::line(points, Stroke::new(3.0, LINE_COLOR)));
        // A mark about where each pole goes.
        let mut next = MARK_STEP / 2.0;
        let mut walked = 0.0;
        for pair in line.windows(2) {
            let step = pair[0].distance(pair[1]);
            while step > 0.0 && next <= walked + step {
                let at = pair[0].lerp(pair[1], (next - walked) / step);
                if let Some(at) = screen.point(at) {
                    painter.circle_filled(at, 4.0, LINE_COLOR);
                }
                next += MARK_STEP;
            }
            walked += step;
        }
    }
    for road in roads {
        let Some(spot) = handle_spot(road).and_then(|p| screen.point(p)) else {
            continue;
        };
        let hovered = input.handle == Some(road.road);
        let fill = if hovered {
            LINE_COLOR
        } else {
            Color32::from_black_alpha(170)
        };
        let ink = if hovered { Color32::BLACK } else { LINE_COLOR };
        painter.circle_filled(spot, 11.0, fill);
        painter.circle_stroke(spot, 11.0, Stroke::new(1.5, LINE_COLOR));
        // Two arrows across the road: the poles go over.
        for (dy, dir) in [(-3.5, 1.0f32), (3.5, -1.0)] {
            let a = spot + egui::vec2(-5.0 * dir, dy);
            let b = spot + egui::vec2(5.0 * dir, dy);
            painter.line_segment([a, b], Stroke::new(1.5, ink));
            painter.line_segment([b, b + egui::vec2(-3.0 * dir, -2.5)], Stroke::new(1.5, ink));
            painter.line_segment([b, b + egui::vec2(-3.0 * dir, 2.5)], Stroke::new(1.5, ink));
        }
    }
    let Some(at) = input.pointer else {
        return;
    };
    let text = if input.handle.is_some() {
        axcenity_locale::tr("Click to put these poles on the road's other side")
    } else if input.hover.is_some() || !input.stroke.is_empty() {
        axcenity_locale::tr("Poles along this side: click, or drag along more roads")
    } else {
        axcenity_locale::tr("Point at the side of a road for its poles")
    };
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let rect = egui::Rect::from_center_size(
        at - egui::vec2(0.0, 16.0 + galley.size().y / 2.0),
        galley.size() + egui::vec2(10.0, 6.0),
    );
    painter.rect_filled(rect, 3.0, Color32::from_black_alpha(170));
    painter.galley(rect.min + egui::vec2(5.0, 3.0), galley, Color32::WHITE);
}
