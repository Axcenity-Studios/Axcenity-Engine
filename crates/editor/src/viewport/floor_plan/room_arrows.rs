//! Push and pull a selected room's walls (building tools plan, step 5,
//! Paul 2026-12-25). With the Select tool, a selected PlanRoom shows one
//! arrow on each of its walls, at the middle of the room's side of it,
//! pointing out of the room. Dragging an arrow moves that wall straight
//! out or in, in grid steps (Shift: free); the walls joined to it stretch
//! to follow, as the Pull tool moves a wall's side
//! (`plan_faces::side_moved`), so the room grows or shrinks and its
//! neighbour changes with it. The distance shows by the arrow. Escape
//! before letting go puts the wall back; the drag is one undo step.

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{JOIN, Layout, Plan, smallest_round};
use axcenity_procedural::plan_faces::side_moved;
use axcenity_render::glam::{Mat3, Quat, Vec2, Vec3};

use super::{PlanAction, round_to};
use crate::gizmo::{self, Axis, Handle, Pose, Tool};
use crate::screen::Screen;

/// One arrow: the wall it moves, where it stands on the plan and which
/// way is out of the room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomArrow {
    pub wall: InstanceId,
    pub at: Vec2,
    pub out: Vec2,
    /// The wall's top there: the arrow stands on it, clear of the floor.
    pub top: f32,
}

/// The arrows of `room`'s walls: one a wall, at the middle of the part of
/// it round the room. None when the room isn't closed in.
pub fn room_arrows(plan: &Plan, room: InstanceId) -> Vec<RoomArrow> {
    let Some(room) = plan.rooms.iter().find(|r| r.id == room) else {
        return Vec::new();
    };
    let spaces = Layout::of(plan).spaces(plan);
    let Some(outline) = smallest_round(&spaces, room.point) else {
        return Vec::new();
    };
    // Each wall's stretch round the room, along it from its Start.
    let mut stretches: Vec<(usize, f32, f32, Vec2)> = Vec::new();
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let side = b - a;
        if side.length() < 1e-3 {
            continue;
        }
        // The outline goes round anticlockwise: the room is on its left.
        let out = Vec2::new(side.y, -side.x).normalize();
        let Some(index) = plan.walls.iter().position(|wall| {
            let d = wall.direction();
            let off = |p: Vec2| (p - wall.start).perp_dot(d).abs();
            off(a) <= JOIN && off(b) <= JOIN && d.dot(side.normalize()).abs() > 0.999
        }) else {
            continue;
        };
        let wall = &plan.walls[index];
        let d = wall.direction();
        let (u, v) = ((a - wall.start).dot(d), (b - wall.start).dot(d));
        let (from, to) = (u.min(v), u.max(v));
        match stretches.iter_mut().find(|s| s.0 == index) {
            Some(s) => {
                s.1 = s.1.min(from);
                s.2 = s.2.max(to);
            }
            None => stretches.push((index, from, to, out)),
        }
    }
    stretches
        .into_iter()
        .map(|(index, from, to, out)| {
            let wall = &plan.walls[index];
            let middle = (from + to) / 2.0;
            RoomArrow {
                wall: wall.id,
                at: wall.start + wall.direction() * middle,
                out,
                top: wall.top_at(middle),
            }
        })
        .collect()
}

/// Where `arrow` stands, its X axis pointing out of the room.
fn pose(plan: &Plan, arrow: &RoomArrow) -> Pose {
    let origin = plan.to_world(arrow.at, arrow.top);
    let x = (plan.to_world(arrow.at + arrow.out, arrow.top) - origin).normalize_or_zero();
    let z = x.cross(Vec3::Y);
    Pose {
        position: origin,
        rotation: Quat::from_mat3(&Mat3::from_cols(x, Vec3::Y, z)),
        size: Vec3::ONE,
    }
}

/// `arrow`'s shapes in `screen`: the Move tool's arrow along X alone.
pub fn shapes(plan: &Plan, arrow: &RoomArrow, screen: &Screen) -> Vec<gizmo::Shape> {
    gizmo::shapes(Tool::Move, pose(plan, arrow), screen)
        .into_iter()
        .filter(|shape| shape.handle == Handle::Move(Axis::X))
        .collect()
}

/// A room's wall arrow being dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomDrag {
    pub arrow: RoomArrow,
    origin: Vec3,
    direction: Vec3,
    grab: f32,
    /// The plan as it was when the drag started: each frame works the
    /// walls' new ends out from it.
    start: Plan,
    /// How far out the wall is now (in when less than 0).
    pub by: f32,
    /// The way a typed distance goes, 1 out or -1 in: the way the wall
    /// was dragged when the first one was typed (0 until then).
    pub way: f32,
}

impl RoomDrag {
    /// Starts dragging `arrow` where `ray` points.
    pub fn start(plan: &Plan, arrow: RoomArrow, ray: axcenity_scene::Ray) -> Option<Self> {
        let pose = pose(plan, &arrow);
        let direction = pose.rotation * Vec3::X;
        let grab = super::arrows::along(pose.position, direction, ray)?;
        Some(Self {
            arrow,
            origin: pose.position,
            direction,
            grab,
            start: plan.clone(),
            by: 0.0,
            way: 0.0,
        })
    }

    /// The walls' ends with the wall `by` units out from where it started.
    pub fn at(&self, by: f32) -> Option<PlanAction> {
        let wall = self.start.walls.iter().find(|w| w.id == self.arrow.wall)?;
        Some(PlanAction::MoveRoomWall(side_moved(
            &self.start,
            wall,
            self.arrow.out * by,
        )))
    }

    /// What dragging to where `ray` points does, rounded to `grid` (0 for
    /// free).
    pub fn moved(&mut self, ray: axcenity_scene::Ray, grid: f32) -> Option<PlanAction> {
        let by = super::arrows::along(self.origin, self.direction, ray)? - self.grab;
        self.by = round_to(by, grid);
        self.at(self.by)
    }
}

/// The arrow under `pointer` among `arrows` (each with its shapes).
pub fn hovered(
    arrows: &[(RoomArrow, Vec<gizmo::Shape>)],
    pointer: eframe::egui::Pos2,
) -> Option<usize> {
    arrows
        .iter()
        .position(|(_, shapes)| gizmo::hovered(shapes, pointer).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, Value, Vector2, World};

    /// Two rooms side by side, 12 by 8 each, the inside wall between them
    /// at X = 12.
    fn two_rooms() -> (World, InstanceId, InstanceId, InstanceId) {
        let mut world = World::new();
        let plan = world.create(ClassName::FloorPlan).unwrap();
        let workspace = world.workspace();
        let _ = world.set_parent(plan, Some(workspace));
        let wall = |world: &mut World, a: (f32, f32), b: (f32, f32)| {
            let id = world.create(ClassName::PlanWall).unwrap();
            let _ = world.set_property(id, "Start", Value::Vector2(Vector2::new(a.0, a.1)));
            let _ = world.set_property(id, "End", Value::Vector2(Vector2::new(b.0, b.1)));
            let _ = world.set_parent(id, Some(plan));
            id
        };
        let corners = [(0.0, 0.0), (24.0, 0.0), (24.0, 8.0), (0.0, 8.0)];
        for i in 0..4 {
            wall(&mut world, corners[i], corners[(i + 1) % 4]);
        }
        let inside = wall(&mut world, (12.0, 0.0), (12.0, 8.0));
        let room = world.create(ClassName::PlanRoom).unwrap();
        let _ = world.set_property(room, "Point", Value::Vector2(Vector2::new(6.0, 4.0)));
        let _ = world.set_parent(room, Some(plan));
        (world, plan, room, inside)
    }

    #[test]
    fn a_rooms_walls_each_get_one_arrow_pointing_out_of_it() {
        let (world, plan, room, inside) = two_rooms();
        let plan = Plan::of(&world, plan).unwrap();
        let arrows = room_arrows(&plan, room);
        assert_eq!(arrows.len(), 4, "{arrows:?}");
        let inner = arrows.iter().find(|a| a.wall == inside).unwrap();
        assert!(inner.out.abs_diff_eq(Vec2::X, 1e-4), "{inner:?}");
        // On the room's part of the long outside walls, not their middle.
        for arrow in &arrows {
            assert!(arrow.at.x <= 12.0 + 1e-3, "{arrow:?}");
            assert!(arrow.at.distance(Vec2::new(6.0, 4.0)) < 6.5, "{arrow:?}");
        }
    }

    #[test]
    fn a_typed_distance_moves_the_wall_that_far_the_way_it_was_dragged() {
        let (world, plan_id, room, inside) = two_rooms();
        let plan = Plan::of(&world, plan_id).unwrap();
        let arrow = *room_arrows(&plan, room)
            .iter()
            .find(|a| a.wall == inside)
            .unwrap();
        // Dragged in a little, the button still down.
        let mut input = super::super::PlanInput {
            room_drag: Some(RoomDrag {
                arrow,
                origin: Vec3::ZERO,
                direction: Vec3::X,
                grab: 0.0,
                start: plan.clone(),
                by: -0.5,
                way: 0.0,
            }),
            ..Default::default()
        };
        let x = |action: Option<PlanAction>| {
            let Some(PlanAction::MoveRoomWall(moves)) = action else {
                panic!("a move");
            };
            moves.iter().find(|((id, _), _)| *id == inside).unwrap().1.x
        };
        let three = super::super::typed_line::length_of("3").unwrap();
        assert_eq!(x(input.type_room_wall("3")), 12.0 - three, "in, as dragged");
        assert!(input.room_drag.is_none(), "typing ends the drag");
        assert!(input.room_held, "the press stays the wall's until let go");
        // Typing again right after changes the same move, still the way
        // it was dragged; a minus turns it round.
        let two = super::super::typed_line::length_of("2").unwrap();
        assert_eq!(x(input.type_room_wall("2")), 12.0 - two);
        assert_eq!(x(input.type_room_wall("-2")), 12.0 + two);
        let one = super::super::typed_line::length_of("1").unwrap();
        assert_eq!(x(input.type_room_wall("1")), 12.0 - one);
        assert!(input.type_room_wall("x").is_none(), "not a length");
    }

    #[test]
    fn pushing_the_inside_wall_out_grows_the_room_and_its_walls_follow() {
        let (world, plan_id, room, inside) = two_rooms();
        let plan = Plan::of(&world, plan_id).unwrap();
        let arrow = *room_arrows(&plan, room)
            .iter()
            .find(|a| a.wall == inside)
            .unwrap();
        let drag = RoomDrag {
            arrow,
            origin: Vec3::ZERO,
            direction: Vec3::X,
            grab: 0.0,
            start: plan.clone(),
            by: 0.0,
            way: 0.0,
        };
        let Some(PlanAction::MoveRoomWall(moves)) = drag.at(2.0) else {
            panic!("a move");
        };
        let ends: Vec<_> = moves.iter().map(|((id, _), at)| (*id, *at)).collect();
        // The inside wall's two ends, two units further out.
        assert!(ends.contains(&(inside, Vec2::new(14.0, 0.0))), "{ends:?}");
        assert!(ends.contains(&(inside, Vec2::new(14.0, 8.0))), "{ends:?}");
        // Only the ends where it meets the outside walls go along: the
        // outside walls' corners stay.
        assert!(
            ends.iter().all(|(_, at)| at.x == 14.0),
            "only the ends on the inside wall move: {ends:?}"
        );
    }
}
