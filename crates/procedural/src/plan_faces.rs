//! The Pull tool on a floor plan wall before it's baked
//! (`docs/editor/sketches.md`, On floor plans). A wall's faces are its
//! plan's numbers, so pulling one changes them: a long side moves the
//! whole wall out or in (the walls that meet it stretch to follow, so the
//! room gets bigger or smaller), the top makes it taller or lower, and an
//! end no other wall meets makes it longer or shorter.

use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};
use glam::{Vec2, Vec3};

use crate::floor_plan::{JOIN, Plan, Wall, plan_of};

/// Lower or shorter than this a pull won't make a wall.
pub const LEAST: f32 = 0.5;
/// How far from a face's plane a hit may be and still be on it: trims and
/// cladding sit on a wall's faces, a little in front.
const NEAR: f32 = 0.15;

/// Which face of a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallFace {
    /// A long side: 1 on the left going from Start to End, -1 the right.
    Side(f32),
    /// Its top.
    Top,
    /// The end at Start (`true`) or End, when no other wall meets it.
    End(bool),
}

/// A face of a wall the Pull tool can take.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub face: WallFace,
    /// Out of the wall, one unit long, in the world.
    pub normal: Vec3,
    /// Its outline in the world.
    pub outline: Vec<Vec3>,
}

/// The wall `wall`'s face hit at `at`, facing `normal` (in the world), if
/// it's a side, the top or a free end.
pub fn wall_face(world: &World, wall: InstanceId, at: Vec3, normal: Vec3) -> Option<Found> {
    if world.get(wall)?.class() != ClassName::PlanWall {
        return None;
    }
    let plan = Plan::of(world, plan_of(world, wall)?)?;
    let w = &plan.walls[plan.wall_index(wall)?];
    let length = w.length();
    if length < 1e-3 {
        return None;
    }
    let frame = Frame::of(&plan, w);
    let local = frame.local(at);
    let n = frame.local_direction(normal);
    let half = w.thickness / 2.0;
    let (x, top) = (local.x.clamp(0.0, length), w.top_at(local.x));
    let corner = |x: f32, y: f32, z: f32| frame.world(Vec3::new(x, y, z));
    // Walls run down through their floor.
    let bottom = -plan.settings.floor_thickness;
    if n.y > 0.5 && (local.y - top).abs() < NEAR {
        return Some(Found {
            face: WallFace::Top,
            normal: Vec3::Y,
            outline: vec![
                corner(0.0, w.top_at(0.0), -half),
                corner(length, w.top_at(length), -half),
                corner(length, w.top_at(length), half),
                corner(0.0, w.top_at(0.0), half),
            ],
        });
    }
    if n.z.abs() > 0.9 && (local.z.abs() - half).abs() < NEAR && local.y < top {
        let side = n.z.signum();
        let z = side * half;
        return Some(Found {
            face: WallFace::Side(side),
            normal: frame.world_direction(Vec3::Z * side),
            outline: vec![
                corner(0.0, bottom, z),
                corner(length, bottom, z),
                corner(length, w.top_at(length), z),
                corner(0.0, w.top_at(0.0), z),
            ],
        });
    }
    if n.x.abs() > 0.9 {
        let start = n.x < 0.0;
        let end_x = if start { 0.0 } else { length };
        // A butt joint or a corner reaches past the end by up to a
        // thickness.
        if (x - end_x).abs() > w.thickness + NEAR || joined(&plan, w, start) {
            return None;
        }
        return Some(Found {
            face: WallFace::End(start),
            normal: frame.world_direction(Vec3::X * n.x.signum()),
            outline: vec![
                corner(end_x, bottom, -half),
                corner(end_x, bottom, half),
                corner(end_x, w.top_at(end_x), half),
                corner(end_x, w.top_at(end_x), -half),
            ],
        });
    }
    None
}

/// What pulling `face` of `wall` `distance` out (in when less than 0)
/// sets: each instance, property and value. `Err` says why it can't.
pub fn pulled(
    world: &World,
    wall: InstanceId,
    face: WallFace,
    distance: f32,
) -> Result<Vec<(InstanceId, &'static str, Value)>, String> {
    let gone = || "the wall isn't there any more.".to_owned();
    let name = world.get(wall).ok_or_else(gone)?.name().to_owned();
    let plan = Plan::of(world, plan_of(world, wall).ok_or_else(gone)?).ok_or_else(gone)?;
    let w = &plan.walls[plan.wall_index(wall).ok_or_else(gone)?];
    let point = |p: Vec2| Value::Vector2(Vector2::new(tidy(p.x), tidy(p.y)));
    match face {
        WallFace::Top => {
            let height = w.height + distance;
            if height < LEAST {
                return Err(format!("that would make {name} lower than {LEAST}."));
            }
            Ok(vec![(wall, "Height", Value::Number(tidy(height) as f64))])
        }
        WallFace::End(start) => {
            let along = w.direction();
            let length = w.length() + distance;
            if length < LEAST {
                return Err(format!("that would make {name} shorter than {LEAST}."));
            }
            Ok(if start {
                vec![(wall, "Start", point(w.end - along * length))]
            } else {
                vec![(wall, "End", point(w.start + along * length))]
            })
        }
        WallFace::Side(side) => {
            let along = w.direction();
            let by = Vec2::new(-along.y, along.x) * side * distance;
            Ok(side_moved(&plan, w, by)
                .into_iter()
                .map(|((id, start), at)| (id, if start { "Start" } else { "End" }, point(at)))
                .collect())
        }
    }
}

/// Where each wall end goes when `wall` moves `by` on the plan, its
/// joined walls stretching to follow: its own ends, the ends at its
/// corners, and the ends of walls that meet its side. Each end is a wall
/// and whether it's that wall's Start. The Pull tool on a wall's side and
/// a selected room's wall arrows both move a wall this way.
pub fn side_moved(plan: &Plan, wall: &Wall, by: Vec2) -> Vec<((InstanceId, bool), Vec2)> {
    let mut moves = Vec::new();
    for other in &plan.walls {
        for (start, at) in [(true, other.start), (false, other.end)] {
            let meets = other.id == wall.id
                || at.distance(wall.start) <= JOIN
                || at.distance(wall.end) <= JOIN
                || distance_to(at, wall.start, wall.end) <= wall.thickness / 2.0 + JOIN;
            if meets {
                moves.push(((other.id, start), at + by));
            }
        }
    }
    moves
}

/// Whether another wall meets `wall`'s end at Start (`start`) or End: at
/// its end or on its side.
fn joined(plan: &Plan, wall: &Wall, start: bool) -> bool {
    let at = if start { wall.start } else { wall.end };
    plan.walls
        .iter()
        .filter(|other| other.id != wall.id)
        .any(|other| {
            other.start.distance(at) <= JOIN
                || other.end.distance(at) <= JOIN
                || distance_to(at, other.start, other.end) <= other.thickness / 2.0 + JOIN
        })
}

fn distance_to(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() < 1e-8 {
        0.0
    } else {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    };
    p.distance(a + ab * t)
}

fn tidy(value: f32) -> f32 {
    (value * 10_000.0).round() / 10_000.0
}

/// A wall's own frame: X from Start to End, Y up from the plan's floor, Z
/// across to its left side (`plan_sketches::host_frame`).
struct Frame {
    origin: Vec3,
    turn: glam::Quat,
}

impl Frame {
    fn of(plan: &Plan, wall: &Wall) -> Self {
        let turn = crate::rotation_from_orientation(Vec3::new(0.0, plan.settings.turn, 0.0));
        let along = wall.direction();
        let yaw = (-along.y).atan2(along.x);
        Self {
            origin: plan.to_world(wall.start, 0.0),
            turn: turn * glam::Quat::from_rotation_y(yaw),
        }
    }

    fn local(&self, at: Vec3) -> Vec3 {
        self.turn.inverse() * (at - self.origin)
    }

    fn local_direction(&self, way: Vec3) -> Vec3 {
        self.turn.inverse() * way
    }

    fn world(&self, local: Vec3) -> Vec3 {
        self.origin + self.turn * local
    }

    fn world_direction(&self, local: Vec3) -> Vec3 {
        self.turn * local
    }
}
