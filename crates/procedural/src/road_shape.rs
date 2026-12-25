//! Whether a road's line can be built, and where it can't (Paul,
//! 2026-12-25: "The road tools should have strict adherence and not make
//! crazy or invalid shapes in general"). One check for every tool that
//! makes or changes a road's line: the Draw Road tool's preview, dragging
//! its points, bridges and the shared preview ghost, so each says the
//! same thing for the same shape.
//!
//! [`check`] walks the line (world points about a unit apart, as
//! [`road_line`](crate::paths::road_line) gives them) and gives each
//! stretch that breaks a limit, as units along it from its start, with
//! why ([`ShapeReason`]): climbing too steeply, bending tighter than the
//! road is wide (its inner edge would fold back over itself), crossing
//! itself, or running along inside another road.

use glam::{Vec2, Vec3};

/// What a road's line must keep to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeLimits {
    /// The steepest it may climb, rise over run (0.1 is 10%).
    pub steepest: f32,
    /// Half its whole width (road, curbs and sidewalks), units: no bend
    /// may be tighter than this and [`BEND_MARGIN`].
    pub half: f32,
}

impl ShapeLimits {
    /// The least radius a bend may have, units: a little more than half
    /// the road's width, so its inner edge never folds.
    pub fn least_radius(&self) -> f32 {
        self.half + BEND_MARGIN
    }
}

/// Units past half the road's width its tightest bend must stay.
pub const BEND_MARGIN: f32 = 1.0;
/// Units along the line over which a climb or a bend is measured: a few,
/// so a single point a little off doesn't count, and a short sharp kink
/// does.
const MEASURE: f32 = 4.0;
/// How near another road's heading (degrees) a stretch inside it must be
/// to run along it rather than cross it.
const ALONG_WITHIN: f32 = 25.0;

/// Why a stretch can't be built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeReason {
    /// Climbing `slope` (rise over run, the steepest of the stretch),
    /// more than `most`.
    Steep { slope: f32, most: f32 },
    /// Bending round `radius` units (the tightest), less than `least`.
    Tight { radius: f32, least: f32 },
    /// Crossing its own line.
    CrossesItself,
    /// Running along inside another road, `RunsAlong` its whole stretch.
    RunsAlong,
}

/// A stretch of a road's line that can't be built: from `from` to `to`
/// units along it, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeProblem {
    pub from: f32,
    pub to: f32,
    pub reason: ShapeReason,
}

/// Another road a line may run into: its line and half its whole width.
#[derive(Clone, Copy, Debug)]
pub struct OtherRoad<'a> {
    pub line: &'a [Vec3],
    pub half: f32,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Every stretch of `line` that breaks `limits` or meets `roads` wrongly,
/// in order along it.
pub fn check(line: &[Vec3], limits: &ShapeLimits, roads: &[OtherRoad]) -> Vec<ShapeProblem> {
    if line.len() < 2 {
        return Vec::new();
    }
    let along = distances(line);
    let mut problems = Vec::new();
    // Each point's worst, then runs of points alike.
    let mut steep = vec![None; line.len()];
    let mut tight = vec![None; line.len()];
    for i in 0..line.len() {
        let (back, ahead) = (
            reach_back(&along, i, MEASURE / 2.0),
            reach_ahead(&along, i, MEASURE / 2.0),
        );
        let run = along[ahead] - along[back];
        if run > 1e-3 {
            let slope = (line[ahead].y - line[back].y) / run;
            if slope.abs() > limits.steepest + 1e-4 {
                steep[i] = Some(slope);
            }
        }
        if back < i
            && i < ahead
            && let Some(radius) = radius(flat(line[back]), flat(line[i]), flat(line[ahead]))
            && radius < limits.least_radius()
        {
            tight[i] = Some(radius);
        }
    }
    for (from, to) in runs(&steep) {
        let slope = (from..=to)
            .filter_map(|i| steep[i])
            .fold(0.0_f32, |m, s| if s.abs() > m.abs() { s } else { m });
        problems.push(stretch(
            &along,
            from,
            to,
            ShapeReason::Steep {
                slope,
                most: limits.steepest,
            },
        ));
    }
    for (from, to) in runs(&tight) {
        let radius = (from..=to)
            .filter_map(|i| tight[i])
            .fold(f32::MAX, f32::min);
        problems.push(stretch(
            &along,
            from,
            to,
            ShapeReason::Tight {
                radius,
                least: limits.least_radius(),
            },
        ));
    }
    for (a, b) in crossings_of_itself(line) {
        problems.push(ShapeProblem {
            from: along[a],
            to: along[(a + 1).min(line.len() - 1)],
            reason: ShapeReason::CrossesItself,
        });
        problems.push(ShapeProblem {
            from: along[b],
            to: along[(b + 1).min(line.len() - 1)],
            reason: ShapeReason::CrossesItself,
        });
    }
    let inside: Vec<Option<()>> = (0..line.len())
        .map(|i| runs_inside(line, i, roads).then_some(()))
        .collect();
    for (from, to) in runs(&inside) {
        // Long enough to be running along it, not crossing it at a slant.
        if along[to] - along[from] >= (2.0 * limits.half).max(MEASURE) {
            problems.push(stretch(&along, from, to, ShapeReason::RunsAlong));
        }
    }
    problems.sort_by(|a, b| a.from.total_cmp(&b.from));
    problems
}

/// Units along `line` to each of its points, from above.
fn distances(line: &[Vec3]) -> Vec<f32> {
    let mut walked = 0.0;
    let mut out = Vec::with_capacity(line.len());
    for (i, p) in line.iter().enumerate() {
        if i > 0 {
            walked += flat(*p).distance(flat(line[i - 1]));
        }
        out.push(walked);
    }
    out
}

/// The point at least `by` units back from point `i`, or the first.
fn reach_back(along: &[f32], i: usize, by: f32) -> usize {
    (0..=i)
        .rev()
        .find(|&j| along[i] - along[j] >= by)
        .unwrap_or(0)
}

/// The point at least `by` units on from point `i`, or the last.
fn reach_ahead(along: &[f32], i: usize, by: f32) -> usize {
    (i..along.len())
        .find(|&j| along[j] - along[i] >= by)
        .unwrap_or(along.len() - 1)
}

/// The radius of the circle through three points, if they bend.
fn radius(a: Vec2, b: Vec2, c: Vec2) -> Option<f32> {
    let area2 = (b - a).perp_dot(c - a).abs();
    if area2 < 1e-6 {
        return None;
    }
    Some(a.distance(b) * b.distance(c) * c.distance(a) / (2.0 * area2))
}

/// Each run of points that are `Some`, as (first, last).
fn runs<T>(marks: &[Option<T>]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, mark) in marks.iter().enumerate() {
        match (mark.is_some(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, i - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, marks.len() - 1));
    }
    out
}

fn stretch(along: &[f32], from: usize, to: usize, reason: ShapeReason) -> ShapeProblem {
    ShapeProblem {
        from: along[from],
        to: along[to],
        reason,
    }
}

/// Each pair of `line`'s segments (by first point) that cross, other
/// than neighbours.
fn crossings_of_itself(line: &[Vec3]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let segments = line.len() - 1;
    for a in 0..segments {
        let (p, q) = (flat(line[a]), flat(line[a + 1]));
        let (low, high) = (p.min(q), p.max(q));
        for b in a + 2..segments {
            let (r, s) = (flat(line[b]), flat(line[b + 1]));
            if r.max(s).cmplt(low).any() || r.min(s).cmpgt(high).any() {
                continue;
            }
            // A ring's last segment meets its first.
            if a == 0 && b == segments - 1 && line[0].distance(line[segments]) < 1e-3 {
                continue;
            }
            if crosses(p, q, r, s) {
                out.push((a, b));
            }
        }
    }
    out
}

fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let (r, s) = (b - a, d - c);
    let across = r.perp_dot(s);
    if across.abs() < 1e-9 {
        return false;
    }
    let t = (c - a).perp_dot(s) / across;
    let u = (c - a).perp_dot(r) / across;
    (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
}

/// Whether point `i` of `line` is inside one of `roads` (over its surface,
/// not past either end) heading nearly along it.
fn runs_inside(line: &[Vec3], i: usize, roads: &[OtherRoad]) -> bool {
    let at = flat(line[i]);
    let before = flat(line[i.saturating_sub(1)]);
    let after = flat(line[(i + 1).min(line.len() - 1)]);
    let Some(way) = (after - before).try_normalize() else {
        return false;
    };
    roads.iter().any(|road| {
        road.line.windows(2).any(|pair| {
            let (a, b) = (flat(pair[0]), flat(pair[1]));
            let step = b - a;
            let length = step.length();
            if length < 1e-6 {
                return false;
            }
            let t = (at - a).dot(step) / (length * length);
            if !(0.0..=1.0).contains(&t) {
                return false;
            }
            let off = (a + step * t).distance(at);
            let angle = (step / length)
                .dot(way)
                .abs()
                .clamp(0.0, 1.0)
                .acos()
                .to_degrees();
            off < road.half && angle < ALONG_WITHIN
        })
    })
}
