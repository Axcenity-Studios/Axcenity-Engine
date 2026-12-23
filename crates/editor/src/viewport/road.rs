//! The Draw Road tool in the Scene View (`docs/architecture/splines.md`,
//! Drawing roads): click points on the ground and press Enter (or
//! double-click the last one) for a road, path or trail through them. The
//! app makes the Spline, its points and the TerrainPath, and shapes the
//! ground under it, as one undo step (`app/roads.rs`).
//!
//! Like the Angular tool, each turn snaps to whole steps of the Rotate
//! snap (15° unless it's set otherwise; the first leg's heading snaps
//! too), and Shift draws freely. While drawing, the leg's length and its
//! angle to the leg before show at the mouse, and a typed length places
//! the next point that far along the snapped heading on Enter (`12<90`
//! at an angle to the leg before), as a floor plan wall's does
//! (`typed_line.rs`: it starts only with a digit, so the camera's W, A, S
//! and D keys still fly). Backspace takes the last point
//! back; Escape forgets the road, or puts the tool away when there's
//! none. Alt-drag still orbits.

use axcenity_core::World;
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui::{self, Color32, Stroke};

use super::typed_line::{self, TypedLine};
use crate::screen::Screen;

/// The road being drawn: its line and its strip's edges.
const LINE_COLOR: Color32 = Color32::from_rgb(255, 196, 64);
const EDGE_COLOR: Color32 = Color32::from_rgba_premultiplied(160, 120, 40, 160);
/// Turns snap to this many degrees when the Rotate snap is off.
const TURN_STEP: f32 = 15.0;

/// What the Draw Road tool did this frame.
#[derive(Clone, Debug, PartialEq)]
pub enum RoadAction {
    /// A road through these points (two or more), in the world.
    Finish(Vec<Vec3>),
    /// Escape with nothing drawn: put the tool away.
    Stop,
}

/// The road being drawn and where the next point would go.
#[derive(Default)]
pub struct RoadToolInput {
    pub points: Vec<Vec3>,
    /// Where a click would put the next point (snapped), if over anything.
    pub hover: Option<Vec3>,
    /// A length being typed for the next leg.
    pub typed: String,
}

impl RoadToolInput {
    /// Forgets the road being drawn.
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// The Draw Road tool's input: hover, clicks and keys. `step` is the
    /// Rotate snap in degrees (0 when it's off).
    pub fn input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        step: f32,
    ) -> Option<RoadAction> {
        let step = if step > 0.0 { step } else { TURN_STEP };
        let (pointer, free) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.shift));
        self.hover = pointer
            .filter(|_| response.contains_pointer())
            .and_then(|pointer| surface_point(world, screen.ray(pointer)))
            .map(|at| {
                if free {
                    at
                } else {
                    snapped(world, &self.points, at, step)
                }
            });
        // A length (and an angle) typed for the next leg, as the floor
        // plan's walls take one: only once a road is started, and only
        // from a digit, so the camera's keys still fly.
        if !self.points.is_empty() {
            typed_line::take_typing(ui, &mut self.typed);
        }
        let mut typed = None;
        let mut finish = false;
        let mut escape = false;
        let mut back = false;
        ui.input(|input| {
            for event in &input.events {
                if let egui::Event::Key {
                    key, pressed: true, ..
                } = event
                {
                    match key {
                        egui::Key::Enter if self.typed.is_empty() => finish = true,
                        egui::Key::Enter => {
                            typed = TypedLine::of(&self.typed);
                            self.typed.clear();
                        }
                        egui::Key::Escape => escape = true,
                        // Typing takes Backspace while there's text.
                        egui::Key::Backspace => back = true,
                        _ => {}
                    }
                }
            }
        });
        if escape {
            if !self.typed.is_empty() {
                self.typed.clear();
                return None;
            }
            if self.points.is_empty() {
                return Some(RoadAction::Stop);
            }
            self.stop();
            return None;
        }
        if back {
            self.points.pop();
        }
        if let (Some(line), Some(&last)) = (typed, self.points.last()) {
            let toward = self
                .hover
                .map(|hover| Vec2::new(hover.x - last.x, hover.z - last.z));
            let way = line.direction(reference(&self.points), toward);
            let at = Vec2::new(last.x, last.z) + way * line.length;
            self.points.push(on_ground(world, at, last.y));
        }
        let alt = ui.input(|input| input.modifiers.alt);
        if response.clicked()
            && !alt
            && let Some(at) = self.hover
        {
            // A click on the last point again (a double-click's second
            // click) finishes instead of doubling it.
            let again = self
                .points
                .last()
                .is_some_and(|last| last.distance(at) < 0.5);
            if !again {
                self.points.push(at);
            }
        }
        if response.double_clicked() && !alt {
            finish = true;
        }
        if finish && self.points.len() >= 2 {
            let points = std::mem::take(&mut self.points);
            self.stop();
            return Some(RoadAction::Finish(points));
        }
        None
    }
}

/// Where `ray` first meets a part or the ground, or the plane at height 0.
fn surface_point(world: &World, ray: axcenity_scene::Ray) -> Option<Vec3> {
    if let Some(hit) = axcenity_scene::pick_hit(world, ray, None) {
        return Some(ray.at(hit.distance));
    }
    (ray.direction.y.abs() > 1e-4)
        .then(|| -ray.origin.y / ray.direction.y)
        .filter(|&t| t > 0.0)
        .map(|t| ray.origin + ray.direction * t)
}

/// The surface straight under `at` (X, Z), or `at` at height `y`.
fn on_ground(world: &World, at: Vec2, y: f32) -> Vec3 {
    let from = Vec3::new(at.x, y + 500.0, at.y);
    let ray = axcenity_scene::Ray {
        origin: from,
        direction: Vec3::NEG_Y,
    };
    axcenity_scene::pick_hit(world, ray, None)
        .map_or(Vec3::new(at.x, y, at.y), |hit| ray.at(hit.distance))
}

/// `at` moved so the leg from the last of `points` turns by a whole number
/// of `step` degrees from the leg before (heads that way, for the first
/// leg), keeping its length, and put on the surface there.
pub fn snapped(world: &World, points: &[Vec3], at: Vec3, step: f32) -> Vec3 {
    let Some(&last) = points.last() else {
        return at;
    };
    let way = Vec2::new(at.x - last.x, at.z - last.z);
    let length = way.length();
    if length < 1e-3 {
        return at;
    }
    let before = points
        .len()
        .checked_sub(2)
        .map(|i| Vec2::new(last.x - points[i].x, last.z - points[i].z))
        .filter(|v| v.length() > 1e-3)
        .map_or(0.0, |v| v.y.atan2(v.x));
    let turn = way.y.atan2(way.x) - before;
    let step = step.to_radians();
    let heading = before + (turn / step).round() * step;
    let to = Vec2::new(last.x, last.z) + Vec2::new(heading.cos(), heading.sin()) * length;
    on_ground(world, to, at.y)
}

/// What a typed angle and the label's angle are measured from: the last
/// leg, or the X axis before there is one.
fn reference(points: &[Vec3]) -> Vec2 {
    match points {
        [.., a, b] => Vec2::new(b.x - a.x, b.z - a.z)
            .try_normalize()
            .unwrap_or(Vec2::X),
        _ => Vec2::X,
    }
}

/// Draws the road being drawn: its points, its line (on to the mouse) and
/// its strip `width` units wide, and the next leg's length and turn.
pub fn paint(painter: &egui::Painter, screen: &Screen, input: &RoadToolInput, width: f32) {
    let mut line: Vec<Vec3> = input.points.clone();
    if let Some(hover) = input.hover {
        line.push(hover);
    }
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let along = Vec2::new(b.x - a.x, b.z - a.z).normalize_or_zero();
        let side = Vec3::new(-along.y, 0.0, along.x) * (width / 2.0);
        for offset in [side, -side] {
            if let (Some(p), Some(q)) = (screen.point(a + offset), screen.point(b + offset)) {
                painter.line_segment([p, q], Stroke::new(1.5, EDGE_COLOR));
            }
        }
        if let (Some(p), Some(q)) = (screen.point(a), screen.point(b)) {
            painter.line_segment([p, q], Stroke::new(3.0, LINE_COLOR));
        }
    }
    for &point in &input.points {
        if let Some(at) = screen.point(point) {
            painter.circle_filled(at, 5.0, LINE_COLOR);
            painter.circle_stroke(at, 5.0, Stroke::new(1.5, Color32::BLACK));
        }
    }
    let (Some(hover), Some(&last)) = (input.hover, input.points.last()) else {
        if let Some(at) = input.hover.and_then(|h| screen.point(h)) {
            painter.circle_stroke(at, 6.0, Stroke::new(2.0, LINE_COLOR));
        }
        return;
    };
    let Some(at) = screen.point(last.lerp(hover, 0.5)) else {
        return;
    };
    // The same label as a floor plan wall's: what's typed, or the leg's
    // length and its angle to the leg before.
    let text = typed_line::label(
        &input.typed,
        (Vec2::new(last.x, last.z), Vec2::new(hover.x, hover.z)),
        reference(&input.points),
    );
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text, font, Color32::WHITE);
    let rect = egui::Rect::from_center_size(
        at - egui::vec2(0.0, 14.0),
        galley.size() + egui::vec2(8.0, 4.0),
    );
    painter.rect_filled(rect, 3.0, Color32::from_black_alpha(170));
    painter.galley(rect.min + egui::vec2(4.0, 2.0), galley, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The turn at the end of the last leg towards `next`, in degrees (left
    /// positive, seen from above), if there's a leg before it.
    fn turn_degrees(points: &[Vec3], next: Vec3) -> Option<f32> {
        let [.., a, b] = points else {
            return None;
        };
        let before = Vec2::new(b.x - a.x, b.z - a.z);
        let after = Vec2::new(next.x - b.x, next.z - b.z);
        if before.length() < 1e-3 || after.length() < 1e-3 {
            return None;
        }
        // Seen from above with Z towards the viewer, a left turn is clockwise
        // in X and Z, so it's the negative of the plane's angle.
        Some(-before.angle_to(after).to_degrees())
    }

    #[test]
    fn turns_snap_to_whole_steps_from_the_leg_before_and_keep_their_length() {
        let world = World::new();
        let points = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0)];
        // About 20 degrees off straight on: 15.
        let at = Vec3::new(10.0 + 9.4, 0.0, 3.4);
        let snapped = snapped(&world, &points, at, 15.0);
        let way = Vec2::new(snapped.x - 10.0, snapped.z);
        assert!((way.length() - Vec2::new(9.4, 3.4).length()).abs() < 1e-3);
        assert!(
            (way.y.atan2(way.x).to_degrees() - 15.0).abs() < 1e-3,
            "{way}"
        );
        // The turn is shown as a left or right turn of 15.
        assert!((turn_degrees(&points, snapped).unwrap().abs() - 15.0).abs() < 1e-3);
        // The first leg's heading snaps too.
        let first = super::snapped(&world, &points[..1], Vec3::new(10.0, 0.0, 1.0), 15.0);
        assert!(first.z.abs() < 1e-3, "{first}");
    }
}
