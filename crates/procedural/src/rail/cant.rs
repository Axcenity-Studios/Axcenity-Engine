//! Cant (trains stage R2): on a curve a railway's outer rail is laid
//! higher than its inner one, so a train leans into the bend and its
//! passengers aren't thrown outwards. How much follows from the line's
//! speed (`LineSpeed`, km/h) and the curve's radius, as a real line is
//! laid out:
//!
//! - The cant that would balance the bend exactly ("equilibrium") is
//!   `G v² / (g R)`: G the 1.5 m between the rails' middles, v the speed
//!   in m/s, R the radius in metres (11.8 V² / R mm, V in km/h).
//! - About two thirds of that is laid, 150 mm at most, in 5 mm steps, so
//!   a slower train doesn't sit hard on the low rail. A line slower than
//!   40 km/h (a siding, a yard) is laid level.
//! - The rest, the "deficiency", may be 110 mm at most, which sets the
//!   tightest curve a line may take: `G v² / (g (0.15 + 0.11))`, and never
//!   under 25 m, the tightest light rail and yard track bends (TCRP Report
//!   155, the Track Design Handbook for Light Rail Transit: 25 m is the
//!   absolute minimum for yards and embedded track, 30 m acceptable in a
//!   yard). So a slow line can bend tightly: 41 m at 30 km/h, 73 m at
//!   40, 164 m at 60, 456 m at 100 ([`fastest_for`] goes the other way).
//! - Cant comes on and goes off along the line at 1 in 400 at most (2.5
//!   mm a metre), smoothed, as it does along a transition curve.
//!
//! Each track tilts about its inner rail, which stays where it was: its
//! ties, rails and clips, and the bed's top under them, rise towards the
//! outside of the bend; between two tracks the bed's top runs straight
//! from one's tie ends to the other's. The bed's foot and what spilled
//! past it stay on the ground, and the bed's texture is moved round its
//! cross-section so a taller side's stones aren't stretched.

use glam::DVec3;

use super::{GAUGE, HEAD, u};
use crate::paths::PathSettings;

/// Metres between the two rails' middles.
pub(super) const CENTRES: f64 = GAUGE + HEAD;
/// The most cant laid, metres.
const MOST_CANT: f64 = 0.15;
/// The most a train may lack of the cant its bend wants, metres.
const MOST_DEFICIENCY: f64 = 0.11;
/// The tightest curve light rail and yard track takes, metres.
const TIGHTEST: f64 = 25.0;
/// A line slower than this (km/h) is laid level.
const LEVEL_UNDER: f64 = 40.0;
/// Most cant gained or lost a metre along the line (1 in 400).
const RAMP: f64 = 0.0025;
/// Units either side of a point its bend is measured over.
const REACH: f64 = u(10.0);
/// Units the cant is smoothed over, either side.
const SMOOTH: f64 = u(15.0);
/// Gravity, m/s².
const G: f64 = 9.81;

/// The speed a line is laid for when it doesn't say, km/h.
pub const LINE_SPEED: f64 = 100.0;

/// The tightest curve (radius, metres) a line laid for `speed` km/h may
/// take.
pub fn tightest_radius(speed: f64) -> f64 {
    let v = speed.max(0.0) / 3.6;
    (CENTRES * v * v / (G * (MOST_CANT + MOST_DEFICIENCY))).max(TIGHTEST)
}

/// The fastest a line may be laid for (km/h, down to the nearest 5) to
/// take a curve of `radius` metres: [`tightest_radius`] the other way. 0
/// for a curve tighter than any track takes.
pub fn fastest_for(radius: f64) -> f64 {
    if radius < TIGHTEST {
        return 0.0;
    }
    let v = (radius * G * (MOST_CANT + MOST_DEFICIENCY) / CENTRES).sqrt();
    (v * 3.6 / 5.0).floor() * 5.0
}

/// The cant (metres) a curve of `radius` metres gets on a line laid for
/// `speed` km/h.
pub fn cant_for(speed: f64, radius: f64) -> f64 {
    if speed < LEVEL_UNDER || !radius.is_finite() || radius <= 0.0 {
        return 0.0;
    }
    let v = speed / 3.6;
    let balanced = CENTRES * v * v / (G * radius);
    ((balanced * 2.0 / 3.0).min(MOST_CANT) / 0.005).round() * 0.005
}

/// Each point's distance along `line` (units, seen from above) from its
/// first.
pub(super) fn alongs(line: &[DVec3]) -> Vec<f64> {
    let mut walked = 0.0;
    let mut out = Vec::with_capacity(line.len());
    for (i, p) in line.iter().enumerate() {
        if i > 0 {
            walked += super::flat(line[i - 1], *p);
        }
        out.push(walked);
    }
    out
}

/// The point `along` units along `line` (whose points are `alongs` along
/// it), seen from above.
fn point_at(line: &[DVec3], alongs: &[f64], along: f64) -> DVec3 {
    let i = alongs
        .partition_point(|&a| a < along)
        .clamp(1, line.len() - 1);
    let (a, b) = (alongs[i - 1], alongs[i]);
    let t = if b > a {
        ((along - a) / (b - a)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    line[i - 1].lerp(line[i], t)
}

/// How sharply `line` bends at each of its points (1 / radius, units),
/// measured through the points `REACH` either side: positive bending to
/// the right (walking along it), negative to the left, 0 where it's
/// straight or too short to tell.
pub fn bends(line: &[DVec3]) -> Vec<f64> {
    if line.len() < 3 {
        return vec![0.0; line.len()];
    }
    let alongs = alongs(line);
    let length = *alongs.last().unwrap_or(&0.0);
    alongs
        .iter()
        .map(|&s| {
            let back = (s - REACH).max(0.0);
            let ahead = (s + REACH).min(length);
            if s - back < REACH * 0.25 || ahead - s < REACH * 0.25 {
                return 0.0;
            }
            let (a, b, c) = (
                point_at(line, &alongs, back),
                point_at(line, &alongs, s),
                point_at(line, &alongs, ahead),
            );
            let (ab, bc, ac) = (b - a, c - b, c - a);
            let cross = ab.x * bc.z - ab.z * bc.x;
            let sides = flat_length(ab) * flat_length(bc) * flat_length(ac);
            if sides <= 1e-12 {
                0.0
            } else {
                2.0 * cross / sides
            }
        })
        .collect()
}

fn flat_length(v: DVec3) -> f64 {
    (v.x * v.x + v.z * v.z).sqrt()
}

/// The tightest radius `line` bends at (units), or `None` where it's
/// straight.
pub fn tightest_bend(line: &[DVec3]) -> Option<f64> {
    let most = bends(line).into_iter().fold(0.0_f64, |m, k| m.max(k.abs()));
    (most > 1e-9).then(|| 1.0 / most)
}

/// How far the track of `path` tilts at each point of `line`: its cant
/// over the distance between the rails' middles (rise over run),
/// positive where its right side is raised (bending left), negative
/// where its left is.
pub(super) fn tilts(path: &PathSettings, line: &[DVec3]) -> Vec<f64> {
    let speed = f64::from(path.line_speed);
    if speed < LEVEL_UNDER || line.len() < 3 {
        return vec![0.0; line.len()];
    }
    let alongs = alongs(line);
    // Raise the side away from the bend.
    let wanted: Vec<f64> = bends(line)
        .into_iter()
        .map(|k| {
            if k.abs() < 1e-9 {
                0.0
            } else {
                -k.signum() * cant_for(speed, 0.35 / k.abs())
            }
        })
        .collect();
    // Smoothed along the line: a running mean `SMOOTH` either side.
    let mut sums = vec![0.0; wanted.len() + 1];
    for (i, w) in wanted.iter().enumerate() {
        let step = if i + 1 < alongs.len() {
            alongs[i + 1] - alongs[i]
        } else {
            0.0
        };
        let before = if i > 0 {
            alongs[i] - alongs[i - 1]
        } else {
            0.0
        };
        // Each point stands for half the steps either side of it.
        sums[i + 1] = sums[i] + w * (step + before) / 2.0;
    }
    let weight: Vec<f64> = (0..alongs.len())
        .map(|i| {
            let step = if i + 1 < alongs.len() {
                alongs[i + 1] - alongs[i]
            } else {
                0.0
            };
            let before = if i > 0 {
                alongs[i] - alongs[i - 1]
            } else {
                0.0
            };
            (step + before) / 2.0
        })
        .collect();
    let mut weights = vec![0.0; weight.len() + 1];
    for (i, w) in weight.iter().enumerate() {
        weights[i + 1] = weights[i] + w;
    }
    let mut cants: Vec<f64> = alongs
        .iter()
        .map(|&s| {
            let from = alongs.partition_point(|&a| a < s - SMOOTH);
            let to = alongs.partition_point(|&a| a <= s + SMOOTH);
            let w = weights[to] - weights[from];
            if w <= 1e-9 {
                0.0
            } else {
                (sums[to] - sums[from]) / w
            }
        })
        .collect();
    // Coming on and going off no faster than 1 in 400, both ways.
    for i in 1..cants.len() {
        let most = RAMP * (alongs[i] - alongs[i - 1]) * 0.35;
        cants[i] = cants[i].clamp(cants[i - 1] - most, cants[i - 1] + most);
    }
    for i in (0..cants.len().saturating_sub(1)).rev() {
        let most = RAMP * (alongs[i + 1] - alongs[i]) * 0.35;
        cants[i] = cants[i].clamp(cants[i + 1] - most, cants[i + 1] + most);
    }
    cants.into_iter().map(|c| c / CENTRES).collect()
}

/// The tilt (as [`tilts`] gives it) `along` units along a line whose
/// points are `alongs` along it, between theirs.
pub(super) fn tilt_at(alongs: &[f64], tilts: &[f64], along: f64) -> f64 {
    if tilts.is_empty() {
        return 0.0;
    }
    let i = alongs.partition_point(|&a| a < along);
    if i == 0 {
        return tilts[0];
    }
    if i >= alongs.len() {
        return tilts[tilts.len() - 1];
    }
    let (a, b) = (alongs[i - 1], alongs[i]);
    let t = if b > a { (along - a) / (b - a) } else { 0.0 };
    tilts[i - 1] + (tilts[i] - tilts[i - 1]) * t
}

/// How far (units) the point `x` units right of the line rises where the
/// track whose middle is `middle` units right of it tilts `tilt`,
/// turning about its inner rail.
pub(super) fn lift(tilt: f64, middle: f64, x: f64) -> f64 {
    tilt * (x - middle) + tilt.abs() * u(CENTRES / 2.0)
}

/// How far (units) the bed's top rises `x` units right of the line where
/// its tracks (their middles `middles`, their ties `tie_half` units each
/// side of them) tilt `tilt`: under each track as that track does, from
/// one track's tie ends to the next's straight across, and past the
/// outermost on as the outermost does.
pub(super) fn bed_lift(tilt: f64, middles: &[f64], tie_half: f64, x: f64) -> f64 {
    let (Some(&first), Some(&last)) = (middles.first(), middles.last()) else {
        return 0.0;
    };
    if x <= first + tie_half {
        return lift(tilt, first, x);
    }
    if x >= last - tie_half {
        return lift(tilt, last, x);
    }
    for pair in middles.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if x <= a + tie_half {
            return lift(tilt, a, x);
        }
        if x < b - tie_half {
            let (from, to) = (a + tie_half, b - tie_half);
            let t = (x - from) / (to - from);
            return lift(tilt, a, from) * (1.0 - t) + lift(tilt, b, to) * t;
        }
        if x <= b + tie_half {
            return lift(tilt, b, x);
        }
    }
    lift(tilt, last, x)
}

/// The bed's cross-section as [`bank`] needs it: its tracks' middles,
/// half a tie's length, the height of its top and how far out its top's
/// edges are (units), how steep its sides are (across over down) and the
/// units one copy of its texture covers.
pub(super) struct BedShape {
    pub middles: Vec<f64>,
    pub tie_half: f64,
    pub top: f64,
    pub edge: f64,
    pub side_slope: f64,
    pub tile: f64,
}

/// Tilts the bed's top (`body`, laid along `line`) as the tracks on it
/// tilt: each corner rises by [`bed_lift`] at its place across the line,
/// fully at and over its top, less down its sides, not at all at or
/// under the ground. Its texture is moved round the cross-section by as
/// much as each side grew, so the stones on a taller side aren't
/// stretched.
pub(super) fn bank(
    body: &mut axcenity_mesh_edit::profile::Body,
    line: &[DVec3],
    tilts: &[f64],
    shape: &BedShape,
) {
    if line.len() < 2 || tilts.iter().all(|t| t.abs() < 1e-9) {
        return;
    }
    let near = Nearest::new(line);
    let frames: Vec<(DVec3, DVec3)> = (0..line.len())
        .map(|i| {
            let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
            let way = DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
            (line[i], way.cross(DVec3::Y).normalize_or_zero())
        })
        .collect();
    // How much longer a side is for each unit its top rises.
    let longer = 1.0 / (1.0 + shape.side_slope * shape.side_slope).sqrt();
    let rise = |p: [f32; 3]| {
        let at = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let i = near.find(at);
        let (base, right) = frames[i];
        let x = (at - base).dot(right);
        let share = ((at.y - base.y) / shape.top).clamp(0.0, 1.0);
        let lift = bed_lift(tilts[i], &shape.middles, shape.tie_half, x) * share;
        (lift, i, right)
    };
    for k in 0..body.positions.len() {
        let (lift, i, right) = rise(body.positions[k]);
        if lift == 0.0 {
            continue;
        }
        body.positions[k][1] += lift as f32;
        let Some(normal) = body.normals.get(k) else {
            continue;
        };
        let n = DVec3::new(
            f64::from(normal[0]),
            f64::from(normal[1]),
            f64::from(normal[2]),
        );
        // Round the section from the right side's foot: up the right
        // side, over the top, down the left side.
        let tilt = tilts[i];
        let right_edge = bed_lift(tilt, &shape.middles, shape.tie_half, shape.edge);
        let left_edge = bed_lift(tilt, &shape.middles, shape.tie_half, -shape.edge);
        let across = n.dot(right);
        let moved = if n.y >= 0.95 {
            longer * right_edge
        } else if across > 0.0 {
            longer * lift
        } else {
            longer * right_edge + longer * (left_edge - lift)
        };
        if let Some(uv) = body.uvs.get_mut(k) {
            uv[1] += (moved / shape.tile) as f32;
        }
    }
    for piece in &mut body.pieces {
        for p in piece {
            let (lift, _, _) = rise(*p);
            p[1] += lift as f32;
        }
    }
}

/// Finds the nearest of a line's points, seen from above, quickly: its
/// points sorted into square cells.
struct Nearest<'a> {
    line: &'a [DVec3],
    cell: f64,
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl<'a> Nearest<'a> {
    fn new(line: &'a [DVec3]) -> Self {
        let cell = u(10.0);
        let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for (i, p) in line.iter().enumerate() {
            cells
                .entry(((p.x / cell).floor() as i64, (p.z / cell).floor() as i64))
                .or_default()
                .push(i);
        }
        Self { line, cell, cells }
    }

    fn find(&self, at: DVec3) -> usize {
        let (cx, cz) = (
            (at.x / self.cell).floor() as i64,
            (at.z / self.cell).floor() as i64,
        );
        let mut best = (f64::MAX, 0);
        for ring in 1..4_i64 {
            for dx in -ring..=ring {
                for dz in -ring..=ring {
                    for &i in self.cells.get(&(cx + dx, cz + dz)).into_iter().flatten() {
                        let d = flat_length(self.line[i] - at);
                        if d < best.0 {
                            best = (d, i);
                        }
                    }
                }
            }
            if best.0 < f64::MAX {
                return best.1;
            }
        }
        // Far from every point: look at them all.
        self.line
            .iter()
            .enumerate()
            .map(|(i, p)| (flat_length(*p - at), i))
            .fold((f64::MAX, 0), |b, c| if c.0 < b.0 { c } else { b })
            .1
    }
}
