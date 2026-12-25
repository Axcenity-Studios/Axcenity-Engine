//! Where paved roads cross, worked out as a whole (`docs/architecture/
//! splines.md`, Junctions): every road that meets at one place is an arm
//! of one crossing, however many there are, and the crossing's outline is
//! found once from all of them, sorted round by angle.
//!
//! - **Arms** ([`Arm`]): each road's line out of the crossing, from where
//!   it leaves the other roads. A road running through has two, one
//!   ending in it one. An arm too short for its corners (a road ending
//!   just past the crossing) is no arm: its stub is cut away.
//! - **Corners** ([`CrossCorner`]): between each pair of neighbouring
//!   arms, one rounded corner (an arc tangent to both edges), so corners
//!   never overlap and every gap between two arms is rounded. Two arms
//!   nearly in line (a road running on through) keep their straight edge;
//!   two closer than [`SHARPEST`] degrees are refused with a reason (their
//!   edges meet at a point, as two roads merging); round the outside of a
//!   bend (more than a half turn) the edges meet at a point.
//! - **Mouths**: each arm's outline crosses it where the farther of its
//!   corners ends. Edge lines and curbs stop where the corners begin; an
//!   arm that gives way paints its stop line (and crosswalk) just past the
//!   others' edge, where its line leaves them, and its centre and lane
//!   lines stop before that; any other arm's paint stops at its mouth.
//!   Where every road is alike, every arm gives way (an all-way stop).
//! - **Core** ([`Crossing::outline`]): the outline, filled a little under
//!   the roads' surfaces by the biggest road where none of them lies, so
//!   no gap between arms shows the ground.
//! - **Refused**: arms closer than [`SHARPEST`], and a road laid along
//!   inside another ([`Arm::inside`]), are laid as well as they can be and
//!   named in [`Crossing::problems`], which the road reports.
//!
//! Heights, which road's surface goes on through and Apply are worked
//! out pair by pair as before (`junctions::layout`, `meet_majors`): the
//! biggest road ([`Paved::outranks`]) keeps its surface, every other one's
//! is cut at its edge.

use axcenity_core::InstanceId;
use glam::DVec2;

use crate::intersections::Intersection;
use crate::junctions::{Corner, Near, Paved, mouths, right};
use crate::road_shape::ShapeReason;

/// Degrees between two neighbouring arms below which they can't have a
/// corner: their edges meet so far out that the two roads run side by
/// side. Such a crossing is refused ([`Crossing::problems`]).
pub const SHARPEST: f64 = crate::road_shape::SHARPEST_MEETING as f64;
/// Degrees off a straight line within which two neighbouring arms are
/// taken as running on in line (their edges join straight).
const IN_LINE: f64 = 10.0;
/// Units an arm must run on past its mouth to be one; shorter, it's a
/// stub cut away.
const SHORTEST_ARM: f64 = 2.0;
/// Units apart two meetings may be and still be one crossing, past the
/// widest of their roads' half widths.
const SAME_CROSSING: f64 = 2.0;

/// One road's line out of a crossing.
#[derive(Clone, Debug)]
pub struct Arm {
    /// The road: its index in the roads the crossing was found among.
    pub road: usize,
    pub id: InstanceId,
    /// Whether it runs out along its road's own way (else back along it).
    pub forward: bool,
    /// How far along its road the crossing's middle is (nearest it).
    pub at: f64,
    /// How far along its road it leaves every other road's surface.
    pub leave: f64,
    /// How far along its road the crossing's outline crosses it: where
    /// its paint may begin.
    pub mouth: f64,
    /// Its line there, and its way out.
    pub point: DVec2,
    pub out: DVec2,
    /// Half its road's width.
    pub half: f64,
    /// Its way out seen from above, in radians round from +X towards +Z.
    pub angle: f64,
    /// For its two sides, right of `out` towards the arm after it round
    /// the crossing, then left towards the one before it ([`SIDES`]): how
    /// far along its road its edge (lines, curbs, sidewalks) is cut from
    /// the middle, or `None` where the edge runs on straight.
    pub edge_to: [Option<f64>; 2],
    /// Whether its road runs on inside another past the crossing (laid one
    /// over the other): it's never taken for a stub and cut away.
    pub inside: bool,
}

/// The sides of an arm, as [`Arm::edge_to`] has them: 1 is right of its
/// way out (`junctions::right`), towards the next arm round.
pub const SIDES: [f64; 2] = [1.0, -1.0];

impl Arm {
    /// 1 when the arm runs along its road's own way, else -1.
    pub fn sign(&self) -> f64 {
        if self.forward { 1.0 } else { -1.0 }
    }

    /// Which of its road's own sides (0 right, 1 left, as `Cuts::edge`)
    /// its `side` (of its way out) is.
    pub fn own_side(&self, side: f64) -> usize {
        if (side > 0.0) == self.forward { 0 } else { 1 }
    }
}

/// The rounded corner between two neighbouring arms.
#[derive(Clone, Copy, Debug)]
pub struct CrossCorner {
    /// The arm before it round the crossing (its right side), and the one
    /// after it (its left side).
    pub arms: (usize, usize),
    /// `minor_tangent` and `minor_along` on the first arm's edge,
    /// `major_tangent` and `major_along` on the second's.
    pub corner: Corner,
}

/// What lies between two neighbouring arms round a crossing.
#[derive(Clone, Copy, Debug)]
enum Gap {
    /// A rounded corner ([`Crossing::corners`]).
    Corner(usize),
    /// Their edges meet at a point: too sharp for a corner, or round the
    /// outside of a bend.
    Point(DVec2),
    /// They run on in line.
    Straight,
}

/// Where paved roads cross, worked out as a whole.
#[derive(Clone, Debug)]
pub struct Crossing {
    /// Its middle, seen from above.
    pub middle: DVec2,
    /// The roads that meet in it (their ids).
    pub roads: Vec<InstanceId>,
    /// The biggest of them, which goes on through and lays its core.
    pub biggest: InstanceId,
    /// Its arms, round from +X towards +Z.
    pub arms: Vec<Arm>,
    pub corners: Vec<CrossCorner>,
    /// Its outline, round the same way: each arm's mouth, then what lies
    /// between it and the next (a corner's arc, the point edges meet at).
    pub outline: Vec<DVec2>,
    /// Roads that end in it without an arm (too short past it), with how
    /// far along each its stub is cut away from.
    pub stubs: Vec<(InstanceId, f64, bool)>,
    /// Why it can't be laid as it should, for its roads to report.
    pub problems: Vec<CrossingProblem>,
    /// What an Intersection there changes, if one does.
    pub intersection: Option<Intersection>,
    /// The road that has the way: the Intersection's main road, else the
    /// biggest.
    pub priority: InstanceId,
}

/// Something wrong with a crossing, in the road shape check's terms
/// ([`ShapeReason::SharpMeeting`] or [`ShapeReason::RunsAlong`]), so a
/// road being drawn can be refused for the same reasons its crossing would
/// be. Shown as text (`to_string`), it names the roads.
#[derive(Clone, Debug, PartialEq)]
pub struct CrossingProblem {
    pub reason: ShapeReason,
    /// Where, seen from above: where the two edges would meet, or where
    /// the road inside the others comes out of the crossing.
    pub at: DVec2,
    /// The roads it's about: for a sharp meeting the two that meet, for
    /// running along the one inside first, then those it runs along in.
    pub roads: Vec<InstanceId>,
    names: Vec<String>,
}

impl std::fmt::Display for CrossingProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = &self.names;
        match self.reason {
            ShapeReason::SharpMeeting { angle, least } => write!(
                f,
                "`{}` and `{}` meet at {angle:.0}°, too sharp for a corner (the least is {least:.0}°)",
                names[0], names[1]
            ),
            ShapeReason::RunsAlong => write!(
                f,
                "`{}` runs along inside `{}`",
                names[0],
                names[1..].join("`, `")
            ),
            other => write!(f, "{other:?}"),
        }
    }
}

impl Crossing {
    /// The arms of the road `id`.
    pub fn arms_of(&self, id: InstanceId) -> impl Iterator<Item = (usize, &Arm)> {
        self.arms
            .iter()
            .enumerate()
            .filter(move |(_, a)| a.id == id)
    }

    pub fn has(&self, id: InstanceId) -> bool {
        self.roads.contains(&id)
    }
}

/// One place where `minor` meets `major` (which outranks it): seen from
/// above, where its line crosses the bigger one's, or where it ends
/// inside it.
fn meeting_points(minor: &Paved, major: &Paved) -> Vec<DVec2> {
    let mut points: Vec<DVec2> = Vec::new();
    for mouth in mouths(minor, major) {
        let (from, to) = mouth.inside;
        let middle = crossing_middle(minor, major, from, to)
            .and_then(|along| point_along(minor, along).map(|(p, _)| p))
            .or_else(|| {
                // Ending inside it: where its end is, on the bigger road's
                // line.
                let end = if mouth.forward { from } else { to };
                let (p, _) = point_along(minor, end)?;
                major.near(p).map(|near| near.point)
            });
        if let Some(p) = middle
            && !points.iter().any(|q| q.distance(p) < 1e-3)
        {
            points.push(p);
        }
    }
    points
}

/// How far along `minor`, between `from` and `to`, it crosses `major`'s
/// line.
fn crossing_middle(minor: &Paved, major: &Paved, from: f64, to: f64) -> Option<f64> {
    let offset = |i: usize| major.near(minor.plan[i]).map(|n| n.offset);
    for i in 1..minor.plan.len() {
        let (a, b) = (minor.along[i - 1], minor.along[i]);
        if b < from || a > to {
            continue;
        }
        let (Some(oa), Some(ob)) = (offset(i - 1), offset(i)) else {
            continue;
        };
        if oa == 0.0 {
            return Some(a);
        }
        if (oa < 0.0) != (ob < 0.0) {
            return Some(a + (b - a) * oa / (oa - ob));
        }
    }
    None
}

/// The point of `road`'s line `along` units along it, and its way there.
pub fn point_along(road: &Paved, along: f64) -> Option<(DVec2, DVec2)> {
    let length = road.length();
    let along = if road.closed && length > 0.0 {
        along.rem_euclid(length)
    } else {
        along.clamp(0.0, length)
    };
    let i = road
        .along
        .partition_point(|&a| a <= along)
        .clamp(1, road.plan.len() - 1);
    let (a0, a1) = (road.along[i - 1], road.along[i]);
    let (p0, p1) = (road.plan[i - 1], road.plan[i]);
    let way = (p1 - p0).try_normalize()?;
    let t = if a1 > a0 {
        (along - a0) / (a1 - a0)
    } else {
        0.0
    };
    Some((p0.lerp(p1, t), way))
}

/// Whether the plans' boxes (each grown by half its road's width) touch.
fn near_each_other(a: &Paved, b: &Paved) -> bool {
    let bounds = |p: &Paved| {
        let grow = DVec2::splat(f64::from(p.settings.width) / 2.0 + 1.0);
        let (lo, hi) = p.plan.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(lo, hi), &q| (lo.min(q), hi.max(q)),
        );
        (lo - grow, hi + grow)
    };
    let ((alo, ahi), (blo, bhi)) = (bounds(a), bounds(b));
    alo.x <= bhi.x && blo.x <= ahi.x && alo.y <= bhi.y && blo.y <= ahi.y
}

/// The crossings among `roads`: every place two or more of them meet at
/// the same level (`level(minor, major, point)`), those that overlap made
/// one. Only those with a road `of` when that's given.
pub fn crossings(
    roads: &[Paved],
    of: Option<InstanceId>,
    mut level: impl FnMut(&Paved, &Paved, DVec2) -> bool,
) -> Vec<Crossing> {
    // Every meeting: where, the two roads, and how far round it reaches.
    let mut found: Vec<(DVec2, usize, usize, f64)> = Vec::new();
    for i in 0..roads.len() {
        for j in i + 1..roads.len() {
            let (a, b) = (&roads[i], &roads[j]);
            if !near_each_other(a, b) {
                continue;
            }
            let (minor, major, mi, ma) = if a.outranks(b) {
                (b, a, j, i)
            } else {
                (a, b, i, j)
            };
            let mut points = meeting_points(minor, major);
            // Ends that meet the other road past its own end, which its
            // mouths don't find (three roads drawn out from one spot).
            for (road, other) in [(minor, major), (major, minor)] {
                for end in road_ends(road) {
                    if distance_to(other, end) < road_half(other)
                        && !points.iter().any(|q| q.distance(end) < road_half(other))
                    {
                        points.push(end);
                    }
                }
            }
            for point in points {
                if !level(minor, major, point) {
                    continue;
                }
                let reach = f64::from(minor.settings.width.max(major.settings.width)) / 2.0;
                found.push((point, mi, ma, reach));
            }
        }
    }
    // Overlapping meetings are one crossing.
    let mut group: Vec<usize> = (0..found.len()).collect();
    fn root(group: &mut [usize], i: usize) -> usize {
        let mut i = i;
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for i in 0..found.len() {
        for j in i + 1..found.len() {
            let (p, .., r) = found[i];
            let (q, .., s) = found[j];
            let shares = [found[i].1, found[i].2]
                .iter()
                .any(|road| *road == found[j].1 || *road == found[j].2);
            let close = p.distance(q) < r + s + SAME_CROSSING;
            if shares && close || p.distance(q) < r.min(s) {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[a] = b;
            }
        }
    }
    let mut groups: Vec<(Vec<usize>, DVec2)> = Vec::new();
    let mut done = vec![false; found.len()];
    for i in 0..found.len() {
        let g = root(&mut group, i);
        if done[g] {
            continue;
        }
        done[g] = true;
        let members: Vec<usize> = (0..found.len())
            .filter(|&k| root(&mut group, k) == g)
            .collect();
        let mut ids: Vec<usize> = Vec::new();
        let mut middle = DVec2::ZERO;
        for &k in &members {
            middle += found[k].0;
            for road in [found[k].1, found[k].2] {
                if !ids.contains(&road) {
                    ids.push(road);
                }
            }
        }
        middle /= members.len() as f64;
        groups.push((ids, middle));
    }
    // Each Intersection changes the crossing of its road nearest it.
    let mut held: Vec<Option<Intersection>> = vec![None; groups.len()];
    for road in roads {
        for intersection in &road.intersections {
            let nearest = groups
                .iter()
                .enumerate()
                .filter(|(_, (ids, _))| ids.iter().any(|&r| roads[r].id == road.id))
                .map(|(g, (ids, middle))| {
                    let widest = ids
                        .iter()
                        .map(|&r| f64::from(roads[r].settings.width))
                        .fold(0.0, f64::max);
                    (g, middle.distance(intersection.at), widest)
                })
                .filter(|&(_, off, widest)| off <= Intersection::reach(widest))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((g, off, _)) = nearest
                && held[g]
                    .as_ref()
                    .is_none_or(|other| groups[g].1.distance(other.at) > off)
            {
                held[g] = Some(intersection.clone());
            }
        }
    }
    let mut out = Vec::new();
    for ((ids, middle), intersection) in groups.into_iter().zip(held) {
        if of.is_some_and(|of| !ids.iter().any(|&r| roads[r].id == of)) {
            continue;
        }
        if let Some(crossing) = solve(roads, &ids, middle, intersection) {
            out.push(crossing);
        }
    }
    out
}

/// A road's two ends (seen from above), or none round a ring.
fn road_ends(road: &Paved) -> Vec<DVec2> {
    match (road.closed, road.plan.first(), road.plan.last()) {
        (false, Some(&first), Some(&last)) => vec![first, last],
        _ => Vec::new(),
    }
}

/// How far `at` is from `road`'s line, round its ends too.
fn distance_to(road: &Paved, at: DVec2) -> f64 {
    road.plan
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let ab = b - a;
            let t = if ab.length_squared() > 0.0 {
                ((at - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (a + ab * t).distance(at)
        })
        .fold(f64::MAX, f64::min)
}

/// Whether `at` lies on any of `others`' surfaces (seen from above).
fn on_any(at: DVec2, others: &[&Paved]) -> bool {
    others.iter().any(|road| {
        road.near(at)
            .is_some_and(|near| near.beside && near.offset.abs() < road_half(road) - 1e-6)
    })
}

fn road_half(road: &Paved) -> f64 {
    f64::from(road.settings.width) / 2.0
}

/// How far along `road` from `at` (the way `sign` says) its line leaves
/// all of `others`: `Left` where it does (within `reach`), `Ends` where it
/// ends first, within `near` (a stub in the crossing), and `Along` where it
/// runs on inside another road further than that (two roads laid one over
/// the other): its arm then starts `near` out, or short of its end.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Leaving {
    Left(f64),
    Ends,
    Along(f64),
}

fn leaving(road: &Paved, at: f64, sign: f64, others: &[&Paved], reach: f64, near: f64) -> Leaving {
    if let Some(along) = leaving_within(road, at, sign, others, reach) {
        return Leaving::Left(along);
    }
    let left = if road.closed {
        f64::MAX
    } else if sign > 0.0 {
        road.length() - at
    } else {
        at
    };
    if left <= near {
        Leaving::Ends
    } else {
        Leaving::Along(at + sign * near.min(left - 2.0 * SHORTEST_ARM))
    }
}

fn leaving_within(road: &Paved, at: f64, sign: f64, others: &[&Paved], reach: f64) -> Option<f64> {
    let length = road.length();
    let limit = if road.closed {
        (length / 2.0).min(reach)
    } else {
        reach
    };
    let step = 0.5;
    let mut d = 0.0;
    loop {
        let along = at + sign * d;
        if !road.closed && !(0.0..=length).contains(&along) {
            return None;
        }
        if d > limit {
            return None;
        }
        let (p, _) = point_along(road, along)?;
        if !on_any(p, others) {
            // Back to where it crosses, to a hundredth.
            let (mut inside, mut outside) = ((d - step).max(0.0), d);
            if d == 0.0 {
                return Some(at);
            }
            for _ in 0..8 {
                let mid = (inside + outside) / 2.0;
                let (q, _) = point_along(road, at + sign * mid)?;
                if on_any(q, others) {
                    inside = mid;
                } else {
                    outside = mid;
                }
            }
            return Some(at + sign * outside);
        }
        d += step;
    }
}

/// The crossing at `middle` of `roads[ids]`.
fn solve(
    roads: &[Paved],
    ids: &[usize],
    middle: DVec2,
    intersection: Option<Intersection>,
) -> Option<Crossing> {
    let mut arms: Vec<Arm> = Vec::new();
    let mut stubs = Vec::new();
    let mut problems: Vec<CrossingProblem> = Vec::new();
    // How far from the middle any arm can be inside the others: past
    // that, two roads lie one along the other.
    let widest = ids
        .iter()
        .map(|&r| road_half(&roads[r]))
        .fold(0.0, f64::max);
    let reach = 4.0 * widest + 20.0;
    let radius = intersection.as_ref().and_then(|i| i.corner_radius);
    // How far from the middle a road's end still stops in the crossing.
    let near_end = 2.0 * widest + 4.0;
    for &r in ids {
        let road = &roads[r];
        let others: Vec<&Paved> = ids
            .iter()
            .filter(|&&o| o != r)
            .map(|&o| &roads[o])
            .collect();
        let near: Near = road.near(middle)?;
        for forward in [true, false] {
            let sign = if forward { 1.0 } else { -1.0 };
            let mut inside = false;
            let leave = match leaving(road, near.along, sign, &others, reach, near_end) {
                Leaving::Left(leave) => leave,
                Leaving::Ends => {
                    stubs.push((road.id, near.along, forward));
                    continue;
                }
                Leaving::Along(past) => {
                    let out_at = point_along(road, past).map(|(p, _)| p);
                    let along: Vec<&&Paved> = others
                        .iter()
                        .filter(|o| out_at.is_some_and(|p| on_any(p, &[o])))
                        .collect();
                    let problem = CrossingProblem {
                        reason: ShapeReason::RunsAlong,
                        at: out_at.unwrap_or(middle),
                        roads: std::iter::once(road.id)
                            .chain(along.iter().map(|o| o.id))
                            .collect(),
                        names: std::iter::once(road.name())
                            .chain(along.iter().map(|o| o.name()))
                            .map(str::to_owned)
                            .collect(),
                    };
                    // The same road may come out of both sides.
                    if !problems
                        .iter()
                        .any(|p| p.to_string() == problem.to_string())
                    {
                        problems.push(problem);
                    }
                    inside = true;
                    past
                }
            };
            let (point, way) = point_along(road, leave)?;
            let out = way * sign;
            arms.push(Arm {
                road: r,
                id: road.id,
                forward,
                at: near.along,
                leave,
                mouth: leave,
                point,
                out,
                half: road_half(road),
                angle: out.y.atan2(out.x),
                edge_to: [None, None],
                inside,
            });
        }
    }
    let biggest = ids
        .iter()
        .copied()
        .reduce(|a, b| if roads[b].outranks(&roads[a]) { b } else { a })?;
    // Arms that hardly run on past the others, or end before their
    // corners round off, are stubs; find the outline again without them
    // until every arm is long enough. (An arm whose corner is too sharp to
    // round stays, refused.)
    loop {
        arms.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        let (corners, gaps, mut sharp) = round(roads, &mut arms, reach, radius);
        let short = arms.iter().enumerate().position(|(k, arm)| {
            let road = &roads[arm.road];
            if road.closed || arm.inside {
                return false;
            }
            let left = |along: f64| {
                if arm.forward {
                    road.length() - along
                } else {
                    along
                }
            };
            let corner_ends = corners.iter().filter_map(|cc| {
                if cc.arms.0 == k {
                    Some(cc.corner.minor_along)
                } else if cc.arms.1 == k {
                    Some(cc.corner.major_along)
                } else {
                    None
                }
            });
            // A stub ends in the crossing: one inside the others further
            // than that is a road laid along inside them, kept.
            left(arm.at) <= near_end
                && (left(arm.leave) < SHORTEST_ARM
                    || corner_ends.into_iter().any(|to| left(to) < 0.5))
        });
        if let Some(k) = short
            && arms.len() > 2
        {
            let arm = arms.remove(k);
            stubs.push((arm.id, arm.at, arm.forward));
            continue;
        }
        let outline = outline(roads, &arms, &corners, &gaps);
        sharp.retain(|p| !problems.iter().any(|q| q.to_string() == p.to_string()));
        problems.extend(sharp);
        let roads_there: Vec<InstanceId> = ids.iter().map(|&r| roads[r].id).collect();
        let priority = intersection
            .as_ref()
            .and_then(|i| i.main_road)
            .filter(|main| roads_there.contains(main))
            .unwrap_or(roads[biggest].id);
        return Some(Crossing {
            middle,
            roads: roads_there,
            biggest: roads[biggest].id,
            arms,
            corners,
            outline,
            stubs,
            problems,
            intersection,
            priority,
        });
    }
}

/// The corners and gaps round `arms` (sorted round), each arm's edges cut
/// and mouth set to match.
fn round(
    roads: &[Paved],
    arms: &mut [Arm],
    reach: f64,
    radius: Option<f64>,
) -> (Vec<CrossCorner>, Vec<Gap>, Vec<CrossingProblem>) {
    let n = arms.len();
    let mut corners = Vec::new();
    let mut gaps = Vec::new();
    let mut problems = Vec::new();
    for arm in arms.iter_mut() {
        arm.mouth = arm.leave;
        arm.edge_to = [None, None];
    }
    if n < 2 {
        return (corners, vec![Gap::Straight; n], problems);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (&arms[i], &arms[j]);
        let gap = (b.angle - a.angle)
            .rem_euclid(std::f64::consts::TAU)
            .to_degrees();
        let gap = if n == 2 && i == 1 {
            360.0
                - (arms[0].angle - arms[1].angle)
                    .rem_euclid(std::f64::consts::TAU)
                    .to_degrees()
        } else {
            gap
        };
        let (ra, rb) = (&roads[a.road], &roads[b.road]);
        let edge_a = a.point + right(a.out) * a.half;
        let edge_b = b.point - right(b.out) * b.half;
        let kind = if (180.0 - gap).abs() <= IN_LINE {
            Gap::Straight
        } else if gap < SHARPEST {
            let meet =
                meet_lines(edge_a, a.out, edge_b, b.out).filter(|p| p.distance(a.point) < reach);
            problems.push(CrossingProblem {
                reason: ShapeReason::SharpMeeting {
                    angle: gap as f32,
                    least: SHARPEST as f32,
                },
                at: meet.unwrap_or((a.point + b.point) / 2.0),
                roads: vec![ra.id, rb.id],
                names: vec![ra.name().to_owned(), rb.name().to_owned()],
            });
            meet.map_or(Gap::Straight, Gap::Point)
        } else if gap < 180.0 {
            match arm_corner(a, ra, b, rb, gap, radius) {
                Some(corner) => {
                    corners.push(CrossCorner {
                        arms: (i, j),
                        corner,
                    });
                    Gap::Corner(corners.len() - 1)
                }
                None => meet_lines(edge_a, a.out, edge_b, b.out).map_or(Gap::Straight, Gap::Point),
            }
        } else {
            // Round the outside of a bend: the edges carried back meet
            // behind the middle, not too far out.
            let reach = 2.0 * a.half.max(b.half) + 2.0;
            let apex = meet_lines(edge_a, a.out, edge_b, b.out)
                .filter(|p| (*p - edge_a).dot(a.out) < 1e-6 && (*p - edge_b).dot(b.out) < 1e-6)
                .filter(|p| p.distance(a.point) < reach && p.distance(b.point) < reach);
            match apex {
                Some(p) => Gap::Point(p),
                None => {
                    // Too wide a turn to meet near: round the back.
                    let back = (a.out + b.out).try_normalize().map_or(-a.out, |w| -w);
                    let middle = (a.point + b.point) / 2.0;
                    Gap::Point(middle + back * a.half.max(b.half))
                }
            }
        };
        gaps.push(kind);
    }
    // Each arm's edges: cut to where its corner leaves it, or to its
    // mouth where its edge meets the next arm's at a point; and its mouth
    // where the farther of those is.
    for (g, gap) in gaps.iter().enumerate() {
        let (i, j) = (g, (g + 1) % n);
        match *gap {
            Gap::Corner(c) => {
                let corner = corners[c].corner;
                arms[i].edge_to[0] = Some(corner.minor_along);
                arms[j].edge_to[1] = Some(corner.major_along);
            }
            Gap::Point(p) => {
                for (k, side) in [(i, 0), (j, 1)] {
                    let arm = &arms[k];
                    let reach = (p - arm.point).dot(arm.out).max(0.0);
                    arms[k].edge_to[side] = Some(arm.leave + arm.sign() * reach);
                }
            }
            Gap::Straight => {
                // Two arms of one road running on keep their edge; two
                // roads joining end to end keep theirs.
            }
        }
    }
    for arm in arms.iter_mut() {
        // Never past its road's end (a corner too sharp to round meets out
        // there).
        let road = &roads[arm.road];
        if !road.closed {
            for to in arm.edge_to.iter_mut().flatten() {
                *to = to.clamp(0.0, road.length());
            }
        }
        for to in arm.edge_to.iter().flatten() {
            if (to - arm.mouth) * arm.sign() > 0.0 {
                arm.mouth = *to;
            }
        }
    }
    for arm in arms.iter_mut() {
        if let Some((point, way)) = point_along(&roads[arm.road], arm.mouth) {
            arm.point = point;
            arm.out = way * arm.sign();
        }
    }
    (corners, gaps, problems)
}

/// Where lines `a + u·da` and `b + v·db` meet, if they aren't near
/// parallel.
fn meet_lines(a: DVec2, da: DVec2, b: DVec2, db: DVec2) -> Option<DVec2> {
    let denom = da.perp_dot(db);
    if denom.abs() < 1e-6 {
        return None;
    }
    let u = (b - a).perp_dot(db) / denom;
    Some(a + da * u)
}

/// The rounded corner between arm `a` (its right side) and the next arm
/// round, `b` (its left side), `gap` degrees apart: an arc of the corner
/// radius their two roads have (or `chosen`, an Intersection's), tangent
/// to both edges where they really are (found by Newton's method from
/// where it would be if both ran straight on).
fn arm_corner(
    a: &Arm,
    ra: &Paved,
    b: &Arm,
    rb: &Paved,
    gap: f64,
    chosen: Option<f64>,
) -> Option<Corner> {
    let (radius, least) = crate::junctions::corner_radii(&ra.settings, &rb.settings);
    let (radius, least) = chosen.map_or((radius, least), |r| (r, least.min(r)));
    let edge_a = a.point + right(a.out) * a.half;
    let edge_b = b.point - right(b.out) * b.half;
    let at = meet_lines(edge_a, a.out, edge_b, b.out)?;
    let half = gap.to_radians() / 2.0;
    let mut radius = radius;
    let mut tangent = radius / half.tan();
    let longest = (crate::junctions::LONGEST_TANGENT * radius).max(least / half.tan());
    if tangent > longest {
        tangent = longest;
        radius = tangent * half.tan();
    }
    let bisector = (a.out + b.out).try_normalize()?;
    let start = at + bisector * (radius / half.sin());
    // Which of each road's own sides the corner is on.
    let side_a = a.sign();
    let side_b = -b.sign();
    let miss = |c: DVec2| -> Option<DVec2> {
        let na = ra.near(c)?;
        let nb = rb.near(c)?;
        Some(DVec2::new(
            na.offset * side_a - (a.half + radius),
            nb.offset * side_b - (b.half + radius),
        ))
    };
    let mut center = start;
    let mut solved = false;
    if let Some(mut f) = miss(center) {
        let step = 1e-3;
        for _ in 0..20 {
            if f.length() < 1e-5 {
                break;
            }
            let (Some(fx), Some(fy)) = (
                miss(center + DVec2::X * step),
                miss(center + DVec2::Y * step),
            ) else {
                break;
            };
            let (dx, dy) = ((fx - f) / step, (fy - f) / step);
            let det = dx.x * dy.y - dy.x * dx.y;
            if det.abs() < 1e-9 {
                break;
            }
            let shift = DVec2::new(-f.x * dy.y + f.y * dy.x, -dx.x * f.y + dx.y * f.x) / det;
            center += shift.clamp_length_max(radius);
            match miss(center) {
                Some(next) => f = next,
                None => break,
            }
        }
        solved = f.length() < 0.01 && center.distance(start) < 2.0 * radius;
    }
    if !solved {
        center = start;
    }
    let tangent_on = |road: &Paved, arm: &Arm, side: f64| -> Option<(DVec2, f64)> {
        let near = road.near(center)?;
        let point = near.point + right(near.tangent) * side * arm.half;
        // On the arm, not round behind the middle.
        ((near.along - arm.at) * arm.sign() > -1e-6).then_some((point, near.along))
    };
    let straight = |arm: &Arm, way: DVec2| {
        let point = at + way * tangent;
        let along = arm.leave + arm.sign() * (point - arm.point).dot(arm.out);
        (point, along)
    };
    let (a_point, a_along) = if solved {
        tangent_on(ra, a, side_a).unwrap_or_else(|| straight(a, a.out))
    } else {
        straight(a, a.out)
    };
    let (b_point, b_along) = if solved {
        tangent_on(rb, b, side_b).unwrap_or_else(|| straight(b, b.out))
    } else {
        straight(b, b.out)
    };
    Some(Corner {
        point: at,
        minor_tangent: a_point,
        minor_along: a_along,
        major_tangent: b_point,
        major_along: b_along,
        center,
        radius,
    })
}

/// The edge of `arm` on `side` (of its way out) `along` units along its
/// road.
fn edge_at(road: &Paved, arm: &Arm, side: f64, along: f64) -> Option<DVec2> {
    let (point, way) = point_along(road, along)?;
    Some(point + right(way * arm.sign()) * side * arm.half)
}

/// The crossing's outline round its arms: each arm's mouth, left side
/// then right, then what lies between it and the next.
fn outline(roads: &[Paved], arms: &[Arm], corners: &[CrossCorner], gaps: &[Gap]) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::new();
    let push = |p: DVec2, out: &mut Vec<DVec2>| {
        if out.last().is_none_or(|q| q.distance(p) > 1e-4) {
            out.push(p);
        }
    };
    for (i, arm) in arms.iter().enumerate() {
        let road = &roads[arm.road];
        // Out along its left edge from where the corner before it leaves
        // it, across its mouth, and back in along its right.
        if let Some(to) = arm.edge_to[1]
            && let Some(p) = edge_at(road, arm, -1.0, to)
        {
            push(p, &mut out);
        }
        for side in [-1.0, 1.0] {
            if let Some(p) = edge_at(road, arm, side, arm.mouth) {
                push(p, &mut out);
            }
        }
        if let Some(to) = arm.edge_to[0]
            && let Some(p) = edge_at(road, arm, 1.0, to)
        {
            push(p, &mut out);
        }
        match gaps.get(i) {
            Some(Gap::Corner(c)) => {
                for p in corners[*c].corner.arc(0.0, 1.0) {
                    push(p, &mut out);
                }
            }
            Some(Gap::Point(p)) => push(*p, &mut out),
            _ => {}
        }
    }
    if out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-4 {
        out.pop();
    }
    out
}
