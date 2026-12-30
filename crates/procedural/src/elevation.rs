//! What holds a road up, stretch by stretch: each `SplinePoint`'s
//! `Elevation` (Ground, Embankment, Bridge or Tunnel) is for the stretch
//! from it to the next point.
//!
//! On the ground a road follows the ground (with `FollowGround`); off it,
//! it's at its points' own heights. A stretch between a Ground point and
//! one that isn't is a ramp: it eases from the ground's height to the
//! point's over the stretch ([`Held::lift`]), and is held up the way the
//! other point says. So points Ground, Bridge, Bridge, Ground make a bridge
//! with a ramp at each end.
//!
//! An `Automatic` point (the Roads panel's default) is picked from its
//! height over what's under it ([`automatic`]): within
//! [`ON_GROUND_WITHIN`] of the ground (or a block's top) it's on the
//! ground; higher it's a `Bridge` (raised earth where it's low, a span
//! where it's high enough over a dip); lower, a `Tunnel` (a cutting, then
//! a bore where it's deep enough). The ground it's read against is beside
//! the road, where its own Apply doesn't change it
//! ([`point_elevations`](crate::paths::point_elevations)), so Apply never
//! turns a raised point into one on the ground.
//!
//! Two roads only meet where they're at about the same height
//! ([`MEET_HEIGHT`]), so a bridge passes over a road under it.
//!
//! Apply ([`apply_line`](crate::paths::apply_line)) shapes the ground to
//! each: on the ground as it always did; on an embankment it fills (or
//! cuts) the ground to the road with sides sloping [`SKIRT_RUN`] across for
//! each unit up; under a bridge high above the ground, or over a tunnel
//! deep under it, it leaves the ground alone (the ramps leading to them
//! are filled and cut like an embankment).

use axcenity_core::spline::{Elevation, SplineCurve};
use axcenity_core::{InstanceId, World};
use glam::{Vec2, Vec3};

/// Units two roads' heights may differ by where they cross and still meet
/// (about 1.4 m). Further apart, one passes over the other.
pub const MEET_HEIGHT: f32 = 4.0;
/// Units across an embankment's or cutting's side for each unit up (a
/// slope of 1 in 2).
pub const SKIRT_RUN: f32 = 2.0;
/// The most units out from a road's edge Apply's sloped sides reach.
pub const LONGEST_SKIRT: f32 = 120.0;
/// Units above the ground a bridge's road may be and still have the ground
/// built up under it: the ramp to it. Higher, the ground is left alone,
/// and the bridge's span starts: its abutment stands where the fill stops
/// ([`structures`](crate::structures)).
pub const BRIDGE_CLEAR: f32 = 3.0;
/// Units above the ground a bridge's road must reach somewhere along a
/// stretch more than [`BRIDGE_CLEAR`] up for that stretch to be a span
/// (about 2 m): a span starts higher than it ends, so a road held just
/// over [`BRIDGE_CLEAR`] above gently rolling ground stays on its fill
/// instead of becoming a long low bridge wherever the ground dips.
pub const BRIDGE_RISE: f32 = 6.0;
/// The fewest units long (seen from above) a span is; shorter, the ground
/// is filled up to the road instead (about 4 m).
pub const SHORTEST_SPAN: f32 = 12.0;
/// Units above the ground a boardwalk (a `Planks` path) on a `Bridge`
/// point may be and still have the ground built up under it (about
/// 20 cm): higher, it stands on timber piles over the ground left as it
/// was, as one does over a marsh, however low.
pub const PILE_CLEAR: f32 = 0.6;
/// The fewest units long a boardwalk's stretch on piles is (about 2.4 m,
/// one bay between two bents of piles).
pub const SHORTEST_PILES: f32 = 7.0;

/// How high over the ground, and over how long a stretch, a road on a
/// `Bridge` point stands on a span with the ground left alone under it
/// (shorter or lower, the ground is filled up to it): [`BRIDGE_CLEAR`],
/// [`BRIDGE_RISE`] and [`SHORTEST_SPAN`] for a road, far less for a
/// boardwalk on piles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clearance {
    /// Units over the ground past which the ground is left alone.
    pub clear: f32,
    /// Units over the ground a span must reach somewhere.
    pub rise: f32,
    /// The fewest units long (seen from above) a span is.
    pub shortest: f32,
}

impl Clearance {
    /// A road's: a bridge's deck, girders and abutments need room.
    pub const ROAD: Clearance = Clearance {
        clear: BRIDGE_CLEAR,
        rise: BRIDGE_RISE,
        shortest: SHORTEST_SPAN,
    };
    /// A boardwalk's: timber piles stand under it however low.
    pub const BOARDWALK: Clearance = Clearance {
        clear: PILE_CLEAR,
        rise: PILE_CLEAR,
        shortest: SHORTEST_PILES,
    };

    /// `path`'s: a boardwalk's ([`Surface::Planks`](crate::paths::Surface)),
    /// else a road's.
    pub fn of(path: &crate::paths::PathSettings) -> Clearance {
        if path.surface == crate::paths::Surface::Planks {
            Clearance::BOARDWALK
        } else {
            Clearance::ROAD
        }
    }
}
/// Units under the ground a tunnel's road may be and still have the ground
/// cut away over it: the cutting leading in. Deeper, the ground is left,
/// and the tunnel's bore starts, with a portal where the cutting stops.
/// Every bore's lining fits under this much hill (about 6.3 m).
pub const TUNNEL_COVER: f32 = 18.0;

/// Units an `Automatic` point may be over or under the ground and still be
/// on it (about 0.35 m): a step of Page Up (1 m) lifts it off.
pub const ON_GROUND_WITHIN: f32 = 1.0;

/// What an `Automatic` point at height `y` is, with the ground (or a
/// block's top) under it at `under`: on the ground within
/// [`ON_GROUND_WITHIN`] of it, or off any ground; over it a `Bridge`,
/// under it a `Tunnel`. Any other Elevation is kept.
pub fn automatic(elevation: Elevation, y: f32, under: Option<f32>) -> Elevation {
    if elevation != Elevation::Automatic {
        return elevation;
    }
    match under {
        Some(g) if y - g > ON_GROUND_WITHIN => Elevation::Bridge,
        Some(g) if g - y > ON_GROUND_WITHIN => Elevation::Tunnel,
        _ => Elevation::Ground,
    }
}

/// What holds one point of a road's line up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    /// What its stretch is: the non-Ground one of the two points either
    /// end (the first, if both are).
    pub elevation: Elevation,
    /// 0 to 1: from the ground's height (0) to its points' own heights (1),
    /// easing along a ramp.
    pub lift: f32,
    /// On the ground, lying on a block's top rather than the terrain
    /// ([`part_tops`](crate::part_tops)): Apply leaves the terrain under it
    /// alone.
    pub on_part: bool,
    /// Units it's brought up off the ground to the rails' tops at a level
    /// crossing ([`rail_crossings::meet_tracks`](crate::rail_crossings::meet_tracks)),
    /// on the ground (0 where it isn't): Apply fills under it with sloped
    /// sides, as under an embankment, though nothing else takes it for one
    /// (no culverts or walls); off the terrain, the road lays its own bank
    /// ([`rail_crossings::banks`](crate::rail_crossings::banks)).
    pub banked: f32,
}

impl Held {
    /// On the ground, at the ground's height.
    pub fn on_ground(&self) -> bool {
        self.elevation == Elevation::Ground || self.lift <= 0.0
    }
}

/// What holds up each of `count` points, evenly spaced from the start of
/// `curve` (the Spline `spline`'s) to its end, as
/// [`curve_points`](crate::paths::curve_points) gives them.
pub fn held_along(
    world: &World,
    spline: InstanceId,
    curve: &SplineCurve,
    count: usize,
) -> Vec<Held> {
    let points = Elevation::of_points(world, spline);
    held_for(&points, curve, count)
}

/// [`held_along`] with each point's Elevation given.
pub fn held_for(points: &[Elevation], curve: &SplineCurve, count: usize) -> Vec<Held> {
    if points.iter().all(|&e| e == Elevation::Ground) {
        return vec![Held::default(); count];
    }
    let starts = curve.stretch_starts();
    let stretches = starts.len().saturating_sub(1);
    let length = curve.length();
    let lift = |e: Elevation| if e == Elevation::Ground { 0.0 } else { 1.0 };
    (0..count)
        .map(|i| {
            if stretches == 0 || points.is_empty() {
                return Held::default();
            }
            let (k, u) = stretch_of(&starts, length, count, i);
            let first = points[k.min(points.len() - 1)];
            let second = points[(k + 1) % points.len()];
            let eased = u * u * (3.0 - 2.0 * u);
            Held {
                elevation: if first == Elevation::Ground {
                    second
                } else {
                    first
                },
                lift: lift(first) + (lift(second) - lift(first)) * eased,
                on_part: false,
                banked: 0.0,
            }
        })
        .collect()
}

/// Which stretch of a curve (from point `.0`, `.1` of the way to the
/// next) the `i`th of `count` points evenly spaced along it is on: the
/// curve `length` long, its stretches starting at `starts`.
fn stretch_of(starts: &[f32], length: f32, count: usize, i: usize) -> (usize, f32) {
    let stretches = starts.len().saturating_sub(1).max(1);
    let along = if count > 1 {
        length * i as f32 / (count - 1) as f32
    } else {
        0.0
    };
    let k = starts[1..]
        .partition_point(|&end| end < along)
        .min(stretches - 1);
    let span = (starts.get(k + 1).copied().unwrap_or(length) - starts[k]).max(1e-6);
    (k, ((along - starts[k]) / span).clamp(0.0, 1.0))
}

/// Makes each stretch of `held` (from [`held_for`], `curve`'s) between two
/// points drawn [`Automatic`](Elevation::Automatic) (`drawn`, as the
/// points are) follow the curve's own heights, a straight grade from one
/// point up or down to the next, rather than easing up from the ground: an
/// Automatic point on the ground is already at its height (or a block's
/// top), so a ramp off a block's edge doesn't dip to the terrain under it
/// first.
pub(crate) fn graded(drawn: &[Elevation], curve: &SplineCurve, held: &mut [Held]) {
    let automatic = |k: usize| drawn.get(k % drawn.len().max(1)) == Some(&Elevation::Automatic);
    if !drawn.contains(&Elevation::Automatic) {
        return;
    }
    let starts = curve.stretch_starts();
    if starts.len() < 2 {
        return;
    }
    let (length, count) = (curve.length(), held.len());
    for (i, held) in held.iter_mut().enumerate() {
        let (k, _) = stretch_of(&starts, length, count, i);
        if held.elevation != Elevation::Ground && automatic(k) && automatic(k + 1) {
            held.lift = 1.0;
        }
    }
}

/// Whether two roads at heights `a` and `b` where they cross are at the
/// same level, and how much: 1 within [`MEET_HEIGHT`], easing to 0 by half
/// as much again.
pub fn meeting(a: f32, b: f32) -> f32 {
    let apart = (a - b).abs();
    let (from, to) = (MEET_HEIGHT, MEET_HEIGHT * 1.5);
    let t = ((apart - from) / (to - from)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Where world `at` (X, Z) is nearest `line` seen from above: how far, the
/// line's height there, and which stretch of it (from point `.2`, `.3` of
/// the way to the next).
pub(crate) fn nearest_on(line: &[Vec3], at: Vec2) -> Option<(f32, f32, usize, f32)> {
    if line.len() == 1 {
        let p = line[0];
        return Some((Vec2::new(p.x, p.z).distance(at), p.y, 0, 0.0));
    }
    line.windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let (a, b) = (pair[0], pair[1]);
            let (fa, fb) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
            let along = fb - fa;
            let t = if along.length_squared() > 1e-12 {
                ((at - fa).dot(along) / along.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            ((fa + along * t).distance(at), a.y + (b.y - a.y) * t, i, t)
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
}

/// How Apply shapes the ground at one place beside a road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Shape {
    /// As a road on the ground: level under it, easing out over its
    /// falloff.
    Ground,
    /// Filled and cut to it, with sloped sides.
    Skirted,
    /// Left alone: under a bridge or over a tunnel.
    Left,
}

/// How Apply shapes the ground beside a point of a road held up by `held`,
/// with the line at `y` and the ground under the line at `under` (if
/// there's ground there), a span past `clearance`.
pub(crate) fn shape(held: Held, y: f32, under: Option<f32>, clearance: Clearance) -> Shape {
    if held.on_part {
        // On a block: the terrain under it isn't the road's.
        return Shape::Left;
    }
    if held.banked > 0.0 {
        return Shape::Skirted;
    }
    if held.on_ground() {
        return Shape::Ground;
    }
    let Some(under) = under else {
        return Shape::Skirted;
    };
    match held.elevation {
        // An Automatic point read nothing to be over or under.
        Elevation::Ground | Elevation::Automatic => Shape::Ground,
        Elevation::Embankment => Shape::Skirted,
        Elevation::Bridge if y - under > clearance.clear => Shape::Left,
        Elevation::Tunnel if under - y > TUNNEL_COVER => Shape::Left,
        Elevation::Bridge | Elevation::Tunnel => Shape::Skirted,
    }
}

/// How Apply shapes the ground beside each point of `line`, held up by
/// `held`, with the ground under the line at `under` (one each): as
/// [`shape`], but a run of points left alone under a bridge stays so only
/// if it's a span ([`spans`]); otherwise it's filled like a ramp.
pub(crate) fn shapes(
    line: &[Vec3],
    held: &[Held],
    under: &[Option<f32>],
    clearance: Clearance,
) -> Vec<Shape> {
    let held_at = |i: usize| held.get(i).copied().unwrap_or_default();
    let mut shapes: Vec<Shape> = line
        .iter()
        .enumerate()
        .map(|(i, p)| shape(held_at(i), p.y, under[i], clearance))
        .collect();
    let bridged: Vec<bool> = (0..line.len())
        .map(|i| shapes[i] == Shape::Left && held_at(i).elevation == Elevation::Bridge)
        .collect();
    let kept = spans(line, under, &bridged, clearance);
    for (i, shape) in shapes.iter_mut().enumerate() {
        if bridged[i] && !kept[i] {
            *shape = Shape::Skirted;
        }
    }
    shapes
}

/// Which of `line`'s points (the ground under each at `under`) that a
/// bridge holds more than `clearance` up (`bridged`) stand on a span:
/// those in a run of such points that reaches its `rise` up somewhere
/// (or leaves the terrain) and is at least its `shortest` long
/// ([`BRIDGE_RISE`] and [`SHORTEST_SPAN`] for a road).
pub(crate) fn spans(
    line: &[Vec3],
    under: &[Option<f32>],
    bridged: &[bool],
    clearance: Clearance,
) -> Vec<bool> {
    let mut kept = vec![false; line.len()];
    let mut i = 0;
    while i < line.len() {
        if !bridged[i] {
            i += 1;
            continue;
        }
        let from = i;
        while i + 1 < line.len() && bridged[i + 1] {
            i += 1;
        }
        let rises = (from..=i).any(|k| under[k].is_none_or(|g| line[k].y - g >= clearance.rise));
        let long: f32 = (from..i)
            .map(|k| Vec2::new(line[k + 1].x - line[k].x, line[k + 1].z - line[k].z).length())
            .sum();
        if rises && long >= clearance.shortest {
            kept[from..=i].fill(true);
        }
        i += 1;
    }
    kept
}

/// The ground's height `past` units out from a skirted road's edge, where
/// the road's edge is at `edge` and the ground was at `ground`: up the
/// embankment's side to the road where the ground is lower, down the
/// cutting's side where it's higher, and as it was beyond them.
pub(crate) fn skirt(edge: f32, past: f32, ground: f32) -> f32 {
    let rise = past.max(0.0) / SKIRT_RUN;
    ground.clamp(edge - rise, edge + rise)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::Vector3;
    use axcenity_core::spline::ControlPoint;

    fn straight(n: usize) -> SplineCurve {
        let points: Vec<ControlPoint> = (0..n)
            .map(|i| ControlPoint::at(Vector3::new(i as f32 * 10.0, 0.0, 0.0)))
            .collect();
        SplineCurve::new(&points, false).unwrap()
    }

    #[test]
    fn a_bridge_between_ground_points_ramps_up_and_down() {
        use Elevation::*;
        let curve = straight(4);
        let held = held_for(&[Ground, Bridge, Bridge, Ground], &curve, 31);
        assert_eq!(held[0], Held::default().with(Bridge, 0.0));
        // Half-way up the first ramp, all the way up in the middle, and
        // back on the ground at the end.
        assert_eq!(held[5].elevation, Bridge);
        assert!((held[5].lift - 0.5).abs() < 0.05);
        assert_eq!(held[15].lift, 1.0);
        assert_eq!(held[30].lift, 0.0);
        assert!(held.iter().all(|h| h.elevation == Bridge));
        // All on the ground: nothing to do.
        assert!(
            held_for(&[Ground; 4], &curve, 31)
                .iter()
                .all(Held::on_ground)
        );
    }

    #[test]
    fn an_automatic_point_is_on_the_ground_raised_or_lowered_by_its_height() {
        use Elevation::*;
        assert_eq!(automatic(Automatic, 10.5, Some(10.0)), Ground);
        assert_eq!(automatic(Automatic, 9.2, Some(10.0)), Ground);
        assert_eq!(automatic(Automatic, 13.0, Some(10.0)), Bridge);
        assert_eq!(automatic(Automatic, 4.0, Some(10.0)), Tunnel);
        // Off any ground, nothing to be over.
        assert_eq!(automatic(Automatic, 40.0, None), Ground);
        // Picked by hand: kept.
        assert_eq!(automatic(Embankment, 10.0, Some(10.0)), Embankment);
        assert_eq!(automatic(Ground, 30.0, Some(10.0)), Ground);
    }

    #[test]
    fn roads_far_apart_in_height_do_not_meet() {
        assert_eq!(meeting(10.0, 12.0), 1.0);
        assert_eq!(meeting(0.0, 20.0), 0.0);
        let partly = meeting(0.0, MEET_HEIGHT * 1.25);
        assert!(partly > 0.0 && partly < 1.0);
    }

    #[test]
    fn a_skirt_slopes_from_the_road_to_the_ground() {
        // A road 10 up: the side comes down 1 in 2 to the ground.
        assert_eq!(skirt(10.0, 0.0, 0.0), 10.0);
        assert_eq!(skirt(10.0, 8.0, 0.0), 6.0);
        assert_eq!(skirt(10.0, 30.0, 0.0), 0.0);
        // A cutting: the ground above comes down to it.
        assert_eq!(skirt(0.0, 8.0, 10.0), 4.0);
        let bridge = Held::default().with(Elevation::Bridge, 1.0);
        assert_eq!(shape(bridge, 20.0, Some(0.0), Clearance::ROAD), Shape::Left);
        assert_eq!(
            shape(bridge, 2.0, Some(0.0), Clearance::ROAD),
            Shape::Skirted
        );
        let tunnel = Held::default().with(Elevation::Tunnel, 1.0);
        assert_eq!(
            shape(tunnel, -20.0, Some(0.0), Clearance::ROAD),
            Shape::Left
        );
        assert_eq!(
            shape(tunnel, -5.0, Some(0.0), Clearance::ROAD),
            Shape::Skirted
        );
    }

    #[test]
    fn a_bridge_only_leaves_the_ground_where_it_spans_something() {
        let bridge = Held::default().with(Elevation::Bridge, 1.0);
        let line: Vec<Vec3> = (0..41)
            .map(|i| Vec3::new(i as f32 * 2.0, 4.0, 0.0))
            .collect();
        let held = vec![bridge; line.len()];
        // Gently rolling ground 3.5 to 5 under the road: no span anywhere,
        // all filled.
        let rolling: Vec<Option<f32>> = (0..41)
            .map(|i| Some(-0.25 + 0.75 * (i as f32 / 3.0).cos()))
            .collect();
        let shaped = shapes(&line, &held, &rolling, Clearance::ROAD);
        assert!(shaped.iter().all(|&s| s == Shape::Skirted), "{shaped:?}");
        // A valley 10 down in the middle: one span, out to where the road
        // stands 3 over the ground, filled beyond.
        let valley: Vec<Option<f32>> = (0..41)
            .map(|i| Some(4.0 - 10.0 * (1.0 - ((i as f32 - 20.0).abs() / 10.0)).max(0.0)))
            .collect();
        let shaped = shapes(&line, &held, &valley, Clearance::ROAD);
        let left: Vec<usize> = (0..41).filter(|&i| shaped[i] == Shape::Left).collect();
        assert_eq!(left, (14..=26).collect::<Vec<_>>());
        // A dip too short to span: filled.
        let dip: Vec<Option<f32>> = (0..41)
            .map(|i| Some(if (19..=21).contains(&i) { -4.0 } else { 3.0 }))
            .collect();
        let shaped = shapes(&line, &held, &dip, Clearance::ROAD);
        assert!(shaped.iter().all(|&s| s == Shape::Skirted), "{shaped:?}");
    }

    impl Held {
        fn with(self, elevation: Elevation, lift: f32) -> Self {
            Held {
                elevation,
                lift,
                on_part: false,
                banked: 0.0,
            }
        }
    }
}
