//! Where paved roads meet (`docs/architecture/splines.md`, Junctions): a
//! T-junction where one road ends on another, or a crossing where it runs
//! over it. Of two paved TerrainPaths that meet, the bigger one
//! ([`Paved::outranks`]: wider, then with curbs, then longer, then by its
//! Spline's name) goes on as it is, and the other one gives way:
//!
//! - **Heights**: the smaller road's line comes to the bigger one's height
//!   where it meets it, blending back to its own over its span and
//!   [`BLEND`] units more ([`meet_majors`], run by `road_line`), so the two
//!   surfaces meet without a step and Apply shapes the ground the same.
//! - **What's cut**: inside the bigger road the smaller road's paint stops
//!   (at a stop line, and a zebra crossing with `Crosswalks`), its surface
//!   sinks under the bigger one's, and its curbs, sidewalks and edge lines
//!   stop where its corners begin. The bigger road's curbs, sidewalks and
//!   edge line are cut across the mouth on that side ([`Cuts`]).
//! - **Corners** ([`Corner`]): each side of each mouth rounds off between
//!   the two roads' edges with an arc ([`CURB_RETURN`] units with curbs on
//!   both, [`ROAD_CORNER`] without), which the smaller road fills with
//!   surface and, with curbs, a curb and sidewalk round the arc.
//! - **Crossings** (`crate::crossings`): what's cut and laid is worked out
//!   for the whole place where roads meet at once, from all its arms sorted
//!   round by angle, so any number of roads from two up gets one corner
//!   between each two neighbouring arms, and one outline every road's
//!   paint, edges and curbs stop at ([`Laid`], laid by `lay_crossing`).
//!   Only the heights and the cut under the bigger road's surface are still
//!   worked out pair by pair.
//!
//! Everything is worked out seen from above, along each road's line every
//! unit (`roads::SPACING`), the same on every
//! device. Only paved roads (a `Surface`) take part: a trail crossing a
//! road is only paint.

use axcenity_core::spline::{Elevation, SplineCurve};
use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::{DVec2, Vec3};

use crate::paths::{
    Bigger, CURB_WIDTH, GUTTER, PathSettings, PavedBeside, PavedCorner, Surface, curve_points,
    spline_of,
};

/// Units of curb return round a corner where both roads have curbs (about
/// 4 m), at least the curb and sidewalk behind it and a little more.
pub const CURB_RETURN: f64 = 12.0;
/// Units the edges round off over where a road without curbs meets another.
pub const ROAD_CORNER: f64 = 6.0;
/// Units past a bigger road's span over which a smaller road's height
/// blends from the bigger one's back to its own.
pub const BLEND: f32 = 12.0;
/// Units a corner's straight edges may run before its arc, against its
/// radius: a sharp corner gets a smaller arc rather than a long one, so
/// its two sides round off over about the same length.
pub(crate) const LONGEST_TANGENT: f64 = 1.25;
/// Sharper than this (degrees between the two roads) and the corner isn't
/// rounded: the roads run nearly side by side.
const SHALLOWEST: f64 = 10.0;

/// A paved road, seen from above.
#[derive(Clone, Debug)]
pub struct Paved {
    pub id: InstanceId,
    pub settings: PathSettings,
    /// Its line every `spacing` units ([`curve_points`], as its road's
    /// line), X and Z, and how far along it each point is.
    pub plan: Vec<DVec2>,
    pub along: Vec<f64>,
    /// Whether any stretch of it is off the ground (a SplinePoint's
    /// `Elevation`): then it only meets roads at about its height
    /// ([`elevation::meeting`](crate::elevation::meeting)).
    pub lifted: bool,
    /// A ring (its Spline `Closed`): its plan runs round to its first
    /// point again, so everywhere near it is beside it.
    pub closed: bool,
    /// What its `JunctionControl` asks for where it meets others.
    pub control: crate::junction_control::Control,
    /// The Intersections inside it: what the junctions it's in do
    /// differently from what their roads ask.
    pub intersections: Vec<crate::intersections::Intersection>,
    name: String,
    /// `plan` in blocks, for [`near`](Self::near).
    index: crate::plan_index::PlanIndex,
}

impl Paved {
    /// Every enabled paved TerrainPath in the Workspace with a curve, in
    /// tree order.
    pub fn all(world: &World, spacing: f32) -> Vec<Paved> {
        world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter_map(|id| Paved::of(world, id, spacing))
            .collect()
    }

    /// The paved TerrainPath `id`, if it's one.
    pub fn of(world: &World, id: InstanceId, spacing: f32) -> Option<Paved> {
        let settings = PathSettings::of(world.get(id)?)?;
        // A railway meets roads at level crossings, not junctions.
        if matches!(settings.surface, Surface::None | Surface::Track) || settings.width <= 0.0 {
            return None;
        }
        let spline = spline_of(world, id)?;
        let curve = SplineCurve::of(world, spline)?;
        let plan: Vec<DVec2> = curve_points(&curve, spacing)
            .into_iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.z)))
            .collect();
        if plan.len() < 2 {
            return None;
        }
        let lifted = crate::paths::point_elevations(world, &settings, spline)
            .iter()
            .any(|&e| e != Elevation::Ground);
        let closed = world
            .get(spline)?
            .property("Closed")
            .is_some_and(|closed| *closed == Value::Bool(true));
        let index = crate::plan_index::PlanIndex::new(&plan);
        Some(Paved {
            id,
            settings,
            along: distances(&plan),
            plan,
            lifted,
            closed,
            control: crate::junction_control::Control::of(world, id),
            intersections: crate::intersections::Intersection::in_road(world, id),
            name: world.get(spline)?.name().to_owned(),
            index,
        })
    }

    pub fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// Its Spline's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The point of its line nearest `at` ([`nearest`]); on a ring always
    /// beside it, as a ring has no ends to be past.
    pub fn near(&self, at: DVec2) -> Option<Near> {
        let near = crate::plan_index::nearest(&self.plan, &self.along, &self.index, at)?;
        Some(Near {
            beside: near.beside || self.closed,
            ..near
        })
    }

    fn half(&self) -> f64 {
        f64::from(self.settings.width) / 2.0
    }

    /// Whether it's the bigger of the two where it meets `other`: a
    /// roundabout's ring, then wider, then with curbs, then longer, then
    /// by its Spline's name and its first point, so two roads always
    /// agree which gives way.
    pub fn outranks(&self, other: &Paved) -> bool {
        let first = |p: &Paved| (p.plan[0].x, p.plan[0].y);
        let order = self
            .settings
            .roundabout
            .cmp(&other.settings.roundabout)
            .then(self.settings.width.total_cmp(&other.settings.width))
            .then(self.settings.curbs.cmp(&other.settings.curbs))
            .then(self.length().total_cmp(&other.length()))
            .then_with(|| other.name.cmp(&self.name))
            .then_with(|| {
                let (a, b) = (first(self), first(other));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
        order == std::cmp::Ordering::Greater
    }
}

/// How far along `plan` each of its points is.
pub fn distances(plan: &[DVec2]) -> Vec<f64> {
    let mut out = Vec::with_capacity(plan.len());
    let mut total = 0.0;
    for (i, p) in plan.iter().enumerate() {
        if i > 0 {
            total += plan[i - 1].distance(*p);
        }
        out.push(total);
    }
    out
}

/// The point of a line nearest somewhere.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    /// How far along the line it is.
    pub along: f64,
    pub point: DVec2,
    /// The line's way there.
    pub tangent: DVec2,
    /// How far right of the line (looking along it) the place is; left is
    /// below 0.
    pub offset: f64,
    /// The segment and how far along it.
    pub segment: usize,
    pub t: f64,
    /// Whether the place is beside the line rather than past one of its
    /// ends.
    pub beside: bool,
}

/// The right of `way` seen from above (X and Z): the profile's X in a
/// sweep, `way × up`.
pub fn right(way: DVec2) -> DVec2 {
    DVec2::new(-way.y, way.x)
}

/// The point of `plan` (with its `along`) nearest `at`.
pub fn nearest(plan: &[DVec2], along: &[f64], at: DVec2) -> Option<Near> {
    let mut best: Option<(f64, Near)> = None;
    let last = plan.len().checked_sub(2)?;
    for (i, pair) in plan.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let step = b - a;
        let length = step.length();
        if length < 1e-9 {
            continue;
        }
        let tangent = step / length;
        let raw = (at - a).dot(tangent) / length;
        let t = raw.clamp(0.0, 1.0);
        let point = a + step * t;
        let distance = point.distance_squared(at);
        if best.as_ref().is_some_and(|(d, _)| *d <= distance) {
            continue;
        }
        let beside = !((i == 0 && raw < 0.0) || (i == last && raw > 1.0));
        best = Some((
            distance,
            Near {
                along: along[i] + length * t,
                point,
                tangent,
                offset: (at - point).dot(right(tangent)),
                segment: i,
                t,
                beside,
            },
        ));
    }
    best.map(|(_, near)| near)
}

/// One side of a junction's mouth, rounded off between the smaller road's
/// edge and the bigger road's.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    /// Where the two edges (each road's half width out) would meet.
    pub point: DVec2,
    /// Where the arc leaves the smaller road's edge, and how far along the
    /// smaller road that is.
    pub minor_tangent: DVec2,
    pub minor_along: f64,
    /// Where it meets the bigger road's edge, and how far along that.
    pub major_tangent: DVec2,
    pub major_along: f64,
    pub center: DVec2,
    pub radius: f64,
}

impl Corner {
    /// The arc from the smaller road's edge round to the bigger one's,
    /// `out` units further from its middle than its radius (in, below 0),
    /// a point about every `step` units.
    pub fn arc(&self, out: f64, step: f64) -> Vec<DVec2> {
        let from = self.minor_tangent - self.center;
        let to = self.major_tangent - self.center;
        let start = from.y.atan2(from.x);
        let mut turn = to.y.atan2(to.x) - start;
        while turn > std::f64::consts::PI {
            turn -= std::f64::consts::TAU;
        }
        while turn < -std::f64::consts::PI {
            turn += std::f64::consts::TAU;
        }
        let radius = (self.radius + out).max(0.0);
        let steps = ((turn.abs() * radius / step.max(0.05)).ceil() as usize).clamp(2, 96);
        (0..=steps)
            .map(|k| {
                let angle = start + turn * k as f64 / steps as f64;
                self.center + DVec2::new(angle.cos(), angle.sin()) * radius
            })
            .collect()
    }
}

/// Where a smaller road comes out of a bigger one.
#[derive(Clone, Debug)]
pub struct Mouth {
    /// Where the smaller road's line crosses the bigger road's edge, and
    /// how far along the smaller road.
    pub point: DVec2,
    pub minor_along: f64,
    /// The way out of the bigger road along the smaller one, and whether
    /// that's the smaller road's own way (else it's back along it).
    pub out: DVec2,
    pub forward: bool,
    /// Which side of the bigger road it's on (1 right, -1 left), and how
    /// far along the bigger road.
    pub major_side: f64,
    pub major_along: f64,
    /// The stretch of the smaller road inside the bigger one this mouth
    /// opens out of (along the smaller road).
    pub inside: (f64, f64),
    /// Its corners: right of `out`, then left (a corner too sharp to
    /// round is left out).
    pub corners: Vec<(f64, Corner)>,
}

impl Mouth {
    /// Units past [`point`](Self::point) along the way out where the
    /// smaller road's edges have both left the bigger road: 0 where it
    /// comes out square, more on its sharp side where it comes out at an
    /// angle. Its stop line and crossing stand this much further out, so
    /// neither reaches back into the bigger road.
    pub fn clear(&self) -> f64 {
        self.corners
            .iter()
            .map(|(_, corner)| (corner.point - self.point).dot(self.out))
            .fold(0.0, f64::max)
    }
}

/// What the paved roads that meet the TerrainPath `id` pave beside it,
/// for Apply to keep at road level: each one's paved width, and the
/// corners rounded between it and them (whichever of the two lays them).
/// Empty for a road that meets none. Its lines are a point every
/// [`SPACING`](crate::roads::SPACING), as its road's are.
pub fn paved_beside(world: &World, id: InstanceId) -> PavedBeside {
    let spacing = crate::roads::SPACING;
    let mut beside = PavedBeside::default();
    crate::rail_crossings::crossing_beside(world, id, &mut beside);
    let Some(me) = Paved::of(world, id, spacing) else {
        return beside;
    };
    let flat = |p: DVec2| glam::Vec2::new(p.x as f32, p.y as f32);
    for other in Paved::all(world, spacing).iter().filter(|o| o.id != id) {
        // (Its mouths out of the bigger road, whichever that is.)
        let met = if other.outranks(&me) {
            mouths(&me, other)
        } else {
            mouths(other, &me)
        };
        if met.is_empty() {
            continue;
        }
        if other.outranks(&me)
            && let Some(mut line) = crate::paths::road_line(world, other.id, spacing)
        {
            if other.closed
                && let Some(&first) = line.first()
            {
                line.push(first);
            }
            beside.bigger.push(Bigger {
                half: other.settings.width / 2.0,
                span: other.settings.level_span(),
                reach: other.settings.span() + BLEND,
                blocks: crate::plan_index::LineBlocks::new(&line),
                line,
            });
        }
        let plan: Vec<_> = other.plan.iter().map(|&p| flat(p)).collect();
        let smaller = !other.outranks(&me);
        if smaller {
            // Its line outside this road's surface.
            let mine: Vec<_> = me.plan.iter().map(|&p| flat(p)).collect();
            let half = me.settings.width / 2.0;
            for strip in
                crate::paths::strips_outside(&plan, |p| crate::paths::on_line(&mine, half, p))
            {
                beside.smaller.push((strip, other.settings.level_span()));
            }
        }
        beside.roads.push((plan, other.settings.width / 2.0));
        for mouth in &met {
            // How far inside a corner's arc its curb and sidewalk reach
            // (as `junction_pieces` lays them).
            let walk = me.settings.walk_width().max(other.settings.walk_width());
            let curbed = me.settings.curbs && other.settings.curbs;
            for (_, corner) in &mouth.corners {
                let radius = corner.radius as f32;
                // (Its ground kept low under the curb and as much of the
                // sidewalk as a ramp slopes over, as along a road.)
                let behind = match (curbed, radius > CURB_WIDTH + walk && walk > 0.0) {
                    (false, _) => 0.0,
                    (true, true) => CURB_WIDTH + crate::paths::ramp_reach(walk),
                    (true, false) => CURB_WIDTH,
                };
                let corner = PavedCorner {
                    middle: flat(corner.center),
                    radius,
                    from: flat(corner.minor_tangent),
                    to: flat(corner.major_tangent),
                    reach: corner.point.distance(corner.center) as f32,
                    behind,
                };
                beside.corners.push(corner);
                if smaller {
                    beside.smaller_corners.push(corner);
                }
            }
        }
    }
    beside
}

/// The corners' arc radius for `minor` meeting `major`.
fn corner_radius(minor: &PathSettings, major: &PathSettings) -> f64 {
    if minor.curbs && major.curbs {
        CURB_RETURN.max(behind(minor, major) + 2.0)
    } else {
        ROAD_CORNER
    }
}

/// The corner radius for two roads meeting, and the smallest a sharp
/// corner's may get ([`corner_radius`], [`least_radius`]).
pub(crate) fn corner_radii(minor: &PathSettings, major: &PathSettings) -> (f64, f64) {
    (corner_radius(minor, major), least_radius(minor, major))
}

/// The smallest a sharp corner's arc may get: room for its curb and
/// sidewalk round it, with curbs on both roads.
fn least_radius(minor: &PathSettings, major: &PathSettings) -> f64 {
    if minor.curbs && major.curbs {
        behind(minor, major) + 1.0
    } else {
        0.0
    }
}

/// Units of curb and sidewalk behind a corner's arc.
fn behind(minor: &PathSettings, major: &PathSettings) -> f64 {
    f64::from(crate::paths::CURB_WIDTH + minor.walk_width().max(major.walk_width()))
}

/// Where lines `a + u·da` and `b + v·db` meet, if they aren't near
/// parallel.
fn meet(a: DVec2, da: DVec2, b: DVec2, db: DVec2) -> Option<DVec2> {
    let denom = da.perp_dot(db);
    if denom.abs() < (SHALLOWEST.to_radians()).sin() {
        return None;
    }
    let u = (b - a).perp_dot(db) / denom;
    Some(a + da * u)
}

/// The corner on side `side` of `out` (1 right, -1 left) of a mouth at
/// `point`: where the edges `minor_half` and `major_half` out meet, rounded
/// with `radius`.
fn corner(
    point: DVec2,
    out: DVec2,
    side: f64,
    minor: &Paved,
    major: &Paved,
    major_side: f64,
    (minor_half, major_half, radius, least): (f64, f64, f64, f64),
) -> Option<Corner> {
    let near = major.near(point)?;
    let minor_edge = point + right(out) * side * minor_half;
    let major_edge = near.point + right(near.tangent) * major_side * major_half;
    let at = meet(minor_edge, out, major_edge, near.tangent)?;
    let into_minor = out;
    let away = (at - point).dot(near.tangent);
    let into_major = near.tangent * if away < 0.0 { -1.0 } else { 1.0 };
    let angle = into_minor.dot(into_major).clamp(-1.0, 1.0).acos();
    if angle < SHALLOWEST.to_radians() || angle > (180.0 - SHALLOWEST).to_radians() {
        return None;
    }
    let half = angle / 2.0;
    // A sharp corner's arc is smaller (its tangents kept to about its
    // radius), but never too small for its curb and sidewalk.
    let mut radius = radius;
    let mut tangent = radius / half.tan();
    let longest = (LONGEST_TANGENT * radius).max(least / half.tan());
    if tangent > longest {
        tangent = longest;
        radius = tangent * half.tan();
    }
    let minor_tangent = at + into_minor * tangent;
    let major_tangent = at + into_major * tangent;
    let center = at + (into_minor + into_major).normalize() * (radius / half.sin());
    let straight = Corner {
        point: at,
        minor_tangent,
        minor_along: 0.0,
        major_tangent,
        major_along: major.near(major_tangent)?.along,
        center,
        radius,
    };
    let mouth = (point, out, side, minor_half);
    let bigger = (major, major_side, major_half);
    Some(
        both_curved(straight, minor, mouth, bigger)
            .or_else(|| curved(straight, mouth, bigger))
            .unwrap_or(straight),
    )
}

/// `corner` (worked out as if both roads ran straight on from the mouth)
/// moved so its arc is its radius from each road's edge where the edge
/// really is: on a curving smaller road its arc leaves that road's own
/// edge, along it, instead of a straight line on from the mouth that
/// left a sliver of ground and a sharp point where the edge curved away
/// (Paul's first road, 2026-12-24). Its middle is found by Newton's
/// method from where it was. The mouth and bigger road are as
/// [`curved`]'s. None where that can't be found near where it was.
fn both_curved(
    corner: Corner,
    minor: &Paved,
    (point, out, side, minor_half): (DVec2, DVec2, f64, f64),
    (major, major_side, major_half): (&Paved, f64, f64),
) -> Option<Corner> {
    let radius = corner.radius;
    // Which side of the smaller road's own line the corner is on: `side`
    // is of the way out, which runs back along the line at its start.
    let line_way = minor.near(point)?.tangent;
    let minor_side = side * if line_way.dot(out) < 0.0 { -1.0 } else { 1.0 };
    // How far the arc's middle is from where it should be, from each edge.
    let miss = |c: DVec2| -> Option<DVec2> {
        let to_minor = minor.near(c)?.offset * minor_side - (minor_half + radius);
        let to_major = major.near(c)?.offset * major_side - (major_half + radius);
        Some(DVec2::new(to_minor, to_major))
    };
    let mut center = corner.center;
    let mut f = miss(center)?;
    let step = 1e-3;
    for _ in 0..16 {
        if f.length() < 1e-5 {
            break;
        }
        let dx = (miss(center + DVec2::X * step)? - f) / step;
        let dy = (miss(center + DVec2::Y * step)? - f) / step;
        // Solve [dx dy] · move = -f.
        let det = dx.x * dy.y - dy.x * dx.y;
        if det.abs() < 1e-9 {
            return None;
        }
        let shift = DVec2::new(-f.x * dy.y + f.y * dy.x, -dx.x * f.y + dx.y * f.x) / det;
        center += shift.clamp_length_max(radius);
        f = miss(center)?;
    }
    if f.length() > 0.01 || center.distance(corner.center) > 2.0 * radius {
        return None;
    }
    let on_minor = minor.near(center)?;
    let on_major = major.near(center)?;
    Some(Corner {
        minor_tangent: on_minor.point + right(on_minor.tangent) * minor_side * minor_half,
        minor_along: on_minor.along,
        major_tangent: on_major.point + right(on_major.tangent) * major_side * major_half,
        major_along: on_major.along,
        center,
        ..corner
    })
}

/// `corner` (worked out as if the bigger road ran straight on from the
/// mouth) moved so its arc meets the bigger road's edge where it really
/// is, curving away or towards it, as round a roundabout's ring: its
/// middle slid along the smaller road until it's its radius from both
/// edges. The mouth is as [`corner`]'s (`point`, `out`, `side`,
/// `minor_half`) and so is the bigger road (`major`, `major_side`,
/// `major_half`). None where that can't be found near where it was.
fn curved(
    corner: Corner,
    (point, out, side, minor_half): (DVec2, DVec2, f64, f64),
    (major, major_side, major_half): (&Paved, f64, f64),
) -> Option<Corner> {
    let radius = corner.radius;
    let across = right(out) * side;
    // The arc's middle is its radius out from the smaller road's edge, `s`
    // along it, and wants to be its radius out from the bigger one's.
    let start = point + across * (minor_half + radius);
    let middle = |s: f64| start + out * s;
    let miss = |s: f64| {
        major
            .near(middle(s))
            .map(|near| near.offset * major_side - (major_half + radius))
    };
    let first = (corner.center - start).dot(out);
    let (mut a, mut b) = (first, first + 1.0);
    let (mut fa, mut fb) = (miss(a)?, miss(b)?);
    for _ in 0..12 {
        if fb.abs() < 1e-4 {
            break;
        }
        if (fb - fa).abs() < 1e-12 {
            return None;
        }
        let next = b - fb * (b - a) / (fb - fa);
        (a, fa) = (b, fb);
        b = next;
        fb = miss(b)?;
    }
    if fb.abs() > 0.01 || (b - first).abs() > 2.0 * radius {
        return None;
    }
    let center = middle(b);
    let near = major.near(center)?;
    let edge = right(near.tangent) * major_side;
    Some(Corner {
        minor_tangent: center - across * radius,
        major_tangent: near.point + edge * major_half,
        major_along: near.along,
        center,
        ..corner
    })
}

/// Where a line crosses an edge: after point `.0 - 1`, `.1` of the way to
/// point `.0`.
type Crossing = (usize, f64);

/// Where `minor` comes out of `major` (both seen from above): one mouth
/// where it ends inside it, two where it crosses it.
pub fn mouths(minor: &Paved, major: &Paved) -> Vec<Mouth> {
    let major_half = major.half();
    let inside: Vec<Option<Near>> = minor
        .plan
        .iter()
        .map(|&p| major.near(p).filter(|n| n.beside))
        .collect();
    let is_in = |n: &Option<Near>| n.is_some_and(|n| n.offset.abs() <= major_half);
    // The stretches inside, each with where it starts and ends.
    // (from, to, where it came in, where it went out): each boundary a
    // segment and how far along it.
    let mut runs: Vec<(f64, f64, Option<Crossing>, Option<Crossing>)> = Vec::new();
    let mut open: Option<(f64, Option<(usize, f64)>)> = None;
    let boundary = |i: usize| -> Option<(f64, f64)> {
        // Between points i - 1 and i, where the offset reaches the edge.
        let (a, b) = (inside[i - 1]?, inside[i]?);
        let outside = if is_in(&Some(a)) { b } else { a };
        let edge = major_half * outside.offset.signum();
        let span = b.offset - a.offset;
        let t = if span.abs() < 1e-9 {
            0.5
        } else {
            ((edge - a.offset) / span).clamp(0.0, 1.0)
        };
        Some((
            minor.along[i - 1] + (minor.along[i] - minor.along[i - 1]) * t,
            t,
        ))
    };
    for i in 0..minor.plan.len() {
        let here = is_in(&inside[i]);
        let before = i > 0 && is_in(&inside[i - 1]);
        if i == 0 {
            if here {
                open = Some((0.0, None));
            }
            continue;
        }
        if here && !before {
            // Coming in from beside it (not round one of its ends).
            let at = boundary(i).map(|(d, t)| (d, Some((i, t))));
            open = Some(at.unwrap_or((minor.along[i - 1], None)));
        } else if !here && before {
            let (start, entry) = open.take().unwrap_or((0.0, None));
            let exit = boundary(i);
            let end = exit.map_or(minor.along[i], |(d, _)| d);
            runs.push((start, end, entry, exit.map(|(_, t)| (i, t))));
        }
    }
    if let Some((start, entry)) = open {
        runs.push((start, minor.length(), entry, None));
    }
    let radius = corner_radius(&minor.settings, &major.settings);
    let least = least_radius(&minor.settings, &major.settings);
    let minor_half = minor.half();
    let mut out = Vec::new();
    for (start, end, entry, exit) in runs {
        for (boundary, forward) in [(entry, false), (exit, true)] {
            let Some((i, t)) = boundary else {
                continue;
            };
            let (a, b) = (minor.plan[i - 1], minor.plan[i]);
            let point = a.lerp(b, t);
            let Some(way) = (b - a).try_normalize() else {
                continue;
            };
            let out_way = if forward { way } else { -way };
            let Some(near) = major.near(point) else {
                continue;
            };
            // The side the road comes out on: where it goes next.
            let past = point + out_way * 0.5;
            let major_side = major
                .near(past)
                .map_or(1.0, |n| if n.offset < 0.0 { -1.0 } else { 1.0 });
            let minor_along = if forward { end } else { start };
            let corners = [1.0, -1.0]
                .into_iter()
                .filter_map(|side| {
                    let mut c = corner(
                        point,
                        out_way,
                        side,
                        minor,
                        major,
                        major_side,
                        (minor_half, major_half, radius, least),
                    )?;
                    let reach = (c.minor_tangent - point).dot(out_way);
                    let straight_on = minor_along + if forward { reach } else { -reach };
                    // Along the road's own line where it curves, as far
                    // as straight on where it doesn't.
                    c.minor_along = minor
                        .near(c.minor_tangent)
                        .map(|near| near.along)
                        .filter(|along| (along - straight_on).abs() < 2.0 * c.radius + 1.0)
                        .unwrap_or(straight_on);
                    Some((side, c))
                })
                .collect();
            out.push(Mouth {
                point,
                minor_along,
                out: out_way,
                forward,
                major_side,
                major_along: near.along,
                inside: (start, end),
                corners,
            });
        }
    }
    out
}

/// What's left out of a road's pieces where it meets others, as
/// stretches along it (from, to).
#[derive(Clone, Debug, Default)]
pub struct Cuts {
    /// Its curbs and sidewalks, right of its line then left.
    pub kerb: [Vec<(f64, f64)>; 2],
    /// All its paint.
    pub paint: Vec<(f64, f64)>,
    /// Its edge lines, right then left.
    pub edge: [Vec<(f64, f64)>; 2],
    /// Where its surface sinks under a bigger road's.
    pub sink: Vec<(f64, f64)>,
    /// The bigger roads it runs into: its surface is cut away along each
    /// one's surface edge, so the two meet flush.
    pub under: Vec<Paved>,
    /// Where it has no surface at all: past the middle of a bigger road it
    /// ends in, so its square end doesn't poke out of the far side.
    pub surface: Vec<(f64, f64)>,
    /// Where it runs through a crossing and has `Crosswalks`: the stretch
    /// (from, to) between its mouths there, kept clear of lights and
    /// manholes.
    pub crossings: Vec<(f64, f64)>,
    /// Where it crosses tracks at level crossings
    /// ([`crate::rail_crossings`]): from stop line to stop line, kept
    /// clear of lights, manholes and storm drains.
    pub tracks: Vec<(f64, f64)>,
    /// What it lays at its crossings ([`crate::crossings`]): the corners
    /// that are its to round, where its arms stop and give way, and, as
    /// the biggest road at a crossing, its core.
    pub laid: Laid,
}

/// A crossing's core: its outline (seen from above), filled a little under
/// the roads where none of their surfaces lies.
#[derive(Clone, Debug, Default)]
pub struct Core {
    pub outline: Vec<DVec2>,
    /// The roads that meet there, each with the stretches of its surface
    /// that are cut away there (`from`, `to` along it): stubs.
    pub roads: Vec<(InstanceId, Vec<(f64, f64)>)>,
}

/// What a road lays at the crossings it's in.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub corners: Vec<LaidCorner>,
    pub stops: Vec<ArmStop>,
    /// How far past each of its corners' tangent points on it (where the
    /// corner's arc leaves it) the corner lays its curb on along the
    /// road ([`corner_run`]), by that point.
    pub runs: Vec<(DVec2, f64)>,
    /// Each crossing's core, filled a little under the roads.
    pub cores: Vec<Core>,
    /// Why a crossing can't be laid as it should.
    pub problems: Vec<String>,
}

/// A corner round a crossing a road lays: between one of its arms and the
/// next arm round (or the one before).
#[derive(Clone, Debug)]
pub struct LaidCorner {
    /// The corner, its `minor_*` on the road's own arm's edge.
    pub corner: Corner,
    /// That arm's way out, and the side of it the corner is on.
    pub out: DVec2,
    pub side: f64,
    /// The road on the corner's other side.
    pub other: PathSettings,
    /// Where the middle of the crosswalk across the other road's arm by
    /// the corner crosses that road's line, and the way out there (its
    /// end may land on this corner's arc, beside the road's own mouth).
    pub other_crosswalk: Option<(DVec2, DVec2)>,
    /// How far the corner lays its curb on straight past each end of its
    /// arc, along the road's own edge (from `minor_tangent`), then the
    /// other road's (from `major_tangent`), their curbs cut back that
    /// far ([`corner_run`]).
    pub runs: [f64; 2],
    /// Those runs: the points of each road's edge past the arc's end
    /// (from `minor_tangent`, then from `major_tangent`), about a unit
    /// apart, following the road's line as it bends, so they meet its
    /// own curb where it was cut back.
    pub straights: [Vec<DVec2>; 2],
    /// Each road's edge the other way, from the arc's end back towards
    /// where the two edges meet and a little past (`minor_tangent`'s,
    /// then `major_tangent`'s), about a unit apart: what the corner's
    /// surface meets. Where a road bends, its edge curves away from the straight
    /// line between, and a corner laid to the straight line left an open
    /// seam along it (2026-12-30).
    pub backs: [Vec<DVec2>; 2],
}

/// The points of `road`'s edge through `tangent` (`tangent_along` along
/// it) for `run` units on past it along `arm`'s way out (back in, below
/// 0), about a unit apart, not counting `tangent` itself.
fn edge_run(
    road: &Paved,
    arm: &crate::crossings::Arm,
    tangent: DVec2,
    tangent_along: f64,
    run: f64,
) -> Vec<DVec2> {
    let Some((at, way)) = crate::crossings::point_along(road, tangent_along) else {
        return Vec::new();
    };
    let right = |w: DVec2| DVec2::new(-w.y, w.x);
    let off = tangent - at;
    let (side, away) = (off.dot(right(way)), off.dot(way));
    let count = run.abs().ceil() as usize;
    (1..=count)
        .filter_map(|i| {
            let along = tangent_along + arm.sign() * run * i as f64 / count as f64;
            let (p, w) = crate::crossings::point_along(road, along)?;
            Some(p + right(w) * side + w * away)
        })
        .collect()
}

/// What a road paints where one of its arms comes into a crossing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmStop {
    /// Its line where it stops, and the way out there: where it leaves
    /// the roads it comes out of when it gives way to them, else past its
    /// corners.
    pub point: DVec2,
    pub out: DVec2,
    /// How far along the road that is, and whether out is along it.
    pub along: f64,
    pub forward: bool,
    /// Its stop line: a give-way line coming into a roundabout, a stop
    /// line where it gives way (or for people crossing), or none.
    pub paint: StopKind,
    /// Whether traffic here gives way to the crossing (rather than only
    /// stopping for people on a crossing).
    pub gives_way: bool,
    /// Whether a zebra crossing is painted in front of it: its road's
    /// `Crosswalks`, or what an Intersection there says.
    pub crosswalks: bool,
    /// Whether its stop line is painted: `None` as its road says (its
    /// `StopLines`, with a centre line), else as an Intersection there
    /// says (also without a centre line).
    pub stop_line: Option<bool>,
    /// Where traffic coming in here can go: left, straight on or right.
    pub turns: Turns,
    /// Whether turn arrows are painted in its lanes: `None` as its lanes
    /// say (two or more coming in), else as an Intersection there says.
    pub arrows: Option<bool>,
}

/// The ways traffic coming into a crossing on one arm can leave it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turns {
    pub left: bool,
    pub through: bool,
    pub right: bool,
}

/// Within this many degrees of straight on, leaving by another arm is
/// going through; past it, a turn (and past `BACK_DEGREES`, turning back).
const THROUGH_DEGREES: f64 = 35.0;
const BACK_DEGREES: f64 = 160.0;

impl Turns {
    /// Where traffic driving up the way `-out` can go, the crossing's arms
    /// leaving it the ways in `exits` (right-hand traffic: seen from
    /// above, with X right of Z).
    pub fn of(out: DVec2, exits: impl IntoIterator<Item = DVec2>) -> Turns {
        let driving = -out.normalize_or_zero();
        let mut turns = Turns::default();
        for exit in exits {
            let exit = exit.normalize_or_zero();
            // Positive towards the driver's right (+X driving -Z).
            let side = driving.x * exit.y - driving.y * exit.x;
            let degrees = side.atan2(driving.dot(exit)).to_degrees();
            if degrees.abs() <= THROUGH_DEGREES {
                turns.through = true;
            } else if degrees.abs() >= BACK_DEGREES {
            } else if degrees > 0.0 {
                turns.right = true;
            } else {
                turns.left = true;
            }
        }
        turns
    }
}

impl ArmStop {
    /// The settings its road `path` paints it with.
    pub fn settings(&self, path: &PathSettings) -> PathSettings {
        let mut here = path.clone();
        here.crosswalks = self.crosswalks;
        match self.stop_line {
            Some(true) => {
                here.stop_lines = true;
                if here.center_line == crate::paths::Line::None {
                    here.center_line = crate::paths::Line::Solid;
                }
            }
            Some(false) => here.stop_lines = false,
            None => {}
        }
        here
    }
}

/// The line an arm has where it comes into a crossing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopKind {
    None,
    Stop,
    /// Coming into a roundabout: its give-way line, out by the ring.
    GiveWay,
    /// Where the junction is controlled by YIELD signs: the same two rows
    /// of dashes, where its stop line would stand.
    Yield,
}

impl Cuts {
    pub fn is_empty(&self) -> bool {
        self.kerb.iter().all(Vec::is_empty)
            && self.paint.is_empty()
            && self.edge.iter().all(Vec::is_empty)
            && self.sink.is_empty()
            && self.surface.is_empty()
            && self.crossings.is_empty()
    }
}

/// A smaller road's mouth, with the bigger road it comes out of and the
/// bigger road's height there.
#[derive(Clone, Debug)]
pub struct Meeting {
    pub mouth: Mouth,
    pub major: PathSettings,
    pub height: f32,
    /// The sides of the mouth (as its corners') whose corner a
    /// neighbouring smaller road coming out beside it lays: the corner
    /// between the two is shared, and laid once.
    pub shared: Vec<f64>,
}

/// Where `road` meets other paved roads: what it leaves out, the mouths
/// it gives way at (for heights and signs), and what it lays at each
/// crossing ([`Cuts::laid`], worked out as a whole by
/// [`crate::crossings`]). `heights` is a road's height at a point along
/// it (its `road_line`).
pub fn layout(
    road: &Paved,
    others: &[Paved],
    mut heights: impl FnMut(&Paved, f64) -> f32,
) -> (Cuts, Vec<Meeting>) {
    let mut cuts = Cuts::default();
    let mut meetings = Vec::new();
    for other in others.iter().filter(|o| o.id != road.id) {
        if !other.outranks(road) {
            continue;
        }
        for mouth in mouths(road, other) {
            if !same_level(road, other, &mouth, &mut heights) {
                continue;
            }
            let (start, end) = mouth.inside;
            cuts.sink.push((start, end));
            if !cuts.under.iter().any(|under| under.id == other.id) {
                cuts.under.push(other.clone());
            }
            // Ending inside it: stop at its middle.
            let ends_inside = if mouth.forward {
                start <= 1e-6
            } else {
                end >= road.length() - 1e-6
            };
            if ends_inside && let Some(middle) = crossing_middle(road, other, start, end) {
                cuts.surface.push(if mouth.forward {
                    (0.0, middle)
                } else {
                    (middle, road.length())
                });
            }
            if inside_another(mouth.point, road, other, others) {
                continue;
            }
            let height = heights(other, mouth.major_along);
            meetings.push(Meeting {
                mouth,
                major: other.settings.clone(),
                height,
                shared: Vec::new(),
            });
        }
    }
    // Every crossing it's in, with all the roads there.
    let mut all: Vec<Paved> = others.iter().filter(|o| o.id != road.id).cloned().collect();
    all.push(road.clone());
    let found = crate::crossings::crossings(&all, Some(road.id), |minor, major, at| {
        if !minor.lifted && !major.lifted {
            return true;
        }
        let (Some(a), Some(b)) = (minor.near(at), major.near(at)) else {
            return false;
        };
        crate::elevation::meeting(heights(minor, a.along), heights(major, b.along)) > 0.5
    });
    for crossing in &found {
        lay_crossing(road, &all, crossing, &mut cuts, &mut meetings, true);
    }
    // A road's arms either side of a crossing cut their stretches from its
    // middle out: one stretch each.
    for spans in [&mut cuts.paint, &mut cuts.surface, &mut cuts.crossings]
        .into_iter()
        .chain(cuts.kerb.iter_mut())
        .chain(cuts.edge.iter_mut())
    {
        join_touching(spans);
    }
    (cuts, meetings)
}

/// `spans` (`from`, `to`) with those that overlap or touch made one, in
/// order.
fn join_touching(spans: &mut Vec<(f64, f64)>) {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut joined: Vec<(f64, f64)> = Vec::with_capacity(spans.len());
    for &(from, to) in spans.iter() {
        match joined.last_mut() {
            Some(last) if from <= last.1 + 1e-6 => last.1 = last.1.max(to),
            _ => joined.push((from, to)),
        }
    }
    *spans = joined;
}

/// What `road` leaves out and lays at `crossing` (among `all` roads):
/// its paint and edges inside the outline, its stub, its corners, stop
/// lines and the core.
fn lay_crossing(
    road: &Paved,
    all: &[Paved],
    crossing: &crate::crossings::Crossing,
    cuts: &mut Cuts,
    meetings: &mut [Meeting],
    others: bool,
) {
    use crate::crossings::SIDES;
    let by_id = |id: InstanceId| all.iter().find(|r| r.id == id);
    let Some(biggest) = by_id(crossing.biggest) else {
        return;
    };
    let length = road.length();
    let ring = biggest.settings.roundabout;
    // What an Intersection there changes: its crosswalks, stop lines,
    // control and the road with the way (`Crossing::priority`).
    let over = crossing.intersection.as_ref();
    let mut settings = road.settings.clone();
    if let Some(crosswalks) = over.and_then(|i| i.crosswalks) {
        settings.crosswalks = crosswalks;
    }
    let crosswalks = settings.crosswalks;
    let chosen_main = over
        .and_then(|i| i.main_road)
        .is_some_and(|main| crossing.roads.contains(&main));
    let has_way = road.id == crossing.priority;
    // Every way in stops where the roads are about the same (a crossing of
    // equals) or the biggest doesn't go on through (unless a main road is
    // chosen), or where any road there asks for an all-way stop or
    // signals; or as an Intersection's control says.
    let second = crossing
        .roads
        .iter()
        .filter(|&&id| id != biggest.id)
        .filter_map(|&id| by_id(id))
        .reduce(|a, b| if b.outranks(a) { b } else { a });
    let equals = second.is_some_and(|second| {
        (second.settings.width - biggest.settings.width).abs() < 0.5
            && second.settings.curbs == biggest.settings.curbs
            && !ring
    });
    // The biggest road has the way only where it goes on through: where
    // it ends there among several others, nobody has it.
    let ends_among_others = crossing.arms.len() >= 3 && crossing.arms_of(biggest.id).count() < 2;
    let every_way = match over.and_then(|i| i.control) {
        Some(control) => control.every_way(),
        None => {
            !chosen_main && (equals || ends_among_others)
                || crossing
                    .roads
                    .iter()
                    .filter_map(|&id| by_id(id))
                    .any(|r| r.control.every_way())
        }
    };
    // Where YIELD signs control it (an Intersection set to Yield, or the
    // most its roads ask for), the ways in that give way paint a yield
    // line instead of a stop line.
    let yields = !every_way
        && match over.and_then(|i| i.control) {
            Some(control) => control == crate::junction_control::Control::Yield,
            None => {
                crossing
                    .roads
                    .iter()
                    .filter_map(|&id| by_id(id))
                    .map(|r| r.control)
                    .max()
                    == Some(crate::junction_control::Control::Yield)
            }
        };
    let is_biggest = road.id == biggest.id;
    // Its surface goes under every bigger road's there, also where its
    // line doesn't run into theirs (where several end at one spot).
    for &id in &crossing.roads {
        if let Some(other) = by_id(id)
            && other.id != road.id
            && other.outranks(road)
            && !cuts.under.iter().any(|under| under.id == id)
        {
            cuts.under.push(other.clone());
        }
    }
    let mine: Vec<(usize, &crate::crossings::Arm)> = crossing.arms_of(road.id).collect();
    // Its paint: from the middle out past each arm's stop line, and to its
    // end where it ends in the crossing.
    let paint_margin = |gives: bool| {
        if gives || crosswalks {
            paint_reach(&settings, ring && !is_biggest)
        } else {
            0.0
        }
    };
    let stops_here = |_: &crate::crossings::Arm| -> (StopKind, bool) {
        if ring && is_biggest {
            (StopKind::None, false)
        } else if ring {
            (StopKind::GiveWay, true)
        } else if yields && !has_way {
            (StopKind::Yield, true)
        } else if !has_way || every_way {
            (StopKind::Stop, true)
        } else if crosswalks {
            (StopKind::Stop, false)
        } else {
            (StopKind::None, false)
        }
    };
    let forward = mine.iter().find(|(_, a)| a.forward).map(|(_, a)| *a);
    let back = mine.iter().find(|(_, a)| !a.forward).map(|(_, a)| *a);
    let at = road.near(crossing.middle).map_or(0.0, |n| n.along);
    // An arm that gives way paints its stop line and crosswalk past where
    // its line leaves the others (their edge), and its paint runs up to
    // them; one that only stops for people crossing paints them past its
    // corners, where the others come out; one that doesn't stop is cut
    // back to the outline.
    // Coming out at an angle, it stands as far further out as its sharp
    // side's corner meets the others' edge ([`Mouth::clear`]), so neither
    // reaches back into them.
    let stop_base = |arm: &crate::crossings::Arm, gives: bool| {
        let k = crossing
            .arms
            .iter()
            .position(|a| a.id == arm.id && a.forward == arm.forward);
        let mine =
            |cc: &&crate::crossings::CrossCorner| Some(cc.arms.0) == k || Some(cc.arms.1) == k;
        let base = if !gives {
            arm.mouth
        } else if let Some((at, way)) = crate::crossings::point_along(road, arm.leave) {
            let out = way * arm.sign();
            let clear = crossing
                .corners
                .iter()
                .filter(mine)
                .map(|cc| (cc.corner.point - at).dot(out))
                .fold(0.0, f64::max);
            arm.leave + arm.sign() * clear
        } else {
            arm.leave
        };
        if !settings.crosswalks || ring || !settings.curbs {
            return base;
        }
        // Its crosswalk far enough out to end at each curbed corner's curb
        // (within `CROSSWALK_CURB` of it, where the arc leaves the road's
        // edge), not on the corner's paving between it and the other
        // road: at an acute corner the arc swings far out from where the
        // two edges meet, and a crosswalk just past that point ended in
        // the middle of the corner.
        let middle = CROSSWALK_GAP + CROSSWALK_LENGTH / 2.0;
        crossing
            .corners
            .iter()
            .filter(mine)
            .filter_map(|cc| {
                let (tangent, theirs) = if Some(cc.arms.0) == k {
                    (cc.corner.minor_along, cc.arms.1)
                } else {
                    (cc.corner.major_along, cc.arms.0)
                };
                let curbed = crossing
                    .arms
                    .get(theirs)
                    .and_then(|a| by_id(a.id))
                    .is_some_and(|other| other.settings.curbs);
                let r = cc.corner.radius;
                let inside = (2.0 * r * CROSSWALK_CURB).min(r * r).sqrt();
                curbed.then_some(tangent - arm.sign() * (inside + middle))
            })
            .fold(base, |base, least| {
                if (least - base) * arm.sign() > 0.0 {
                    least
                } else {
                    base
                }
            })
    };
    let reach = |arm: &crate::crossings::Arm| {
        let (kind, gives) = stops_here(arm);
        if kind == StopKind::None {
            arm.mouth
        } else {
            stop_base(arm, gives) + arm.sign() * paint_margin(gives)
        }
    };
    let hi = forward.map_or(length, reach);
    let lo = back.map_or(0.0, reach);
    let (hi_plain, lo_plain) = (
        forward.map_or(length, |arm| arm.mouth),
        back.map_or(0.0, |arm| arm.mouth),
    );
    let wrap = |cuts: &mut Vec<(f64, f64)>, from: f64, to: f64| {
        if road.closed && from < 0.0 {
            cuts.push((from + length, length));
            cuts.push((0.0, to));
        } else if road.closed && to > length {
            cuts.push((from, length));
            cuts.push((0.0, to - length));
        } else if to > from {
            cuts.push((from, to));
        }
    };
    wrap(&mut cuts.paint, lo.min(hi), hi.max(lo));
    if crosswalks {
        wrap(
            &mut cuts.crossings,
            lo_plain.min(hi_plain),
            hi_plain.max(lo_plain),
        );
    }
    // How far past a corner's tangent point (`tangent` along the road)
    // on `arm` the corner lays the curb on, so the ramp at that arm's
    // crosswalk end fits there whole, as [`corner_run`] has it: 0 without
    // a crosswalk there.
    let usable = f64::from(settings.width) / 2.0
        - if settings.curbs {
            f64::from(crate::paths::GUTTER)
        } else {
            0.0
        };
    let run_past = |arm: &crate::crossings::Arm, tangent: f64| -> f64 {
        let (kind, gives) = stops_here(arm);
        let crosswalk = (settings.surface != crate::paths::Surface::None
            && usable > CROSSWALK_STRIPE)
            .then(|| crosswalk_reach(&settings, kind == StopKind::GiveWay))
            .flatten();
        let Some((near, far)) = crosswalk else {
            return 0.0;
        };
        let middle = stop_base(arm, gives) + arm.sign() * (near + far) / 2.0;
        corner_run((middle - tangent) * arm.sign())
    };
    // Its edges, side by side: to each corner (its curbs, as far again as
    // the corner lays them on past its arc), or to its end.
    for (_, arm) in &mine {
        let k_arm = crossing
            .arms
            .iter()
            .position(|a| a.id == arm.id && a.forward == arm.forward);
        for (k, &side) in SIDES.iter().enumerate() {
            if let Some(to) = arm.edge_to[k] {
                let own = arm.own_side(side);
                // The corner whose arc leaves this edge there, and its
                // tangent point on it.
                let corner = crossing.corners.iter().find_map(|cc| {
                    let (mine, theirs, point) = if k == 0 {
                        (cc.arms.0, cc.arms.1, cc.corner.minor_tangent)
                    } else {
                        (cc.arms.1, cc.arms.0, cc.corner.major_tangent)
                    };
                    (Some(mine) == k_arm).then_some((theirs, point, cc.corner))
                });
                let run = corner.map_or(0.0, |(theirs, point, c)| {
                    let other = crossing.arms.get(theirs).and_then(|a| by_id(a.id));
                    let run = other
                        .filter(|other| corner_ramps(&settings, &other.settings, &c))
                        .map_or(0.0, |_| run_past(arm, to));
                    cuts.laid.runs.push((point, run));
                    run
                });
                let past = to + arm.sign() * run;
                let past = if road.closed {
                    past
                } else {
                    past.clamp(0.0, length)
                };
                let (from, kerb_to) = if arm.forward { (at, past) } else { (past, at) };
                wrap(&mut cuts.kerb[own], from.min(kerb_to), from.max(kerb_to));
                let (from, to) = if arm.forward { (at, to) } else { (to, at) };
                wrap(&mut cuts.edge[own], from.min(to), from.max(to));
            }
        }
    }
    for (end_forward, arm) in [(true, forward), (false, back)] {
        if arm.is_none() && !road.closed {
            let (from, to) = if end_forward { (at, length) } else { (0.0, at) };
            for own in 0..2 {
                wrap(&mut cuts.kerb[own], from, to);
                wrap(&mut cuts.edge[own], from, to);
            }
        }
    }
    // A stub too short to be an arm is cut away (the core lies under it),
    // but for the widest road's when it's wider than the rest: nothing
    // there lies over it (it may be laid along inside a narrower road to
    // its end).
    let widest_alone = is_biggest
        && crossing
            .roads
            .iter()
            .filter(|&&id| id != road.id)
            .all(|&id| by_id(id).is_none_or(|other| other.settings.width < road.settings.width));
    for &(id, from, stub_forward) in &crossing.stubs {
        if id == road.id && !road.closed && !widest_alone {
            let (from, to) = if stub_forward {
                (from, length)
            } else {
                (0.0, from)
            };
            wrap(&mut cuts.surface, from, to);
        }
    }
    // Its corners: each the smaller of its two roads' to round.
    for cc in &crossing.corners {
        let (a, b) = (&crossing.arms[cc.arms.0], &crossing.arms[cc.arms.1]);
        let (Some(ra), Some(rb)) = (by_id(a.id), by_id(b.id)) else {
            continue;
        };
        let layer = if ra.id == rb.id || rb.outranks(ra) {
            ra.id
        } else {
            rb.id
        };
        if layer != road.id {
            continue;
        }
        let corner = &cc.corner;
        // The other arm's crosswalk, from where that road stops there
        // (laid as it would lay it, but for what it stops at).
        // (And how far the corner lays its curb on along that road, as
        // that road cuts its own curb back for it.)
        let other_crosswalk = |arm: &crate::crossings::Arm, other: &Paved, tangent: DVec2| {
            if !others {
                return (None, 0.0);
            }
            let mut theirs = Cuts::default();
            lay_crossing(other, all, crossing, &mut theirs, &mut [], false);
            let run = theirs
                .laid
                .runs
                .iter()
                .find(|(point, _)| point.distance(tangent) < 1e-6)
                .map_or(0.0, |&(_, run)| run);
            let crosswalk = (|| {
                let stop = theirs
                    .laid
                    .stops
                    .iter()
                    .find(|stop| stop.forward == arm.forward)?;
                let settings = stop.settings(&other.settings);
                let (near, far) = crosswalk_reach(&settings, stop.paint == StopKind::GiveWay)?;
                let sign = if stop.forward { 1.0 } else { -1.0 };
                crate::crossings::point_along(other, stop.along + sign * (near + far) / 2.0)
                    .map(|(point, way)| (point, way * sign))
            })();
            (crosswalk, run)
        };
        let own_run = |tangent: DVec2| {
            cuts.laid
                .runs
                .iter()
                .find(|(point, _)| point.distance(tangent) < 1e-6)
                .map_or(0.0, |&(_, run)| run)
        };
        // Back from an arc's end to where the edges meet, and on a little
        // past it, as a bend moves where they really meet.
        let back = |tangent: DVec2| tangent.distance(corner.point) * 1.25 + 2.0;
        let laid = if a.id == road.id && (layer == ra.id) {
            let (other_crosswalk, run) = other_crosswalk(b, rb, corner.major_tangent);
            let runs = [own_run(corner.minor_tangent), run];
            LaidCorner {
                corner: *corner,
                out: a.out,
                side: 1.0,
                other: rb.settings.clone(),
                other_crosswalk,
                runs,
                straights: [
                    edge_run(ra, a, corner.minor_tangent, corner.minor_along, runs[0]),
                    edge_run(rb, b, corner.major_tangent, corner.major_along, runs[1]),
                ],
                backs: [
                    edge_run(
                        ra,
                        a,
                        corner.minor_tangent,
                        corner.minor_along,
                        -back(corner.minor_tangent),
                    ),
                    edge_run(
                        rb,
                        b,
                        corner.major_tangent,
                        corner.major_along,
                        -back(corner.major_tangent),
                    ),
                ],
            }
        } else {
            let (other_crosswalk, run) = other_crosswalk(a, ra, corner.minor_tangent);
            let runs = [own_run(corner.major_tangent), run];
            LaidCorner {
                corner: Corner {
                    minor_tangent: corner.major_tangent,
                    minor_along: corner.major_along,
                    major_tangent: corner.minor_tangent,
                    major_along: corner.minor_along,
                    ..*corner
                },
                out: b.out,
                side: -1.0,
                other: ra.settings.clone(),
                other_crosswalk,
                runs,
                straights: [
                    edge_run(rb, b, corner.major_tangent, corner.major_along, runs[0]),
                    edge_run(ra, a, corner.minor_tangent, corner.minor_along, runs[1]),
                ],
                backs: [
                    edge_run(
                        rb,
                        b,
                        corner.major_tangent,
                        corner.major_along,
                        -back(corner.major_tangent),
                    ),
                    edge_run(
                        ra,
                        a,
                        corner.minor_tangent,
                        corner.minor_along,
                        -back(corner.minor_tangent),
                    ),
                ],
            }
        };
        cuts.laid.corners.push(laid);
    }
    // Its mouths' corners, for the signs standing at them.
    for meeting in meetings.iter_mut() {
        let mouth = &mut meeting.mouth;
        let Some((k, _)) = mine
            .iter()
            .filter(|(_, arm)| arm.forward == mouth.forward)
            .map(|(k, arm)| (k, (arm.leave - mouth.minor_along).abs()))
            .filter(|(_, off)| *off < 4.0 * f64::from(biggest.settings.width).max(8.0))
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            continue;
        };
        mouth.corners.clear();
        for cc in &crossing.corners {
            if cc.arms.0 == *k {
                mouth.corners.push((1.0, cc.corner));
            } else if cc.arms.1 == *k {
                let c = cc.corner;
                mouth.corners.push((
                    -1.0,
                    Corner {
                        minor_tangent: c.major_tangent,
                        minor_along: c.major_along,
                        major_tangent: c.minor_tangent,
                        major_along: c.minor_along,
                        ..c
                    },
                ));
            }
        }
    }
    // Where each arm stops.
    for (_, arm) in &mine {
        let (paint, gives_way) = stops_here(arm);
        let along = stop_base(arm, gives_way);
        let (point, out) = crate::crossings::point_along(road, along)
            .map_or((arm.point, arm.out), |(point, way)| {
                (point, way * arm.sign())
            });
        cuts.laid.stops.push(ArmStop {
            point,
            out,
            along,
            forward: arm.forward,
            paint,
            gives_way,
            crosswalks,
            stop_line: over.and_then(|i| i.stop_lines),
            turns: Turns::of(
                arm.out,
                crossing
                    .arms
                    .iter()
                    .filter(|other| !(other.id == arm.id && other.forward == arm.forward))
                    .map(|other| other.out),
            ),
            arrows: over.and_then(|i| i.turn_arrows),
        });
    }
    if is_biggest && crossing.outline.len() >= 3 {
        let roads = crossing
            .roads
            .iter()
            .map(|&id| {
                let length = by_id(id).map_or(0.0, |road| road.length());
                let cut = crossing
                    .stubs
                    .iter()
                    .filter(|stub| stub.0 == id && !(id == road.id && widest_alone))
                    .map(|&(_, from, forward)| if forward { (from, length) } else { (0.0, from) })
                    .collect();
                (id, cut)
            })
            .collect();
        cuts.laid.cores.push(Core {
            outline: crossing.outline.clone(),
            roads,
        });
    }
    if is_biggest {
        cuts.laid
            .problems
            .extend(crossing.problems.iter().map(|p| p.to_string()));
    }
}

/// Whether `point`, where `a` comes out of `b`, lies inside a third paved
/// road of `others`: where several roads meet in one place, two smaller
/// ones cross inside the biggest, which lays that junction, so they lay
/// no corners or crossings of their own there.
fn inside_another(point: DVec2, a: &Paved, b: &Paved, others: &[Paved]) -> bool {
    others
        .iter()
        .filter(|third| third.id != a.id && third.id != b.id)
        .any(|third| {
            third
                .near(point)
                .is_some_and(|near| near.beside && near.offset.abs() < third.half() - 1e-6)
        })
}

/// Whether `minor` and `major` are at the same level at `mouth` (by their
/// heights, `heights` as [`layout`] has them): always when both are on
/// the ground all along, as roads always met.
fn same_level(
    minor: &Paved,
    major: &Paved,
    mouth: &Mouth,
    heights: &mut impl FnMut(&Paved, f64) -> f32,
) -> bool {
    if !minor.lifted && !major.lifted {
        return true;
    }
    let (a, b) = (
        heights(minor, mouth.minor_along),
        heights(major, mouth.major_along),
    );
    crate::elevation::meeting(a, b) > 0.5
}

/// How far along `minor`, between `from` and `to`, it crosses the middle of
/// `major`, if it does.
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

/// Where traffic stops coming up to a junction: one of a road's stop
/// lines, for stop signs and signals to stand by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopLine {
    /// The middle of the line, at the top of its paint (world units).
    pub middle: Vec3,
    /// The way traffic drives up to it, seen from above (X and Z, unit
    /// length): a sign faces the other way.
    pub arriving: glam::Vec2,
    /// Half its length across the lanes coming in.
    pub half_width: f32,
    /// Whether the road gives way here (a smaller road coming out of a
    /// bigger one), or only stops for people on a crossing (a bigger
    /// road with `Crosswalks`).
    pub gives_way: bool,
    /// Whether it's where the road comes into a roundabout, at a dashed
    /// give-way line: a sign here says give way, not stop.
    pub roundabout: bool,
}

/// The stop lines of the paved road `id` where it meets others: one where
/// it gives way at each mouth, and with `Crosswalks` one on each side of
/// where a smaller road comes out of it. They're where its stop lines are
/// painted, and where they would be on a road without a centre line. None
/// for a road without a surface or with lanes too narrow for one.
pub fn stop_lines(world: &World, id: InstanceId) -> Vec<StopLine> {
    crate::roads::stop_lines(world, id)
}

/// Units past the bigger road's edge a smaller road's stop line stands: in
/// front of its zebra crossing, if it has one, set [`STOP_BACK`] behind it.
pub fn stop_distance(path: &PathSettings) -> f64 {
    if path.crosswalks {
        CROSSWALK_GAP + CROSSWALK_LENGTH + STOP_BACK
    } else {
        1.5
    }
}

/// Units from the bigger road's edge to a zebra crossing, and how long its
/// stripes are along the road (3 m).
pub const CROSSWALK_GAP: f64 = 1.0;
pub const CROSSWALK_LENGTH: f64 = 8.6;
/// Units a stop line stands back from the crosswalk in front of it (1.4
/// m: 1.2 to 1.5 m is usual).
pub const STOP_BACK: f64 = 1.4 / 0.35;
/// Units from a roundabout's edge to a zebra crossing on a road coming
/// into it: a car length (about 7 m) behind its give-way line, so a car
/// waiting to go in isn't standing on it.
pub const ROUNDABOUT_CROSSWALK: f64 = 20.0;

/// Units past the bigger road's edge a smaller road's stop line (or, at
/// a `roundabout`, its give-way line) stands.
pub fn stop_reach(path: &PathSettings, roundabout: bool) -> f64 {
    if roundabout { 1.5 } else { stop_distance(path) }
}

/// From and to how many units past the bigger road's edge a smaller
/// road's zebra crossing runs, if it has `Crosswalks`: between its stop
/// line and the junction, or behind its give-way line at a `roundabout`.
pub fn crosswalk_reach(path: &PathSettings, roundabout: bool) -> Option<(f64, f64)> {
    if !path.crosswalks {
        return None;
    }
    let near = if roundabout {
        ROUNDABOUT_CROSSWALK
    } else {
        CROSSWALK_GAP
    };
    Some((near, near + CROSSWALK_LENGTH))
}

/// Units at most between the end of a crosswalk (the road's edge) and a
/// corner's curb in front of it: the arc's way back from the edge there.
const CROSSWALK_CURB: f64 = 1.0;

/// Units across a crosswalk bar ([`crosswalk_reach`]): a road needs more
/// than one of them each side of its line to paint one.
const CROSSWALK_STRIPE: f64 = 0.6 / 0.35;

/// Whether the corner `corner` between roads `a` and `b` gets curb ramps
/// (as `roads.rs` lays its pieces): both curbed, with curb ramps, and a
/// sidewalk round it.
pub fn corner_ramps(a: &PathSettings, b: &PathSettings, corner: &Corner) -> bool {
    let walk = f64::from(a.walk_width().max(b.walk_width()));
    a.curbs
        && b.curbs
        && a.curb_ramps
        && b.curb_ramps
        && walk > 0.0
        && corner.radius > f64::from(crate::paths::CURB_WIDTH) + walk
}

/// How far past the end of a corner's arc it lays the curb on along a
/// road, so the curb ramp at the end of the crosswalk across that road
/// fits whole on the corner: the crosswalk's middle `past` units past the
/// arc's end along the road (less than 0 where its middle line meets the
/// arc). The ramp's middle stands where the curb is squarest to the
/// crosswalk within [`CROSSWALK_REACH`] of its middle ([`ramp_middle`]);
/// the curb is laid on for its foot, a flare and a unit of curb past
/// that. 0 where the road's own straight curb has room for the ramp
/// near enough the crosswalk's middle (`roads.rs` `straight_ramps`), or
/// none is needed.
///
/// A corner's ramps once had only its arc: on a 4 m corner a ramp's
/// 1.5 m flares didn't fit beside a crosswalk's end, so it slid to the
/// arc's middle and pointed between the two crosswalks, and a crosswalk
/// ending just past the arc had none (2026-12-29).
pub fn corner_run(past: f64) -> f64 {
    let ramp = crate::streetscape::ramp_half() + 1.0;
    if past >= ramp - CROSSWALK_REACH + 0.25 {
        0.0
    } else {
        (ramp_middle(past) + ramp).max(0.0)
    }
}

/// Most units a curb ramp's middle stands from the middle of the
/// crosswalk it's at, so its level foot stays inside the crosswalk.
pub const CROSSWALK_REACH: f64 = CROSSWALK_LENGTH / 2.0 - crate::streetscape::RAMP_WIDTH / 2.0;

/// Where a corner puts the middle of the ramp at a crosswalk whose middle
/// is `past` units past its arc's end (as [`corner_run`]): there on the
/// straight, else on the arc as near its end as stays inside the
/// crosswalk, where the curb is squarest to it.
pub fn ramp_middle(past: f64) -> f64 {
    if past >= 0.0 {
        past
    } else {
        (past + CROSSWALK_REACH).min(0.0)
    }
}

/// Units past the bigger road's edge a smaller road's own paint (its
/// centre line) stops: clear of its stop line or give-way line (two rows
/// deep, at a `roundabout`) and its zebra crossing.
fn paint_reach(path: &PathSettings, roundabout: bool) -> f64 {
    let line = stop_reach(path, roundabout) + if roundabout { 2.0 } else { 0.0 };
    let crossing = crosswalk_reach(path, roundabout).map_or(0.0, |(_, far)| far);
    line.max(crossing) + 0.6
}

/// Brings `line` (the paved road `path`'s, every `spacing` units) to the
/// height of each bigger road it meets: fully inside it, blending back to
/// its own height over the bigger road's span and [`BLEND`] more. (Its
/// pieces and Apply then bend across it to the bigger road's slope there,
/// [`PavedBeside::grade`].) The
/// bigger road's heights are `major_line(major)`.
pub fn meet_majors(
    world: &World,
    path: InstanceId,
    line: &mut [Vec3],
    spacing: f32,
    mut major_line: impl FnMut(InstanceId) -> Option<Vec<Vec3>>,
) {
    let Some(me) = Paved::of(world, path, spacing) else {
        return;
    };
    for major in Paved::all(world, spacing) {
        if major.id == path || !major.outranks(&me) {
            continue;
        }
        let Some(heights) = major_line(major.id) else {
            continue;
        };
        if heights.len() != major.plan.len() {
            continue;
        }
        let half = major.half() as f32;
        let reach = major.settings.span() + BLEND;
        let levels = me.lifted || major.lifted;
        for point in line.iter_mut() {
            let at = DVec2::new(f64::from(point.x), f64::from(point.z));
            let Some(near) = major.near(at).filter(|n| n.beside) else {
                continue;
            };
            let away = near.offset.abs() as f32;
            if away >= reach {
                continue;
            }
            let weight = if away <= half {
                1.0
            } else {
                1.0 - smoothstep(half, reach, away)
            };
            let (a, b) = (heights[near.segment], heights[near.segment + 1]);
            let there = a.y + (b.y - a.y) * near.t as f32;
            // Off the ground, only where they're at about the same height:
            // a bridge passes over.
            let weight = if levels {
                weight * crate::elevation::meeting(point.y, there)
            } else {
                weight
            };
            point.y += (there - point.y) * weight;
        }
    }
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The gutter in front of a curb, for corners: none without curbs on both.
pub fn corner_gutter(minor: &PathSettings, major: &PathSettings) -> f64 {
    if minor.curbs && major.curbs {
        f64::from(GUTTER)
    } else {
        0.0
    }
}

/// The height of `major`'s line (its `road_line`, point for point with its
/// plan) `along` units along it.
pub fn height_at(major: &Paved, line: &[Vec3], along: f64) -> f32 {
    if line.len() != major.plan.len() || line.is_empty() {
        return line.first().map_or(0.0, |p| p.y);
    }
    let i = major.along.partition_point(|&a| a <= along);
    if i == 0 {
        return line[0].y;
    }
    if i >= line.len() {
        return line[line.len() - 1].y;
    }
    let (a0, a1) = (major.along[i - 1], major.along[i]);
    let t = if a1 > a0 {
        ((along - a0) / (a1 - a0)) as f32
    } else {
        0.0
    };
    line[i - 1].y + (line[i].y - line[i - 1].y) * t
}
