//! What scatter rules keep off besides paths (procedural worlds PW5):
//! anchored, colliding parts standing on or near the ground, such as a
//! house's walls and floor, a placed rock model or a fence; not a
//! character's, which its controller anchors but which walk about. A rule with
//! `AvoidParts` places nothing whose spot is under such a part (grown by
//! its `PartMargin`) or that would grow into one.
//!
//! [`Obstacles`] keeps the Workspace's parts between frames: the list of
//! BaseParts is read again only when the Workspace's structure changes, and
//! a part's box only when its revision does, so an unchanged world costs a
//! pass over the parts' revisions.

use std::collections::{HashMap, HashSet};

use axcenity_core::{Instance, InstanceId, Value, World};
use glam::{Quat, Vec2, Vec3};

use crate::rotation_from_orientation;
use crate::terrain_scatter::fnv;

/// Units above the ground a part has to be entirely to let plants grow
/// under it: a part whose bottom is lower than this over a spot keeps
/// plants off it.
pub const CLEARANCE: f32 = 12.0;

/// Units below the ground the column starts, so a floor laid flush with
/// the ground (its top level with it, give or take rounding in the saved
/// heights) still keeps plants off.
pub const BELOW: f32 = 1.0;

/// One anchored, colliding part's box.
#[derive(Clone, Debug, PartialEq)]
pub struct Obstacle {
    pub center: Vec3,
    pub rotation: Quat,
    pub half: Vec3,
    /// Its box seen from above (world X and Z), without a margin.
    pub min: Vec2,
    pub max: Vec2,
    /// Of its place, turn and size, to tell when it changed.
    pub hash: u64,
}

impl Obstacle {
    /// The box of an anchored, colliding BasePart, or `None` for anything
    /// else.
    pub fn of(instance: &Instance) -> Option<Obstacle> {
        if instance.property("Anchored") != Some(&Value::Bool(true))
            || instance.property("CanCollide") != Some(&Value::Bool(true))
        {
            return None;
        }
        Obstacle::part_box(instance)
    }

    /// Any BasePart's box, anchored or not.
    pub fn part_box(instance: &Instance) -> Option<Obstacle> {
        if !instance.class().is_base_part() {
            return None;
        }
        let vector = |name| {
            let v = instance.property(name).and_then(Value::as_vector3)?;
            let v = Vec3::new(v.x, v.y, v.z);
            v.is_finite().then_some(v)
        };
        let center = vector("Position")?;
        let rotation = rotation_from_orientation(vector("Orientation").unwrap_or(Vec3::ZERO));
        let half = vector("Size")?.abs() / 2.0;
        // The box's corners seen from above.
        let reach = (rotation * Vec3::X * half.x).abs()
            + (rotation * Vec3::Y * half.y).abs()
            + (rotation * Vec3::Z * half.z).abs();
        let bits: Vec<u8> = [center, half]
            .iter()
            .flat_map(|v| v.to_array())
            .chain(rotation.to_array())
            .flat_map(|f| f.to_bits().to_le_bytes())
            .collect();
        Some(Obstacle {
            center,
            rotation,
            half,
            min: Vec2::new(center.x - reach.x, center.z - reach.z),
            max: Vec2::new(center.x + reach.x, center.z + reach.z),
            hash: fnv(&bits),
        })
    }

    /// The height of the box's top under world `at` (X, Z) seen from
    /// world Y `from` straight down, if the box is under there (wholly
    /// below `from`: a box `from` is inside isn't under it).
    pub fn top_under(&self, at: Vec2, from: f32) -> Option<f32> {
        if at.x < self.min.x || at.x > self.max.x || at.y < self.min.y || at.y > self.max.y {
            return None;
        }
        // Down a ray in the box's own frame, through each pair of faces.
        let back = self.rotation.inverse();
        let start = back * (Vec3::new(at.x, from, at.y) - self.center);
        let way = back * Vec3::NEG_Y;
        let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
        for axis in 0..3 {
            let (o, d, h) = (start[axis], way[axis], self.half[axis]);
            if d.abs() < 1e-6 {
                if o.abs() > h {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-h - o) / d, (h - o) / d);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near >= 0.0 && near <= far).then_some(from - near)
    }

    /// Whether the column from [`BELOW`] units under `ground` to
    /// [`CLEARANCE`] units above it at world `at` (X, Z) passes through the
    /// box grown by `margin` units across (not up or down).
    pub fn blocks(&self, at: Vec2, ground: f32, margin: f32) -> bool {
        self.covers(at, (ground - BELOW, ground + CLEARANCE), margin)
    }

    /// Whether the upright column at world `at` (X, Z) from world Y `low`
    /// to `high` passes through the box grown by `margin` units across
    /// (not up or down).
    pub fn covers(&self, at: Vec2, (low_y, high_y): (f32, f32), margin: f32) -> bool {
        if at.x < self.min.x - margin
            || at.y < self.min.y - margin
            || at.x > self.max.x + margin
            || at.y > self.max.y + margin
        {
            return false;
        }
        // The column in the box's own space, against the box grown
        // sideways by the margin (a slab test).
        let inverse = self.rotation.inverse();
        let from = inverse * (Vec3::new(at.x, low_y, at.y) - self.center);
        let along = inverse * Vec3::new(0.0, high_y - low_y, 0.0);
        let half = self.half + Vec3::new(margin, 0.0, margin);
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        for axis in 0..3 {
            let (start, step, size) = (from[axis], along[axis], half[axis]);
            if step.abs() < 1e-6 {
                if start.abs() > size {
                    return false;
                }
                continue;
            }
            let (a, b) = ((-size - start) / step, (size - start) / step);
            low = low.max(a.min(b));
            high = high.min(a.max(b));
            if low > high {
                return false;
            }
        }
        true
    }

    /// How far world `at` (X, Z) is from the box seen from above: 0 under
    /// it. Measured along the box's own sides as they lie seen from above
    /// (exact for an upright or turned box, near enough for a tilted one).
    pub fn distance_from_above(&self, at: Vec2) -> f32 {
        let offset = at - Vec2::new(self.center.x, self.center.z);
        let mut outside = Vec2::ZERO;
        // The box's two sides that lie most flat, as seen from above.
        let mut axes = [
            (self.rotation * Vec3::X, self.half.x),
            (self.rotation * Vec3::Y, self.half.y),
            (self.rotation * Vec3::Z, self.half.z),
        ];
        axes.sort_by(|a, b| a.0.y.abs().total_cmp(&b.0.y.abs()));
        for (index, (axis, half)) in axes.iter().take(2).enumerate() {
            let flat = Vec2::new(axis.x, axis.z);
            let length = flat.length();
            if length < 1e-6 {
                continue;
            }
            // How far the box reaches along this side seen from above,
            // with the third side's slant added.
            let (third, third_half) = (axes[2].0, axes[2].1);
            let reach =
                half * length + third_half * Vec2::new(third.x, third.z).dot(flat / length).abs();
            outside[index] = (offset.dot(flat / length).abs() - reach).max(0.0);
        }
        outside.length()
    }

    /// Its bottom (world Y): the lowest of its corners.
    pub fn bottom(&self) -> f32 {
        let reach = (self.rotation * Vec3::X * self.half.x).y.abs()
            + (self.rotation * Vec3::Y * self.half.y).y.abs()
            + (self.rotation * Vec3::Z * self.half.z).y.abs();
        self.center.y - reach
    }

    /// Whether its box seen from above, grown by `margin`, overlaps the
    /// box from `min` to `max`.
    pub fn overlaps(&self, min: Vec2, max: Vec2, margin: f32) -> bool {
        self.min.x - margin <= max.x
            && self.min.y - margin <= max.y
            && self.max.x + margin >= min.x
            && self.max.y + margin >= min.y
    }
}

/// Whether `part` belongs to a character: inside a Model that has a
/// Humanoid or a character controller. A controller anchors the parts it
/// moves (kinematic), so they read as anchored and colliding, but a
/// character walks about: kept off like a wall, the ground cover round it
/// was made again every frame it moved.
fn in_a_character(world: &World, part: InstanceId) -> bool {
    let mut at = world.get(part).and_then(|instance| instance.parent());
    while let Some(id) = at {
        let Some(instance) = world.get(id) else {
            return false;
        };
        let is_character = instance.children().iter().any(|&child| {
            world.get(child).is_some_and(|child| {
                child.class() == axcenity_core::ClassName::Humanoid
                    || child.class().is_character_controller()
            })
        });
        if is_character {
            return true;
        }
        at = instance.parent();
    }
    false
}

/// The Workspace's anchored, colliding parts, kept between frames.
#[derive(Default)]
pub struct Obstacles {
    /// Leave out parts a generator made (a floor plan's own pieces), for
    /// [`Obstacles::grounds`].
    skip_made: bool,
    /// The world and Workspace structure the part list was read for.
    read_for: Option<(u64, u64)>,
    parts: Vec<InstanceId>,
    /// Per part: the revision its box was read at, and the box.
    boxes: HashMap<InstanceId, (u64, Option<Obstacle>)>,
    list: Vec<Obstacle>,
}

impl Obstacles {
    /// The parts laid as ground (a baseplate, a slab, a deck): the
    /// anchored, colliding parts no generator made, so a floor plan's own
    /// pieces are never the ground it stands on.
    pub fn grounds() -> Obstacles {
        Obstacles {
            skip_made: true,
            ..Obstacles::default()
        }
    }

    /// The obstacles in `world`, in tree order, read again where parts
    /// changed.
    pub fn update(&mut self, world: &World) -> &[Obstacle] {
        let workspace = world.workspace();
        let key = (world.identity(), world.structure_version_of(workspace));
        let mut changed = false;
        if self.read_for != Some(key) {
            // Another world's (a copy's) parts keep their revisions but
            // may differ: read them all again.
            if self.read_for.map(|(identity, _)| identity) != Some(key.0) {
                self.boxes.clear();
            }
            self.read_for = Some(key);
            self.parts = world.all_below(workspace, |class| class.is_base_part());
            let skip_made = self.skip_made;
            self.parts.retain(|&id| {
                !axcenity_core::csg::out_of_world(world, id)
                    && !in_a_character(world, id)
                    && !(skip_made && axcenity_core::spline::generator_of(world, id).is_some())
            });
            let parts: HashSet<InstanceId> = self.parts.iter().copied().collect();
            self.boxes.retain(|id, _| parts.contains(id));
            changed = true;
        }
        for &id in &self.parts {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let revision = instance.revision();
            match self.boxes.get(&id) {
                Some((seen, _)) if *seen == revision => {}
                _ => {
                    self.boxes.insert(id, (revision, Obstacle::of(instance)));
                    changed = true;
                }
            }
        }
        if changed {
            self.list = self
                .parts
                .iter()
                .filter_map(|id| self.boxes.get(id).and_then(|(_, b)| b.clone()))
                .collect();
        }
        &self.list
    }
}
