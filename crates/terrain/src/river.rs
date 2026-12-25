//! Rivers: a channel carved along a line, with painted water that falls
//! steadily downstream.
//!
//! A [`River`] is a line seen from above (world X, Z), a width and a
//! depth. The water's surface follows the ground along the line, a little
//! below its banks ([`BANK`]), but never rises downstream: where the
//! ground climbs, the channel cuts through it, so the water always runs
//! one way. The surface is eased along the line so it slopes rather than
//! stepping from pool to pool. Across, the bed is a smooth hollow, deepest
//! in the middle, and outside the channel the banks slope back to the land
//! as a grade's sides do ([`grade::Sides`], 1 in 3 by default), cutting
//! into high ground and building up a low bank where the land beside it is
//! lower than the water.
//!
//! Painted water holds one level a cell, and the water's mesh averages the
//! levels where cells meet, so a level that falls a little from cell to
//! cell draws as one sloping surface.
//!
//! [`plan`] works out the new heights and water without changing anything,
//! with the earth dug and the fall; [`write`] puts them in. Tests:
//! `river_tests.rs`.

use axcenity_core::{SampleRect, TerrainData};
use glam::{Vec2, Vec3};

use crate::Placement;
use crate::grade::{self, GradePlan, Sides};

/// The channel's width at the top of its banks, by default, in units.
pub const RIVER_WIDTH: f32 = 14.0;
/// How far the bed's middle lies below the water, by default.
pub const RIVER_DEPTH: f32 = 2.5;
/// How far the water lies below the top of its banks.
pub const BANK: f32 = 0.5;
/// Units across for each unit up the banks slope, by default: gentler than
/// a pad's sides, as a river's banks are.
pub const BANK_SLOPE: f32 = 3.0;
/// The narrowest and shallowest river, in units.
pub const NARROWEST: f32 = 2.0;
pub const SHALLOWEST: f32 = 0.25;

/// A river to carve.
#[derive(Clone, Debug, PartialEq)]
pub struct River {
    /// Its middle, seen from above (world X, Z). It runs downhill: from
    /// whichever end is higher.
    pub line: Vec<Vec2>,
    /// Units across at the top of its banks.
    pub width: f32,
    /// Units from the water down to the middle of its bed.
    pub depth: f32,
    /// How the banks slope back to the land.
    pub sides: Sides,
}

impl River {
    /// A river along `line`, at the default width and depth.
    pub fn new(line: Vec<Vec2>) -> River {
        River {
            line,
            width: RIVER_WIDTH,
            depth: RIVER_DEPTH,
            sides: Sides {
                side_slope: BANK_SLOPE,
                ..Sides::default()
            },
        }
    }

    /// Its length along the line, in units.
    pub fn length(&self) -> f32 {
        self.line
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    }
}

/// What carving a river would do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RiverPlan {
    /// The bed and banks.
    pub ground: GradePlan,
    /// New water levels: (sample index, level in the heights' 0 to 1).
    pub water: Vec<(usize, f32)>,
    /// The cells `water` changes.
    pub water_rect: SampleRect,
    /// The water's surface along the line, from its upper end down (world
    /// X, Y, Z), one point every half a cell or so.
    pub surface: Vec<Vec3>,
    /// How far the water falls from end to end, in units.
    pub fall: f32,
    /// True when it runs from the line's last point to its first.
    pub reversed: bool,
}

impl RiverPlan {
    /// Whether it changes anything.
    pub fn any(&self) -> bool {
        self.ground.any() || !self.water.is_empty()
    }

    /// The samples it changes, ground and water.
    pub fn rect(&self) -> SampleRect {
        self.ground.rect.union(self.water_rect)
    }
}

/// What carving `river` into `data` (placed by `placement`) would do,
/// without changing anything. Empty for a line under two points long, or
/// off the terrain.
pub fn plan(data: &TerrainData, placement: &Placement, river: &River) -> RiverPlan {
    let mut out = RiverPlan::default();
    let Some(surface) = surface_line(data, placement, river) else {
        return out;
    };
    out.reversed = surface.1;
    let surface = surface.0;
    let width = river.width.max(NARROWEST);
    let half = width / 2.0;
    let depth = river.depth.max(SHALLOWEST);
    let (min, max) = surface.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(min, max), p| {
            let p = Vec2::new(p.x, p.z);
            (min.min(p), max.max(p))
        },
    );
    let (min, max) = (min - half, max + half);
    out.ground = grade::plan_by(data, placement, &river.sides, (min, max), |at| {
        let (away, water) = grade::nearest_on_line(&surface, at)?;
        Some(if away <= half {
            // A smooth hollow from the top of one bank to the other.
            let across = away / half;
            (0.0, water + BANK - (depth + BANK) * (1.0 - across * across))
        } else {
            (away - half, water + BANK)
        })
    });
    // Water in every cell whose middle is inside the channel; where its bed
    // stays above the water the mesh leaves the cell out.
    let (size_x, size_z) = data.size();
    let low = placement.to_grid(data, min.x, min.y).floor();
    let high = placement.to_grid(data, max.x, max.y).ceil();
    let cells_x = size_x.saturating_sub(1);
    let cells_z = size_z.saturating_sub(1);
    let (x0, z0) = (
        (low.x.max(0.0) as usize).min(cells_x),
        (low.y.max(0.0) as usize).min(cells_z),
    );
    let (x1, z1) = (
        ((high.x + 1.0).max(0.0) as usize).min(cells_x),
        ((high.y + 1.0).max(0.0) as usize).min(cells_z),
    );
    let (mut rx0, mut rz0, mut rx1, mut rz1) = (usize::MAX, usize::MAX, 0, 0);
    for z in z0..z1 {
        for x in x0..x1 {
            let middle = placement.to_world_xz(data, Vec2::new(x as f32 + 0.5, z as f32 + 0.5));
            let Some((away, water)) = grade::nearest_on_line(&surface, middle) else {
                continue;
            };
            if away > half {
                continue;
            }
            let level = placement.height_of(water).clamp(0.0, 1.0);
            let index = z * size_x + x;
            if data.water().get(index) == Some(&level) {
                continue;
            }
            out.water.push((index, level));
            (rx0, rz0) = (rx0.min(x), rz0.min(z));
            (rx1, rz1) = (rx1.max(x + 1), rz1.max(z + 1));
        }
    }
    if !out.water.is_empty() {
        out.water_rect = SampleRect::new(rx0, rz0, rx1, rz1);
    }
    out.fall = surface.first().map_or(0.0, |p| p.y) - surface.last().map_or(0.0, |p| p.y);
    out.surface = surface;
    out
}

/// Carves `river` into `data` and returns what it did ([`plan`]'s answer).
pub fn apply(data: &mut TerrainData, placement: &Placement, river: &River) -> RiverPlan {
    let planned = plan(data, placement, river);
    write(data, &planned);
    planned
}

/// Writes `planned`'s bed, banks and water into `data`.
pub fn write(data: &mut TerrainData, planned: &RiverPlan) {
    grade::write(data, &planned.ground);
    if planned.water.is_empty() {
        return;
    }
    let water = data.water_mut_in(planned.water_rect);
    for &(index, level) in &planned.water {
        water[index] = level;
    }
}

/// The water's surface along `river`'s line from its higher end (world
/// X, Y, Z), and whether that's the line's last point; `None` for a line
/// too short or with no ground under it.
fn surface_line(
    data: &TerrainData,
    placement: &Placement,
    river: &River,
) -> Option<(Vec<Vec3>, bool)> {
    let mut line = river.line.clone();
    line.dedup_by(|a, b| a.distance(*b) < 1e-3);
    if line.len() < 2 || river.length() < NARROWEST {
        return None;
    }
    let ground = |p: Vec2| placement.ground_y(data, p.x, p.y);
    let first = ground(line[0]);
    let last = ground(line[line.len() - 1]);
    let reversed = match (first, last) {
        (Some(first), Some(last)) => last > first,
        _ => false,
    };
    if reversed {
        line.reverse();
    }
    // Points every half a cell along the line, at the ground there.
    let step = (placement.cell_size(data).min_element() / 2.0).max(0.1);
    let mut points: Vec<(Vec2, Option<f32>)> = Vec::new();
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let steps = (a.distance(b) / step).ceil().max(1.0) as usize;
        for i in 0..steps {
            let p = a.lerp(b, i as f32 / steps as f32);
            points.push((p, ground(p)));
        }
    }
    let end = line[line.len() - 1];
    points.push((end, ground(end)));
    // Off the terrain the water keeps the last level it had.
    let start = points.iter().find_map(|p| p.1)?;
    let mut lowest = start;
    let banks: Vec<f32> = points
        .iter()
        .map(|&(_, y)| {
            lowest = lowest.min(y.unwrap_or(lowest));
            lowest
        })
        .collect();
    // Eased over about the river's width, which keeps it falling (an
    // average of a falling line falls), and never above its banks.
    let ease = ((river.width.max(NARROWEST) / step) as usize).max(1);
    let n = banks.len();
    let mut sums = vec![0.0f64; n + 1];
    for (i, &y) in banks.iter().enumerate() {
        sums[i + 1] = sums[i] + y as f64;
    }
    let surface = points
        .iter()
        .enumerate()
        .map(|(i, &(p, _))| {
            let (from, to) = (i.saturating_sub(ease), (i + ease + 1).min(n));
            // Past the ends the line goes on level, so the ends ease too.
            let before = ease.saturating_sub(i) as f64 * banks[0] as f64;
            let after = (i + ease + 1).saturating_sub(n) as f64 * banks[n - 1] as f64;
            let eased = ((sums[to] - sums[from] + before + after) / (2 * ease + 1) as f64) as f32;
            Vec3::new(p.x, eased.min(banks[i]) - BANK, p.y)
        })
        .collect();
    Some((surface, reversed))
}

#[cfg(test)]
#[path = "river_tests.rs"]
mod tests;
