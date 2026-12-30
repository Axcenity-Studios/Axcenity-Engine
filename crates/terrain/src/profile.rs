//! A road's or a railway's height line over the ground: as near the ground
//! as it can lie, never climbing steeper than the kind allows, with its
//! crests and sags rounded, and the earth to cut and fill under it.
//!
//! [`profile`] reads the ground along a drawn line (world X, Z) and gives
//! the heights to lay it at (Paul, 2026-12-30: drawing roads and tracks,
//! "it should allow for adjusting the terrain in the process"). Where the
//! ground is gentle enough the line follows it, only rounded; where it is
//! too steep the line runs at the steepest it may, with the earth cut out
//! of the high ground and filled into the low about evenly. Heights it is
//! told to keep (a leg's ends, a join, a bridge end) are kept exactly.
//! [`earthwork`] is the grading that lays the ground to it: a strip the
//! road's width at those heights with sloped sides back to the land
//! (`grade::plan_with`), which `grade::write` applies and a TerrainGhost
//! previews. Neither changes anything by itself.

use axcenity_core::TerrainData;
use glam::{Vec2, Vec3};

use crate::Placement;
use crate::grade::{GradePlan, Sides, plan_with};

/// Units between the stations a profile is worked out at, at most (finer
/// on a terrain with finer samples).
pub const STATION: f32 = 1.0;
/// The shortest vertical curve, in units, a profile asking for none gets,
/// and the longest (the default is `CURVE_PER_GRADE` over the steepest,
/// so a railway's line, allowed less, rounds over longer).
pub const SHORTEST_CURVE: f32 = 12.0;
pub const LONGEST_CURVE: f32 = 80.0;
/// Units of vertical curve per unit of its steepest grade by default: 20
/// on a road allowed 10%, 80 on a railway allowed 2% (by the
/// `LONGEST_CURVE`), about the lengths real ones round a change of grade
/// over at their speeds.
pub const CURVE_PER_GRADE: f32 = 2.0;
/// The most a fixed height may lie off its station's neighbours' line for
/// the profile to still count as through it.
const KEPT: f32 = 1e-3;

/// What to work a profile out for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProfileAsk {
    /// The drawn line (world X, Z), at any spacing.
    pub line: Vec<Vec2>,
    /// The steepest it may climb or fall, rise over run (0.1 is 10%).
    pub steepest: f32,
    /// Heights it must keep exactly: distance along `line` and world Y (a
    /// leg's ends, a join, a bridge end). None keeps neither end: then the
    /// line starts and ends where the profile finds best.
    pub fixed: Vec<(f32, f32)>,
    /// The shortest vertical curve, in units: how far a crest or sag is
    /// rounded over. 0 for the default by `steepest` ([`curve_for`]).
    pub smoothest: f32,
}

/// A height line along a drawn line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    /// The drawn line (world X, Z) it was worked out for.
    pub line: Vec<Vec2>,
    /// Each station's distance along the line, from 0, rising.
    pub along: Vec<f32>,
    /// The height (world Y) at each station.
    pub heights: Vec<f32>,
    /// The ground's height (world Y) at each station, as it was.
    pub ground: Vec<f32>,
    /// The steepest it climbs or falls anywhere, rise over run: no more
    /// than asked unless two fixed heights are too steep between them.
    pub steepest: f32,
    /// The most units it lies under the ground anywhere along it.
    pub deepest_cut: f32,
    /// The most units it lies over the ground anywhere along it.
    pub highest_fill: f32,
}

impl Profile {
    /// Its height (world Y) `along` units along the line, between
    /// stations straight, held at the ends.
    pub fn height_at(&self, along: f32) -> f32 {
        interpolate(&self.along, &self.heights, along)
    }

    /// The drawn line's own points at its heights (world X, Y, Z).
    pub fn points(&self) -> Vec<Vec3> {
        let mut along = 0.0;
        let mut out = Vec::with_capacity(self.line.len());
        for (i, &p) in self.line.iter().enumerate() {
            if i > 0 {
                along += p.distance(self.line[i - 1]);
            }
            out.push(Vec3::new(p.x, self.height_at(along), p.y));
        }
        out
    }

    /// Its stations as a line (world X, Y, Z).
    pub fn stations(&self) -> Vec<Vec3> {
        self.along
            .iter()
            .zip(&self.heights)
            .map(|(&along, &y)| {
                let xz = point_along(&self.line, along);
                Vec3::new(xz.x, y, xz.y)
            })
            .collect()
    }

    /// Whether it climbs no steeper than `steepest` anywhere.
    pub fn within(&self, steepest: f32) -> bool {
        self.steepest <= steepest + 1e-4
    }
}

/// The vertical curve a line allowed `steepest` gets by default.
pub fn curve_for(steepest: f32) -> f32 {
    if steepest > 0.0 && steepest.is_finite() {
        (CURVE_PER_GRADE / steepest).clamp(SHORTEST_CURVE, LONGEST_CURVE)
    } else {
        SHORTEST_CURVE
    }
}

/// The height line for `ask` over `data` (placed by `placement`): see the
/// module. Empty for a line under two points long or with no ground under
/// it at all; where it runs off the terrain the ground is held at the last
/// height found.
pub fn profile(data: &TerrainData, placement: &Placement, ask: &ProfileAsk) -> Profile {
    let length: f32 = ask.line.windows(2).map(|w| w[0].distance(w[1])).sum();
    if ask.line.len() < 2 || length <= 1e-3 {
        return Profile::default();
    }
    let cell = placement.cell_size(data);
    let step = STATION.min(cell.x.abs().min(cell.y.abs())).max(0.05);
    let along = stations(length, step, &ask.fixed);
    let Some(ground) = ground_along(data, placement, &ask.line, &along) else {
        return Profile::default();
    };
    let steepest = if ask.steepest.is_finite() {
        ask.steepest.max(0.0)
    } else {
        f32::INFINITY
    };
    let fixed: Vec<(usize, f32)> = ask
        .fixed
        .iter()
        .filter(|(at, y)| at.is_finite() && y.is_finite())
        .map(|&(at, y)| (nearest_station(&along, at), y))
        .collect();
    let (low, high) = fixed_bounds(&along, &fixed, steepest);
    // As near the ground as it can lie (the least squares of its height
    // off it) climbing no steeper than allowed, through its fixed heights.
    let mut heights = nearest_within(&along, &ground, steepest, &low, &high);
    keep_between(&mut heights, &low, &high);
    // Rounded over its vertical curves: a mean of a line no steeper than
    // allowed is no steeper either. Kept through its fixed heights after.
    let curve = if ask.smoothest > 0.0 {
        ask.smoothest
    } else {
        curve_for(steepest)
    };
    let half = ((curve * 0.25) / step).round() as usize;
    for _ in 0..2 {
        heights = box_mean(&heights, half);
    }
    keep_between(&mut heights, &low, &high);
    let reached = along
        .windows(2)
        .zip(heights.windows(2))
        .map(|(s, h)| (h[1] - h[0]).abs() / (s[1] - s[0]).max(1e-6))
        .fold(0.0, f32::max);
    let (mut cut, mut fill) = (0.0f32, 0.0f32);
    for (h, g) in heights.iter().zip(&ground) {
        cut = cut.max(g - h);
        fill = fill.max(h - g);
    }
    Profile {
        line: ask.line.clone(),
        along,
        heights,
        ground,
        steepest: reached,
        deepest_cut: cut,
        highest_fill: fill,
    }
}

/// The grading that lays the ground to `profile`: a strip `width` units
/// across along it at its heights, its sides sloping back to the land as
/// `sides` says (their reach, `Sides::reach`, at most), with nothing
/// changed further out. A preview until `grade::write` applies it.
pub fn earthwork(
    data: &TerrainData,
    placement: &Placement,
    profile: &Profile,
    width: f32,
    sides: Sides,
) -> GradePlan {
    let line = profile.stations();
    if line.len() < 2 {
        return GradePlan::default();
    }
    let half = width.max(0.0) * 0.5;
    let reach = sides.reach(placement);
    let index = Segments::new(&line, half + reach);
    let first = Vec2::new(line[0].x, line[0].z);
    let (min, max) = line.iter().fold((first, first), |(min, max), p| {
        let p = Vec2::new(p.x, p.z);
        (min.min(p), max.max(p))
    });
    let bounds = (min - Vec2::splat(half), max + Vec2::splat(half));
    plan_with(data, placement, reach, bounds, |at| {
        let (away, y) = index.nearest(&line, at)?;
        let past = (away - half).max(0.0);
        (past <= reach).then_some((past, y, sides))
    })
}

/// Stations every `step` (or a little less, evenly) from 0 to `length`,
/// with one at each fixed distance.
fn stations(length: f32, step: f32, fixed: &[(f32, f32)]) -> Vec<f32> {
    let count = (length / step).ceil().max(1.0) as usize;
    let mut along: Vec<f32> = (0..=count)
        .map(|i| length * i as f32 / count as f32)
        .collect();
    for &(at, _) in fixed {
        if at.is_finite() {
            along.push(at.clamp(0.0, length));
        }
    }
    along.sort_by(f32::total_cmp);
    along.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    along
}

/// The ground (world Y) at each station along `line`, a missing one held
/// at its nearest found; `None` if none is found.
fn ground_along(
    data: &TerrainData,
    placement: &Placement,
    line: &[Vec2],
    along: &[f32],
) -> Option<Vec<f32>> {
    let found: Vec<Option<f32>> = along
        .iter()
        .map(|&s| {
            let p = point_along(line, s);
            placement.ground_y(data, p.x, p.y)
        })
        .collect();
    let first = found.iter().flatten().copied().next()?;
    let mut last = first;
    Some(
        found
            .iter()
            .map(|y| {
                if let Some(y) = y {
                    last = *y;
                }
                last
            })
            .collect(),
    )
}

/// The point (world X, Z) `along` units along `line`, held at its ends.
fn point_along(line: &[Vec2], along: f32) -> Vec2 {
    let mut left = along.max(0.0);
    for pair in line.windows(2) {
        let length = pair[0].distance(pair[1]);
        if left <= length {
            return pair[0].lerp(pair[1], if length > 0.0 { left / length } else { 0.0 });
        }
        left -= length;
    }
    *line.last().unwrap_or(&Vec2::ZERO)
}

/// `values` at `at` between `keys` (rising), straight, held at the ends.
fn interpolate(keys: &[f32], values: &[f32], at: f32) -> f32 {
    match keys.len() {
        0 => 0.0,
        1 => values[0],
        _ => {
            let i = keys.partition_point(|&k| k <= at).clamp(1, keys.len() - 1);
            let (a, b) = (keys[i - 1], keys[i]);
            let t = if b > a {
                ((at - a) / (b - a)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            values[i - 1] + (values[i] - values[i - 1]) * t
        }
    }
}

fn nearest_station(along: &[f32], at: f32) -> usize {
    let i = along.partition_point(|&s| s < at);
    match (i.checked_sub(1), along.get(i)) {
        (Some(before), Some(&after)) if (at - along[before]).abs() < (after - at).abs() => before,
        (Some(before), None) => before,
        _ => i.min(along.len() - 1),
    }
}

/// The lowest and highest each station may be and still reach every
/// fixed height no steeper than `steepest`; unbounded with none. Where
/// two fixed heights are too steep between them, both bounds are the
/// mean of the two.
fn fixed_bounds(along: &[f32], fixed: &[(usize, f32)], steepest: f32) -> (Vec<f32>, Vec<f32>) {
    let n = along.len();
    let mut low = vec![f32::NEG_INFINITY; n];
    let mut high = vec![f32::INFINITY; n];
    for &(i, y) in fixed {
        low[i] = low[i].max(y);
        high[i] = high[i].min(y);
    }
    if steepest.is_finite() {
        let spread = |values: &mut Vec<f32>, sign: f32| {
            for i in 1..n {
                let run = along[i] - along[i - 1];
                let from = values[i - 1] - sign * steepest * run;
                values[i] = if sign > 0.0 {
                    values[i].max(from)
                } else {
                    values[i].min(from)
                };
            }
            for i in (0..n - 1).rev() {
                let run = along[i + 1] - along[i];
                let from = values[i + 1] - sign * steepest * run;
                values[i] = if sign > 0.0 {
                    values[i].max(from)
                } else {
                    values[i].min(from)
                };
            }
        };
        spread(&mut low, 1.0);
        spread(&mut high, -1.0);
    }
    // Where two fixed heights are too steep between them, straight from
    // one to the other.
    let mut kept: Vec<(usize, f32)> = fixed.to_vec();
    kept.sort_by_key(|&(i, _)| i);
    for &(i, y) in &kept {
        (low[i], high[i]) = (y, y);
    }
    for i in 0..n {
        if low[i] > high[i] + KEPT {
            let before = kept.iter().rev().find(|&&(k, _)| k <= i);
            let after = kept.iter().find(|&&(k, _)| k >= i);
            let y = match (before, after) {
                (Some(&(a, ya)), Some(&(b, yb))) if b > a => {
                    ya + (yb - ya) * (along[i] - along[a]) / (along[b] - along[a])
                }
                (Some(&(_, y)), _) | (_, Some(&(_, y))) => y,
                _ => (low[i] + high[i]) * 0.5,
            };
            (low[i], high[i]) = (y, y);
        }
    }
    (low, high)
}

/// Sweeps [`nearest_within`] makes at most, and the change (units) in a
/// sweep under which it stops.
const MOST_SWEEPS: usize = 6000;
const SETTLED: f32 = 1e-5;

/// The heights nearest `ground` (least squares) that climb no steeper
/// than `steepest` between stations and stay between `low` and `high`:
/// Dykstra's alternating projections, onto each pair of neighbouring
/// stations' limit in turn and onto the bounds, sweeping forward and back
/// (each projection moves a pair too steep apart toward each other
/// evenly, so where the ground is too steep the line cuts the high side as
/// much as it fills the low). Where the ground is gentle enough it is the
/// ground.
fn nearest_within(
    along: &[f32],
    ground: &[f32],
    steepest: f32,
    low: &[f32],
    high: &[f32],
) -> Vec<f32> {
    let n = ground.len();
    let mut x: Vec<f32> = ground.to_vec();
    keep_between(&mut x, low, high);
    if n < 2 || !steepest.is_finite() {
        return x;
    }
    let limits: Vec<f32> = along.windows(2).map(|s| steepest * (s[1] - s[0])).collect();
    // Each set's last correction: a pair's on its two stations, the
    // bounds' on every station.
    let mut pairs = vec![(0.0f32, 0.0f32); n - 1];
    let mut bounds = vec![0.0f32; n];
    for sweep in 0..MOST_SWEEPS {
        let mut moved = 0.0f32;
        for step in 0..n - 1 {
            let k = if sweep % 2 == 0 { step } else { n - 2 - step };
            let (ci, cj) = pairs[k];
            let (yi, yj) = (x[k] + ci, x[k + 1] + cj);
            let rise = yj - yi;
            let over = (rise.abs() - limits[k]).max(0.0) * 0.5 * rise.signum();
            let (pi, pj) = (yi + over, yj - over);
            pairs[k] = (yi - pi, yj - pj);
            moved = moved.max((pi - x[k]).abs()).max((pj - x[k + 1]).abs());
            (x[k], x[k + 1]) = (pi, pj);
        }
        for i in 0..n {
            let y = x[i] + bounds[i];
            let p = y.max(low[i]).min(high[i]);
            bounds[i] = y - p;
            moved = moved.max((p - x[i]).abs());
            x[i] = p;
        }
        if moved < SETTLED {
            break;
        }
    }
    // Exactly within its limits whatever is left unsettled.
    let under = envelope(along, &x, steepest, f32::min);
    let over = envelope(along, &x, steepest, f32::max);
    let mut out: Vec<f32> = under
        .iter()
        .zip(&over)
        .map(|(a, b)| (a + b) * 0.5)
        .collect();
    keep_between(&mut out, low, high);
    out
}

/// The highest line under `ground` (`pick` f32::min) or the lowest over it
/// (f32::max) that climbs no steeper than `steepest`.
fn envelope(along: &[f32], ground: &[f32], steepest: f32, pick: fn(f32, f32) -> f32) -> Vec<f32> {
    let mut out = ground.to_vec();
    if !steepest.is_finite() {
        return out;
    }
    let toward = |from: f32, run: f32| {
        if pick(1.0, 2.0) == 1.0 {
            from + steepest * run
        } else {
            from - steepest * run
        }
    };
    for i in 1..out.len() {
        let next = toward(out[i - 1], along[i] - along[i - 1]);
        out[i] = pick(out[i], next);
    }
    for i in (0..out.len().saturating_sub(1)).rev() {
        let next = toward(out[i + 1], along[i + 1] - along[i]);
        out[i] = pick(out[i], next);
    }
    out
}

fn keep_between(heights: &mut [f32], low: &[f32], high: &[f32]) {
    for ((h, &lo), &hi) in heights.iter_mut().zip(low).zip(high) {
        *h = h.max(lo).min(hi);
    }
}

/// Each value the mean of those within `half` of it, past the ends going
/// on as they head (mirrored about the end value), so a steady grade stays
/// as it is up to its ends.
fn box_mean(values: &[f32], half: usize) -> Vec<f32> {
    if half == 0 || values.len() < 3 {
        return values.to_vec();
    }
    let n = values.len() as isize;
    let at = |i: isize| {
        if i < 0 {
            2.0 * values[0] - values[(-i).min(n - 1) as usize]
        } else if i >= n {
            2.0 * values[(n - 1) as usize] - values[(2 * (n - 1) - i).max(0) as usize]
        } else {
            values[i as usize]
        }
    };
    let width = (2 * half + 1) as f32;
    let mut sum: f32 = (-(half as isize)..=half as isize).map(at).sum();
    let mut out = Vec::with_capacity(values.len());
    for i in 0..n {
        out.push(sum / width);
        sum += at(i + half as isize + 1) - at(i - half as isize);
    }
    out
}

/// A line's segments bucketed by where they lie, so the nearest is found
/// without looking at every one.
struct Segments {
    origin: Vec2,
    size: f32,
    columns: usize,
    rows: usize,
    buckets: Vec<Vec<u32>>,
}

impl Segments {
    /// `line`'s segments, each in the buckets within `reach` of it.
    fn new(line: &[Vec3], reach: f32) -> Segments {
        let flat: Vec<Vec2> = line.iter().map(|p| Vec2::new(p.x, p.z)).collect();
        let (min, max) = flat.iter().fold((flat[0], flat[0]), |(min, max), &p| {
            (min.min(p), max.max(p))
        });
        let size = (reach.max(1.0) * 0.5).max(4.0);
        let origin = min - Vec2::splat(reach + size);
        let span = max + Vec2::splat(reach + size) - origin;
        let columns = ((span.x / size).ceil() as usize).max(1);
        let rows = ((span.y / size).ceil() as usize).max(1);
        let mut buckets = vec![Vec::new(); columns * rows];
        for (i, pair) in flat.windows(2).enumerate() {
            let lo = (pair[0].min(pair[1]) - Vec2::splat(reach) - origin) / size;
            let hi = (pair[0].max(pair[1]) + Vec2::splat(reach) - origin) / size;
            let (x0, z0) = (
                lo.x.floor().max(0.0) as usize,
                lo.y.floor().max(0.0) as usize,
            );
            let (x1, z1) = (
                (hi.x.floor() as usize).min(columns - 1),
                (hi.y.floor() as usize).min(rows - 1),
            );
            for z in z0..=z1 {
                for x in x0..=x1 {
                    buckets[z * columns + x].push(i as u32);
                }
            }
        }
        Segments {
            origin,
            size,
            columns,
            rows,
            buckets,
        }
    }

    /// How far `at` is from `line` seen from above and the line's height
    /// at its nearest point, among the segments within reach.
    fn nearest(&self, line: &[Vec3], at: Vec2) -> Option<(f32, f32)> {
        let cell = (at - self.origin) / self.size;
        if cell.x < 0.0 || cell.y < 0.0 {
            return None;
        }
        let (x, z) = (cell.x as usize, cell.y as usize);
        if x >= self.columns || z >= self.rows {
            return None;
        }
        self.buckets[z * self.columns + x]
            .iter()
            .map(|&i| {
                let (a, b) = (line[i as usize], line[i as usize + 1]);
                let (fa, fb) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
                let ab = fb - fa;
                let t = if ab.length_squared() > 1e-12 {
                    ((at - fa).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                ((fa + ab * t).distance(at), a.y + (b.y - a.y) * t)
            })
            .min_by(|p, q| p.0.total_cmp(&q.0))
    }
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
