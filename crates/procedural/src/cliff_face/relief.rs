//! A cliff's face as one rough surface (2026-12-30, after a 40 m test
//! beside the jointed blocks: the blocks read as boards in every view, the
//! surface as stone). The blocks' front, found by rays across the coast's
//! line, smoothed into ribs and bays with no deep slots, then a few
//! gullies that change width, lean and stop at ledges, sloping ledges,
//! a lean back that grows toward the top, chipped all over by flat cuts at
//! three sizes, and rolled over into the ground at the top under a ragged
//! turf. The blocks stay as what's walked on and climbed only through the
//! surface's own collision: a convex piece per patch of it.

use axcenity_assets::{ModelMaterial, Primitive};
use axcenity_terrain::coast_plants::{LipKind, LipPlant};
use axcenity_terrain::coast_rocks::{
    self, CoastRock, EDGE_STRIP, RockPlace, SOIL_OVER, STONES, SoilEdge, TOP_STONE, WET_STONE,
};
use glam::{Vec2, Vec3};

use super::{FaceModel, Gathered, LOOKS_UP, clip, hash, solid};

/// Units between the surface's columns along the cliff and, about, its
/// rows up it.
const COLUMN: f32 = 0.6;
const ROW: f32 = 0.5;
/// How far a column of the blocks' front may stand back from the
/// furthest forward within [`RECESS_REACH`] of it along the row: the
/// slots between blocks closed (straight, parallel-sided slots from the top
/// to the water were the weakest part from the sea, 2026-12-30).
const RECESS_MOST: f32 = 1.2;
const RECESS_REACH: f32 = 7.0;
/// Gullies: units between them (uneven), how deep and how wide at most.
const GULLY_APART: [f32; 2] = [14.0, 34.0];
const GULLY_DEEP: [f32; 2] = [1.0, 3.5];
const GULLY_WIDE: [f32; 2] = [1.2, 3.2];
/// Flat cuts chipping the face, at three sizes (about 3 m, 1 m and
/// 0.3 m across, stretched tall as the joints are): units across, how
/// many times as tall, and how deep the deepest goes.
const FACETS: [(f32, f32, f32); 3] = [(8.6, 2.6, 1.8), (2.9, 2.4, 0.7), (0.9, 2.0, 0.22)];
/// The rounding of the face's top into the ground: its radius (units).
const ROLL: [f32; 2] = [1.0, 2.6];
/// Units the rock picture repeats every.
const ROCK_TILE: f32 = 9.0;
/// How much further back the face leans than the blocks at its foot and
/// at its top, in degrees.
const LEAN_MORE: [f32; 2] = [1.0, 7.0];
/// Units of the cliff's length a model: each its own box to cull.
const PIECE: f32 = 48.0;
/// A collision piece's columns and rows, and how far back from the face
/// it reaches (units).
const HULL_COLUMNS: usize = 8;
const HULL_ROWS: usize = 10;
const HULL_BACK: f32 = 4.0;
/// How far back from the face the piece holding its top reaches: its box
/// keeps the grass off, and 4 units back it left a bare strip of soil
/// behind the turf (2026-12-30).
const TOP_HULL_BACK: f32 = 1.5;
/// Faces meeting at more than this (cosine: about 35 degrees) keep their
/// own normals: a hard edge between two flat cuts.
const CREASE: f32 = 0.82;

/// Smooth value noise from 0 to 1, a bump a unit.
fn noise(p: Vec2, seed: f32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let h = |x: f32, y: f32| hash(x * 1.731 + y * 7.123 + seed * 13.37);
    let a = h(i.x, i.y);
    let b = h(i.x + 1.0, i.y);
    let c = h(i.x, i.y + 1.0);
    let d = h(i.x + 1.0, i.y + 1.0);
    a + (b - a) * u.x + (c - a) * u.y + (a - b - c + d) * u.x * u.y
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How deep (units) flat cuts of `across` by `tall` times as tall, up to
/// `deep`, chip the face at `p` (along, up): the deepest of the cuts of
/// the cells round it, each a tilted plane, so the faces between are flat
/// and meet at hard ridges. (A cut is shallower away from its own cell,
/// so a far one never wins.)
fn facets(p: Vec2, across: f32, tall: f32, deep: f32, seed: f32) -> f32 {
    let cell = Vec2::new(across, across * tall);
    let base = (p / cell).floor();
    let mut most = 0.0f32;
    for dx in -1..=1 {
        for dy in -1..=1 {
            let c = base + Vec2::new(dx as f32, dy as f32);
            let h = |s: f32| hash(c.x * 1.731 + c.y * 7.123 + seed * 13.37 + s * 0.917);
            let centre = (c + Vec2::new(0.2 + 0.6 * h(1.0), 0.2 + 0.6 * h(2.0))) * cell;
            let off = (p - centre) / cell;
            let tilt = Vec2::new(h(3.0) - 0.5, h(4.0) - 0.5) * 2.0 * deep * 0.9;
            let reach = (off.length() - 0.75).max(0.0) * deep * 3.0;
            most = most.max(deep * (0.35 + 0.65 * h(5.0)) + tilt.dot(off) - reach);
        }
    }
    most
}

/// The dry stone of [`STONES`] at world `at`: broad patches drifting from
/// grey through buff and ochre to rust a step at a time (by place, not by
/// block: a colour a block read as boards side by side), crossed by
/// near-level bedding a metre or so apart that carries the far view.
pub fn patch_stone(at: Vec3) -> usize {
    // Broad patches drifting slowly along the cliff, and beds a few metres
    // deep, near level, over them: the colour changes along lines lying
    // near level (as beds do), not in blobs a quad at a time, whose
    // stepped edges read as camouflage close up.
    let along = at.x * 0.8 + at.z * 0.6;
    let bedding = noise(Vec2::new(at.y / 2.6 + along * 0.012, 7.7), 23.0);
    let drift = noise(Vec2::new(along / 60.0, at.y / 40.0), 21.0);
    // Ragged where two meet, a few quads either way, not in a stepped line.
    let ragged = (hash(at.x * 3.17 + at.y * 1.91 + at.z * 2.3) - 0.5) * 0.12;
    let warmth = 0.45 * drift + 0.55 * bedding + ragged;
    let warmth = ((warmth - 0.5) * 2.4 + 0.45).clamp(0.0, 1.0);
    TINT_BASE + ((warmth * (TINTS - 1) as f32).round() as usize).min(TINTS - 1)
}

/// How many colours the face's patches take, from a warm grey through buff
/// and ochre to a reddish ochre (`STONES`' first four, from
/// [`TINT_RANGE`]'s start to its end in even steps): a plain model has no
/// colour a corner, so each triangle is one colour, and each colour is a
/// primitive, a draw a model. Four, from the grey to the rust, stepped in
/// hard-edged blocks close up; ten cost a fifth more draws (2026-12-30).
const TINTS: usize = 6;
/// Where along `STONES`' first four the tints start and end (0 the grey,
/// 3 the rust): short of either, so neighbours are near each other.
const TINT_RANGE: [f32; 2] = [0.4, 2.4];
/// The material index of the first of them, past [`STONES`]' own.
const TINT_BASE: usize = 10;

/// Every material index the face's models use: [`STONES`]' and the tints.
pub fn rock_materials() -> impl Iterator<Item = usize> {
    (0..STONES.len()).chain(TINT_BASE..TINT_BASE + TINTS)
}

/// Tint `k`'s colour (between `STONES`' first four, along [`TINT_RANGE`]).
fn tint(k: usize) -> [f32; 3] {
    let t = TINT_RANGE[0] + (TINT_RANGE[1] - TINT_RANGE[0]) * k as f32 / (TINTS - 1) as f32;
    let i = (t.floor() as usize).min(WET_STONE - 2);
    let f = t - i as f32;
    let (a, b) = (STONES[i], STONES[i + 1]);
    [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * f)
}

/// How far along `dir` from `from` (world) the ray first enters `rock`'s
/// plain solid, or `None`.
fn enters(rock: &CoastRock, from: Vec3, dir: Vec3) -> Option<f32> {
    let turn = rock.rotation().inverse();
    let o = turn * (from - rock.middle);
    let d = turn * dir;
    let half = rock.size * 0.5;
    let mut planes: Vec<(Vec3, f32)> = vec![
        (Vec3::X, half.x),
        (-Vec3::X, half.x),
        (Vec3::Y, half.y),
        (-Vec3::Y, half.y),
        (Vec3::Z, half.z),
        (-Vec3::Z, half.z),
    ];
    planes.extend(rock.cuts.iter().map(|c| (c.normal, c.offset)));
    let (mut enter, mut exit) = (f32::MIN, f32::MAX);
    for (n, offset) in planes {
        let along = n.dot(d);
        let left = offset - n.dot(o);
        if along.abs() < 1e-6 {
            if left < 0.0 {
                return None;
            }
            continue;
        }
        let t = left / along;
        if along > 0.0 {
            exit = exit.min(t);
        } else {
            enter = enter.max(t);
        }
    }
    (enter <= exit && exit > 0.0).then_some(enter.max(0.0))
}

/// Blurs `values` (rows of columns) by a 1-2-1 kernel `passes` times along
/// each row, and `down` times down each column.
fn blur(values: &mut [Vec<f32>], passes: usize, down: usize) {
    for row in values.iter_mut() {
        for _ in 0..passes {
            let was = row.clone();
            for i in 0..row.len() {
                let l = was[i.saturating_sub(1)];
                let r = was[(i + 1).min(was.len() - 1)];
                row[i] = 0.25 * l + 0.5 * was[i] + 0.25 * r;
            }
        }
    }
    for _ in 0..down {
        let was = values.to_vec();
        for j in 0..values.len() {
            for i in 0..values[j].len() {
                let l = was[j.saturating_sub(1)][i];
                let r = was[(j + 1).min(was.len() - 1)][i];
                values[j][i] = 0.25 * l + 0.5 * was[j][i] + 0.25 * r;
            }
        }
    }
}

/// The coast's line (world X, Z), measured along: the frame the surface
/// is built in, so it follows a curving cliff.
struct Line {
    points: Vec<Vec2>,
    at: Vec<f32>,
}

impl Line {
    fn new(points: &[Vec2]) -> Option<Line> {
        let mut kept: Vec<Vec2> = Vec::new();
        for &p in points {
            if kept.last().is_none_or(|q| q.distance(p) > 0.01) {
                kept.push(p);
            }
        }
        if kept.len() < 2 {
            return None;
        }
        let mut at = vec![0.0];
        for w in kept.windows(2) {
            at.push(at[at.len() - 1] + w[0].distance(w[1]));
        }
        Some(Line { points: kept, at })
    }

    /// The point `u` along it, straight on past its ends.
    fn point(&self, u: f32) -> Vec2 {
        let n = self.points.len();
        let k = self.at.partition_point(|&a| a <= u).clamp(1, n - 1);
        let (a, b) = (self.points[k - 1], self.points[k]);
        let t = (u - self.at[k - 1]) / (self.at[k] - self.at[k - 1]).max(1e-6);
        a + (b - a) * t
    }

    /// Its way at `u`, evened over a few units.
    fn tangent(&self, u: f32) -> Vec2 {
        (self.point(u + 3.0) - self.point(u - 3.0)).normalize_or(Vec2::X)
    }

    /// How far along it the point of it nearest `p` is (straight on past
    /// its ends).
    fn project(&self, p: Vec2) -> f32 {
        let last = self.points.len() - 2;
        let mut best = (f32::MAX, 0.0);
        for k in 0..=last {
            let (a, b) = (self.points[k], self.points[k + 1]);
            let ab = b - a;
            let mut t = (p - a).dot(ab) / ab.length_squared().max(1e-9);
            if k > 0 {
                t = t.max(0.0);
            }
            if k < last {
                t = t.min(1.0);
            }
            let d = p.distance(a + ab * t);
            if d < best.0 {
                best = (d, self.at[k] + t * ab.length());
            }
        }
        best.1
    }
}

/// One run of the surface (a cliff with a gap in it has two): its world
/// corners in rows (bottom up, then back under the soil) of columns, each
/// column's distance along the line and seaward way.
struct Surface {
    us: Vec<f32>,
    outs: Vec<Vec2>,
    corners: Vec<Vec<Vec3>>,
    face_rows: usize,
}

/// Whether `rock` is drawn as part of the surface (the rest, the rubble
/// and the scree, stay blocks).
pub fn drawn_by_relief(rock: &CoastRock) -> bool {
    matches!(
        rock.place,
        RockPlace::Top | RockPlace::Lower | RockPlace::Foot | RockPlace::Slab
    )
}

fn surfaces(rocks: &[&CoastRock], line: &Line) -> Vec<Surface> {
    if rocks.is_empty() {
        return Vec::new();
    }
    // Seaward: the side the blocks face.
    let side = rocks
        .iter()
        .map(|r| {
            let u = line.project(Vec2::new(r.middle.x, r.middle.z));
            r.facing.dot(line.tangent(u).perp())
        })
        .sum::<f32>()
        .signum();
    let side = if side == 0.0 { 1.0 } else { side };
    let normal = |u: f32| line.tangent(u).perp() * side;
    let point = |u: f32, d: f32, y: f32| {
        let q = line.point(u) + normal(u) * d;
        Vec3::new(q.x, y, q.y)
    };
    let (mut foot, mut high, mut out) = (f32::MAX, f32::MIN, f32::MIN);
    let mut spans = Vec::with_capacity(rocks.len());
    for rock in rocks {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for p in solid(rock).iter().flatten() {
            let flat = Vec2::new(p.x, p.z);
            let u = line.project(flat);
            lo = lo.min(u);
            hi = hi.max(u);
            out = out.max((flat - line.point(u)).dot(normal(u)));
            foot = foot.min(p.y);
            high = high.max(p.y);
        }
        spans.push((lo, hi));
    }
    let u0 = spans.iter().map(|s| s.0).fold(f32::MAX, f32::min);
    let u1 = spans.iter().map(|s| s.1).fold(f32::MIN, f32::max);
    let start = out + 10.0;
    // The furthest seaward a ray toward the cliff meets a block.
    let hit = |u: f32, y: f32| -> Option<f32> {
        let from = point(u, start, y);
        let n = normal(u);
        let dir = -Vec3::new(n.x, 0.0, n.y);
        rocks
            .iter()
            .zip(&spans)
            .filter(|(_, s)| s.0 - 0.5 <= u && u <= s.1 + 0.5)
            .filter_map(|(rock, _)| enters(rock, from, dir).map(|t| start - t))
            .max_by(f32::total_cmp)
    };
    let columns = ((u1 - u0) / COLUMN).ceil() as usize + 1;
    let us: Vec<f32> = (0..columns).map(|i| u0 + i as f32 * COLUMN).collect();
    // Each column's top: the highest a ray finds rock, in steps of 0.2;
    // none where there's no rock (a gap between two cliffs).
    let tops: Vec<Option<f32>> = us
        .iter()
        .map(|&u| {
            let mut y = high + 0.2;
            while y > foot + 1.0 {
                if hit(u, y).is_some() {
                    return Some(y);
                }
                y -= 0.2;
            }
            None
        })
        .collect();
    // Runs of columns with rock, each a surface.
    let mut runs = Vec::new();
    let mut i = 0;
    while i < columns {
        if tops[i].is_none() {
            i += 1;
            continue;
        }
        let first = i;
        while i < columns && tops[i].is_some() {
            i += 1;
        }
        if i - first >= 4 {
            runs.push(first..i);
        }
    }
    runs.into_iter()
        .map(|run| {
            let us = us[run.clone()].to_vec();
            let mut tops: Vec<f32> = tops[run].iter().map(|t| t.unwrap_or(foot)).collect();
            {
                let mut rows = vec![tops.clone()];
                blur(&mut rows, 1, 0);
                tops = rows.remove(0);
            }
            build(&us, &tops, foot, high, &hit, &point, &normal)
        })
        .collect()
}

/// The surface over columns `us` with tops `tops`, from `foot` up to at
/// most `high`, round the blocks `hit` finds.
// Grid loops index neighbouring rows and columns together.
#[allow(clippy::needless_range_loop)]
fn build(
    us: &[f32],
    tops: &[f32],
    foot: f32,
    high: f32,
    hit: &dyn Fn(f32, f32) -> Option<f32>,
    point: &dyn Fn(f32, f32, f32) -> Vec3,
    normal: &dyn Fn(f32) -> Vec2,
) -> Surface {
    let columns = us.len();
    let (u0, u1) = (us[0], us[columns - 1]);
    let rows = ((high - foot) / ROW).ceil().max(2.0) as usize;
    // The blocks' front at each row of each column (rows evenly up each
    // column's height).
    let mut front = vec![vec![f32::NAN; columns]; rows + 1];
    for (i, &u) in us.iter().enumerate() {
        for (j, row) in front.iter_mut().enumerate() {
            let y = foot + (tops[i] - 0.05 - foot) * j as f32 / rows as f32;
            if let Some(d) = hit(u, y) {
                row[i] = d;
            }
        }
    }
    // Misses (a slot, a scree slope's place): the more forward of the
    // nearest hit each side in the row, else the row above's.
    let reach = (6.0 / COLUMN) as usize;
    for j in (0..=rows).rev() {
        for i in 0..columns {
            if front[j][i].is_nan() {
                let left = (1..=reach.min(i))
                    .map(|k| front[j][i - k])
                    .find(|d| !d.is_nan());
                let right = (1..=reach)
                    .filter(|k| i + k < columns)
                    .map(|k| front[j][i + k])
                    .find(|d| !d.is_nan());
                let near = match (left, right) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                let fallback = front
                    .get(j + 1)
                    .map(|r| r[i])
                    .filter(|d| !d.is_nan())
                    .unwrap_or(0.0);
                front[j][i] = near.unwrap_or(fallback);
            }
        }
    }
    // No deep slots between blocks: none stands back more than
    // RECESS_MOST from the most forward near it.
    let recess = (RECESS_REACH / COLUMN) as usize;
    for row in front.iter_mut() {
        let was = row.clone();
        for (i, d) in row.iter_mut().enumerate() {
            let lo = i.saturating_sub(recess);
            let hi = (i + recess).min(columns - 1);
            let most = was[lo..=hi].iter().copied().fold(f32::MIN, f32::max);
            *d = d.max(most - RECESS_MOST);
        }
    }
    // Rounded where the blocks meet: blurred along and a little up.
    blur(&mut front, 3, 2);
    let height = high - foot;
    // Sloping ledges at uneven heights, each along part of the cliff: the
    // face under one stands further out.
    let count = ((u1 - u0) / 14.0).round().max(2.0) as usize;
    let ledges: Vec<(f32, f32, f32, f32, f32)> = (0..count)
        .map(|l| {
            let r = |s: f32| hash(u0 * 0.11 + l as f32 * 5.3 + s);
            let at = foot + height * (0.25 + 0.5 * r(1.0));
            let slope = (r(2.0) - 0.5) * 0.25;
            let centre = u0 + (u1 - u0) * (l as f32 + r(3.0)) / count as f32;
            let reach = 8.0 + 14.0 * r(4.0);
            let step = 1.0 + 1.5 * r(5.0);
            (at, slope, centre, reach, step)
        })
        .collect();
    let ledge_line =
        |&(at, slope, centre, _, _): &(f32, f32, f32, f32, f32), u: f32| at + slope * (u - centre);
    // A few gullies, each changing width and depth down it, leaning, and
    // starting at the foot or a ledge and stopping well under the top.
    let mut gullies: Vec<(f32, f32, f32, f32, f32, f32)> = Vec::new();
    let mut u = u0 + 4.0 + hash(u0 * 0.37 + 1.0) * 10.0;
    while u < u1 - 4.0 {
        let r = |s: f32| hash(u * 0.913 + s);
        let deep = GULLY_DEEP[0] + (GULLY_DEEP[1] - GULLY_DEEP[0]) * r(1.0) * r(2.0);
        let wide = GULLY_WIDE[0] + (GULLY_WIDE[1] - GULLY_WIDE[0]) * r(3.0);
        let lean = (r(4.0) - 0.5) * 0.4;
        let on_ledge = ledges
            .iter()
            .filter(|l| (u - l.2).abs() < l.3 * 0.8)
            .map(|l| ledge_line(l, u))
            .next();
        let lo = match on_ledge {
            Some(at) if r(5.0) > 0.4 => at,
            _ => foot,
        };
        let hi = (lo + height * (0.3 + 0.45 * r(7.0))).min(foot + height * 0.85);
        if hi > lo + 4.0 {
            gullies.push((u, deep, wide, lean, lo, hi));
        }
        u += GULLY_APART[0] + (GULLY_APART[1] - GULLY_APART[0]) * r(8.0);
    }
    let lean = |y: f32, top: f32| -> f32 {
        // How far forward the face stands at `y` past the blocks, for
        // leaning further back: LEAN_MORE from the foot's to the top's.
        let s = ((y - foot) / (top - foot).max(1.0)).clamp(0.0, 1.0);
        let a = LEAN_MORE[0].to_radians().tan();
        let b = (LEAN_MORE[1] - LEAN_MORE[0]).to_radians().tan();
        let h = top - foot;
        // Integral of a + b s^2 from s to 1, over the height.
        h * (a * (1.0 - s) + b * (1.0 - s * s * s) / 3.0)
    };
    let mut corners = Vec::with_capacity(rows + 1 + EDGE_STRIP.len());
    let mut tops_d = vec![0.0; columns];
    for j in 0..=rows {
        let mut row = Vec::with_capacity(columns);
        for (i, &u) in us.iter().enumerate() {
            let top = tops[i] - 0.3 * noise(Vec2::new(u / 3.0, 0.0), 7.0);
            let y = foot + (top - foot) * j as f32 / rows as f32;
            let near_top = ((top - y) / 3.0).clamp(0.0, 1.0);
            let mut d = front[j][i] + lean(y, top);
            for &(g, deep, wide, slant, lo, hi) in &gullies {
                let centre = g + slant * (y - lo);
                let w = wide * (0.6 + 0.4 * noise(Vec2::new(y / 5.0, g), 9.0));
                let x = (u - centre) / w;
                if x.abs() < 1.0 {
                    let carve = 0.5 + 0.5 * (x * std::f32::consts::PI).cos();
                    let ends = smooth(lo, lo + 2.5, y) * (1.0 - smooth(hi - 3.0, hi, y));
                    let deep = deep * (0.6 + 0.4 * noise(Vec2::new(y / 7.0, g + 3.0), 10.0));
                    d -= deep * carve * ends;
                }
            }
            for ledge in &ledges {
                let (_, _, centre, reach, step) = *ledge;
                let line = ledge_line(ledge, u);
                let span = 1.0 - ((u - centre).abs() / reach).clamp(0.0, 1.0).powi(4);
                let under = 1.0 - smooth(line - 0.4, line + 0.4, y);
                d += step * under * span;
            }
            let p = Vec2::new(u, y);
            // Chipped by flat cuts (smooth bumps read as clay), less where
            // the top rolls over.
            for (k, &(across, tall, deep)) in FACETS.iter().enumerate() {
                d -= facets(p, across, tall, deep, 11.0 + k as f32) * (0.3 + 0.7 * near_top);
            }
            // Rolled over into the ground: a quarter round back at the top.
            let roll = ROLL[0] + (ROLL[1] - ROLL[0]) * noise(Vec2::new(u / 4.0, 0.5), 41.0);
            let t = ((y - (top - roll)) / roll).clamp(0.0, 1.0);
            d -= roll * (1.0 - (1.0 - t * t).sqrt());
            if j == rows {
                tops_d[i] = d;
            }
            row.push(point(u, d, y));
        }
        corners.push(row);
    }
    // Back under the soil from the top.
    for &(back, drop) in &EDGE_STRIP {
        let row = (0..columns)
            .map(|i| point(us[i], tops_d[i] - back, corners[rows][i].y - drop))
            .collect();
        corners.push(row);
    }
    Surface {
        us: us.to_vec(),
        outs: us.iter().map(|&u| normal(u)).collect(),
        corners,
        face_rows: rows,
    }
}

/// The surface's mesh, every `every`th corner of columns `cols` (a range,
/// its last included): a primitive per stone.
// Grid loops index neighbouring rows and columns together.
#[allow(clippy::needless_range_loop)]
fn mesh(
    surface: &Surface,
    water: f32,
    middle: Vec3,
    every: usize,
    cols: (usize, usize),
) -> Vec<Primitive> {
    let rows: Vec<usize> = (0..surface.corners.len())
        .filter(|j| j % every == 0 || *j == surface.face_rows || *j + 1 == surface.corners.len())
        .collect();
    let cols: Vec<usize> = (cols.0..=cols.1)
        .filter(|i| i % every == 0 || *i == cols.0 || *i == cols.1)
        .collect();
    if cols.len() < 2 {
        return Vec::new();
    }
    let at = |jj: usize, ii: usize| surface.corners[rows[jj]][cols[ii]];
    let (nr, nc) = (rows.len() - 1, cols.len() - 1);
    // Each quad's own normal (out of the face, as `(up) x (right)`).
    let normals: Vec<Vec<Vec3>> = (0..nr)
        .map(|jj| {
            (0..nc)
                .map(|ii| {
                    (at(jj + 1, ii) - at(jj, ii + 1))
                        .cross(at(jj + 1, ii + 1) - at(jj, ii))
                        .normalize_or(Vec3::Y)
                })
                .collect()
        })
        .collect();
    // A corner's normal for the quad `(jj, ii)`: the quads round it that
    // lie near the quad's own plane, together. Across a crease, each side
    // keeps its own: flat cuts meeting at a hard edge.
    let corner_normal = |jj: usize, ii: usize, cj: usize, ci: usize| {
        let own = normals[jj][ii];
        let mut sum = Vec3::ZERO;
        for qj in cj.saturating_sub(1)..=cj.min(nr - 1) {
            for qi in ci.saturating_sub(1)..=ci.min(nc - 1) {
                let n = normals[qj][qi];
                if n.dot(own) > CREASE {
                    sum += n;
                }
            }
        }
        sum.normalize_or(own)
    };
    let mut by_stone: std::collections::BTreeMap<usize, Gathered> = Default::default();
    for jj in 0..nr {
        for ii in 0..nc {
            let quad = [(jj, ii), (jj, ii + 1), (jj + 1, ii + 1), (jj + 1, ii)];
            let p: Vec<Vec3> = quad.iter().map(|&(a, b)| at(a, b)).collect();
            let n: Vec<Vec3> = quad
                .iter()
                .map(|&(a, b)| corner_normal(jj, ii, a, b))
                .collect();
            let mid = (p[0] + p[1] + p[2] + p[3]) * 0.25;
            let facing = normals[jj][ii];
            let wet_line = water + 1.0 + 0.8 * noise(Vec2::new(mid.x, mid.z) / 4.0, 5.0);
            // Split along the diagonal nearer flat, so a crease across the
            // quad stays a straight edge.
            let tris: [[usize; 3]; 2] = if n[0].dot(n[2]) >= n[1].dot(n[3]) {
                [[0, 1, 2], [0, 2, 3]]
            } else {
                [[0, 1, 3], [1, 2, 3]]
            };
            let flip = (p[1] - p[0]).cross(p[2] - p[0]).dot(facing) < 0.0;
            let level = Vec2::new(facing.x, facing.z);
            let sideways = level.length() > 0.1
                && level.normalize().dot(surface.outs[cols[ii]]).abs() < SIDEWAYS;
            for tri in tris {
                let centre = (p[tri[0]] + p[tri[1]] + p[tri[2]]) / 3.0;
                let stone = if mid.y < wet_line && rows[jj] < surface.face_rows {
                    WET_STONE
                } else if rows[jj] >= surface.face_rows {
                    // (Only the top under the soil: picked quad by quad, the
                    // upward faces were a scatter of dark squares.)
                    TOP_STONE
                } else {
                    // A triangle at a time: a quad at a time, where two
                    // colours met they stepped in squares (2026-12-30).
                    patch_stone(centre)
                };
                let g = by_stone.entry(stone).or_default();
                let first = g.positions.len() as u32;
                for &k in &tri {
                    let corner = p[k];
                    g.positions.push((corner - middle).to_array());
                    g.normals.push(n[k].to_array());
                    // Along the cliff and up it, or across a ledge's top,
                    // the same for every quad: by each corner's own normal
                    // the texture swirled in rings.
                    let (_, b) = quad[k];
                    let (u, v) = if facing.y >= LOOKS_UP {
                        (corner.x, corner.z)
                    } else if sideways {
                        // Facing along the line (where the top steps up or
                        // down): across it by how far back of its column's
                        // top each corner is, as along the line its corners
                        // hardly move (the rock's photograph ran in long
                        // streaks across it, 2026-12-30).
                        let c = cols[b];
                        let top = surface.corners[surface.face_rows][c];
                        let back =
                            Vec2::new(corner.x - top.x, corner.z - top.z).dot(surface.outs[c]);
                        (surface.us[c] + back, corner.y)
                    } else {
                        (surface.us[cols[b]], corner.y)
                    };
                    g.uvs.push([u / ROCK_TILE, v / ROCK_TILE]);
                }
                if flip {
                    g.indices.extend([first, first + 2, first + 1]);
                } else {
                    g.indices.extend([first, first + 1, first + 2]);
                }
            }
        }
    }
    by_stone
        .into_iter()
        .map(|(stone, g)| g.primitive(rock_material(stone)))
        .collect()
}

/// A few loose blocks lying on the ledges of columns `cols`, and turf
/// tufts beside them.
fn on_ledges(
    surface: &Surface,
    water: f32,
    cols: (usize, usize),
) -> (Vec<Vec<Vec3>>, Vec<LipPlant>) {
    let mut blocks = Vec::new();
    let mut plants = Vec::new();
    let rows = surface.face_rows;
    for j in 1..rows.saturating_sub(2) {
        for i in cols.0.max(1)..cols.1.min(surface.corners[j].len() - 1) {
            let p = surface.corners[j][i];
            let up = surface.corners[j + 1][i];
            // A ledge: the face over it stands well back.
            let back = Vec2::new(up.x - p.x, up.z - p.z).length();
            if back < 1.2 * (up.y - p.y).max(0.1) || p.y < water + 3.0 {
                continue;
            }
            let r = |s: f32| hash(p.x * 0.731 + p.y * 1.37 + p.z * 0.913 + s);
            if r(1.0) < 0.06 {
                let size = 0.6 + 0.9 * r(2.0);
                let half = Vec3::new(
                    size,
                    size * (0.5 + 0.4 * r(3.0)),
                    size * (0.7 + 0.5 * r(4.0)),
                ) * 0.5;
                let mut faces = super::box_faces(half);
                for c in 0..3 {
                    let n = Vec3::new(
                        r(5.0 + c as f32) - 0.5,
                        r(8.0 + c as f32) - 0.3,
                        r(11.0 + c as f32) - 0.5,
                    )
                    .normalize_or(Vec3::Y);
                    let cut = clip(&faces, n, half.length() * (0.55 + 0.3 * r(14.0 + c as f32)));
                    if cut.len() >= 4 {
                        faces = cut;
                    }
                }
                let at = (p + up) * 0.5 + Vec3::Y * (half.y * 0.6);
                blocks.extend(
                    faces
                        .into_iter()
                        .map(|f| f.into_iter().map(|q| q + at).collect::<Vec<_>>()),
                );
            } else if r(1.0) < 0.22 {
                plants.push(LipPlant {
                    kind: if r(6.0) < 0.6 {
                        LipKind::Grass
                    } else {
                        LipKind::Sedge
                    },
                    foot: (p * 0.4 + up * 0.6) - Vec3::Y * 0.1,
                    yaw: 360.0 * r(7.0),
                    lean: 10.0 * r(8.0),
                    scale: 0.6 + 0.5 * r(9.0),
                });
            }
        }
    }
    (blocks, plants)
}

/// `points` as a polygon facing `toward` (turned round if it faces away).
fn toward(mut points: Vec<Vec3>, toward: Vec3) -> Vec<Vec3> {
    let mut n = Vec3::ZERO;
    for (i, &a) in points.iter().enumerate() {
        n += a.cross(points[(i + 1) % points.len()]);
    }
    if n.dot(toward) < 0.0 {
        points.reverse();
    }
    points
}

/// The soil's edge along the surface's top, a station a column.
fn soil_edge(surface: &Surface) -> Vec<SoilEdge> {
    let top = &surface.corners[surface.face_rows];
    let last = top.len() - 1;
    top.iter()
        .zip(&surface.us)
        .zip(&surface.outs)
        .enumerate()
        .map(|(i, ((&at, &u), &out))| SoilEdge {
            at,
            out,
            // Ragged: here at the rock's front, there more than a metre back.
            lip: 0.1 + 1.3 * noise(Vec2::new(u / 2.7, 3.5), 51.0),
            // Along the edge, toward the next column: its ends' beyond.
            beyond: if i == 0 {
                -flat(top[1] - at)
            } else if i == last {
                flat(at - top[last - 1])
            } else {
                Vec2::ZERO
            },
        })
        .collect()
}

/// `v` seen from above, a unit long.
fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z).normalize_or_zero()
}

type Faces = Vec<Vec<Vec3>>;

/// How far a quad of the surface faces from straight out from the line
/// (the cosine) before its texture is laid across its depth instead of
/// along the line ([`mesh`]).
const SIDEWAYS: f32 = 0.5;

/// How far behind the soil's edge the turf runs, in units: over the
/// ground's own edge first ([`TURF_OVER`]), then down under it. The
/// ground's first unit or so behind the soil's edge, where it drops down to
/// the face, has no grass and its steep normals showed the rock paint: a
/// grey shelf between the turf and the grass (2026-12-30).
pub(super) const TURF_BACK: f32 = 4.8;

/// How far behind the soil's edge the turf lies over the ground, in units
/// (the soil laid to it, `coast_rocks::TURF_OVER`), and how high over the
/// soil's level ([`TURF_RISE`]); behind that it runs down under the ground
/// to [`TURF_BACK`].
pub(super) const TURF_OVER: f32 = coast_rocks::TURF_OVER;
const TURF_RISE: f32 = 0.12;

/// The turf hanging over the soil's edge, `edge`, over columns `cols`:
/// in a ragged line, out 10 cm to half a metre past it, drooping where it
/// hangs furthest, 20 to 40 cm thick, here and there pulled back short of
/// it (the soil's bank showing); behind it, lying over the ground's edge
/// and running down under it ([`TURF_OVER`], [`TURF_BACK`]); and the grass,
/// sedge and shrubs on it, leaning out, with some grass standing on it
/// further back. Its turf faces, its soil faces (front, under, back and
/// ends), and the plants.
fn rim(edge: &[SoilEdge], us: &[f32], cols: (usize, usize)) -> (Faces, Faces, Vec<LipPlant>) {
    let over = SOIL_OVER;
    // Where the sections stand: every column and [`TURF_STEPS`] between
    // each and the next, so the front wavers between columns (straight
    // from one column to the next, it read as a row of cut pieces).
    let mut places = Vec::new();
    for i in cols.0..=cols.1 {
        let steps = if i < cols.1 { TURF_STEPS } else { 1 };
        for t in 0..steps {
            let f = t as f32 / TURF_STEPS as f32;
            let (a, b) = (&edge[i], &edge[(i + 1).min(cols.1)]);
            let tuft = |k: usize| hash(us[k] * 7.31 + 0.37);
            places.push(TurfPlace {
                at: a.at.lerp(b.at, f),
                out: a.out.lerp(b.out, f).normalize_or(a.out),
                lip: a.lip + (b.lip - a.lip) * f,
                u: us[i] + (us[(i + 1).min(cols.1)] - us[i]) * f,
                tuft: tuft(i) + (tuft((i + 1).min(cols.1)) - tuft(i)) * f,
                column: (t == 0).then_some(i),
            });
        }
    }
    // A section across the turf at each place: its back under the ground,
    // its top over the ground's edge and at the soil's edge (level: the
    // ground's edge stood through it where it sloped down to its front),
    // its front, its front's foot and its underside's back.
    let sections: Vec<[Vec3; 6]> = places
        .iter()
        .map(|place| {
            let u = place.u;
            let out = Vec3::new(place.out.x, 0.0, place.out.y);
            let wide = noise(Vec2::new(u / 3.3, 0.5), 31.0);
            // Where the turf is pulled back, the soil's bank shows at the
            // edge, but the turf still covers the ground behind it.
            let bank = wide < 0.28;
            // Here and there the soil has crumbled away under it: its
            // front hangs less and dips.
            let crumbled = crumbled(u);
            let lowered = 0.1 * crumbled;
            let e = place.at - out * place.lip + Vec3::Y * (over - lowered);
            // Ragged a column at a time too (tufts), not only in long
            // waves (a smooth front read as a rug laid on the rock), and
            // wavering a hand's width between them.
            let wave = TURF_WAVE * (2.0 * noise(Vec2::new(u / 0.5, 8.5), 35.0) - 1.0);
            let hang = if bank {
                -0.25
            } else {
                ((0.2 + 1.2 * noise(Vec2::new(u / 1.3, 2.5), 32.0) * wide + 0.45 * place.tuft)
                    .min(1.6)
                    + wave)
                    * (1.0 - 0.6 * crumbled)
            };
            let droop = 0.1 + 0.45 * hang.max(0.0);
            let dip = CRUMBLE_DIP * crumbled;
            let thick = 0.35 + 0.45 * noise(Vec2::new(u / 2.1, 4.5), 33.0) + 0.25 * crumbled;
            [
                e - out * TURF_BACK - Vec3::Y * 0.45,
                e - out * TURF_OVER + Vec3::Y * (TURF_RISE + lowered),
                e + out * (hang.min(0.0) - 0.05) + Vec3::Y * TURF_RISE,
                e + out * hang - Vec3::Y * (droop * 0.5 + dip),
                e + out * (hang * 0.7) - Vec3::Y * (droop + thick + dip),
                e - out * 0.3 - Vec3::Y * thick,
            ]
        })
        .collect();
    let (mut turf, mut soil) = (Vec::new(), Vec::new());
    let last = sections.len() - 1;
    for (k, pair) in sections.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let o = places[k].out;
        let side = Vec3::new(-o.y, 0.0, o.x);
        let out = Vec3::new(o.x, 0.0, o.y);
        if k == 0 {
            soil.push(toward(a.to_vec(), -side));
        }
        if k + 1 == last {
            soil.push(toward(b.to_vec(), side));
        }
        for top in 0..3 {
            turf.push(toward(
                vec![a[top], b[top], b[top + 1], a[top + 1]],
                Vec3::Y,
            ));
        }
        soil.push(toward(vec![a[3], b[3], b[4], a[4]], out));
        soil.push(toward(vec![a[4], b[4], b[5], a[5]], -Vec3::Y));
        // Its back, seen from under it only where the ground is cut.
        soil.push(toward(vec![a[5], b[5], b[0], a[0]], -Vec3::Y - out));
    }
    let mut plants = Vec::new();
    for (place, section) in places.iter().zip(&sections) {
        let &[_, over_edge, lip, front, _, _] = section;
        let out = Vec3::new(place.out.x, 0.0, place.out.y);
        let e = place.at;
        let r = |s: f32| hash(e.x * 0.731 + e.z * 0.913 + s);
        // Grass over the whole turf from a hand's width short of its
        // front back to where the ground's own grass grows thick: there
        // is no ground under the front of it (the rock and the air over
        // the face), so with none it read as a bare mat laid on the
        // cliff (2026-12-30). A row of tufts a column and, at half of
        // them, another between.
        let on = |d: f32| turf_top(section, d);
        let hang = (front - lip).dot(out);
        let mut d = hang.max(0.0) - TURF_WAVE;
        let between = place.column.is_none() && place.u.fract() < 0.5;
        if place.column.is_some() || (between && r(11.0) < 0.7) {
            let mut n = 0.0;
            while d > -(place.lip.min(1.0) + TUFTS_BACK) {
                plants.push(LipPlant {
                    kind: LipKind::Grass,
                    foot: on(d) + out.cross(Vec3::Y) * (0.25 * (r(12.0 + n) - 0.5))
                        - Vec3::Y * 0.04,
                    yaw: 360.0 * r(13.0 + n),
                    lean: if d > 0.0 {
                        10.0 + 15.0 * r(14.0 + n)
                    } else {
                        3.0 + 9.0 * r(14.0 + n)
                    },
                    scale: TUFT_SCALE[0] + (TUFT_SCALE[1] - TUFT_SCALE[0]) * r(15.0 + n),
                });
                d -= TUFT_STEP * (0.8 + 0.4 * r(16.0 + n));
                n += 1.0;
            }
        }
        let Some(i) = place.column else {
            continue;
        };
        let s = &edge[i];
        let r = |t: f32| hash(s.at.x * 0.731 + s.at.z * 0.913 + t);
        if r(1.0) > 0.8 {
            continue;
        }
        // The turf's top 1.2 behind the soil's edge, where the plants
        // leaning out stood before it ran further back.
        let lip_back = over_edge.lerp(lip, (TURF_OVER - 1.2) / TURF_OVER);
        // Grass on the turf behind the edge too, standing up.
        if r(6.0) < 0.4 {
            plants.push(LipPlant {
                kind: LipKind::Grass,
                foot: over_edge.lerp(lip, 0.8 * r(7.0)) - Vec3::Y * 0.05,
                yaw: 360.0 * r(8.0),
                lean: 5.0 + 10.0 * r(9.0),
                scale: 0.7 + 0.5 * r(10.0),
            });
        }
        // None leaning out over a bare bank.
        if hang < 0.0 {
            continue;
        }
        // Now and then a tuft hanging down over the front.
        if hang > 0.4 && r(17.0) < HANGING_SHARE {
            plants.push(LipPlant {
                kind: LipKind::Grass,
                foot: front - out * 0.1 - Vec3::Y * 0.05,
                yaw: 360.0 * r(18.0),
                lean: 75.0 + 30.0 * r(19.0),
                scale: 0.8 + 0.4 * r(20.0),
            });
        }
        let reach = r(2.0);
        let kind = match r(3.0) {
            t if t < 0.5 => LipKind::Grass,
            t if t < 0.72 => LipKind::Sedge,
            _ => LipKind::Shrub,
        };
        plants.push(LipPlant {
            kind,
            foot: lip_back.lerp(front, 0.45 + 0.45 * reach) - Vec3::Y * 0.05,
            yaw: 360.0 * r(4.0),
            lean: 15.0 + 35.0 * reach,
            scale: 0.7 + 0.6 * r(5.0),
        });
    }
    (turf, soil, plants)
}

/// Where a section of the turf stands ([`rim`]): its station's top, out
/// and lip, between columns where it isn't at one.
struct TurfPlace {
    at: Vec3,
    out: Vec2,
    lip: f32,
    u: f32,
    tuft: f32,
    /// The column it stands at, if it does.
    column: Option<usize>,
}

/// How many sections of the turf a column, and how far its front wavers
/// between them, in units (a hand's width).
const TURF_STEPS: usize = 3;
const TURF_WAVE: f32 = 0.3;
/// How much lower the turf's front hangs where the soil has crumbled.
const CRUMBLE_DIP: f32 = 0.5;
/// Grass tufts over the turf: how far apart across it, and how far behind
/// the soil's edge they run (the ground's own grows thick behind that).
const TUFT_STEP: f32 = 0.45;
/// Their sizes, as shares of the built-in grass tuft's (about 0.56 units
/// high): as tall as the ground's grass behind (small ones read as a few
/// sprouts on bare ground).
const TUFT_SCALE: [f32; 2] = [1.4, 2.2];
const TUFTS_BACK: f32 = 0.6;
/// The share of the columns with a tuft hanging over the front.
const HANGING_SHARE: f32 = 0.3;

/// How much the soil has crumbled from under the turf at `u` along the
/// line: 0 mostly, up to 1 in a few places a metre or two long.
fn crumbled(u: f32) -> f32 {
    smooth(0.8, 0.92, noise(Vec2::new(u / 3.0, 9.0), 36.0))
}

/// The turf's top in `section`, `d` out from the soil's edge (behind it
/// below 0).
fn turf_top(section: &[Vec3; 6], d: f32) -> Vec3 {
    let [_, over_edge, lip, front, _, _] = *section;
    let out = Vec2::new(front.x - lip.x, front.z - lip.z);
    let hang = out.length();
    let along = |a: Vec3, b: Vec3, t: f32| a.lerp(b, t.clamp(0.0, 1.0));
    if d >= 0.0 && hang > 1e-3 {
        along(lip, front, d / hang)
    } else {
        along(lip, over_edge, -d / TURF_OVER)
    }
}

/// A collision model of `pieces` (world): a triangle across its box first,
/// as its drawn object (never drawn: the part is see-through), and a
/// `CliffFace_COL…` object a piece.
fn collision_model(pieces: &[&Vec<Vec3>]) -> FaceModel {
    let (low, high) = bounds(pieces.iter().copied().flatten());
    let middle = (low + high) * 0.5;
    let corner = |p: Vec3| (p - middle).to_array();
    let sized = Gathered {
        positions: vec![
            corner(low),
            corner(high),
            corner(Vec3::new(low.x, high.y, low.z)),
        ],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        uvs: vec![[0.0, 0.0]; 3],
        indices: vec![0, 1, 2],
    };
    let mut objects = vec![(
        "CliffFace".to_owned(),
        vec![sized.primitive(rock_material(1))],
    )];
    for (n, piece) in pieces.iter().enumerate() {
        let g = Gathered {
            positions: piece.iter().map(|&p| corner(p)).collect(),
            normals: vec![[0.0, 1.0, 0.0]; piece.len()],
            uvs: vec![[0.0, 0.0]; piece.len()],
            indices: (1..piece.len() as u32 - 1)
                .flat_map(|k| [0, k, k + 1])
                .collect(),
        };
        objects.push((
            format!("CliffFace_COL{}", n + 1),
            vec![g.primitive(rock_material(1))],
        ));
    }
    model(objects, low, high)
}

/// The collision pieces of columns `cols` of the surface, [`HULL_COLUMNS`]
/// columns at a time: a convex piece a patch of the face, out to its
/// front and [`HULL_BACK`] behind it ([`TOP_HULL_BACK`] for the one
/// holding the top rows), up to under its rolled top (walked on there is
/// the soil); the pieces under the top first, then the top's.
fn hulls(surface: &Surface, cols: (usize, usize)) -> Vec<(Vec<Vec<Vec3>>, Vec<Vec3>)> {
    let rows = surface.face_rows;
    let mut groups = Vec::new();
    let mut i0 = cols.0;
    while i0 < cols.1 {
        let i1 = (i0 + HULL_COLUMNS).min(cols.1);
        let mut pieces = Vec::new();
        let mut top = Vec::new();
        let mut j0 = 0;
        while j0 < rows - 1 {
            let j1 = (j0 + HULL_ROWS).min(rows - 1);
            let holds_top = j1 == rows - 1;
            let back = if holds_top { TOP_HULL_BACK } else { HULL_BACK };
            let mut points = Vec::new();
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let p = surface.corners[j][i];
                    let out = surface.outs[i];
                    points.push(p);
                    points.push(p - Vec3::new(out.x, 0.0, out.y) * back);
                }
            }
            if holds_top {
                top = points;
            } else {
                pieces.push(points);
            }
            j0 = j1;
        }
        groups.push((pieces, top));
        i0 = i1;
    }
    groups
}

/// The material of stone `index` of [`STONES`]: its colour over a plain
/// rock picture (the ground's own rock, with no cracks drawn in it: the
/// shape makes those).
pub fn rock_material_name(index: usize) -> String {
    format!("CliffRock{index}")
}

pub(super) fn rock_material(index: usize) -> ModelMaterial {
    let [r, g, b] = if index >= TINT_BASE {
        tint((index - TINT_BASE).min(TINTS - 1))
    } else {
        STONES[index.min(STONES.len() - 1)]
    };
    ModelMaterial {
        name: rock_material_name(index),
        base_color: [r, g, b, 1.0],
        roughness: 1.0,
        metalness: 0.0,
        ..ModelMaterial::default()
    }
}

/// A cliff's face drawn as one surface ([`relief`]).
#[derive(Default)]
pub struct Relief {
    /// The surface and the loose blocks on its ledges, a model every
    /// [`PIECE`] units along: to be drawn, not collided with (so grass
    /// grows up to its edge).
    pub drawn: Vec<FaceModel>,
    /// The turf over its edge, a model beside each drawn one: drawn, not
    /// collided with, and apart from the rock so it isn't bedded into the
    /// ground as the rock is (`TerrainBlend`: lying just over the ground,
    /// it took the ground's look, its photographs stretched in streaks,
    /// 2026-12-30).
    pub turf: Vec<FaceModel>,
    /// What it collides as, a model each beside the drawn ones: their
    /// `_COL` pieces, round a single triangle as large as they are (the
    /// part is to be fully transparent).
    pub collision: Vec<FaceModel>,
    /// The plants along its edge and on its ledges.
    pub plants: Vec<LipPlant>,
    /// Its top's edge, for the soil (`coast_rocks::lay_soil_along`).
    pub edge: Vec<SoilEdge>,
}

/// The models for `parts` (named objects of primitives about a middle),
/// their box from `points` (world).
fn model(objects: Vec<(String, Vec<Primitive>)>, low: Vec3, high: Vec3) -> FaceModel {
    let triangles = objects
        .first()
        .map(|(_, p)| p.iter().map(|p| p.indices.len() / 3).sum())
        .unwrap_or(0);
    FaceModel {
        objects,
        middle: (low + high) * 0.5,
        size: high - low,
        triangles,
    }
}

fn bounds<'a>(points: impl Iterator<Item = &'a Vec3>) -> (Vec3, Vec3) {
    points.fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    )
}

/// The face of a cliff whose `rocks` (those [`drawn_by_relief`]; any
/// others are left out) stand along the coast's `line` (world X, Z) over
/// `water` (world Y), as one rough surface. The same every time for the
/// same rocks.
pub fn relief(rocks: &[CoastRock], water: f32, line: &[Vec2]) -> Relief {
    let drawn: Vec<&CoastRock> = rocks.iter().filter(|r| drawn_by_relief(r)).collect();
    let Some(line) = Line::new(line) else {
        return Relief::default();
    };
    let mut out = Relief::default();
    for surface in surfaces(&drawn, &line) {
        let edge = soil_edge(&surface);
        let columns = surface.us.len();
        let per = ((PIECE / COLUMN) as usize).max(4);
        let mut a = 0;
        while a + 1 < columns {
            let b = (a + per).min(columns - 1);
            let cols = (a, b);
            let (turf, soil, plants) = rim(&edge, &surface.us, cols);
            let (blocks, ledge_plants) = on_ledges(&surface, water, cols);
            out.plants.extend(plants);
            out.plants.extend(ledge_plants);
            let (low, high) = bounds(
                surface
                    .corners
                    .iter()
                    .flat_map(|row| &row[a..=b])
                    .chain(blocks.iter().flatten()),
            );
            let middle = (low + high) * 0.5;
            let mut near = mesh(&surface, water, middle, 1, cols);
            let far = mesh(&surface, water, middle, 3, cols);
            if !blocks.is_empty() {
                let mut loose = Gathered::default();
                loose.add(&blocks, middle, [0.0, 0.0]);
                near.push(loose.primitive(rock_material(patch_stone(middle))));
            }
            out.drawn.push(model(
                vec![
                    ("CliffFace".to_owned(), near),
                    ("CliffFace_LOD1".to_owned(), far),
                ],
                low,
                high,
            ));
            if !turf.is_empty() || !soil.is_empty() {
                let (low, high) = bounds(turf.iter().flatten().chain(soil.iter().flatten()));
                let middle = (low + high) * 0.5;
                let mut primitives = Vec::new();
                for (faces, material) in [
                    (&turf, super::plain(super::TURF_MATERIAL, super::TURF_TINT)),
                    (&soil, super::plain(super::SOIL_MATERIAL, super::SOIL_TINT)),
                ] {
                    if !faces.is_empty() {
                        let mut gathered = Gathered::default();
                        gathered.add(faces, middle, [0.0, 0.0]);
                        primitives.push(gathered.primitive(material));
                    }
                }
                // Small enough to draw as it is far off too: no simpler copy.
                out.turf
                    .push(model(vec![("CliffTurf".to_owned(), primitives)], low, high));
            }
            // Its collision, beside it: a few columns wide, the pieces
            // under the top one model and the top's another, so that no
            // model's box reaches the soil behind the edge (a model's box
            // keeps the grass off: one box a piece, or one for all of a
            // few columns, left the land behind the edge bare,
            // 2026-12-30).
            for (under, top) in hulls(&surface, cols) {
                let pieces: Vec<&Vec<Vec3>> = under.iter().collect();
                if !pieces.is_empty() {
                    out.collision.push(collision_model(&pieces));
                }
                if !top.is_empty() {
                    out.collision.push(collision_model(&[&top]));
                }
            }
            a = b;
        }
        out.edge.extend(edge);
    }
    out
}

#[cfg(test)]
#[path = "relief_tests.rs"]
mod tests;
