//! Move arrows on a floor plan's pieces (Paul's hand test, 2026-12-23).
//!
//! With the Select tool, a clicked corner or stairs or railing end, or a
//! selected wall, opening, flight of stairs or railing, shows the Move
//! tool's three arrows along the plan's own axes (an opening's along its
//! wall, and no arrow across it). Dragging the flat ones moves it on the
//! plan in grid steps; the up arrow raises or lowers it in Move steps
//! (Shift: free):
//!
//! - a corner: every wall's top there, so the walls slope (`Rise`);
//! - a railing end: that end, so the railing slopes; a stairs foot: its
//!   `Base`; a stairs top: how high it climbs;
//! - a wall: its height; a door or window: its sill; stairs or a railing:
//!   its `Base`, the whole piece.
//!
//! There's no Rotate or Resize here: those are the whole plan's, as for
//! any model.

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{Plan, StairShape};
use axcenity_render::glam::{Mat3, Quat, Vec2, Vec3};
use eframe::egui;

use super::{PlanAction, WallEnd, ends_at, round_to, stair_ends_at};
use crate::gizmo::{self, Axis, Handle, Pose, Tool};
use crate::screen::Screen;

/// What the arrows move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The corner at this point on the plan, and every wall end there.
    Corner(Vec2),
    /// The stairs and railing ends at this point on the plan.
    End(Vec2),
    /// A wall, opening, flight of stairs or railing, whole.
    Item(InstanceId),
}

/// An arrow being dragged: what it moves, along which axis, from where.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrowDrag {
    pub target: Target,
    axis: Axis,
    /// The arrow's line in the world, and how far along it the mouse
    /// grabbed it.
    origin: Vec3,
    direction: Vec3,
    grab: f32,
    /// The same way on the plan, for the flat arrows.
    on_plan: Vec2,
    /// The plan as it was when the drag started: each frame works the new
    /// values out from it, so rounding never adds up.
    start: Plan,
}

/// Where `target`'s arrows stand, turned to the plan (or its wall), and
/// whether it has an arrow across (an opening hasn't).
pub fn arrows_at(plan: &Plan, target: Target) -> Option<(Pose, bool)> {
    let pose = |at: Vec2, up: f32, along: Vec2| {
        let origin = plan.to_world(at, up);
        let x = (plan.to_world(at + along, up) - origin).normalize_or_zero();
        let z = x.cross(Vec3::Y);
        Pose {
            position: origin,
            rotation: Quat::from_mat3(&Mat3::from_cols(x, Vec3::Y, z)),
            size: Vec3::ONE,
        }
    };
    match target {
        Target::Corner(at) => {
            let ends = ends_at(plan, at);
            let top = ends
                .iter()
                .filter_map(|&(id, start)| {
                    let wall = plan.walls.iter().find(|w| w.id == id)?;
                    Some(wall.top_at(if start { 0.0 } else { wall.length() }))
                })
                .fold(None, |most: Option<f32>, top| {
                    Some(most.map_or(top, |m| m.max(top)))
                })?;
            Some((pose(at, top, Vec2::X), true))
        }
        Target::End(at) => {
            let &(id, start) = stair_ends_at(plan, at).first()?;
            Some((pose(at, end_height(plan, id, start)?, Vec2::X), true))
        }
        Target::Item(id) => {
            if let Some(wall) = plan.walls.iter().find(|w| w.id == id) {
                let middle = (wall.start + wall.end) / 2.0;
                let top = wall.top_at(wall.length() / 2.0);
                return Some((pose(middle, top, Vec2::X), true));
            }
            if let Some(opening) = plan.openings.iter().find(|o| o.id == id) {
                let hole = plan.hole(opening)?;
                let wall = plan.walls.iter().find(|w| Some(w.id) == opening.wall)?;
                let d = wall.direction();
                let middle = wall.start + d * (hole.from + hole.to) / 2.0;
                // In its middle, clear of its edges' handles.
                return Some((pose(middle, (hole.sill + hole.top) / 2.0, d), false));
            }
            if let Some(stair) = plan.stairs.iter().find(|s| s.id == id) {
                let middle = (stair.start + stair.end) / 2.0;
                return Some((pose(middle, stair.base, Vec2::X), true));
            }
            let railing = plan.railings.iter().find(|r| r.id == id)?;
            let middle = (railing.start + railing.end) / 2.0;
            Some((
                pose(middle, railing.base + railing.rise / 2.0, Vec2::X),
                true,
            ))
        }
    }
}

/// How high a stairs or railing end stands: a railing's at its Base (and
/// Rise at its End); stairs' foot at their Base, their top where they
/// climb to.
fn end_height(plan: &Plan, id: InstanceId, start: bool) -> Option<f32> {
    if let Some(railing) = plan.railings.iter().find(|r| r.id == id) {
        return Some(railing.base + if start { 0.0 } else { railing.rise });
    }
    let stair = plan.stairs.iter().find(|s| s.id == id)?;
    Some(match (start, stair.shape) {
        (true, StairShape::Straight) => stair.flight.base,
        (true, _) => stair.base,
        (false, StairShape::Straight) => stair.flight.top(),
        (false, _) => stair.base + stair.rise,
    })
}

/// `target`'s arrows in `screen`.
pub fn shapes(plan: &Plan, target: Target, screen: &Screen) -> Vec<gizmo::Shape> {
    let Some((pose, across)) = arrows_at(plan, target) else {
        return Vec::new();
    };
    gizmo::shapes(Tool::Move, pose, screen)
        .into_iter()
        .filter(|shape| across || shape.handle != Handle::Move(Axis::Z))
        .collect()
}

/// Where along the line from `origin` going `direction` (one unit long)
/// comes nearest `ray`, or `None` if the ray runs along it.
pub(super) fn along(origin: Vec3, direction: Vec3, ray: axcenity_scene::Ray) -> Option<f32> {
    let w = origin - ray.origin;
    let b = direction.dot(ray.direction);
    let denom = 1.0 - b * b;
    if denom.abs() < 1e-4 {
        return None;
    }
    let (d, e) = (direction.dot(w), ray.direction.dot(w));
    Some((b * e - d) / denom)
}

impl ArrowDrag {
    /// The arrow it holds.
    pub fn handle(&self) -> Handle {
        Handle::Move(self.axis)
    }

    /// Starts dragging `handle` of `target`'s arrows where `ray` points.
    pub fn start(
        plan: &Plan,
        target: Target,
        handle: Handle,
        ray: axcenity_scene::Ray,
    ) -> Option<Self> {
        let Handle::Move(axis) = handle else {
            return None;
        };
        let (pose, _) = arrows_at(plan, target)?;
        let local = match axis {
            Axis::X => Vec3::X,
            Axis::Y => Vec3::Y,
            Axis::Z => Vec3::Z,
        };
        let direction = pose.rotation * local;
        let grab = along(pose.position, direction, ray)?;
        let flat = plan.to_plan(pose.position + direction) - plan.to_plan(pose.position);
        Some(Self {
            target,
            axis,
            origin: pose.position,
            direction,
            grab,
            on_plan: flat.normalize_or_zero(),
            start: plan.clone(),
        })
    }

    /// What moving to where `ray` points does: the change to make, and
    /// where the target is now. The flat arrows round to `grid`, the up
    /// arrow to `step` (0 for neither).
    pub fn moved(
        &self,
        ray: axcenity_scene::Ray,
        (grid, step): (f32, f32),
    ) -> Option<(PlanAction, Target)> {
        let by = along(self.origin, self.direction, ray)? - self.grab;
        let p = &self.start;
        if self.axis == Axis::Y {
            let by = round_to(by, step);
            return Some((raised(p, self.target, by)?, self.target));
        }
        let shift = self.on_plan * round_to(by, grid);
        Some(match self.target {
            Target::Corner(at) => {
                let moves = ends_at(p, at).into_iter().map(|end| (end, at + shift));
                (
                    PlanAction::SetEnds(moves.collect()),
                    Target::Corner(at + shift),
                )
            }
            Target::End(at) => {
                let moves = stair_ends_at(p, at)
                    .into_iter()
                    .map(|end| (end, at + shift));
                (
                    PlanAction::SetStairPoints(moves.collect()),
                    Target::End(at + shift),
                )
            }
            Target::Item(id) => (slid(p, id, self.on_plan, round_to(by, grid))?, self.target),
        })
    }
}

/// `id` (a wall, opening, flight or railing) moved `by` units along `way`
/// on the plan.
pub(super) fn slid(p: &Plan, id: InstanceId, way: Vec2, by: f32) -> Option<PlanAction> {
    let shift = way * by;
    if let Some(wall) = p.walls.iter().find(|w| w.id == id) {
        // Its corners go with it, so the walls joined there stretch.
        let mut moves: Vec<(WallEnd, Vec2)> = ends_at(p, wall.start)
            .into_iter()
            .map(|end| (end, wall.start + shift))
            .collect();
        moves.extend(
            ends_at(p, wall.end)
                .into_iter()
                .map(|end| (end, wall.end + shift)),
        );
        return Some(PlanAction::SetEnds(moves));
    }
    if let Some(opening) = p.openings.iter().find(|o| o.id == id) {
        let hole = p.hole(opening)?;
        let wall = p.walls.iter().find(|w| Some(w.id) == opening.wall)?;
        // Within its wall's room and short of its neighbours, as when it's
        // dragged by its dot (the beginner house walk slid a door over a
        // window by its arrow).
        let room = p.opening_room(opening).unwrap_or((0.0, wall.length()));
        let (first, last, _) = super::beside_neighbours(p, opening, room);
        let half = ((hole.to - hole.from) / 2.0).min((last - first) / 2.0);
        let offset = ((hole.from + hole.to) / 2.0 + by).clamp(first + half, last - half);
        return Some(PlanAction::MoveOpening {
            opening: id,
            offset,
        });
    }
    let (start, end) = if let Some(stair) = p.stairs.iter().find(|s| s.id == id) {
        (stair.start, stair.end)
    } else {
        let railing = p.railings.iter().find(|r| r.id == id)?;
        (railing.start, railing.end)
    };
    Some(PlanAction::SetStairPoints(vec![
        ((id, true), start + shift),
        ((id, false), end + shift),
    ]))
}

/// `target` raised `by` units (lowered if negative), from the plan `p`
/// as it was.
fn raised(p: &Plan, target: Target, by: f32) -> Option<PlanAction> {
    let mut values: Vec<(InstanceId, &'static str, f32)> = Vec::new();
    let label;
    match target {
        Target::Corner(at) => {
            label = "Raise Corner";
            for (id, start) in ends_at(p, at) {
                let wall = p.walls.iter().find(|w| w.id == id)?;
                // Height is its top at its Start; Rise how much higher
                // its End's is.
                if start {
                    values.push((id, "Height", (wall.height + by).max(0.1)));
                    values.push((id, "Rise", wall.rise - by));
                } else {
                    values.push((id, "Rise", wall.rise + by));
                }
            }
        }
        Target::End(at) => {
            label = "Raise Point";
            for (id, start) in stair_ends_at(p, at) {
                if let Some(railing) = p.railings.iter().find(|r| r.id == id) {
                    if start {
                        values.push((id, "Base", railing.base + by));
                        values.push((id, "Rise", railing.rise - by));
                    } else {
                        values.push((id, "Rise", railing.rise + by));
                    }
                    continue;
                }
                let stair = p.stairs.iter().find(|s| s.id == id)?;
                if start {
                    values.push((id, "Base", stair.base + by));
                    // Its top stays where it was.
                    if stair.own_rise {
                        values.push((id, "Rise", (stair.rise - by).max(0.25)));
                    }
                } else {
                    let rise = match stair.shape {
                        StairShape::Straight => stair.flight.top() - stair.flight.base,
                        _ => stair.rise,
                    };
                    values.push((id, "Rise", (rise + by).max(0.25)));
                }
            }
        }
        Target::Item(id) => {
            if let Some(wall) = p.walls.iter().find(|w| w.id == id) {
                label = "Set Wall Height";
                values.push((id, "Height", (wall.height + by).max(0.1)));
            } else if let Some(opening) = p.openings.iter().find(|o| o.id == id) {
                label = "Raise Opening";
                let sill = p.hole(opening).map_or(opening.sill, |hole| hole.sill);
                values.push((id, "Sill", (sill + by).max(0.0)));
            } else if let Some(stair) = p.stairs.iter().find(|s| s.id == id) {
                label = "Raise Stairs";
                values.push((id, "Base", stair.base + by));
            } else {
                label = "Raise Railing";
                let railing = p.railings.iter().find(|r| r.id == id)?;
                values.push((id, "Base", railing.base + by));
            }
        }
    }
    Some(PlanAction::SetNumbers { label, values })
}

/// The arrow under `pointer` among `shapes`.
pub fn hovered(shapes: &[gizmo::Shape], pointer: egui::Pos2) -> Option<Handle> {
    gizmo::hovered(shapes, pointer)
}
