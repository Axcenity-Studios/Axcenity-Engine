//! How the Draw Road tool draws (`docs/architecture/splines.md`, Drawing
//! roads): its modes (a line of clicked points, curves of two clicks,
//! freehand by dragging, and a grid of streets between two corners) and
//! what the next point snaps to (roads already there, their ends, whole
//! angles, and the heading of a road beside it).
//!
//! Everything here is seen from above (X and Z) and works on plain
//! points, so it's tested without a viewport.

use axcenity_render::glam::{Vec2, Vec3};

/// How the Draw Road tool draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DrawMode {
    /// Click each point; the road runs through them.
    #[default]
    Line,
    /// Each stretch is two clicks: where it bends towards, then where it
    /// ends.
    Curve,
    /// Hold the button and drag; letting go finishes the road.
    Free,
    /// Click two corners for a grid of streets between them.
    Grid,
    /// Click the middle of a roundabout, then how far out its ring runs.
    Roundabout,
}

/// What the next point snaps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadSnaps {
    /// A road's middle, for a junction in one click.
    pub roads: bool,
    /// A road's end, to carry on from it.
    pub ends: bool,
    /// A road's own points, the middle of each stretch between them and
    /// where it crosses another road.
    pub points: bool,
    /// Turns of whole steps of the Rotate snap.
    pub angles: bool,
    /// The heading of a road nearby, to run beside it.
    pub parallel: bool,
}

impl Default for RoadSnaps {
    fn default() -> Self {
        Self {
            roads: true,
            ends: true,
            points: true,
            angles: true,
            parallel: true,
        }
    }
}

/// A road already in the world, as the tool snaps to it: its line (the
/// middle of the road) and how far its edges are from it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NearbyRoad {
    pub line: Vec<Vec3>,
    pub half: f32,
    /// A ring, with no ends to snap to.
    pub closed: bool,
    /// The spots on it the mouse snaps to besides its ends: its points
    /// ([`Snapped::Point`]), the middle of each stretch between two
    /// ([`Snapped::Middle`]) and where it crosses another road
    /// ([`Snapped::Junction`]), on its line.
    pub targets: Vec<(Vec3, Snapped)>,
}

/// One road of a grid: its points and whether it's a ring.
#[derive(Clone, Debug, PartialEq)]
pub struct Street {
    pub points: Vec<Vec3>,
    pub closed: bool,
}

/// What a point snapped to, for the marker and label at the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snapped {
    /// The end of a road already there.
    End,
    /// One of a road's own points.
    Point,
    /// The middle of a stretch between two of a road's points.
    Middle,
    /// Where two roads cross.
    Junction,
    /// Anywhere on a road already there: the new one makes a junction.
    Road,
    /// The heading of a road nearby.
    Parallel,
}

impl Snapped {
    /// Whether a leg ending here joins the road it's on.
    pub fn joins(self) -> bool {
        self != Snapped::Parallel
    }

    /// The word at the mouse; `track`: a railway is being laid, so it
    /// says track, not road.
    pub fn label(self, track: bool) -> &'static str {
        use axcenity_locale::tr;
        match self {
            Snapped::End => tr("End"),
            Snapped::Point => tr("Point"),
            Snapped::Middle => tr("Middle"),
            Snapped::Junction => tr("Junction"),
            Snapped::Road if track => tr("On track"),
            Snapped::Road => tr("On road"),
            Snapped::Parallel if track => tr("Beside track"),
            Snapped::Parallel => tr("Beside road"),
        }
    }

    /// Which wins when two spots are as near: an end, then a junction,
    /// a point and a middle.
    fn rank(self) -> u8 {
        match self {
            Snapped::End => 0,
            Snapped::Junction => 1,
            Snapped::Point => 2,
            Snapped::Middle => 3,
            Snapped::Road | Snapped::Parallel => 4,
        }
    }
}

/// How near a road's end or point the mouse must be (units, from above)
/// to snap to it, where the Scene view doesn't say
/// ([`snap_to_roads_within`] takes a reach measured on screen): tests.
#[cfg(test)]
const END_REACH: f32 = 6.0;
/// How far past a road's edge the mouse may be to snap onto its middle.
const ROAD_REACH: f32 = 2.0;
/// How near a road's heading a leg must be (degrees) to run parallel to
/// it, and how far away that road may be (units).
const PARALLEL_WITHIN: f32 = 6.0;
const PARALLEL_REACH: f32 = 80.0;

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// The point of `line` nearest `at` from above, how far it is, and the
/// line's heading there.
fn nearest_on(line: &[Vec3], at: Vec2) -> Option<(Vec3, f32, Vec2)> {
    let mut best: Option<(Vec3, f32, Vec2)> = None;
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let step = flat(b) - flat(a);
        let length_sq = step.length_squared();
        if length_sq < 1e-8 {
            continue;
        }
        let t = ((at - flat(a)).dot(step) / length_sq).clamp(0.0, 1.0);
        let point = a.lerp(b, t);
        let distance = flat(point).distance(at);
        if best.is_none_or(|(_, d, _)| distance < d) {
            best = Some((point, distance, step.normalize()));
        }
    }
    best
}

/// Where a road end or a road's middle near `at` (from above) puts the
/// next point, if `snaps` takes it: an end or point before a middle.
#[cfg(test)]
pub fn snap_to_roads(at: Vec3, roads: &[NearbyRoad], snaps: RoadSnaps) -> Option<(Vec3, Snapped)> {
    snap_to_roads_within(at, roads, snaps, END_REACH)
}

/// [`snap_to_roads`] catching an end, point, middle or junction within
/// `reach` units of `at` from above (the Scene view gives the same reach
/// on screen whatever the zoom): the nearest of them (an end first when
/// two are about as near), then anywhere on a road within its width.
pub fn snap_to_roads_within(
    at: Vec3,
    roads: &[NearbyRoad],
    snaps: RoadSnaps,
    reach: f32,
) -> Option<(Vec3, Snapped)> {
    let here = flat(at);
    let mut spots: Vec<(Vec3, Snapped)> = Vec::new();
    for road in roads {
        if snaps.ends && !road.closed {
            for end in [road.line.first(), road.line.last()].into_iter().flatten() {
                spots.push((*end, Snapped::End));
            }
        }
        if snaps.points {
            spots.extend(road.targets.iter().copied());
        }
    }
    // The nearest, an end ahead of a junction, a point and a middle by a
    // tenth of the reach each: a road's end where another's stretch has
    // its middle is the end.
    let score = |kind: Snapped, d: f32| d + f32::from(kind.rank()) * reach * 0.1;
    let nearest = spots
        .into_iter()
        .map(|(spot, kind)| (spot, kind, flat(spot).distance(here)))
        .filter(|&(_, _, d)| d <= reach)
        .min_by(|a, b| score(a.1, a.2).total_cmp(&score(b.1, b.2)));
    if let Some((spot, kind, _)) = nearest {
        return Some((spot, kind));
    }
    if snaps.roads {
        let on = roads
            .iter()
            .filter_map(|road| {
                let (point, distance, _) = nearest_on(&road.line, here)?;
                (distance <= road.half + ROAD_REACH).then_some((road, point, distance))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((road, point, _)) = on {
            // On the road's last stretch as long as it's wide, the end:
            // a click on the end of a road carries it on (Paul clicked on
            // his track's end and got a second track).
            let end = [road.line.first(), road.line.last()]
                .into_iter()
                .flatten()
                .find(|end| {
                    snaps.ends && !road.closed && flat(**end).distance(flat(point)) <= road.half
                });
            if let Some(&end) = end {
                return Some((end, Snapped::End));
            }
            return Some((point, Snapped::Road));
        }
    }
    None
}

/// The spots on `line` (a road's, every few units) the mouse snaps to
/// besides its ends: its own `points` (as placed on the line), the middle
/// of each stretch between two, and where it crosses each of `others`.
pub fn targets_on(line: &[Vec3], points: &[Vec3], others: &[&[Vec3]]) -> Vec<(Vec3, Snapped)> {
    let mut out = Vec::new();
    // Each point, on the line, and how far along it that is.
    let mut along_of = Vec::new();
    for &point in points {
        if let Some((on, _, _)) = nearest_on(line, flat(point)) {
            along_of.push(distance_along(line, on));
            out.push((on, Snapped::Point));
        }
    }
    for pair in along_of.windows(2) {
        out.push((
            point_along(line, (pair[0] + pair[1]) / 2.0),
            Snapped::Middle,
        ));
    }
    for other in others {
        for (a, b) in line.iter().zip(line.iter().skip(1)) {
            for (c, d) in other.iter().zip(other.iter().skip(1)) {
                if let Some(t) = crossing(flat(*a), flat(*b), flat(*c), flat(*d)) {
                    out.push((a.lerp(*b, t), Snapped::Junction));
                }
            }
        }
    }
    // A road's first and last points are its ends.
    out.retain(|(spot, kind)| {
        *kind != Snapped::Point
            || [line.first(), line.last()]
                .into_iter()
                .flatten()
                .all(|end| flat(*end).distance(flat(*spot)) > 0.5)
    });
    out
}

/// Units from the start of `line` to `on` (a spot on it), from above.
fn distance_along(line: &[Vec3], on: Vec3) -> f32 {
    let here = flat(on);
    let mut walked = 0.0;
    let mut best = (f32::MAX, 0.0);
    for pair in line.windows(2) {
        let (a, b) = (flat(pair[0]), flat(pair[1]));
        let step = b - a;
        let length = step.length();
        let t = if length > 1e-6 {
            ((here - a).dot(step) / (length * length)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let off = (a + step * t).distance(here);
        if off < best.0 {
            best = (off, walked + length * t);
        }
        walked += length;
    }
    best.1
}

/// The spot `along` units along `line` from its start, from above.
fn point_along(line: &[Vec3], along: f32) -> Vec3 {
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let length = flat(pair[1]).distance(flat(pair[0]));
        if walked + length >= along && length > 0.0 {
            return pair[0].lerp(pair[1], (along - walked) / length);
        }
        walked += length;
    }
    line.last().copied().unwrap_or_default()
}

/// How far along `a`-`b` it crosses `c`-`d` (0 to 1), if it does.
fn crossing(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<f32> {
    let (r, s) = (b - a, d - c);
    let across = r.perp_dot(s);
    if across.abs() < 1e-9 {
        return None;
    }
    let t = (c - a).perp_dot(s) / across;
    let u = (c - a).perp_dot(r) / across;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// The heading of a road near `from` that a leg heading `way` (from
/// above) runs within [`PARALLEL_WITHIN`] of, either way along it.
pub fn parallel_heading(from: Vec3, way: Vec2, roads: &[NearbyRoad]) -> Option<Vec2> {
    let way = way.try_normalize()?;
    let near = flat(from);
    let mut best: Option<(f32, Vec2)> = None;
    for road in roads {
        let Some((_, distance, heading)) = nearest_on(&road.line, near) else {
            continue;
        };
        if distance > PARALLEL_REACH {
            continue;
        }
        let heading = if heading.dot(way) < 0.0 {
            -heading
        } else {
            heading
        };
        let off = heading.angle_to(way).abs().to_degrees();
        if off <= PARALLEL_WITHIN && best.is_none_or(|(o, _)| off < o) {
            best = Some((off, heading));
        }
    }
    best.map(|(_, heading)| heading)
}

/// The points a curve stretch adds after `from`, bending towards `bend`
/// and ending at `to`: a quadratic curve about every `step` units, the
/// last point `to` (`from` itself left out).
pub fn curve_points(from: Vec3, bend: Vec3, to: Vec3, step: f32) -> Vec<Vec3> {
    let length = from.distance(bend) + bend.distance(to);
    let count = ((length / step.max(1.0)).ceil() as usize).clamp(2, 64);
    (1..=count)
        .map(|i| {
            let t = i as f32 / count as f32;
            let u = 1.0 - t;
            from * (u * u) + bend * (2.0 * u * t) + to * (t * t)
        })
        .collect()
}

/// The most a curve turns between two of the points it's laid through,
/// degrees: the road's Spline curves smoothly through them, so a few
/// points make the whole bend (Paul, 2026-12-30: a curve made "a lot of
/// sections").
pub const CURVE_TURN_PER_POINT: f32 = 30.0;
/// The most units between two of a curve's points over uneven ground, so
/// a long, gentle one still follows it. On even ground the turn alone
/// says how many ([`curve_stops_over`]).
pub const CURVE_LONGEST_STRETCH: f32 = 150.0;

/// The points a curve stretch is laid through after `from`, bending
/// towards `bend` and ending at `to`: as few as keep the road's smooth
/// curve through them on the quadratic curve from `from` to `to` (a point
/// for each [`CURVE_TURN_PER_POINT`] degrees it turns, at least two
/// stretches, none longer than [`CURVE_LONGEST_STRETCH`]), evenly along
/// it, the last `to` (`from` itself left out).
pub fn curve_stops(from: Vec3, bend: Vec3, to: Vec3) -> Vec<Vec3> {
    curve_stops_over(from, bend, to, CURVE_LONGEST_STRETCH)
}

/// [`curve_stops`] with no stretch longer than `longest` units: infinite
/// over even ground, where more points would only be more to drag.
pub fn curve_stops_over(from: Vec3, bend: Vec3, to: Vec3, longest: f32) -> Vec<Vec3> {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let (into, out) = (flat(bend) - flat(from), flat(to) - flat(bend));
    let turn = if into.length() > 1e-3 && out.length() > 1e-3 {
        into.angle_to(out).abs().to_degrees()
    } else {
        0.0
    };
    // The curve finely, and how far along it each fine point is.
    let fine = curve_points(from, bend, to, 1.0);
    let mut along = Vec::with_capacity(fine.len());
    let mut total = 0.0;
    let mut last = from;
    for &p in &fine {
        total += last.distance(p);
        along.push(total);
        last = p;
    }
    let count = ((turn / CURVE_TURN_PER_POINT).ceil() as usize)
        .max((total / longest).ceil() as usize)
        .clamp(2, 24);
    (1..=count)
        .map(|i| {
            if i == count {
                return to;
            }
            let want = total * i as f32 / count as f32;
            let k = along.partition_point(|&a| a < want).min(fine.len() - 1);
            let (a, b) = (if k == 0 { from } else { fine[k - 1] }, fine[k]);
            let (da, db) = (if k == 0 { 0.0 } else { along[k - 1] }, along[k]);
            let t = if db > da {
                (want - da) / (db - da)
            } else {
                0.0
            };
            a.lerp(b, t)
        })
        .collect()
}

/// Points a grid's rounded corner is laid through.
const CORNER_STEPS: usize = 6;

/// The streets of a grid between corners `a` and `b` (from above, along X
/// and Z) with blocks about `block` units across: a ring round its edge,
/// its corners rounded so a road `half` units from its middle to its outer
/// edge turns them cleanly, and a street across from one side of the ring
/// to the other between each two blocks, ending in the ring's middle so
/// each meets it at a junction. Heights are left at `a`'s; the caller
/// puts them on the ground.
pub fn grid_streets(a: Vec3, b: Vec3, block: f32, half: f32) -> Vec<Street> {
    let (low, high) = (a.min(b), a.max(b));
    let size = Vec2::new(high.x - low.x, high.z - low.z);
    if size.x < 1.0 || size.y < 1.0 {
        return Vec::new();
    }
    let block = block.max(10.0);
    let across = |span: f32| ((span / block).round() as usize).max(1);
    let (columns, rows) = (across(size.x), across(size.y));
    let cell = Vec2::new(size.x / columns as f32, size.y / rows as f32);
    let radius = (half + 8.0).min(cell.x / 2.0).min(cell.y / 2.0);
    let y = a.y;
    let at = |x: f32, z: f32| Vec3::new(x, y, z);
    // Round the ring, the corners' middles and where each arc starts.
    let corners = [
        (Vec2::new(high.x - radius, low.z + radius), -90.0f32),
        (Vec2::new(high.x - radius, high.z - radius), 0.0),
        (Vec2::new(low.x + radius, high.z - radius), 90.0),
        (Vec2::new(low.x + radius, low.z + radius), 180.0),
    ];
    let mut ring = Vec::new();
    for (middle, from) in corners {
        for step in 0..=CORNER_STEPS {
            let angle = (from + 90.0 * step as f32 / CORNER_STEPS as f32).to_radians();
            ring.push(at(
                middle.x + radius * angle.cos(),
                middle.y + radius * angle.sin(),
            ));
        }
    }
    let mut streets = vec![Street {
        points: ring,
        closed: true,
    }];
    for i in 1..columns {
        let x = low.x + cell.x * i as f32;
        streets.push(Street {
            points: vec![at(x, low.z), at(x, high.z)],
            closed: false,
        });
    }
    for j in 1..rows {
        let z = low.z + cell.y * j as f32;
        streets.push(Street {
            points: vec![at(low.x, z), at(high.x, z)],
            closed: false,
        });
    }
    streets
}

/// Units at least between a roundabout's middle and the inside of its
/// ring: an island about 3 m across, a mini roundabout's.
pub const SMALLEST_ISLAND: f32 = 4.0;

/// The line of a roundabout's ring round `middle` (from above, along X and
/// Z) out to `edge`, the mouse: a circle through it, never so small that
/// a road `half` units from its line to its outer edge leaves less than
/// [`SMALLEST_ISLAND`] in the middle, through a point about every `step`
/// units (at least 12). Heights are left at `middle`'s; the caller puts
/// them on the ground.
pub fn roundabout_ring(middle: Vec3, edge: Vec3, half: f32, step: f32) -> Vec<Vec3> {
    let radius = roundabout_radius(middle, edge, half);
    let count = ((std::f32::consts::TAU * radius / step.max(1.0)).ceil() as usize).max(12);
    (0..count)
        .map(|k| {
            let angle = std::f32::consts::TAU * k as f32 / count as f32;
            Vec3::new(
                middle.x + radius * angle.cos(),
                middle.y,
                middle.z + radius * angle.sin(),
            )
        })
        .collect()
}

/// How far a roundabout's ring round `middle` runs from it, out to the
/// mouse at `edge` ([`roundabout_ring`]).
pub fn roundabout_radius(middle: Vec3, edge: Vec3, half: f32) -> f32 {
    flat(middle)
        .distance(flat(edge))
        .max(half + SMALLEST_ISLAND)
}

/// `line` with a point about every `step` units between its points, so
/// each can be put on the ground; round to its first point again when
/// `closed` (which isn't repeated).
pub fn filled(line: &[Vec3], step: f32, closed: bool) -> Vec<Vec3> {
    let mut stretch = line.to_vec();
    if closed && let Some(&first) = line.first() {
        stretch.push(first);
    }
    let mut out = Vec::new();
    for pair in stretch.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let count = ((flat(a).distance(flat(b)) / step.max(1.0)).ceil() as usize).max(1);
        if out.is_empty() {
            out.push(a);
        }
        for i in 1..=count {
            out.push(a.lerp(b, i as f32 / count as f32));
        }
    }
    if closed {
        out.pop();
    }
    out
}

/// A road drawn through `points` (on the ground) raised `height` units
/// (lowered, when it's negative): each point with how much of `height`
/// it's raised by, 0 to 1. With `ramp` (units along the road), an open
/// road eases up from the ground at each end over that far, a point added
/// where each ramp tops out; a ring, or without `ramp`, is raised all
/// along.
pub fn lifted(points: &[Vec3], height: f32, ramp: Option<f32>, closed: bool) -> Vec<(Vec3, f32)> {
    let raise = |p: Vec3, share: f32| (p + Vec3::Y * height * share, share);
    let ramp = match ramp {
        Some(ramp) if ramp > 0.0 && !closed && points.len() >= 2 => ramp,
        _ => return points.iter().map(|&p| raise(p, 1.0)).collect(),
    };
    let mut along = vec![0.0];
    for pair in points.windows(2) {
        along.push(along.last().unwrap() + flat(pair[1]).distance(flat(pair[0])));
    }
    let length = *along.last().unwrap();
    // Where the ramps top out, or the middle on a road too short for both.
    let tops: Vec<f32> = if 2.0 * ramp < length {
        vec![ramp, length - ramp]
    } else {
        vec![length / 2.0]
    };
    let mut marks: Vec<(f32, Vec3)> = along.iter().copied().zip(points.iter().copied()).collect();
    for top in tops {
        if marks.iter().any(|(d, _)| (d - top).abs() < 1.0) {
            continue;
        }
        let k = along
            .partition_point(|&d| d < top)
            .clamp(1, points.len() - 1);
        let t = (top - along[k - 1]) / (along[k] - along[k - 1]).max(1e-6);
        marks.push((top, points[k - 1].lerp(points[k], t)));
    }
    marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    marks
        .into_iter()
        .map(|(d, p)| raise(p, (d / ramp).min((length - d) / ramp).clamp(0.0, 1.0)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avenue() -> NearbyRoad {
        NearbyRoad {
            line: vec![Vec3::new(-100.0, 2.0, 0.0), Vec3::new(100.0, 2.0, 0.0)],
            half: 12.0,
            closed: false,
            targets: Vec::new(),
        }
    }

    #[test]
    fn the_mouse_snaps_to_a_road_end_before_its_middle_and_only_when_asked() {
        let roads = [avenue()];
        let on = RoadSnaps::default();
        // Over the road: onto its middle, at its height.
        let (at, kind) = snap_to_roads(Vec3::new(30.0, 0.0, 9.0), &roads, on).unwrap();
        assert_eq!(kind, Snapped::Road);
        assert!(at.distance(Vec3::new(30.0, 2.0, 0.0)) < 1e-4, "{at}");
        // Near its end: the end.
        let (at, kind) = snap_to_roads(Vec3::new(97.0, 0.0, 4.0), &roads, on).unwrap();
        assert_eq!(kind, Snapped::End);
        assert_eq!(at, Vec3::new(100.0, 2.0, 0.0));
        // Off it, or with snapping off: nothing.
        assert_eq!(snap_to_roads(Vec3::new(30.0, 0.0, 20.0), &roads, on), None);
        let off = RoadSnaps {
            roads: false,
            ends: false,
            ..on
        };
        assert_eq!(snap_to_roads(Vec3::new(30.0, 0.0, 9.0), &roads, off), None);
    }

    #[test]
    fn every_point_middle_and_crossing_of_a_road_is_a_spot_to_snap_to() {
        let line: Vec<Vec3> = (0..=50)
            .map(|i| Vec3::new(-100.0 + i as f32 * 4.0, 2.0, 0.0))
            .collect();
        let points = [
            Vec3::new(-100.0, 2.0, 0.0),
            Vec3::new(-20.0, 3.0, 0.5),
            Vec3::new(100.0, 2.0, 0.0),
        ];
        let across = [Vec3::new(30.0, 2.0, -50.0), Vec3::new(30.0, 2.0, 50.0)];
        let targets = targets_on(&line, &points, &[&across]);
        let kinds = |kind| -> Vec<f32> {
            targets
                .iter()
                .filter(|(_, k)| *k == kind)
                .map(|(at, _)| at.x)
                .collect()
        };
        // Its first and last points are its ends, not points.
        assert_eq!(kinds(Snapped::Point), vec![-20.0]);
        let middles = kinds(Snapped::Middle);
        assert_eq!(middles.len(), 2);
        assert!((middles[0] + 60.0).abs() < 0.1 && (middles[1] - 40.0).abs() < 0.1);
        assert_eq!(kinds(Snapped::Junction), vec![30.0]);
        let road = NearbyRoad {
            targets,
            ..avenue()
        };
        let roads = [road];
        let on = RoadSnaps::default();
        // Within the reach: the point, on its line.
        let (at, kind) = snap_to_roads_within(Vec3::new(-21.0, 0.0, 1.5), &roads, on, 3.0).unwrap();
        assert_eq!(kind, Snapped::Point);
        assert_eq!(at, Vec3::new(-20.0, 2.0, 0.0));
        let (_, kind) = snap_to_roads_within(Vec3::new(31.0, 0.0, 1.0), &roads, on, 3.0).unwrap();
        assert_eq!(kind, Snapped::Junction);
        // Past it (zoomed in, the same distance is farther on screen): on
        // the road.
        let (_, kind) = snap_to_roads_within(Vec3::new(-21.0, 0.0, 1.5), &roads, on, 1.0).unwrap();
        assert_eq!(kind, Snapped::Road);
        // With Road points off, only the road.
        let no_points = RoadSnaps {
            points: false,
            ..on
        };
        let (_, kind) =
            snap_to_roads_within(Vec3::new(-21.0, 0.0, 1.5), &roads, no_points, 3.0).unwrap();
        assert_eq!(kind, Snapped::Road);
    }

    #[test]
    fn a_leg_nearly_beside_a_road_takes_its_heading() {
        let roads = [avenue()];
        let from = Vec3::new(-50.0, 0.0, 40.0);
        // 4 degrees off, going back along it.
        let way = Vec2::new(-1.0, 4f32.to_radians().tan());
        assert_eq!(
            parallel_heading(from, way, &roads),
            Some(Vec2::new(-1.0, 0.0))
        );
        // 20 degrees off: not parallel.
        let way = Vec2::new(1.0, 20f32.to_radians().tan());
        assert_eq!(parallel_heading(from, way, &roads), None);
        // Too far away.
        assert_eq!(
            parallel_heading(Vec3::new(0.0, 0.0, 200.0), Vec2::X, &roads),
            None
        );
    }

    #[test]
    fn a_curve_bends_towards_its_middle_click_and_ends_on_its_last() {
        let (from, bend, to) = (
            Vec3::ZERO,
            Vec3::new(50.0, 0.0, 0.0),
            Vec3::new(50.0, 0.0, 50.0),
        );
        let points = curve_points(from, bend, to, 10.0);
        assert_eq!(*points.last().unwrap(), to);
        assert!(points.len() >= 8, "{}", points.len());
        // Its middle is between the corner and the straight line.
        let middle = points[points.len() / 2 - 1].lerp(points[points.len() / 2], 0.5);
        assert!(middle.x > 25.0 && middle.z < 25.0, "{middle}");
        // Its turns are gentle.
        let mut legs = vec![from];
        legs.extend(points);
        for three in legs.windows(3) {
            let (a, b) = (flat(three[1] - three[0]), flat(three[2] - three[1]));
            assert!(a.angle_to(b).abs().to_degrees() < 20.0);
        }
    }

    /// The heading of `line` (from above) at each fine step, degrees.
    fn turns(line: &[axcenity_core::Vector3]) -> Vec<f32> {
        line.windows(3)
            .map(|w| {
                let a = Vec2::new(w[1].x - w[0].x, w[1].z - w[0].z);
                let b = Vec2::new(w[2].x - w[1].x, w[2].z - w[1].z);
                a.angle_to(b).abs().to_degrees()
            })
            .collect()
    }

    #[test]
    fn a_curve_is_laid_through_a_few_points_and_the_spline_rounds_it_smoothly() {
        use axcenity_core::spline::{ControlPoint, SplineCurve};
        // A straight, then a right-angle curve on from it, its bend
        // straight on from the straight.
        let (start, from, bend, to) = (
            Vec3::new(-150.0, 0.0, 0.0),
            Vec3::ZERO,
            Vec3::new(100.0, 0.0, 0.0),
            Vec3::new(100.0, 0.0, 100.0),
        );
        let stops = curve_stops(from, bend, to);
        // Paul's curve had 17 points; a right angle needs three.
        assert_eq!(stops.len(), 3, "{stops:?}");
        assert_eq!(*stops.last().unwrap(), to);
        let mut points = vec![start, from];
        points.extend(&stops);
        let controls: Vec<ControlPoint> = points
            .iter()
            .map(|p| ControlPoint::at(axcenity_core::Vector3::new(p.x, p.y, p.z)))
            .collect();
        let curve = SplineCurve::new(&controls, false).unwrap();
        let line = curve.polyline(1.0);
        // No kink anywhere, at the joint with the straight either: under
        // 2 degrees a unit (the curve's own, about 1).
        let sharpest = turns(&line).into_iter().fold(0.0, f32::max);
        assert!(sharpest < 2.0, "sharpest turn {sharpest} degrees a unit");
        // And the road follows the curve drawn, within a unit and a half.
        for p in curve_points(from, bend, to, 2.0) {
            let near = line
                .iter()
                .map(|q| Vec2::new(q.x - p.x, q.z - p.z).length())
                .fold(f32::MAX, f32::min);
            assert!(near < 1.5, "{p} is {near} off the road");
        }
        // A gentle curve still gets a middle point, a long one more.
        assert_eq!(
            curve_stops(from, bend, Vec3::new(200.0, 0.0, 20.0)).len(),
            2
        );
        assert!(
            curve_stops(
                from,
                Vec3::new(400.0, 0.0, 0.0),
                Vec3::new(800.0, 0.0, 60.0)
            )
            .len()
                >= 6
        );
    }

    #[test]
    fn a_grid_is_a_rounded_ring_with_streets_across_it_between_whole_blocks() {
        let streets = grid_streets(
            Vec3::new(0.0, 3.0, 0.0),
            Vec3::new(250.0, 3.0, -120.0),
            120.0,
            17.0,
        );
        // Two blocks across X (one street between them), one along Z.
        assert_eq!(streets.len(), 2);
        let ring = &streets[0];
        assert!(ring.closed);
        assert!(ring.points.iter().all(|p| p.y == 3.0));
        // The ring keeps to the grid's edge and rounds its corners.
        let (low_x, high_x) = ring
            .points
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.x), h.max(p.x)));
        assert!(low_x.abs() < 1e-3 && (high_x - 250.0).abs() < 1e-3);
        assert!(
            ring.points
                .iter()
                .all(|p| p.distance(Vec3::new(0.0, 3.0, 0.0)) > 5.0),
            "no square corner"
        );
        let across = &streets[1];
        assert!(!across.closed);
        assert_eq!(
            across.points,
            [Vec3::new(125.0, 3.0, -120.0), Vec3::new(125.0, 3.0, 0.0)]
        );
        assert!(grid_streets(Vec3::ZERO, Vec3::new(0.5, 0.0, 50.0), 100.0, 10.0).is_empty());
        assert_eq!(
            filled(&across.points, 40.0, false).len(),
            4,
            "120 units in 3 steps"
        );
        let ring_points = filled(&ring.points, 30.0, true);
        assert_ne!(
            ring_points.first(),
            ring_points.last(),
            "a ring's first point isn't repeated"
        );
    }

    #[test]
    fn a_raised_road_ramps_up_from_the_ground_at_each_end() {
        let line = [Vec3::ZERO, Vec3::new(100.0, 0.0, 0.0)];
        let raised = lifted(&line, 10.0, Some(30.0), false);
        let heights: Vec<(f32, f32)> = raised
            .iter()
            .map(|(p, _)| ((p.x * 100.0).round() / 100.0, (p.y * 100.0).round() / 100.0))
            .collect();
        assert_eq!(
            heights,
            [(0.0, 0.0), (30.0, 10.0), (70.0, 10.0), (100.0, 0.0)]
        );
        assert_eq!(raised[0].1, 0.0);
        assert_eq!(raised[1].1, 1.0);
        // Too short for two ramps: up to a point half-way, not all the way.
        let short = lifted(&line, 10.0, Some(80.0), false);
        assert_eq!(short.len(), 3);
        assert!((short[1].0.y - 10.0 * 50.0 / 80.0).abs() < 1e-4);
        // A ring, or no ramps: raised all along.
        assert!(
            lifted(&line, 10.0, None, false)
                .iter()
                .all(|(p, s)| p.y == 10.0 && *s == 1.0)
        );
        assert!(
            lifted(&line, -5.0, Some(30.0), true)
                .iter()
                .all(|(p, _)| p.y == -5.0)
        );
    }
}
