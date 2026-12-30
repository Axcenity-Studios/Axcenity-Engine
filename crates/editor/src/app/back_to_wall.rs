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
//! its moulding, not its box. A fitted piece (a base cabinet, a range, a
//! fridge, a sofa: [`FITTED_DEEP`] deep and [`FITTED_TALL`] tall or more)
//! goes past a room's low trim to the wall's face, as cabinets are fitted,
//! and a fitted piece dropped against a wall butts up against the fitted
//! piece beside it along the wall, [`BUTT_REACH`] away or less.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use axcenity_render::glam::{Quat, Vec3};

use super::assets::{bounds, shift, with_descendants};
use super::*;
use crate::gizmo::Pose;

pub(super) mod at_table;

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

/// A piece this deep both ways (about 49 cm; a chair or a console table
/// is shallower)...
const FITTED_DEEP: f32 = 1.4;

/// ...and this tall (70 cm) is fitted: it goes past a baseboard.
const FITTED_TALL: f32 = 2.0;

/// A room's trim no taller than this (35 cm) is low: a baseboard.
const TRIM_LOW: f32 = 1.0;

/// A fitted piece dropped against a wall this near the fitted piece beside
/// it along the wall (about 21 cm) butts up against it.
const BUTT_REACH: f32 = 0.6;

/// A piece hung this near another hung beside it along the wall (about
/// 35 cm)...
const LINE_REACH: f32 = 1.0;

/// ...lines its top or its bottom up with that one's, if they're this
/// near already (about 21 cm).
const LINE_UP: f32 = 0.6;

/// A piece this thin front to back or thinner (about 21 cm: a picture, a
/// towel, a clock) hangs on any upright face it's dropped on, not just a
/// wall's.
const THIN: f32 = 0.6;

/// Hung pieces this deep (about 25 cm: wall cabinets, not pictures) also
/// butt up against each other, [`BUTT_REACH`] apart or less.
const CABINET_DEEP: f32 = 0.7;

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

/// The parts of a door that swing with it: not walls, as an open door
/// stands out across the room.
const DOOR_LEAF: [&str; 8] = [
    "Leaf",
    "Glass",
    "Panel",
    "Handle",
    "Hinge",
    "Astragal",
    "Deadbolt",
    "Kickplate",
];

/// Whether `id` is a wall: in a floor plan (but not a door's leaf), or a
/// part tall and long.
fn is_wall(world: &World, id: InstanceId, instance: &Instance) -> bool {
    if DOOR_LEAF.contains(&instance.name())
        && instance
            .parent()
            .and_then(|parent| world.get(parent))
            .is_some_and(|parent| {
                parent.class() == ClassName::PlanOpening
                    && matches!(parent.property("Kind"), Some(Value::EnumItem(kind)) if kind.item == "Door")
            })
    {
        return false;
    }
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

/// Whether `id` is a room's low trim: a baseboard.
fn is_low_trim(world: &World, instance: &Instance) -> bool {
    let mut up = instance.parent();
    let in_room = loop {
        match up.and_then(|id| world.get(id)) {
            Some(at) if at.class() == ClassName::PlanRoom => break true,
            Some(at) => up = at.parent(),
            None => break false,
        }
    };
    in_room && Pose::of(instance).is_some_and(|pose| world_reach(&pose).y * 2.0 <= TRIM_LOW)
}

/// Whether `body` is fitted: deep and tall enough to go past a baseboard.
fn is_fitted(min: Vec3, max: Vec3) -> bool {
    let size = max - min;
    size.x.min(size.z) >= FITTED_DEEP && size.y >= FITTED_TALL
}

/// Whether a piece put on `support` keeps to the move grid: on the
/// ground, a floor plan's piece or a part at least [`WALL_LONG`] across
/// both ways (a floor), but not on a nightstand's top or a shelf, where a
/// 1-unit grid would put a lamp off the middle or off the edge.
pub(in crate::app) fn grid_holds(world: &World, support: Option<InstanceId>) -> bool {
    let Some((support, instance)) = support.and_then(|id| Some((id, world.get(id)?))) else {
        return true;
    };
    if instance.class() == ClassName::Terrain || is_wall(world, support, instance) {
        return true;
    }
    Pose::of(instance).is_none_or(|pose| {
        let reach = world_reach(&pose);
        reach.x.min(reach.z) * 2.0 >= WALL_LONG
    })
}

/// Whether `id` is a wall ([`is_wall`]), for a body drag's snaps.
pub(crate) fn is_a_wall(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .is_some_and(|instance| is_wall(world, id, instance))
}

/// A part's half size along each world axis, however it's turned.
fn world_reach(pose: &Pose) -> Vec3 {
    let half = pose.size / 2.0;
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| (pose.rotation * axis).abs());
    axes[0] * half.x + axes[1] * half.y + axes[2] * half.z
}

/// A piece being put down, as the boxes of its parts in the world, moved
/// and turned (level) as a whole: the parts of something dropped, or of
/// the Place panel's ghost, which isn't in the world. It remembers where
/// its own origin went and how far it's turned, so the same move can be
/// made to the real thing ([`Body::apply`]) or to a ghost's look.
#[derive(Clone, Debug)]
pub(crate) struct Body {
    boxes: Vec<Pose>,
    /// What rays pass through: the piece itself, when it's in the world.
    own: Vec<InstanceId>,
    /// Where the origin of the space it started in is now.
    pub(crate) origin: Vec3,
    /// How far it's turned about Y from how it started, radians.
    pub(in crate::app) yaw: f32,
}

impl Body {
    /// The parts in `ids` (and inside them) where they are.
    pub(crate) fn of(world: &World, ids: &[InstanceId]) -> Option<Body> {
        let own = with_descendants(world, ids);
        let boxes: Vec<Pose> = own
            .iter()
            .filter_map(|&id| world.get(id).and_then(Pose::of))
            .collect();
        (!boxes.is_empty()).then_some(Body {
            boxes,
            own,
            origin: Vec3::ZERO,
            yaw: 0.0,
        })
    }

    /// Its world-aligned box.
    pub(in crate::app) fn bounds(&self) -> (Vec3, Vec3) {
        self.boxes
            .iter()
            .map(|pose| {
                let reach = world_reach(pose);
                (pose.position - reach, pose.position + reach)
            })
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
            .unwrap_or_default()
    }

    /// Its lowest and highest `p · dir`, each part by its turned box.
    fn extent_along(&self, dir: Vec3) -> (f32, f32) {
        self.boxes
            .iter()
            .map(|pose| {
                let half = pose.size / 2.0;
                let reach = [(Vec3::X, half.x), (Vec3::Y, half.y), (Vec3::Z, half.z)]
                    .into_iter()
                    .map(|(axis, half)| (pose.rotation * axis).dot(dir).abs() * half)
                    .sum::<f32>();
                let middle = pose.position.dot(dir);
                (middle - reach, middle + reach)
            })
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
            .unwrap_or_default()
    }

    pub(crate) fn shift(&mut self, by: Vec3) {
        for pose in &mut self.boxes {
            pose.position += by;
        }
        self.origin += by;
    }

    /// Turns it `yaw` radians about Y, about the middle of its box.
    pub(in crate::app) fn turn(&mut self, yaw: f32) {
        let (min, max) = self.bounds();
        let centre = (min + max) / 2.0;
        let turn = Quat::from_rotation_y(yaw);
        for pose in &mut self.boxes {
            pose.position = centre + turn * (pose.position - centre);
            pose.rotation = turn * pose.rotation;
        }
        self.origin = centre + turn * (self.origin - centre);
        self.yaw += yaw;
    }

    /// Makes the same move to `ids`, the parts it was made [`of`](Self::of).
    pub(in crate::app) fn apply(&self, world: &mut World, ids: &[InstanceId]) {
        move_rigid(world, ids, self.yaw, self.origin);
    }

    /// Rests it on an upward surface at `point`, its box's middle over it
    /// (`snap`ped across the surface), as `rest_on` does.
    pub(in crate::app) fn rest_at(&mut self, point: Vec3, normal: Vec3, snap: impl Fn(f32) -> f32) {
        let (min, max) = self.bounds();
        let centre = (min + max) / 2.0;
        let half = (max - min) / 2.0;
        let normal = normal.normalize_or(Vec3::Y);
        let mut wanted = point + normal * normal.abs().dot(half);
        for axis in 0..3 {
            if normal[axis].abs() < 0.5 {
                wanted[axis] = snap(wanted[axis]);
            }
        }
        self.shift(wanted - centre);
    }
}

/// Turns `ids` (and what's inside them) `yaw` radians about Y about the
/// world's origin, then moves them `by`.
pub(in crate::app) fn move_rigid(world: &mut World, ids: &[InstanceId], yaw: f32, by: Vec3) {
    super::fit_to_face::turn_about(world, ids, Vec3::ZERO, Quat::from_rotation_y(yaw));
    shift(world, ids, by);
}

/// The walls round `body` no further than `beyond` past its own level
/// half size, nearest first: level rays out of its middle at its foot,
/// middle height and top, meeting walls as drawn and passing through
/// everything else (the piece itself too).
fn walls_around(world: &World, assets: &Assets, body: &Body, beyond: f32) -> Vec<Wall> {
    let (min, max) = body.bounds();
    let middle = (min + max) / 2.0;
    let half = (max - min) / 2.0;
    let reach = half.x.hypot(half.z) + beyond;
    let height = max.y - min.y;
    let rim = (height / 2.0).min(0.1);
    let mut heights = vec![min.y + rim, middle.y, max.y - rim];
    heights.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    let past_trim = is_fitted(min, max);
    let mut walls: Vec<Wall> = Vec::new();
    for y in heights {
        for step in 0..DIRECTIONS {
            let angle = step as f32 / DIRECTIONS as f32 * std::f32::consts::TAU;
            let ray = axcenity_scene::Ray {
                origin: Vec3::new(middle.x, y, middle.z),
                direction: Vec3::new(angle.cos(), 0.0, angle.sin()),
            };
            let Some(hit) = axcenity_scene::pick_drawn(world, assets, ray, |id, instance| {
                !body.own.contains(&id)
                    && is_wall(world, id, instance)
                    && !(past_trim && is_low_trim(world, instance))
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

/// How far `body` goes into `wall`'s face: positive inside it.
fn depth_in(body: &Body, wall: &Wall) -> f32 {
    wall.offset - body.extent_along(wall.normal).0
}

/// Moves `body` along `wall`'s normal so its back is on its face.
fn against(body: &mut Body, wall: &Wall) {
    let by = depth_in(body, wall);
    if by.abs() > 1e-5 {
        body.shift(wall.normal * by);
    }
}

/// Moves `body` out of every wall it's gone into, a few times over, as one
/// wall pushed out of can put it into another.
fn out_of_walls(world: &World, assets: &Assets, body: &mut Body) {
    for _ in 0..4 {
        let deepest = walls_around(world, assets, body, 0.1)
            .into_iter()
            .map(|wall| (depth_in(body, &wall), wall))
            .filter(|(depth, _)| *depth > 1e-4)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((depth, wall)) = deepest else {
            return;
        };
        body.shift(wall.normal * depth);
    }
}

/// How near a wall (in units, about 35 cm) a piece dragged by its body
/// across a floor snaps back against it.
pub(crate) const DRAG_REACH: f32 = 1.0;

/// `body`, dragged across a floor, goes back against the nearest wall its
/// side is within `reach` of (not turning), and out of every wall. False
/// with none that near, when it's left where it is.
pub(crate) fn snap_to_wall(world: &World, assets: &Assets, body: &mut Body, reach: f32) -> bool {
    let near = walls_around(world, assets, body, reach)
        .into_iter()
        .find(|wall| (-reach..=1e-4).contains(&depth_in(body, wall)));
    let inside = walls_around(world, assets, body, 0.1)
        .iter()
        .any(|wall| depth_in(body, wall) > 1e-4);
    if let Some(wall) = near {
        against(body, &wall);
    }
    if near.is_some() || inside {
        out_of_walls(world, assets, body);
        return true;
    }
    false
}

/// The walls `body` is against now.
fn walls_touching(world: &World, assets: &Assets, body: &Body) -> Vec<Wall> {
    walls_around(world, assets, body, 0.1)
        .into_iter()
        .filter(|wall| depth_in(body, wall).abs() <= TOUCHING)
        .collect()
}

/// The `FrontTurn` of the first of `ids` that has one, in radians.
pub(in crate::app) fn front_turn(world: &World, ids: &[InstanceId]) -> f32 {
    ids.iter()
        .find_map(|&id| world.get(id)?.attribute(FRONT_TURN)?.as_number())
        .map_or(0.0, |degrees| (degrees as f32).to_radians())
}

/// The turn about Y that faces -Z toward `toward` (level).
fn yaw_toward(toward: Vec3) -> f32 {
    (-toward.x).atan2(-toward.z)
}

/// `body`, resting on an upward surface, goes to a table there first
/// ([`at_table`]: a chair beside it turns to it and tucks in, a setting
/// on it faces out over its edge). Else it goes back against the nearest
/// wall within reach: turned so its back (+Z, after `front`, its
/// `FrontTurn` in radians) faces it, then by `turn` more (`,` and `.` on
/// the Place panel's ghost), then moved straight back onto the wall's face
/// and out of any other. On a part that isn't a floor (a nightstand's top)
/// it turns but isn't moved off it. False with no wall near, when it's
/// left as it is.
pub(in crate::app) fn back_to_wall(
    world: &World,
    assets: &Assets,
    body: &mut Body,
    support: Option<InstanceId>,
    front: f32,
    turn: f32,
) -> bool {
    if at_table::at_table(world, assets, body, support, front, turn) {
        return true;
    }
    // The nearest; of two as near (in a corner), the one it turns least
    // to put its back to.
    let back = Quat::from_rotation_y(body.yaw - front) * Vec3::Z;
    let walls = walls_around(world, assets, body, NEAR);
    let nearest = walls.first().map_or(0.0, |wall| wall.distance);
    let Some(wall) = walls
        .into_iter()
        .filter(|wall| wall.distance <= nearest + 0.05)
        .max_by(|a, b| (-a.normal).dot(back).total_cmp(&(-b.normal).dot(back)))
    else {
        return false;
    };
    body.turn(yaw_toward(wall.normal) + front - body.yaw + turn);
    let turned = body.clone();
    against(body, &wall);
    out_of_walls(world, assets, body);
    if let Some(support) = support
        && !stays_on(world, body, support)
    {
        *body = turned;
        out_of_walls(world, assets, body);
    } else if grid_holds(world, support) {
        butt_up(world, assets, body, &wall);
    }
    true
}

/// The whole piece `id` is part of: the prefab copy it's in, up through
/// the Models it's in, else the Model it's in, else itself (not a Model
/// that groups a room's furniture).
fn piece_of(world: &World, id: InstanceId) -> InstanceId {
    let mut at = Some(id);
    while let Some((here, instance)) = at.and_then(|id| Some((id, world.get(id)?))) {
        if instance.prefab().is_some() {
            return here;
        }
        at = instance.parent().filter(|&parent| {
            world
                .get(parent)
                .is_some_and(|it| it.class() == ClassName::Model)
        });
    }
    world
        .get(id)
        .and_then(Instance::parent)
        .filter(|&parent| {
            world
                .get(parent)
                .is_some_and(|it| it.class() == ClassName::Model)
        })
        .unwrap_or(id)
}

/// `body`, fitted and against `wall`, slides along it to butt up against
/// what's nearer beside it, [`BUTT_REACH`] away or less (or back out of it
/// if it's let go that far into it): a fitted piece against the same wall
/// (a cabinet in a run, box to box), or the wall across a corner.
fn butt_up(world: &World, assets: &Assets, body: &mut Body, wall: &Wall) {
    let (min, max) = body.bounds();
    if !is_fitted(min, max) {
        return;
    }
    let middle = (min + max) / 2.0;
    let along = Vec3::new(-wall.normal.z, 0.0, wall.normal.x);
    let near = |gap: &f32| (-BUTT_REACH..=BUTT_REACH).contains(gap);
    let nearest = [along, -along]
        .into_iter()
        .flat_map(|dir| {
            let ray = axcenity_scene::Ray {
                origin: middle,
                direction: dir,
            };
            let neighbour = axcenity_scene::pick_drawn(world, assets, ray, |id, instance| {
                !body.own.contains(&id)
                    && !is_wall(world, id, instance)
                    && !grid_holds(world, Some(id))
            })
            .and_then(|hit| {
                let piece = piece_of(world, hit.part);
                let (low, high) = bounds(world, &[piece])?;
                let it = Body::of(world, &[piece])?;
                let against_wall = (it.extent_along(wall.normal).0 - wall.offset).abs() <= 0.3;
                let gap = it.extent_along(dir).0 - body.extent_along(dir).1;
                (is_fitted(low, high) && against_wall).then_some(gap)
            });
            // A wall across a corner, as it is at the floor (not a
            // window's reveal above a sink).
            let foot = axcenity_scene::Ray {
                origin: Vec3::new(middle.x, min.y + 0.1, middle.z),
                direction: dir,
            };
            let corner = axcenity_scene::pick_drawn(world, assets, foot, |id, instance| {
                !body.own.contains(&id)
                    && is_wall(world, id, instance)
                    && !is_low_trim(world, instance)
            })
            .filter(|hit| hit.normal.dot(dir) < -0.99)
            .map(|hit| hit.distance - (body.extent_along(dir).1 - middle.dot(dir)));
            [neighbour, corner]
                .into_iter()
                .flatten()
                .filter(near)
                .map(move |gap| (gap, dir))
        })
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    if let Some((gap, dir)) = nearest {
        body.shift(dir * gap);
    }
}

/// Whether `body`'s footprint is still over `support` (a floor plan's
/// piece or the terrain always holds it).
fn stays_on(world: &World, body: &Body, support: InstanceId) -> bool {
    let Some(instance) = world.get(support) else {
        return true;
    };
    if instance.class() == ClassName::Terrain || is_wall(world, support, instance) {
        return true;
    }
    let Some((under_low, under_high)) = bounds(world, &[support]) else {
        return true;
    };
    let (low, high) = body.bounds();
    let slack = 0.05;
    low.x >= under_low.x - slack
        && low.z >= under_low.z - slack
        && high.x <= under_high.x + slack
        && high.z <= under_high.z + slack
}

/// `body`, put against a wall's face at `point` (`normal` out of it),
/// turns its back to it (after `front`, then `turn` more) and hangs there
/// flush, its middle at the pointer's height, out of any wall beside it
/// and never down into the floor. False when what's there isn't a wall
/// and the piece isn't [`THIN`].
#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn hang_on_wall(
    world: &World,
    assets: &Assets,
    body: &mut Body,
    part: Option<InstanceId>,
    point: Vec3,
    normal: Vec3,
    front: f32,
    turn: f32,
) -> bool {
    let level = normal.with_y(0.0);
    if normal.y.abs() >= UPRIGHT || level.length() < 1e-3 {
        return false;
    }
    let Some(part) = part else {
        return false;
    };
    let on_wall = world
        .get(part)
        .is_some_and(|instance| is_wall(world, part, instance));
    // Anything hangs on a wall; on another upright face (a chimney
    // breast, an oven's door), only a thin piece: a picture or a towel.
    let back = Quat::from_rotation_y(body.yaw - front) * Vec3::Z;
    let (behind, ahead) = body.extent_along(back);
    if !on_wall && ahead - behind > THIN {
        return false;
    }
    let normal = level.normalize();
    let wall = Wall {
        normal,
        offset: point.dot(normal),
        distance: 0.0,
    };
    body.turn(yaw_toward(normal) + front - body.yaw + turn);
    against(body, &wall);
    out_of_walls(world, assets, body);
    line_up(world, assets, body, &wall);
    // Not down into the floor: a bed dropped low on a wall stands on it.
    // Only the floor: a hood or curtains hung over a cabinet or a chair
    // stay where they're hung.
    if let Some(up) = floor_under(world, assets, body).map(|top| top - body.bounds().0.y)
        && up > 1e-4
    {
        body.shift(Vec3::Y * up);
    }
    true
}

/// `body`, hung on `wall`, lines its top or bottom up with the piece
/// against the same wall nearest beside it ([`LINE_REACH`], [`LINE_UP`]):
/// a wall cabinet beside another, or beside the fridge's top, but never
/// down into what's under it. Two as deep as cabinets ([`CABINET_DEEP`])
/// butt up against each other too.
fn line_up(world: &World, assets: &Assets, body: &mut Body, wall: &Wall) {
    let (min, max) = body.bounds();
    let middle = (min + max) / 2.0;
    let along = Vec3::new(-wall.normal.z, 0.0, wall.normal.x);
    let depth = |it: &Body| {
        let (back, front) = it.extent_along(wall.normal);
        front - back
    };
    let nearest = [along, -along]
        .into_iter()
        .filter_map(|dir| {
            let ray = axcenity_scene::Ray {
                origin: middle,
                direction: dir,
            };
            let hit = axcenity_scene::pick_drawn(world, assets, ray, |id, instance| {
                !body.own.contains(&id)
                    && !is_wall(world, id, instance)
                    && !grid_holds(world, Some(id))
            })?;
            let it = Body::of(world, &[piece_of(world, hit.part)])?;
            let against_wall = (it.extent_along(wall.normal).0 - wall.offset).abs() <= 0.3;
            let gap = it.extent_along(dir).0 - body.extent_along(dir).1;
            (against_wall && gap.abs() <= LINE_REACH).then_some((gap, dir, it))
        })
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
    let Some((gap, dir, it)) = nearest else {
        return;
    };
    let (low, high) = it.bounds();
    let up = [high.y - max.y, low.y - min.y]
        .into_iter()
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or_default();
    // Not down into what's under it: a cabinet over the fridge.
    let under = axcenity_scene::pick_drawn(
        world,
        assets,
        axcenity_scene::Ray {
            origin: middle,
            direction: Vec3::NEG_Y,
        },
        |id, instance| {
            !body.own.contains(&id) && !is_wall(world, id, instance) && !grid_holds(world, Some(id))
        },
    )
    .map(|hit| middle.y - hit.distance);
    if up.abs() <= LINE_UP && under.is_none_or(|top| up >= 0.0 || min.y + up >= top - 1e-3) {
        body.shift(Vec3::Y * up);
    }
    if gap.abs() <= BUTT_REACH && depth(body) >= CABINET_DEEP && depth(&it) >= CABINET_DEEP {
        body.shift(dir * gap);
    }
}

/// The top of the floor under `body`: the highest floor ([`grid_holds`]:
/// the ground, a floor plan's piece or a part as big as a floor) rays
/// straight down from its middle height meet, at its middle and near its
/// corners. They pass through furniture.
fn floor_under(world: &World, assets: &Assets, body: &Body) -> Option<f32> {
    let (min, max) = body.bounds();
    let middle = (min + max) / 2.0;
    let half = (max - min) / 2.0 * 0.9;
    [
        Vec3::ZERO,
        Vec3::new(half.x, 0.0, half.z),
        Vec3::new(-half.x, 0.0, half.z),
        Vec3::new(half.x, 0.0, -half.z),
        Vec3::new(-half.x, 0.0, -half.z),
    ]
    .into_iter()
    .filter_map(|offset| {
        let ray = axcenity_scene::Ray {
            origin: middle + offset,
            direction: Vec3::NEG_Y,
        };
        let hit = axcenity_scene::pick_drawn(world, assets, ray, |id, _| {
            !body.own.contains(&id) && grid_holds(world, Some(id))
        })?;
        Some(ray.at(hit.distance).y)
    })
    .max_by(f32::total_cmp)
}

/// `ids`, just rested on the surface at `spot` (`rest_on`), go back
/// against a wall near them, or hang on the wall they're dropped on.
pub(super) fn settle_dropped(
    world: &mut World,
    assets: &Assets,
    ids: &[InstanceId],
    part: Option<InstanceId>,
    point: Vec3,
    normal: Vec3,
) {
    let Some(mut body) = Body::of(world, ids) else {
        return;
    };
    let front = front_turn(world, ids);
    let moved = if normal.y >= 0.5 {
        back_to_wall(world, assets, &mut body, part, front, 0.0)
    } else {
        hang_on_wall(world, assets, &mut body, part, point, normal, front, 0.0)
    };
    if moved {
        body.apply(world, ids);
    }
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
        let Some(mut body) = Body::of(&self.world, &roots) else {
            return;
        };
        let touching = walls_touching(&self.world, &self.assets, &body);
        body.turn((degrees as f32).to_radians());
        for wall in &touching {
            against(&mut body, wall);
        }
        out_of_walls(&self.world, &self.assets, &mut body);
        body.apply(&mut self.world, &roots);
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
