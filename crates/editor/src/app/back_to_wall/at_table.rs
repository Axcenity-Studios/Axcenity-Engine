//! Pieces put down at a table. A chair dropped beside one turns its front
//! to the table's nearest side and tucks in, its front [`TUCK`] under the
//! edge. A low piece put on a table near its edge (a place setting, no
//! taller than [`SETTING_LOW`], in the outer half of the table) faces out
//! over that edge, [`INSET`] in from it; a long one (a runner) lies along
//! the table, down its middle. Either way it stays within the side it's
//! at. One put on a runner or a mat on the table goes by the table under
//! it.
//!
//! A table is a top [`TABLE_LOW`] to [`TABLE_HIGH`] above the floor and at
//! least [`TABLE_MIN`] across both ways, open underneath: a level ray at
//! knee height goes [`OPEN_DEEP`] in under the edge, past where a
//! cabinet's doors or a sideboard's front would be. A chair is a piece no
//! more than [`CHAIR_WIDE`] across and [`CHAIR_TALL`] tall whose top is
//! above the table's (a lamp, a plant pot or a stool isn't one).

use super::*;

/// A chair's front goes this far in under the table's edge, in units
/// (about 14 cm): pulled up to the table, its back still out.
pub(in crate::app) const TUCK: f32 = 0.4;

/// A setting's outer edge stays this far in from the table's (about 3 cm).
pub(in crate::app) const INSET: f32 = 0.1;

/// A piece on a table within this of its edge faces out over it (28 cm).
const EDGE_REACH: f32 = 0.8;

/// A table's top is this high above the floor or more (about 53 cm)...
const TABLE_LOW: f32 = 1.5;

/// ...and this high or less (about 1.1 m, a bar table).
const TABLE_HIGH: f32 = 3.2;

/// A table is at least this across both ways (about 70 cm; a side table
/// by a sofa is smaller).
const TABLE_MIN: f32 = 2.0;

/// A setting is no taller than this (about 21 cm; a lamp or a vase is).
const SETTING_LOW: f32 = 0.6;

/// How far in under a table's edge a level ray at knee height goes clear
/// (about 20 cm).
const OPEN_DEEP: f32 = 0.6;

/// A chair is no more than this across either way (about 90 cm)...
const CHAIR_WIDE: f32 = 2.6;

/// ...and no taller than this (about 1.3 m; a floor lamp is taller).
const CHAIR_TALL: f32 = 3.8;

/// A table's top, level: its middle, its own two level axes and its half
/// size along each.
#[derive(Clone, Copy, Debug)]
struct Table {
    id: InstanceId,
    middle: Vec3,
    axes: [Vec3; 2],
    half: [f32; 2],
    top: f32,
}

/// One side of a table: `out` level and away from the table, `along`
/// along the side.
#[derive(Clone, Copy, Debug)]
struct Side {
    out: Vec3,
    along: Vec3,
    /// How far along `out` the table's edge is.
    edge: f32,
    /// The side's middle and half length, along `along`.
    middle: f32,
    half: f32,
}

impl Table {
    /// `id`'s box as a table, its top at `top`. `None` when it's turned
    /// off level or smaller than [`TABLE_MIN`].
    fn of(world: &World, id: InstanceId, top: f32) -> Option<Table> {
        let pose = Pose::of(world.get(id)?)?;
        if (pose.rotation * Vec3::Y).y < 0.95 {
            return None;
        }
        let axes = [Vec3::X, Vec3::Z].map(|axis| (pose.rotation * axis).with_y(0.0).normalize());
        let half = [pose.size.x / 2.0, pose.size.z / 2.0];
        (half[0].min(half[1]) * 2.0 >= TABLE_MIN).then_some(Table {
            id,
            middle: pose.position,
            axes,
            half,
            top,
        })
    }

    /// The side `point` is outside of, or nearest to.
    fn side_toward(&self, point: Vec3) -> Side {
        let from = (point - self.middle).with_y(0.0);
        let outside = [0, 1].map(|i| from.dot(self.axes[i]).abs() - self.half[i]);
        let (i, j) = if outside[0] >= outside[1] {
            (0, 1)
        } else {
            (1, 0)
        };
        let out = self.axes[i] * from.dot(self.axes[i]).signum();
        Side {
            out,
            along: self.axes[j],
            edge: self.middle.dot(out) + self.half[i],
            middle: self.middle.dot(self.axes[j]),
            half: self.half[j],
        }
    }

    /// The table's long side, level.
    fn long_axis(&self) -> (Vec3, Vec3) {
        if self.half[0] >= self.half[1] {
            (self.axes[0], self.axes[1])
        } else {
            (self.axes[1], self.axes[0])
        }
    }

    /// The floor's top under `side`'s edge, just outside it.
    fn floor(&self, world: &World, assets: &Assets, side: &Side, own: &[InstanceId]) -> f32 {
        let outside = side.out * (side.edge + 0.3 - self.middle.dot(side.out));
        let ray = axcenity_scene::Ray {
            origin: self.middle.with_y(self.top) + outside,
            direction: Vec3::NEG_Y,
        };
        axcenity_scene::pick_drawn(world, assets, ray, |id, _| {
            !own.contains(&id) && id != self.id && grid_holds(world, Some(id))
        })
        .map_or(self.top - 2.2, |hit| ray.at(hit.distance).y)
    }

    /// Whether it stands at a table's height over `floor` and is open
    /// under `side` at `along` (or a little to either side of it): not a
    /// counter, a sideboard or a chest.
    fn is_open(
        &self,
        world: &World,
        assets: &Assets,
        side: &Side,
        along: f32,
        floor: f32,
        own: &[InstanceId],
    ) -> bool {
        let height = self.top - floor;
        if !(TABLE_LOW..=TABLE_HIGH).contains(&height) {
            return false;
        }
        let start = 0.5;
        [0.0, -0.4, 0.4].into_iter().any(|aside| {
            let at = (along + aside).clamp(side.middle - side.half, side.middle + side.half);
            let level = side.out * (side.edge + start) + side.along * at;
            let ray = axcenity_scene::Ray {
                origin: Vec3::new(level.x, floor + height * 0.45, level.z),
                direction: -side.out,
            };
            axcenity_scene::pick_drawn(world, assets, ray, |id, _| {
                !own.contains(&id) && !grid_holds(world, Some(id))
            })
            .is_none_or(|hit| hit.distance >= start + OPEN_DEEP)
        })
    }
}

/// A piece put down on a floor or a top goes to the table there, if
/// there's one: a chair beside it turns to it and tucks in; a setting on
/// it faces out over its nearest edge, or a runner lies down its middle.
/// `front` is the piece's `FrontTurn`, `turn` more from `,` and `.`. False
/// when there's no table, when it's left as it is.
pub(super) fn at_table(
    world: &World,
    assets: &Assets,
    body: &mut Body,
    support: Option<InstanceId>,
    front: f32,
    turn: f32,
) -> bool {
    match support {
        Some(support) if !grid_holds(world, Some(support)) => {
            on_table(world, assets, body, front, turn)
        }
        _ => chair_to_table(world, assets, body, front, turn),
    }
}

/// What a ray looking for a table stops at: not `body`, a floor, a wall or
/// anything smaller than a table (a runner or a plate on it).
fn could_be_table(world: &World, body: &Body, id: InstanceId, instance: &Instance) -> bool {
    !body.own.contains(&id)
        && !grid_holds(world, Some(id))
        && !is_wall(world, id, instance)
        && Pose::of(instance).is_some_and(|pose| {
            let reach = world_reach(&pose);
            reach.x.min(reach.z) * 2.0 >= TABLE_MIN
        })
}

/// The table `body` stands on, through a runner or a mat under it.
fn table_under(world: &World, assets: &Assets, body: &Body) -> Option<Table> {
    let (min, max) = body.bounds();
    let middle = (min + max) / 2.0;
    let ray = axcenity_scene::Ray {
        origin: Vec3::new(middle.x, min.y + 0.05, middle.z),
        direction: Vec3::NEG_Y,
    };
    let hit = axcenity_scene::pick_drawn(world, assets, ray, |id, instance| {
        could_be_table(world, body, id, instance)
    })?;
    (hit.normal.y > 0.9).then_some(())?;
    Table::of(world, hit.part, ray.at(hit.distance).y)
}

/// The nearest table round `body` standing on a floor: rays straight down
/// from above it, at its middle, then in rings further out, to [`NEAR`]
/// past its own half size.
fn table_beside(world: &World, assets: &Assets, body: &Body) -> Option<Table> {
    let (min, max) = body.bounds();
    let middle = (min + max) / 2.0;
    let half = (max.x - min.x).max(max.z - min.z) / 2.0;
    let rings = [0.0, half * 0.5, half, half + 0.5, half + 1.0, half + NEAR];
    for distance in rings {
        let steps = if distance == 0.0 { 1 } else { DIRECTIONS };
        let found = (0..steps)
            .filter_map(|step| {
                let angle = step as f32 / DIRECTIONS as f32 * std::f32::consts::TAU;
                let ray = axcenity_scene::Ray {
                    origin: Vec3::new(
                        middle.x + angle.cos() * distance,
                        max.y + 0.05,
                        middle.z + angle.sin() * distance,
                    ),
                    direction: Vec3::NEG_Y,
                };
                let hit = axcenity_scene::pick_drawn(world, assets, ray, |id, instance| {
                    could_be_table(world, body, id, instance)
                })?;
                (hit.normal.y > 0.9).then(|| (hit.part, ray.at(hit.distance).y))
            })
            .find_map(|(id, top)| Table::of(world, id, top));
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Whether `body` is the size of a chair at `table`.
fn is_chair(body: &Body, table: &Table) -> bool {
    let (min, max) = body.bounds();
    let height = max.y - min.y;
    (max.x - min.x).max(max.z - min.z) <= CHAIR_WIDE
        && height <= CHAIR_TALL
        && max.y > table.top + 0.2
}

/// `body` on a floor beside a table turns its front to the table's
/// nearest side and goes [`TUCK`] in under its edge, within that side.
fn chair_to_table(world: &World, assets: &Assets, body: &mut Body, front: f32, turn: f32) -> bool {
    let Some(table) = table_beside(world, assets, body) else {
        return false;
    };
    if !is_chair(body, &table) {
        return false;
    }
    let (min, max) = body.bounds();
    let middle = (min + max) / 2.0;
    let side = table.side_toward(middle);
    if !table.is_open(
        world,
        assets,
        &side,
        middle.dot(side.along),
        min.y,
        &body.own,
    ) {
        return false;
    }
    body.turn(yaw_toward(-side.out) + front - body.yaw + turn);
    let near = body.extent_along(side.out).0;
    body.shift(side.out * (side.edge - TUCK - near));
    within(body, &side, true);
    out_of_walls(world, assets, body);
    true
}

/// `body` on a table's top: low and near its edge, it faces out over it,
/// [`INSET`] in; long as half the table, it lies down its middle.
fn on_table(world: &World, assets: &Assets, body: &mut Body, front: f32, turn: f32) -> bool {
    let (min, max) = body.bounds();
    let Some(table) = table_under(world, assets, body) else {
        return false;
    };
    let middle = (min + max) / 2.0;
    let side = table.side_toward(middle);
    let floor = table.floor(world, assets, &side, &body.own);
    if !table.is_open(
        world,
        assets,
        &side,
        middle.dot(side.along),
        floor,
        &body.own,
    ) {
        return false;
    }
    let (long, across) = table.long_axis();
    let long_half = table.half[0].max(table.half[1]);
    let (wide, narrow) = {
        let (a, b) = ((max.x - min.x), (max.z - min.z));
        (a.max(b), a.min(b))
    };
    if wide >= narrow * 2.0 && wide >= long_half {
        // A runner: along the table, down its middle.
        body.turn(yaw_toward(long) + front - body.yaw + turn);
        let (low, high) = body.extent_along(long);
        let (side_low, side_high) = body.extent_along(across);
        if high - low < side_high - side_low {
            body.turn(std::f32::consts::FRAC_PI_2);
        }
        let (low, high) = body.extent_along(across);
        body.shift(across * (table.middle.dot(across) - (low + high) / 2.0));
        return true;
    }
    let gap = side.edge - body.extent_along(side.out).1;
    let outer_half =
        side.edge - middle.dot(side.out) <= (side.edge - table.middle.dot(side.out)) / 2.0;
    if max.y - min.y > SETTING_LOW || gap > EDGE_REACH || !outer_half {
        return false;
    }
    body.turn(yaw_toward(side.out) + front - body.yaw + turn);
    let far = body.extent_along(side.out).1;
    body.shift(side.out * (side.edge - INSET - far));
    within(body, &side, false);
    true
}

/// Keeps `body` within `side`'s length; a chair at a side too short for
/// two of it goes to its middle (the end of a table).
fn within(body: &mut Body, side: &Side, middle_if_short: bool) {
    let (low, high) = body.extent_along(side.along);
    if middle_if_short && side.half * 2.0 < (high - low) * 2.0 {
        body.shift(side.along * (side.middle - (low + high) / 2.0));
        return;
    }
    let by = (side.middle - side.half - low).max(0.0) + (side.middle + side.half - high).min(0.0);
    body.shift(side.along * by);
}
