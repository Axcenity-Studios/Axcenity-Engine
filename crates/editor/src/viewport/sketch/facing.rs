//! Seeing the plane a sketch lies on: the camera turned to face it when a
//! sketch is placed, and a grid drawn on it while it is edited.
//!
//! Placing a sketch on a face swings the camera round to look straight at
//! that face, framing it, with the face's edges square to the screen (the
//! sketch is lined up with the part, [`super::turn_for`]); a sketch on the
//! ground looks straight down. The Sketch panel's Finish swings back to
//! where the camera was. The grid's lines are the panel's grid, doubled
//! until they are far enough apart to read, with every fifth line
//! stronger.

use axcenity_core::{InstanceId, World};
use axcenity_render::glam::{DVec2, Quat, Vec3};
use axcenity_scene::FlyCamera;
use eframe::egui;

use super::Plane;
use crate::screen::Screen;

/// How far a sketch on the ground reaches from where it was clicked,
/// for framing it.
pub const GROUND_REACH: f32 = 8.0;

/// The camera's distance from a face, as a multiple of how far the face
/// reaches from its middle: the face fills about two thirds of the view
/// (the view is 50 degrees high).
const FRAMING: f32 = 2.8;

/// The closest the camera comes when framing a small face.
const NEAREST: f32 = 4.0;

/// The fewest points between two grid lines on the screen.
const GRID_GAP: f32 = 12.0;

/// The most grid lines drawn each way.
const MOST_LINES: i64 = 120;

const GRID_COLOR: egui::Color32 = egui::Color32::from_rgba_premultiplied(40, 46, 56, 56);
const GRID_MAJOR: egui::Color32 = egui::Color32::from_rgba_premultiplied(70, 84, 104, 104);
const PLANE_FILL: egui::Color32 = egui::Color32::from_rgba_premultiplied(10, 24, 40, 40);

/// A camera looking straight at the plane through `center` turned by
/// `turn` (its up side, turn × Y, toward the camera), from far enough that
/// a face reaching `reach` from `center` fits. Its screen's up is the
/// plane's −Y (as the view cube's top view), so a part's edges stay square
/// to the screen.
pub fn facing(center: Vec3, turn: Quat, reach: f32) -> FlyCamera {
    let up = turn * Vec3::Y;
    let distance = (reach * FRAMING).max(NEAREST);
    // Straight on has no way to face: lean a hair toward the plane's +Y,
    // so the camera's up is the plane's −Y.
    let eye = center + up * distance + turn * Vec3::Z * (distance * 1e-3);
    let mut camera = FlyCamera::looking_at(eye, center);
    // The camera can't look quite straight down, so put it back along the
    // way it does look, keeping `center` in the middle of the view.
    camera.position = center - camera.forward() * distance;
    camera
}

/// How far the face of `part` facing along `turn` × Y reaches from its
/// middle: half the longest of the part's sizes across that face.
pub fn reach_of(world: &World, part: Option<InstanceId>, turn: Quat) -> f32 {
    let Some(instance) = part.and_then(|id| world.get(id)) else {
        return GROUND_REACH;
    };
    let Some(size) = instance.property("Size").and_then(|v| v.as_vector3()) else {
        return GROUND_REACH;
    };
    let part_turn = instance
        .property("Orientation")
        .and_then(|v| v.as_vector3())
        .map_or(Quat::IDENTITY, |o| {
            axcenity_procedural::rotation_from_orientation(Vec3::new(o.x, o.y, o.z))
        });
    let normal = part_turn.inverse() * (turn * Vec3::Y);
    let across = [
        (normal.x.abs(), size.x),
        (normal.y.abs(), size.y),
        (normal.z.abs(), size.z),
    ]
    .into_iter()
    .filter(|(along, _)| *along < 0.5)
    .map(|(_, size)| size)
    .fold(0.0_f32, f32::max);
    if across > 0.0 {
        across / 2.0
    } else {
        GROUND_REACH
    }
}

/// The spacing of the grid's lines: `snap` (1 for none), doubled until
/// lines are at least [`GRID_GAP`] points apart on the screen.
fn spacing(screen: &Screen, plane: Plane, middle: DVec2, snap: f64) -> f64 {
    let gap = |step: f64| -> f32 {
        let at = |p: DVec2| screen.point(plane.to_world(p));
        let (Some(a), Some(x), Some(y)) = (
            at(middle),
            at(middle + DVec2::X * step),
            at(middle + DVec2::Y * step),
        ) else {
            return 0.0;
        };
        a.distance(x).max(a.distance(y))
    };
    let mut step = if snap > 0.0 { snap } else { 1.0 };
    while gap(step) < GRID_GAP && step < 1e5 {
        step *= 2.0;
    }
    step
}

/// Draws a grid on `plane` from `low` to `high` (on the plane): a faint
/// fill and the lines of the grid `snap` snaps to.
pub fn paint_grid(
    painter: &egui::Painter,
    screen: &Screen,
    plane: Plane,
    (low, high): (DVec2, DVec2),
    snap: f64,
) {
    let step = spacing(screen, plane, (low + high) / 2.0, snap);
    let first = (low / step).floor();
    let last = (high / step).ceil();
    let (from, to) = (first * step, last * step);
    let corners = [
        DVec2::new(from.x, from.y),
        DVec2::new(to.x, from.y),
        DVec2::new(to.x, to.y),
        DVec2::new(from.x, to.y),
    ];
    let filled: Option<Vec<egui::Pos2>> = corners
        .iter()
        .map(|&c| screen.point(plane.to_world(c)))
        .collect();
    if let Some(points) = filled {
        painter.add(egui::Shape::convex_polygon(
            points,
            PLANE_FILL,
            egui::Stroke::NONE,
        ));
    }
    let stroke = |n: i64| {
        if n % 5 == 0 {
            egui::Stroke::new(1.0, GRID_MAJOR)
        } else {
            egui::Stroke::new(1.0, GRID_COLOR)
        }
    };
    let (xs, ys) = (
        first.x as i64..=last.x as i64,
        first.y as i64..=last.y as i64,
    );
    for n in xs.take(MOST_LINES as usize) {
        let x = n as f64 * step;
        if let Some(segment) = screen.line(
            plane.to_world(DVec2::new(x, from.y)),
            plane.to_world(DVec2::new(x, to.y)),
        ) {
            painter.line_segment(segment, stroke(n));
        }
    }
    for n in ys.take(MOST_LINES as usize) {
        let y = n as f64 * step;
        if let Some(segment) = screen.line(
            plane.to_world(DVec2::new(from.x, y)),
            plane.to_world(DVec2::new(to.x, y)),
        ) {
            painter.line_segment(segment, stroke(n));
        }
    }
}

/// Where the grid of a sketch with `outlines` reaches: round its shapes
/// and its middle, with room to draw more.
pub fn grid_bounds<'a>(outlines: impl IntoIterator<Item = &'a [DVec2]>) -> (DVec2, DVec2) {
    let (mut low, mut high) = (DVec2::splat(-6.0), DVec2::splat(6.0));
    for outline in outlines {
        for &p in outline {
            low = low.min(p);
            high = high.max(p);
        }
    }
    let room = ((high - low).max_element() * 0.25).max(4.0);
    (low - DVec2::splat(room), high + DVec2::splat(room))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, Value, Vector3};

    #[test]
    fn a_ground_sketch_is_seen_from_straight_above_with_its_middle_in_view() {
        let camera = facing(Vec3::new(3.0, 0.0, -2.0), Quat::IDENTITY, 5.0);
        assert!(camera.forward().y < -0.99, "{:?}", camera.forward());
        let middle = camera.position + camera.forward() * 14.0;
        assert!(
            middle.distance(Vec3::new(3.0, 0.0, -2.0)) < 0.01,
            "{middle}"
        );
        // The plane's −Y (world −Z) is up on the screen: the camera's
        // forward leans that way.
        assert!(camera.forward().z < 0.0);
    }

    #[test]
    fn a_wall_face_is_seen_straight_on_from_in_front_of_it() {
        let turn = Quat::from_rotation_arc(Vec3::Y, Vec3::Z);
        let camera = facing(Vec3::new(0.0, 4.0, 0.0), turn, 10.0);
        assert!(
            camera.forward().dot(-Vec3::Z) > 0.99,
            "{:?}",
            camera.forward()
        );
        assert!(
            (camera.position.z - 28.0).abs() < 0.1,
            "{}",
            camera.position
        );
    }

    #[test]
    fn a_parts_face_reaches_half_its_longest_side_across_it() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_property(part, "Size", Value::Vector3(Vector3::new(12.0, 1.0, 4.0)))
            .unwrap();
        // The top face: 12 by 4.
        assert_eq!(reach_of(&world, Some(part), Quat::IDENTITY), 6.0);
        // The +X side: 1 by 4.
        let side = Quat::from_rotation_arc(Vec3::Y, Vec3::X);
        assert_eq!(reach_of(&world, Some(part), side), 2.0);
        assert_eq!(reach_of(&world, None, Quat::IDENTITY), GROUND_REACH);
    }

    #[test]
    fn the_grid_reaches_round_the_shapes_with_room_to_spare() {
        // Always round the middle; then a quarter of the size beyond.
        let square = [DVec2::new(0.0, 0.0), DVec2::new(40.0, 20.0)];
        let (low, high) = grid_bounds([&square[..]]);
        assert_eq!(low, DVec2::splat(-17.5));
        assert_eq!(high, DVec2::new(51.5, 31.5));
        let (low, high) = grid_bounds(std::iter::empty());
        assert_eq!((low, high), (DVec2::splat(-10.0), DVec2::splat(10.0)));
    }
}
