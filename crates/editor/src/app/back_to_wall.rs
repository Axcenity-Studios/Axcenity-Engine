//! A piece dropped near a wall turns its back to it and sits flush, and
//! never ends up inside a wall. A piece's back is its +Z side, as the
//! architecture kit's (`docs/editor/assets.md`); one whose front isn't -Z
//! carries a `FrontTurn` number attribute on its top object: the degrees
//! about Y that turn its front to -Z. `,` and `.` turn the selection 15° a
//! press, keeping it against the wall it's against and out of every wall.
//!
//! A wall is an upright surface of a floor plan's piece (its walls, doors
//! and a room's baseboard), or of a part both tall and long
//! ([`WALL_TALL`], [`WALL_LONG`]); furniture isn't one. Walls are found by
//! level rays out of the piece's middle, at its foot, its middle height
//! and its top, and met as drawn (`pick_drawn`), so a baseboard counts by
//! its moulding, not its box.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use axcenity_render::glam::{Quat, Vec3};

use super::assets::{bounds, shift, with_descendants};
use super::*;
use crate::gizmo::Pose;

/// The number attribute on a piece's top object that turns its front to
/// -Z: the degrees about Y, for a model made facing another way.
pub(crate) const FRONT_TURN: &str = "FrontTurn";

/// How much further than its own half size a wall can be for a piece
/// dropped on the floor to go back against it, in units (about 0.5 m).
const NEAR: f32 = 1.5;

/// A part this tall (about 1.4 m)...
const WALL_TALL: f32 = 4.0;

/// ...and this long across (about 2 m) is a wall, wherever it is.
const WALL_LONG: f32 = 6.0;

/// Rays round the piece, level.
const DIRECTIONS: usize = 16;

/// A surface whose normal leans less than this from level is upright.
const UPRIGHT: f32 = 0.3;

/// Closer than this to a wall counts as against it, in units.
const TOUCHING: f32 = 0.02;

/// A wall's upright face where a ray met it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wall {
    /// Level, one unit long, out of the wall toward the piece.
    pub(super) normal: Vec3,
    /// How far along `normal` the face is from the world's origin.
    pub(super) offset: f32,
    /// How far the piece's middle is from it.
    pub(super) distance: f32,
}

/// Whether `id` is a wall: in a floor plan, or a part tall and long.
fn is_wall(world: &World, id: InstanceId, instance: &Instance) -> bool {
    let mut up = Some(id);
    while let Some(at) = up.and_then(|id| world.get(id)) {
        if at.class() == ClassName::FloorPlan {
            return true;
        }
        up = at.parent();
    }
    let Some(pose) = Pose::of(instance) else {
        return false;
    };
    let reach = world_reach(&pose);
    reach.y * 2.0 >= WALL_TALL && reach.x.max(reach.z) * 2.0 >= WALL_LONG
}

/// A part's half size along each world axis, however it's turned.
fn world_reach(pose: &Pose) -> Vec3 {
    let half = pose.size / 2.0;
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| (pose.rotation * axis).abs());
    axes[0] * half.x + axes[1] * half.y + axes[2] * half.z
}

/// How far the parts in `ids` (and inside them) reach along `dir`: their
/// lowest and highest `p · dir`, each by its turned box.
pub(super) fn extent_along(world: &World, ids: &[InstanceId], dir: Vec3) -> Option<(f32, f32)> {
    let mut found: Option<(f32, f32)> = None;
    for id in with_descendants(world, ids) {
        let Some(pose) = world.get(id).and_then(Pose::of) else {
            continue;
        };
        let half = pose.size / 2.0;
        let reach = [Vec3::X, Vec3::Y, Vec3::Z]
            .iter()
            .zip([half.x, half.y, half.z])
            .map(|(axis, half)| (pose.rotation * *axis).dot(dir).abs() * half)
            .sum::<f32>();
        let middle = pose.position.dot(dir);
        let (low, high) = (middle - reach, middle + reach);
        found = Some(match found {
            Some((a, b)) => (a.min(low), b.max(high)),
            None => (low, high),
        });
    }
    found
}

/// The walls round `ids` no further than `beyond` past the piece's own
/// level half size, nearest first: level rays out of its middle at its
/// foot, middle height and top, meeting walls as drawn and passing
/// through everything else (`ids` themselves too).
pub(super) fn walls_around(
    world: &World,
    assets: &Assets,
    ids: &[InstanceId],
    beyond: f32,
) -> Vec<Wall> {
    let Some((min, max)) = bounds(world, ids) else {
        return Vec::new();
    };
    let own = with_descendants(world, ids);
    let middle = (min + max) / 2.0;
    let half = (max - min) / 2.0;
    let reach = half.x.hypot(half.z) + beyond;
    let height = max.y - min.y;
    let rim = (height / 2.0).min(0.1);
    let mut heights = vec![min.y + rim, middle.y, max.y - rim];
    heights.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    let mut walls: Vec<Wall> = Vec::new();
    for y in heights {
        for step in 0..DIRECTIONS {
            let angle = step as f32 / DIRECTIONS as f32 * std::f32::consts::TAU;
            let ray = axcenity_scene::Ray {
                origin: Vec3::new(middle.x, y, middle.z),
                direction: Vec3::new(angle.cos(), 0.0, angle.sin()),
            };
            let Some(hit) = axcenity_scene::pick_drawn(world, assets, ray, |id, instance| {
                !own.contains(&id) && is_wall(world, id, instance)
            }) else {
                continue;
            };
            let level = hit.normal.with_y(0.0);
            if hit.distance > reach || hit.normal.y.abs() >= UPRIGHT || level.length() < 1e-3 {
                continue;
            }
            let normal = level.normalize();
            let offset = ray.at(hit.distance).dot(normal);
            let distance = ray.origin.dot(normal) - offset;
            // One face met by several rays is one wall.
            if walls
                .iter()
                .any(|wall| wall.normal.dot(normal) > 0.999 && (wall.offset - offset).abs() < 0.01)
            {
                continue;
            }
            walls.push(Wall {
                normal,
                offset,
                distance,
            });
        }
    }
    walls.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    walls
}

/// How far `ids` go into `wall`'s face: positive inside it.
fn depth_in(world: &World, ids: &[InstanceId], wall: &Wall) -> f32 {
    extent_along(world, ids, wall.normal).map_or(0.0, |(low, _)| wall.offset - low)
}

/// Moves `ids` along `wall`'s normal so their back is on its face.
fn against(world: &mut World, ids: &[InstanceId], wall: &Wall) {
    let by = depth_in(world, ids, wall);
    if by.abs() > 1e-5 {
        shift(world, ids, wall.normal * by);
    }
}

/// Moves `ids` out of every wall they've gone into, a few times over, as
/// one wall pushed out of can put them into another.
pub(super) fn out_of_walls(world: &mut World, assets: &Assets, ids: &[InstanceId]) {
    for _ in 0..4 {
        let deepest = walls_around(world, assets, ids, 0.1)
            .into_iter()
            .map(|wall| (depth_in(world, ids, &wall), wall))
            .filter(|(depth, _)| *depth > 1e-4)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((depth, wall)) = deepest else {
            return;
        };
        shift(world, ids, wall.normal * depth);
    }
}

/// The walls `ids` are against now.
pub(super) fn walls_touching(world: &World, assets: &Assets, ids: &[InstanceId]) -> Vec<Wall> {
    walls_around(world, assets, ids, 0.1)
        .into_iter()
        .filter(|wall| depth_in(world, ids, wall).abs() <= TOUCHING)
        .collect()
}

/// The `FrontTurn` of the first of `ids` that has one, in radians.
fn front_turn(world: &World, ids: &[InstanceId]) -> f32 {
    ids.iter()
        .find_map(|&id| world.get(id)?.attribute(FRONT_TURN)?.as_number())
        .map_or(0.0, |degrees| (degrees as f32).to_radians())
}

/// Turns `ids` (and what's inside them) by `yaw` radians about Y, about the
/// middle of their box.
pub(super) fn turn_level(world: &mut World, ids: &[InstanceId], yaw: f32) {
    let Some((min, max)) = bounds(world, ids) else {
        return;
    };
    super::fit_to_face::turn_about(world, ids, (min + max) / 2.0, Quat::from_rotation_y(yaw));
}

/// The turn about Y that faces -Z toward `toward` (level).
fn yaw_toward(toward: Vec3) -> f32 {
    (-toward.x).atan2(-toward.z)
}

/// `ids`, resting on an upward surface, go back against the nearest wall
/// within reach: turned so their back (+Z, after any `FrontTurn`) faces it,
/// then moved straight back onto its face, then out of any other. On a
/// part that isn't a floor (a nightstand's top), they turn but aren't moved
/// off it. False with no wall near, when they're left as they are.
pub(super) fn back_to_wall(
    world: &mut World,
    assets: &Assets,
    ids: &[InstanceId],
    support: Option<InstanceId>,
) -> bool {
    let Some(wall) = walls_around(world, assets, ids, NEAR).first().copied() else {
        return false;
    };
    turn_level(world, ids, yaw_toward(wall.normal) + front_turn(world, ids));
    let turned = bounds(world, ids);
    against(world, ids, &wall);
    out_of_walls(world, assets, ids);
    if let (Some(support), Some((was, _))) = (support, turned)
        && !stays_on(world, ids, support)
        && let Some((now, _)) = bounds(world, ids)
    {
        shift(world, ids, was - now);
        out_of_walls(world, assets, ids);
    }
    true
}

/// Whether `ids`' footprint is still over `support` (a floor plan's piece
/// or the terrain always holds it).
fn stays_on(world: &World, ids: &[InstanceId], support: InstanceId) -> bool {
    let Some(instance) = world.get(support) else {
        return true;
    };
    if instance.class() == ClassName::Terrain || is_wall(world, support, instance) {
        return true;
    }
    let (Some((low, high)), Some((under_low, under_high))) =
        (bounds(world, ids), bounds(world, &[support]))
    else {
        return true;
    };
    let slack = 0.05;
    low.x >= under_low.x - slack
        && low.z >= under_low.z - slack
        && high.x <= under_high.x + slack
        && high.z <= under_high.z + slack
}

/// `ids`, dropped on a wall's face at `point` (`normal` out of it), turn
/// their back to it and hang there flush, their middle at the pointer's
/// height, out of any wall beside them and never down into the floor. False
/// when what's there isn't a wall.
pub(super) fn hang_on_wall(
    world: &mut World,
    assets: &Assets,
    ids: &[InstanceId],
    part: Option<InstanceId>,
    point: Vec3,
    normal: Vec3,
) -> bool {
    let level = normal.with_y(0.0);
    if normal.y.abs() >= UPRIGHT || level.length() < 1e-3 {
        return false;
    }
    let Some(part) = part else {
        return false;
    };
    if !world
        .get(part)
        .is_some_and(|instance| is_wall(world, part, instance))
    {
        return false;
    }
    let normal = level.normalize();
    let wall = Wall {
        normal,
        offset: point.dot(normal),
        distance: 0.0,
    };
    turn_level(world, ids, yaw_toward(normal) + front_turn(world, ids));
    against(world, ids, &wall);
    out_of_walls(world, assets, ids);
    // Not down into the floor: a bed dropped low on a wall stands on it.
    if let Some(up) = super::drop_to_surface::drop_distance(world, assets, ids)
        && up > 1e-4
    {
        shift(world, ids, Vec3::Y * up);
    }
    true
}

impl EditorApp {
    /// `,` and `.`: turns the selection `degrees` about Y, about its middle,
    /// keeping it against the walls it's against and out of every wall,
    /// as one undo step.
    pub(super) fn turn_selection(&mut self, degrees: f64) {
        if self.playing() {
            return;
        }
        let roots: Vec<InstanceId> = self
            .selection_roots()
            .into_iter()
            .filter(|&id| bounds(&self.world, &[id]).is_some())
            .collect();
        if roots.is_empty() {
            return;
        }
        let moved = with_descendants(&self.world, &roots);
        let read = |world: &World, id: InstanceId, name: &str| {
            world
                .get(id)
                .and_then(|instance| instance.property(name))
                .and_then(Value::as_vector3)
        };
        let before: Vec<(Option<Vector3>, Option<Vector3>)> = moved
            .iter()
            .map(|&id| {
                (
                    read(&self.world, id, "Position"),
                    read(&self.world, id, "Orientation"),
                )
            })
            .collect();
        let touching = walls_touching(&self.world, &self.assets, &roots);
        turn_level(&mut self.world, &roots, (degrees as f32).to_radians());
        for wall in &touching {
            against(&mut self.world, &roots, wall);
        }
        out_of_walls(&mut self.world, &self.assets, &roots);
        // Everything goes back, and the change is made as one undo step.
        let mut edits: Vec<(InstanceId, Vec<Edit>)> = Vec::new();
        for (&id, (position, orientation)) in moved.iter().zip(before) {
            let mut changes = Vec::new();
            for (name, was) in [("Position", position), ("Orientation", orientation)] {
                let Some(was) = was else {
                    continue;
                };
                let now = read(&self.world, id, name);
                if now.is_some_and(|now| now != was) {
                    let _ = self.world.set_property(id, name, Value::Vector3(was));
                    changes.push(Edit::Property(name, Value::Vector3(now.unwrap_or(was))));
                }
            }
            if !changes.is_empty() {
                edits.push((id, changes));
            }
        }
        if edits.is_empty() {
            return;
        }
        let label = match roots.as_slice() {
            [only] => format!("Turn {}", self.world.get(*only).map_or("", |i| i.name())),
            _ => format!("Turn {} items", roots.len()),
        };
        self.change_many(Field::Property("Orientation"), label, edits);
        self.history.seal();
    }
}
