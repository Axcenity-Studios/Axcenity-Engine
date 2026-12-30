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
//! itself, running along inside another road, or meeting another road
//! at too shallow an angle for a junction.
//!
//! Heights count: a road only runs into or meets another (or itself)
//! where the two are at about the same height
//! ([`MEET_HEIGHT`](crate::elevation::MEET_HEIGHT)), as junctions are
//! made. Further apart, one passes over the other, which needs
//! [`PASS_OVER`] between them (room under the upper one's deck); less is
//! [`ShapeReason::Clearance`].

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
/// The shallowest angle (degrees) a road may meet another at: two arms of
/// a junction nearer than this can't both be built. The same limit the
/// junction editing refuses at (the intersections work's
/// `crossings::SHARPEST`), so the road being drawn turns red for the same
/// reason a junction would refuse it.
pub const SHARPEST_MEETING: f32 = 20.0;
/// Units between two roads' lines where one passes over the other (about
/// 6.4 m): about 4.9 m clear for a truck under the upper road and 1.5 m
/// for its deck.
pub const PASS_OVER: f32 = (6.4 / axcenity_core::units::METRES_PER_UNIT) as f32;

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
    /// Running along inside another road, its whole stretch.
    RunsAlong,
    /// Meeting another road `angle` degrees from its heading, less than
    /// `least` ([`SHARPEST_MEETING`]), where it crosses it or ends on it.
    SharpMeeting { angle: f32, least: f32 },
    /// Passing over or under another road (or itself) `have` units from
    /// it, too far to meet it and less than `need` ([`PASS_OVER`]).
    Clearance { have: f32, need: f32 },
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

/// The tightest bend of `line` (radius, units), read as [`check`] reads
/// it: across [`MEASURE`] units round each of its points, flat. Infinite
/// for a straight line.
pub fn tightest_bend(line: &[Vec3]) -> f32 {
    let along = distances(line);
    (0..line.len())
        .filter_map(|i| {
            let (back, ahead) = (
                reach_back(&along, i, MEASURE / 2.0),
                reach_ahead(&along, i, MEASURE / 2.0),
            );
            (back < i && i < ahead)
                .then(|| radius(flat(line[back]), flat(line[i]), flat(line[ahead])))
                .flatten()
        })
        .fold(f32::INFINITY, f32::min)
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
    for (a, b, apart) in crossings_of_itself(line) {
        // Over or under itself, as a ramp looping round does: only too
        // close is a problem.
        let reason = match level(apart) {
            Level::Same => ShapeReason::CrossesItself,
            Level::TooClose => ShapeReason::Clearance {
                have: apart,
                need: PASS_OVER,
            },
            Level::Clear => continue,
        };
        for k in [a, b] {
            problems.push(ShapeProblem {
                from: along[k],
                to: along[(k + 1).min(line.len() - 1)],
                reason,
            });
        }
    }
    // Inside another road heading along it: running along it at its
    // height; over or under it, only too close is a problem (a road on top
    // of another, as a double-deck one, is fine).
    let inside: Vec<Option<f32>> = (0..line.len()).map(|i| inside_of(line, i, roads)).collect();
    let along_it: Vec<Option<()>> = inside
        .iter()
        .map(|apart| apart.filter(|&a| level(a) == Level::Same).map(|_| ()))
        .collect();
    for (from, to) in runs(&along_it) {
        // Long enough to be running along it, not crossing it at a slant.
        if along[to] - along[from] >= (2.0 * limits.half).max(MEASURE) {
            problems.push(stretch(&along, from, to, ShapeReason::RunsAlong));
        }
    }
    let low: Vec<Option<f32>> = inside
        .iter()
        .map(|apart| apart.filter(|&a| level(a) == Level::TooClose))
        .collect();
    for (from, to) in runs(&low) {
        let have = (from..=to).filter_map(|i| low[i]).fold(f32::MAX, f32::min);
        problems.push(stretch(
            &along,
            from,
            to,
            ShapeReason::Clearance {
                have,
                need: PASS_OVER,
            },
        ));
    }
    for meeting in meetings(line, &along, roads) {
        let reason = match level(meeting.apart) {
            Level::Same if meeting.angle < SHARPEST_MEETING => ShapeReason::SharpMeeting {
                angle: meeting.angle,
                least: SHARPEST_MEETING,
            },
            Level::TooClose => ShapeReason::Clearance {
                have: meeting.apart,
                need: PASS_OVER,
            },
            Level::Same | Level::Clear => continue,
        };
        problems.push(ShapeProblem {
            from: (meeting.at - MEASURE / 2.0).max(0.0),
            to: (meeting.at + MEASURE / 2.0).min(along[along.len() - 1]),
            reason,
        });
    }

    problems.sort_by(|a, b| a.from.total_cmp(&b.from));
    // A stretch inside a road too close over it also crosses its middle:
    // one problem there is enough.
    problems.dedup_by(|later, kept| {
        matches!(
            (kept.reason, later.reason),
            (ShapeReason::Clearance { .. }, ShapeReason::Clearance { .. })
        ) && later.from <= kept.to
    });
    problems
}

/// How two roads `apart` units in height where they cross or overlap
/// stand to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    /// About the same height: they meet.
    Same,
    /// Too far apart to meet, too close for one to pass over the other.
    TooClose,
    /// One passes over the other.
    Clear,
}

fn level(apart: f32) -> Level {
    if apart <= crate::elevation::MEET_HEIGHT {
        Level::Same
    } else if apart < PASS_OVER {
        Level::TooClose
    } else {
        Level::Clear
    }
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
/// than neighbours, and how far apart in height they are there.
fn crossings_of_itself(line: &[Vec3]) -> Vec<(usize, usize, f32)> {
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
            if let Some((t, u)) = crossing_params(p, q, r, s) {
                let here = line[a].y + (line[a + 1].y - line[a].y) * t;
                let there = line[b].y + (line[b + 1].y - line[b].y) * u;
                out.push((a, b, (here - there).abs()));
            }
        }
    }
    out
}

/// Where `line` crosses or ends on one of `roads`: units along it, the
/// angle between them there (degrees, from 0 along to 90 square) and how
/// far apart in height they are.
struct Meeting {
    at: f32,
    angle: f32,
    apart: f32,
}

/// Where `line` meets each of `roads`: where it crosses one's middle
/// line, and where either of its ends lies on one. Not near one's own
/// ends: carrying a road on from its end, or ending on another's end,
/// joins them rather than making a junction.
fn meetings(line: &[Vec3], along: &[f32], roads: &[OtherRoad]) -> Vec<Meeting> {
    let angle = |a: Vec2, b: Vec2| {
        let cos = a.normalize_or_zero().dot(b.normalize_or_zero()).abs();
        cos.clamp(0.0, 1.0).acos().to_degrees()
    };
    let mut out: Vec<Meeting> = Vec::new();
    for road in roads {
        let (Some(&first), Some(&last)) = (road.line.first(), road.line.last()) else {
            continue;
        };
        let by_an_end =
            |at: Vec2| flat(first).distance(at) < road.half || flat(last).distance(at) < road.half;
        for pair in road.line.windows(2) {
            let (r, s) = (flat(pair[0]), flat(pair[1]));
            for i in 0..line.len() - 1 {
                let (p, q) = (flat(line[i]), flat(line[i + 1]));
                if let Some((t, u)) = crossing_params(p, q, r, s)
                    && !by_an_end(p.lerp(q, t))
                {
                    let here = line[i].y + (line[i + 1].y - line[i].y) * t;
                    let there = pair[0].y + (pair[1].y - pair[0].y) * u;
                    out.push(Meeting {
                        at: along[i] + (along[i + 1] - along[i]) * t,
                        angle: angle(q - p, s - r),
                        apart: (here - there).abs(),
                    });
                }
            }
        }
        // An end that stops on it, as a side road's does.
        let last = line.len() - 1;
        for (end, next) in [(0, 1), (last, last - 1)] {
            let at = flat(line[end]);
            let way = flat(line[next]) - at;
            let on = road.line.windows(2).find_map(|pair| {
                let (r, s) = (flat(pair[0]), flat(pair[1]));
                let (off, u) = off_segment(at, r, s);
                (off < road.half).then_some((pair, u))
            });
            if let Some((pair, u)) = on.filter(|_| !by_an_end(at)) {
                let heading = angle(way, flat(pair[1]) - flat(pair[0]));
                let there = pair[0].y + (pair[1].y - pair[0].y) * u;
                // It crossed the middle line too: counted there.
                if !out
                    .iter()
                    .any(|meeting| (meeting.at - along[end]).abs() < road.half)
                {
                    out.push(Meeting {
                        at: along[end],
                        angle: heading,
                        apart: (line[end].y - there).abs(),
                    });
                }
            }
        }
    }
    out
}

/// How far `at` is from `a`..`b`, and how far along it (0 to 1) the
/// nearest point is.
fn off_segment(at: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let step = b - a;
    let t = ((at - a).dot(step) / step.length_squared().max(1e-9)).clamp(0.0, 1.0);
    ((a + step * t).distance(at), t)
}

/// How far along `a`..`b` (0 to 1) it crosses `c`..`d`, and how far
/// along that, if it does.
fn crossing_params(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<(f32, f32)> {
    let (r, s) = (b - a, d - c);
    let across = r.perp_dot(s);
    if across.abs() < 1e-9 {
        return None;
    }
    let t = (c - a).perp_dot(s) / across;
    let u = (c - a).perp_dot(r) / across;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// If point `i` of `line` is inside one of `roads` (over its surface, not
/// past either end) heading nearly along it, how far apart in height the
/// two are there (the least, inside more than one).
fn inside_of(line: &[Vec3], i: usize, roads: &[OtherRoad]) -> Option<f32> {
    let at = flat(line[i]);
    let before = flat(line[i.saturating_sub(1)]);
    let after = flat(line[(i + 1).min(line.len() - 1)]);
    let way = (after - before).try_normalize()?;
    roads
        .iter()
        .flat_map(|road| {
            road.line.windows(2).filter_map(move |pair| {
                let (a, b) = (flat(pair[0]), flat(pair[1]));
                let step = b - a;
                let length = step.length();
                if length < 1e-6 {
                    return None;
                }
                let t = (at - a).dot(step) / (length * length);
                if !(0.0..=1.0).contains(&t) {
                    return None;
                }
                let off = (a + step * t).distance(at);
                let angle = (step / length)
                    .dot(way)
                    .abs()
                    .clamp(0.0, 1.0)
                    .acos()
                    .to_degrees();
                let there = pair[0].y + (pair[1].y - pair[0].y) * t;
                (off < road.half && angle < ALONG_WITHIN).then_some((line[i].y - there).abs())
            })
        })
        .reduce(f32::min)
}
