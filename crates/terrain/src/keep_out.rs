//! What painted plants keep out of: the boxes of anchored, colliding parts
//! such as a house's walls, floor and roof, a fence or a placed rock (Paul's
//! Overgrown Street room, 2026-12-25: a painted oak grew inside a house and
//! two more pushed their branches in through its walls).
//!
//! A plant keeps out of a box when it would stand in it or grow into it:
//! its stems (the lower part of its height, a quarter of its width
//! across) and its crown (the rest, its whole width) are each an upright
//! column tested against the box. A tree's crown can spread over a low
//! fence, but not through a house's walls; a fern's fronds don't reach
//! through a wall it stands against. A plant of unknown size is a column
//! [`CLEARANCE`] units high with no width, as scatter rules' `AvoidParts`
//! test their spots (procedural's `obstacles`, which share [`PartBox`]).

use axcenity_core::FoliageSource;
use glam::{Quat, Vec2, Vec3};

/// Units above the ground a part has to be entirely to let plants of
/// unknown size grow under it.
pub const CLEARANCE: f32 = 12.0;

/// Units below the ground a plant's column starts, so a floor laid flush
/// with the ground (its top level with it, give or take rounding in the
/// saved heights) still keeps plants off.
pub const BELOW: f32 = 1.0;

/// The share of a plant's height that is its stems, below its crown.
const STEMS: f32 = 0.4;
/// How much of a plant's width its stems take up.
const STEM_WIDTH: f32 = 0.25;
/// Units a plant keeps from a box past its own width.
const EDGE: f32 = 0.1;

/// A part's box: where it is, how it's turned and half its size, with its
/// box seen from above (world X and Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartBox {
    pub center: Vec3,
    pub rotation: Quat,
    pub half: Vec3,
    pub min: Vec2,
    pub max: Vec2,
}

impl PartBox {
    pub fn new(center: Vec3, rotation: Quat, half: Vec3) -> PartBox {
        let reach = (rotation * Vec3::X * half.x).abs()
            + (rotation * Vec3::Y * half.y).abs()
            + (rotation * Vec3::Z * half.z).abs();
        PartBox {
            center,
            rotation,
            half,
            min: Vec2::new(center.x - reach.x, center.z - reach.z),
            max: Vec2::new(center.x + reach.x, center.z + reach.z),
        }
    }

    /// Whether its box seen from above, grown by `margin`, overlaps the
    /// box from `min` to `max`.
    pub fn overlaps(&self, min: Vec2, max: Vec2, margin: f32) -> bool {
        self.min.x - margin <= max.x
            && self.min.y - margin <= max.y
            && self.max.x + margin >= min.x
            && self.max.y + margin >= min.y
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
}

/// What a Scatter stroke keeps its plants out of: the parts' boxes, and
/// each item's size at scale 1 (across X, up Y, across Z) where it's
/// known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeepOut {
    pub boxes: Vec<PartBox>,
    pub sizes: Vec<(FoliageSource, Vec3)>,
}

impl KeepOut {
    /// The width (units across) and height of `source` at `scale`, if its
    /// size is known.
    fn size_of(&self, source: &FoliageSource, scale: f32) -> Option<(f32, f32)> {
        self.sizes
            .iter()
            .find(|(known, _)| known == source)
            .map(|(_, size)| {
                let size = size.abs() * scale;
                (size.x.max(size.z), size.y)
            })
            .filter(|(width, height)| width.is_finite() && height.is_finite())
    }

    /// The most units any plant reaches out from its spot, for picking the
    /// boxes near a stamp.
    pub fn reach(&self, scale: f32) -> f32 {
        self.sizes
            .iter()
            .map(|(_, size)| 0.5 * size.x.abs().max(size.z.abs()) * scale)
            .filter(|reach| reach.is_finite())
            .fold(0.0, f32::max)
            + EDGE
    }

    /// The boxes of `boxes` within `margin` of the box from `min` to `max`
    /// seen from above.
    pub fn near(&self, min: Vec2, max: Vec2, margin: f32) -> Vec<&PartBox> {
        self.boxes
            .iter()
            .filter(|part| part.overlaps(min, max, margin))
            .collect()
    }

    /// Whether `source` at `scale`, standing at world `at` (X, Z) on
    /// ground at world Y `ground`, would stand in or grow into one of
    /// `boxes`.
    pub fn blocks(
        &self,
        boxes: &[&PartBox],
        (source, scale): (&FoliageSource, f32),
        at: Vec2,
        ground: f32,
    ) -> bool {
        if boxes.is_empty() {
            return false;
        }
        let low = ground - BELOW;
        match self.size_of(source, scale) {
            Some((width, height)) => {
                let height = height.max(0.05);
                let stems = ground + height * STEMS;
                let crown = (ground + height).max(stems);
                boxes.iter().any(|part| {
                    part.covers(at, (low, stems), 0.5 * width * STEM_WIDTH + EDGE)
                        || part.covers(at, (stems, crown), 0.5 * width + EDGE)
                })
            }
            None => boxes
                .iter()
                .any(|part| part.covers(at, (low, ground + CLEARANCE), EDGE)),
        }
    }
}
