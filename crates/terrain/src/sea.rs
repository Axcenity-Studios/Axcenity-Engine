//! A sea made where there was only land: the ground on one side of a
//! line clicked across dry land is lowered under a new water level, so a
//! coast can then be shaped along the line ([`crate::coast`]).
//!
//! The line is the clicked points joined straight, its first and last
//! parts carried on to the terrain's edges, so it cuts the terrain in
//! two. The sea goes on the smaller part (most often the side by the
//! nearer edge); when the two are within [`EVEN_SIDES`] of each other, on
//! the side whose ground lies lower; [`plan`]'s `swap` puts it on the
//! other. The water's level is [`BELOW_LAND`] under the ground along the
//! line (its middle height), and every sample on the sea's side is
//! lowered, never raised, to a floor that falls from the ground at the
//! line, as a bank [`SHORE_BANK`] units wide, to [`SHORE_DEPTH`] under the
//! water, then to [`SEA_DEPTH`] [`SEA_RUN`] units further out: a beach
//! shaped along the line afterwards meets it, and past the clicked line's
//! ends, where there's no beach, the shore is that bank, not a step down
//! (2026-12-30 review: the beach ended square against a straight wall). A hill on the sea's side
//! goes too, which the preview shows first. The floor stops at the
//! terrain's bottom.
//!
//! [`plan`] works it out without changing anything; [`grade::write`]
//! writes its `ground`. Tests: `sea_tests.rs`.

use axcenity_core::{SampleRect, TerrainData};
use glam::Vec2;

use crate::Placement;
use crate::grade::GradePlan;
use crate::river::smoothstep;

/// How far under the ground along the line the new water lies, in units:
/// a beach then slopes down to it from the land instead of building a
/// bank up over it.
pub const BELOW_LAND: f32 = 2.0;
/// How deep under the water the sea's floor is at the line.
pub const SHORE_DEPTH: f32 = 2.0;
/// How deep it is out past [`SEA_RUN`].
pub const SEA_DEPTH: f32 = 8.0;
/// How far out from the line the bank down to [`SHORE_DEPTH`] runs (about
/// 1 in 3 at its steepest).
pub const SHORE_BANK: f32 = 16.0;
/// How far out from the line the floor takes to reach [`SEA_DEPTH`].
pub const SEA_RUN: f32 = 40.0;
/// Two sides whose sizes differ by less than this share of the terrain
/// count as even, and the lower one takes the sea.
pub const EVEN_SIDES: f32 = 0.1;

/// A new sea beside a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewSea {
    /// The water's level (world Y).
    pub water: f32,
    /// True when the sea is on the line's left, walking from its first
    /// point.
    pub sea_left: bool,
    /// The ground lowered under it.
    pub ground: GradePlan,
    /// How much of the terrain is on the sea's side, 0 to 1.
    pub share: f32,
    /// The sea's side as an outline (world X, Z): the line carried on to
    /// the terrain's edges, then round its edges on the sea's side.
    pub outline: Vec<Vec2>,
}

/// The clicked points with repeats dropped.
fn cleaned(points: &[Vec2]) -> Vec<Vec2> {
    let mut line = points.to_vec();
    line.dedup_by(|a, b| a.distance(*b) < 1e-3);
    line
}

/// How far `at` is to the left of `line` (negative to its right), its
/// first and last parts carried on past its ends without end.
pub fn left_of(line: &[Vec2], at: Vec2) -> f32 {
    let n = line.len();
    let mut best: Option<(f32, f32)> = None;
    for (i, pair) in line.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let span = b - a;
        let mut t = (at - a).dot(span) / span.length_squared().max(1e-12);
        if i > 0 {
            t = t.max(0.0);
        }
        if i + 2 < n {
            t = t.min(1.0);
        }
        let point = a + span * t;
        let distance = point.distance_squared(at);
        if best.is_none_or(|(d, _)| distance < d) {
            let left = (at - point).dot(span.normalize_or_zero().perp());
            // Past a corner the nearest point is the corner itself, where
            // the side is the corner's: which of its two parts it lies on.
            best = Some((distance, left));
        }
    }
    best.map_or(0.0, |(_, left)| left)
}

/// The new sea beside the line through `points` (world X, Z) on `data`,
/// on its smaller side or, with `swap`, on the other: `None` for a line
/// under two points, under a unit long, or off the terrain.
pub fn plan(
    data: &TerrainData,
    placement: &Placement,
    points: &[Vec2],
    swap: bool,
) -> Option<NewSea> {
    let line = cleaned(points);
    let length: f32 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
    if line.len() < 2 || length < 1.0 {
        return None;
    }
    // The ground along the line, a point a unit: its middle height.
    let mut along = Vec::new();
    for pair in line.windows(2) {
        let steps = pair[0].distance(pair[1]).ceil().max(1.0) as usize;
        for s in 0..=steps {
            let p = pair[0].lerp(pair[1], s as f32 / steps as f32);
            along.extend(placement.ground_y(data, p.x, p.y));
        }
    }
    if along.is_empty() {
        return None;
    }
    along.sort_by(f32::total_cmp);
    let water = along[along.len() / 2] - BELOW_LAND;

    // Each sample's side and how far it is from the line.
    let (size_x, size_z) = data.size();
    let heights = data.heights();
    let mut lefts = Vec::with_capacity(heights.len());
    let (mut left_count, mut left_sum, mut right_sum) = (0usize, 0.0f32, 0.0f32);
    for z in 0..size_z {
        for x in 0..size_x {
            let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let left = left_of(&line, at);
            let y = placement.world_y(heights[z * size_x + x]);
            if left > 0.0 {
                left_count += 1;
                left_sum += y;
            } else {
                right_sum += y;
            }
            lefts.push(left);
        }
    }
    let count = heights.len();
    let right_count = count - left_count;
    let even = (left_count as f32 - right_count as f32).abs() < EVEN_SIDES * count as f32;
    let mean = |sum: f32, n: usize| sum / n.max(1) as f32;
    let mut sea_left = if even {
        mean(left_sum, left_count) < mean(right_sum, right_count)
    } else {
        left_count < right_count
    };
    if swap {
        sea_left = !sea_left;
    }

    // Down to the floor on the sea's side, never up.
    let mut ground = GradePlan::default();
    let (mut x0, mut z0, mut x1, mut z1) = (usize::MAX, usize::MAX, 0, 0);
    let area = {
        let cell = placement.cell_size(data);
        cell.x * cell.y
    };
    let mut sea_samples = 0usize;
    for (index, &left) in lefts.iter().enumerate() {
        let out = if sea_left { left } else { -left };
        if out <= 0.0 {
            continue;
        }
        sea_samples += 1;
        let depth = if out < SHORE_BANK {
            -BELOW_LAND + (BELOW_LAND + SHORE_DEPTH) * smoothstep(out / SHORE_BANK)
        } else {
            SHORE_DEPTH + (SEA_DEPTH - SHORE_DEPTH) * smoothstep((out - SHORE_BANK) / SEA_RUN)
        };
        let floor = placement.height_of(water - depth).max(0.0);
        let old = heights[index];
        if floor >= old {
            continue;
        }
        if placement.height_of(water - depth) < 0.0 {
            ground.out_of_range += 1;
        }
        let (x, z) = (index % size_x, index / size_x);
        x0 = x0.min(x);
        z0 = z0.min(z);
        x1 = x1.max(x + 1);
        z1 = z1.max(z + 1);
        let dug = (old - floor) * placement.size.y;
        ground.cut += dug * area;
        ground.deepest_cut = ground.deepest_cut.max(dug);
        ground.changes.push((index, floor));
    }
    if !ground.changes.is_empty() {
        ground.rect = SampleRect::new(x0, z0, x1, z1);
    }
    let outline = sea_outline(data, placement, &line, sea_left);
    Some(NewSea {
        water,
        sea_left,
        ground,
        share: sea_samples as f32 / count as f32,
        outline,
    })
}

/// Where a ray from `from` along `direction` leaves the rectangle `min` to
/// `max` (from inside it), or `None` when `from` isn't inside.
fn leaves(from: Vec2, direction: Vec2, min: Vec2, max: Vec2) -> Option<Vec2> {
    if !(from.cmpge(min).all() && from.cmple(max).all()) {
        return None;
    }
    let direction = direction.normalize_or_zero();
    let mut t = f32::INFINITY;
    for axis in 0..2 {
        let d = direction[axis];
        if d > 1e-6 {
            t = t.min((max[axis] - from[axis]) / d);
        } else if d < -1e-6 {
            t = t.min((min[axis] - from[axis]) / d);
        }
    }
    t.is_finite().then(|| from + direction * t)
}

/// The sea's side of the terrain as an outline: the line carried on to
/// the terrain's edges, then round the corners on the sea's side. Empty
/// when a point of the line is off the terrain.
fn sea_outline(
    data: &TerrainData,
    placement: &Placement,
    line: &[Vec2],
    sea_left: bool,
) -> Vec<Vec2> {
    let min = placement.to_world_xz(data, Vec2::ZERO);
    let (size_x, size_z) = data.size();
    let max = placement.to_world_xz(data, Vec2::new((size_x - 1) as f32, (size_z - 1) as f32));
    let n = line.len();
    let (Some(start), Some(end)) = (
        leaves(line[0], line[0] - line[1], min, max),
        leaves(line[n - 1], line[n - 1] - line[n - 2], min, max),
    ) else {
        return Vec::new();
    };
    let mut outline = vec![start];
    outline.extend_from_slice(line);
    outline.push(end);
    // Round the edge from `end` back to `start`, the corners in order,
    // the way that keeps to the sea's side: anticlockwise (seen from
    // above, X right and Z down) when it's on the left.
    let corners = [min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
    // How far round the edge a point on it is, 0 to 4 from `min`.
    let round = |p: Vec2| -> f32 {
        let span = max - min;
        let u = ((p - min) / span).clamp(Vec2::ZERO, Vec2::ONE);
        let on = |a: f32, b: f32| (a - b).abs() < 1e-3;
        if on(p.y, min.y) && !on(p.x, max.x) {
            u.x
        } else if on(p.x, max.x) && !on(p.y, max.y) {
            1.0 + u.y
        } else if on(p.y, max.y) && !on(p.x, min.x) {
            3.0 - u.x
        } else {
            4.0 - u.y
        }
    };
    let (from, to) = (round(end), round(start));
    // The corners passed going round one way or the other, in order.
    let passed = |forwards: bool| -> Vec<Vec2> {
        let gap = if forwards { to - from } else { from - to }.rem_euclid(4.0);
        let mut passed: Vec<(f32, Vec2)> = (0..4)
            .map(|c| {
                let c_at = c as f32;
                let away = if forwards { c_at - from } else { from - c_at }.rem_euclid(4.0);
                (away, corners[c])
            })
            .filter(|&(away, _)| away > 1e-4 && away < gap)
            .collect();
        passed.sort_by(|a, b| a.0.total_cmp(&b.0));
        passed.into_iter().map(|(_, corner)| corner).collect()
    };
    let on_sea = |p: Vec2| {
        let left = left_of(line, p);
        if sea_left { left > 0.0 } else { left < 0.0 }
    };
    // The way whose corners lie on the sea's side; with none either way
    // (both ends on one edge), the way with none.
    let (ahead, back) = (passed(true), passed(false));
    let path = match (ahead.first(), back.first()) {
        (Some(&corner), _) if on_sea(corner) => ahead,
        (_, Some(&corner)) if on_sea(corner) => back,
        (None, _) => ahead,
        _ => back,
    };
    outline.extend(path);
    outline
}

#[cfg(test)]
#[path = "sea_tests.rs"]
mod tests;
