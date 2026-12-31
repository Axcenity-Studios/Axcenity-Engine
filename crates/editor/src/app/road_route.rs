//! Finishing a route between two road ends (Paul 2026-12-30: "a system
//! for autocompletion to find the shortest possible path to finish the
//! route"). With a road selected whose end has another road's end of its
//! kind in reach ([`roads::joinable`]), a "Finish the route to …" button
//! stands between them in the Scene view. It works out the shortest way
//! the kind allows from one to the other: leaving this road's end the way
//! it points and coming into the other's the way that one points, no bend
//! tighter than the road's least (its width, or a railway's speed), as
//! arcs and a straight ([`shortest_way`], a Dubins path). The way is shown
//! first, its strip blue or red with why, with Build and Cancel; built,
//! the other road's points carry this one on, one undo step, and its new
//! points can be dragged as any are. Open ground only for now: buildings
//! and water aren't gone round.

use std::f32::consts::{PI, TAU};

use axcenity_core::{Value, Vector3};
use axcenity_procedural::paths::{PathSettings, Surface};
use axcenity_render::glam::{Vec2, Vec3};

use axcenity_locale::tr;

use super::*;
use crate::viewport::road::{Blocked, Reshaping};

/// How far apart (units, from above) two track ends may lie for the
/// offer: about 500 m, as a track's curves are wide.
const ROUTE_REACH: f32 = 1500.0;
/// How far apart two road ends may lie for the offer: about 100 m. In
/// the town block walk (2026-12-30) every street had another's end
/// within 500 m, so the button stood over the whole town.
const ROAD_ROUTE_REACH: f32 = 300.0;
/// How nearly each end must point at the other for the offer (the
/// cosine: about 66° off at most), so it carries both roads on rather
/// than turning back beside one.
const FACING: f32 = 0.4;
/// How many times wider than the road's least its bends are first made,
/// so the curve through the points stays clear of it.
const ROOM: f32 = 1.2;
/// About how far a bend's points are apart round it (radians, 30°), so
/// the curve through them is round.
const ARC_STEP: f32 = PI / 6.0;

/// One piece of a [`shortest_way`]: turning left (anticlockwise seen from
/// above, X to Z) or right round the bend, by an angle, or straight on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Piece {
    Left(f32),
    Right(f32),
    Straight(f32),
}

fn wrap(angle: f32) -> f32 {
    angle.rem_euclid(TAU)
}

/// The shortest way (a Dubins path) from `from` heading `from_way` to `to`
/// heading `to_way` (flat, X and Z), turning no tighter than `radius`: up
/// to three pieces, the angles in radians and the straight in units.
pub(super) fn shortest_way(
    from: Vec2,
    from_way: Vec2,
    to: Vec2,
    to_way: Vec2,
    radius: f32,
) -> Option<[Piece; 3]> {
    let gap = (to - from) / radius;
    let d = gap.length();
    let theta = gap.y.atan2(gap.x);
    let a = wrap(from_way.y.atan2(from_way.x) - theta);
    let b = wrap(to_way.y.atan2(to_way.x) - theta);
    let (sa, ca, sb, cb) = (a.sin(), a.cos(), b.sin(), b.cos());
    let cab = (a - b).cos();
    let mut ways: Vec<(f32, [Piece; 3])> = Vec::new();
    let mut add = |t: f32, p: f32, q: f32, pieces: [Piece; 3]| {
        if t.is_finite() && p.is_finite() && q.is_finite() {
            ways.push((t + p + q, pieces));
        }
    };
    use Piece::{Left as L, Right as R, Straight as S};
    // Left, straight, left.
    let p2 = 2.0 + d * d - 2.0 * cab + 2.0 * d * (sa - sb);
    if p2 >= 0.0 {
        let tmp = (cb - ca).atan2(d + sa - sb);
        let (t, p, q) = (wrap(-a + tmp), p2.sqrt(), wrap(b - tmp));
        add(t, p, q, [L(t), S(p * radius), L(q)]);
    }
    // Right, straight, right.
    let p2 = 2.0 + d * d - 2.0 * cab + 2.0 * d * (sb - sa);
    if p2 >= 0.0 {
        let tmp = (ca - cb).atan2(d - sa + sb);
        let (t, p, q) = (wrap(a - tmp), p2.sqrt(), wrap(-b + tmp));
        add(t, p, q, [R(t), S(p * radius), R(q)]);
    }
    // Left, straight, right.
    let p2 = -2.0 + d * d + 2.0 * cab + 2.0 * d * (sa + sb);
    if p2 >= 0.0 {
        let p = p2.sqrt();
        let tmp = (-ca - cb).atan2(d + sa + sb) - (-2.0_f32).atan2(p);
        let (t, q) = (wrap(-a + tmp), wrap(-b + tmp));
        add(t, p, q, [L(t), S(p * radius), R(q)]);
    }
    // Right, straight, left.
    let p2 = d * d - 2.0 + 2.0 * cab - 2.0 * d * (sa + sb);
    if p2 >= 0.0 {
        let p = p2.sqrt();
        let tmp = (ca + cb).atan2(d - sa - sb) - 2.0_f32.atan2(p);
        let (t, q) = (wrap(a - tmp), wrap(b - tmp));
        add(t, p, q, [R(t), S(p * radius), L(q)]);
    }
    // Right, left, right.
    let tmp = (6.0 - d * d + 2.0 * cab + 2.0 * d * (sa - sb)) / 8.0;
    if tmp.abs() <= 1.0 {
        let p = wrap(TAU - tmp.acos());
        let t = wrap(a - (ca - cb).atan2(d - sa + sb) + p / 2.0);
        let q = wrap(a - b - t + p);
        add(t, p, q, [R(t), L(p), R(q)]);
    }
    // Left, right, left.
    let tmp = (6.0 - d * d + 2.0 * cab + 2.0 * d * (sb - sa)) / 8.0;
    if tmp.abs() <= 1.0 {
        let p = wrap(TAU - tmp.acos());
        let t = wrap(-a - (ca - cb).atan2(d + sa - sb) + p / 2.0);
        let q = wrap(b - a - t + p);
        add(t, p, q, [L(t), R(p), L(q)]);
    }
    ways.into_iter()
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, pieces)| pieces)
}

/// The longest stretch between two of a route's points, in units, over
/// uneven ground, so the road still follows it on a long, gentle one (as
/// curved track drawn, `road_draw::CURVE_LONGEST_STRETCH`). Over even
/// ground (within [`EVEN_WITHIN`] of a straight slope end to end) a bend
/// gets points from its turn alone.
const LONGEST_STRETCH: f32 = 150.0;
const EVEN_WITHIN: f32 = 0.5;

/// One of a route's points (from above): where it is, whether the stretch
/// on from it is straight, how far that stretch turns (radians), and its
/// `Smoothing`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RoutePoint {
    pub(super) at: Vec2,
    pub(super) straight: bool,
    pub(super) turn: f32,
    pub(super) smoothing: f32,
}

/// The points along `pieces` from `from` heading `way`, turning round
/// `radius`: as few as the shape needs (Paul, 2026-12-30: curved track
/// made "a lot of sections"). A bend gets a point for each [`ARC_STEP`]
/// it turns, a straight none between its ends, and no stretch is longer
/// than `longest` ([`LONGEST_STRETCH`] over uneven ground). A straight's stretch is marked straight, so
/// the curve beside it leaves along it; and each point's `Smoothing`
/// makes its handles on a bend's side as long as a circle's
/// ([`smoothing_for`]), as two points round a gentle bend, or a bend's
/// point beside a long straight, would otherwise get handles from their
/// far neighbour and kink the curve. The first point is `from` itself;
/// the last is where the pieces end.
pub(super) fn points_along(
    from: Vec2,
    way: Vec2,
    pieces: &[Piece],
    radius: f32,
    longest: f32,
) -> Vec<RoutePoint> {
    let point = |at: Vec2| RoutePoint {
        at,
        straight: false,
        turn: 0.0,
        smoothing: 1.0,
    };
    let mut at = from;
    let mut heading = way.y.atan2(way.x);
    let mut out = vec![point(from)];
    let straight_on = |out: &mut Vec<RoutePoint>, at: &mut Vec2, heading: f32, length: f32| {
        let along = Vec2::new(heading.cos(), heading.sin());
        let count = (length / longest).ceil().max(1.0) as usize;
        let start = *at;
        for k in 1..=count {
            if let Some(last) = out.last_mut() {
                last.straight = true;
            }
            *at = start + along * (length * k as f32 / count as f32);
            out.push(point(*at));
        }
    };
    // Straights next to each other (round a bend of nothing) are one.
    let mut straight = 0.0;
    for &piece in pieces {
        match piece {
            Piece::Straight(length) => straight += length,
            Piece::Left(angle) | Piece::Right(angle) => {
                if angle < 1e-3 {
                    continue;
                }
                if straight >= 0.5 {
                    straight_on(&mut out, &mut at, heading, straight);
                }
                straight = 0.0;
                let turn = if matches!(piece, Piece::Left(_)) {
                    1.0
                } else {
                    -1.0
                };
                let steps = (angle / ARC_STEP)
                    .ceil()
                    .max((angle * radius / longest).ceil())
                    .max(1.0) as usize;
                let step = angle / steps as f32;
                for _ in 0..steps {
                    let next = heading + turn * step;
                    at += if turn > 0.0 {
                        Vec2::new(next.sin() - heading.sin(), heading.cos() - next.cos())
                    } else {
                        Vec2::new(heading.sin() - next.sin(), next.cos() - heading.cos())
                    } * radius;
                    heading = next;
                    if let Some(last) = out.last_mut() {
                        last.turn = step;
                    }
                    out.push(point(at));
                }
            }
        }
    }
    if straight >= 0.5 {
        straight_on(&mut out, &mut at, heading, straight);
    }
    for i in 1..out.len().saturating_sub(1) {
        out[i].smoothing = smoothing_for(&out, i);
    }
    out
}

/// The `Smoothing` that gives `points[i]`'s handles on its bends' sides
/// the length a circle's arc has (a Bézier handle of 4/3 tan(θ/4) of the
/// radius): the spline's own handle there is Catmull-Rom's, half the way
/// from its neighbour before to the one after, at most twice the stretch
/// on that side (`core::spline`), which a far neighbour makes too long. A
/// straight side's handles lie along it whatever this is. Averaged over
/// its bend sides, kept to what `Smoothing` takes (0.25 to 3).
fn smoothing_for(points: &[RoutePoint], i: usize) -> f32 {
    let (prev, here, next) = (points[i - 1], points[i], points[i + 1]);
    let tangent = next.at.distance(prev.at) / 2.0;
    let side = |chord: f32, turn: f32| -> Option<f32> {
        if turn < 1e-4 || chord < 1e-4 {
            return None;
        }
        let radius = chord / (2.0 * (turn / 2.0).sin());
        let wanted = 4.0 * radius * (turn / 4.0).tan();
        let has = tangent.min(2.0 * chord);
        Some(wanted / has)
    };
    let sides: Vec<f32> = [
        (!prev.straight)
            .then(|| side(here.at.distance(prev.at), prev.turn))
            .flatten(),
        (!here.straight)
            .then(|| side(next.at.distance(here.at), here.turn))
            .flatten(),
    ]
    .into_iter()
    .flatten()
    .collect();
    if sides.is_empty() {
        return 1.0;
    }
    (sides.iter().sum::<f32>() / sides.len() as f32).clamp(0.25, 3.0)
}

/// How far apart a route's points are round a bend of `radius` between
/// ends `apart`: an [`ARC_STEP`] of the bend, or on a wide bend (a
/// track's) a sixth of the way at most, so the first point out of an end
/// doesn't overshoot the other.
pub(super) fn spacing(radius: f32, apart: f32) -> f32 {
    (radius * ARC_STEP).min(apart / 6.0).max(1.0)
}

/// Another road's end a road could be routed on to: the road and its end,
/// and this road's end it would leave from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RouteEnds {
    pub(super) path: InstanceId,
    pub(super) point: InstanceId,
    pub(super) at: Vec3,
    pub(super) out: Vec3,
    pub(super) other: InstanceId,
    pub(super) theirs: Vec3,
    pub(super) their_out: Vec3,
}

/// A route worked out, shown before it's built: where its new points go
/// (each with whether the stretch on from it is straight, the first being
/// this road's end), and its strip with why it can't be built, if not.
pub(super) struct RoutePreview {
    pub(super) ends: RouteEnds,
    /// A track's route bending tighter than its line's speed takes: the
    /// speed (km/h) trains slow to on it.
    pub(super) slower: Option<f32>,
    pub(super) points: Vec<(Vec3, bool, f32)>,
    pub(super) outline: Reshaping,
    /// Too steep: the ground shaped to fit, or why it can't be
    /// (`road_route_ground.rs`).
    pub(super) shaping:
        Option<Result<super::road_route_ground::RouteShaping, super::road_route_ground::ShapeWhy>>,
    /// The route is shown on the ground shaped (`shaping`).
    pub(super) shaped: bool,
}

/// Each open end of `path` with the way the road goes out there (flat).
fn ends_out(world: &World, path: InstanceId) -> Vec<(InstanceId, Vec3, Vec3)> {
    let Some((kept, first, last)) = roads::open_ends(world, path) else {
        return Vec::new();
    };
    let at = |id: InstanceId| {
        let p = world.get(id)?.property("Position")?.as_vector3()?;
        Some(Vec3::new(p.x, p.y, p.z))
    };
    let way = |end: Vec3, next: InstanceId| {
        let next = at(next)?;
        Some(Vec3::new(end.x - next.x, 0.0, end.z - next.z).normalize_or_zero())
    };
    let n = kept.len();
    [(kept[0], first, kept[1]), (kept[n - 1], last, kept[n - 2])]
        .into_iter()
        .filter_map(|(point, end, next)| Some((point, end, way(end, next)?)))
        .collect()
}

/// Whether `end` lies on a road other than `path` (inside its edges,
/// from above, at about its height): a junction there, no loose end.
fn end_meets_a_road(world: &World, path: InstanceId, end: Vec3) -> bool {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter(|&other| other != path && roads::road_of_a_spline(world, other))
        .any(|other| {
            let Some(half) = world
                .get(other)
                .and_then(PathSettings::of)
                .map(|settings| settings.width * 0.5 + 1.0)
            else {
                return false;
            };
            let Some(spline) = world.get(other).and_then(|o| o.parent()) else {
                return false;
            };
            let line: Vec<Vec3> = crate::splines::points(world, spline)
                .into_iter()
                .filter_map(|point| {
                    let p = world.get(point)?.property("Position")?.as_vector3()?;
                    Some(Vec3::new(p.x, p.y, p.z))
                })
                .collect();
            line.windows(2).any(|pair| {
                let (a, b, e) = (flat(pair[0]), flat(pair[1]), flat(end));
                let along = (b - a).length_squared().max(1e-6);
                let t = ((e - a).dot(b - a) / along).clamp(0.0, 1.0);
                let y = pair[0].y + (pair[1].y - pair[0].y) * t;
                (a + (b - a) * t).distance(e) <= half
                    && (y - end.y).abs() <= axcenity_procedural::elevation::MEET_HEIGHT
            })
        })
}

/// The nearest end of another road `path` can be made one with
/// ([`roads::joinable`]) near one of its own loose ends: within
/// [`ROAD_ROUTE_REACH`] ([`ROUTE_REACH`] for a track), each pointing at
/// the other ([`FACING`]), and neither on a road already.
pub(super) fn route_ends_for(world: &World, path: InstanceId) -> Option<RouteEnds> {
    let track = world
        .get(path)
        .and_then(PathSettings::of)
        .is_some_and(|settings| settings.surface == Surface::Track);
    let reach = if track { ROUTE_REACH } else { ROAD_ROUTE_REACH };
    let facing = |from: Vec3, out: Vec3, to: Vec3| {
        Vec2::new(to.x - from.x, to.z - from.z)
            .normalize_or_zero()
            .dot(Vec2::new(out.x, out.z))
            >= FACING
    };
    let mine: Vec<_> = ends_out(world, path)
        .into_iter()
        .filter(|&(_, at, _)| !end_meets_a_road(world, path, at))
        .collect();
    let mut best: Option<(f32, RouteEnds)> = None;
    for other in world.all_below(world.workspace(), |class| class == ClassName::TerrainPath) {
        if other == path
            || !roads::road_of_a_spline(world, other)
            || !roads::joinable(world, path, other)
        {
            continue;
        }
        for &(point, at, out) in &mine {
            for (_, theirs, their_out) in ends_out(world, other) {
                let long = Vec2::new(theirs.x - at.x, theirs.z - at.z).length();
                if long > 1.0
                    && long <= reach
                    && best.is_none_or(|(d, _)| long < d)
                    && facing(at, out, theirs)
                    && facing(theirs, their_out, at)
                    && !end_meets_a_road(world, other, theirs)
                {
                    best = Some((
                        long,
                        RouteEnds {
                            path,
                            point,
                            at,
                            out,
                            other,
                            theirs,
                            their_out,
                        },
                    ));
                }
            }
        }
    }
    best.map(|(_, ends)| ends)
}

/// The least radius (units) a road of `settings` bends round: its span
/// and a unit ([`road_shape::ShapeLimits::least_radius`]), or for a
/// railway, the tightest its line's speed takes.
pub(super) fn least_radius(settings: &PathSettings) -> f32 {
    let road = settings.span() + axcenity_procedural::road_shape::BEND_MARGIN;
    if settings.surface == Surface::Track {
        let rail = (axcenity_procedural::rail::tightest_radius(f64::from(settings.line_speed))
            * UNITS_PER_METRE) as f32;
        road.max(rail)
    } else {
        road
    }
}

/// The length (units) of the [`shortest_way`] `pieces` round `radius`.
fn way_length(pieces: &[Piece], radius: f32) -> f32 {
    pieces
        .iter()
        .map(|piece| match *piece {
            Piece::Left(angle) | Piece::Right(angle) => angle * radius,
            Piece::Straight(length) => length,
        })
        .sum()
}

/// Units past the road's side a route's card stands, so it doesn't cover
/// the route it's about.
const CARD_CLEAR: f32 = 4.0;

/// A route's curve keeps to its least radius when it's no tighter than
/// this share of it (the bend measured over a few units wanders a little).
const KEPT_TO: f32 = 0.95;

/// A route's pieces from `ends.at` to `ends.theirs` round `radius`, a
/// point's spacing straight out of each end first, so the ends' points
/// have neighbours as near as the rest; and that spacing.
fn route_way(ends: &RouteEnds, radius: f32) -> Option<(Vec<Piece>, f32)> {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let lead = spacing(radius, flat(ends.at).distance(flat(ends.theirs)));
    let (out, their_in) = (flat(ends.out), -flat(ends.their_out));
    let way = shortest_way(
        flat(ends.at) + out * lead,
        out,
        flat(ends.theirs) - their_in * lead,
        their_in,
        radius,
    )?;
    let mut pieces = vec![Piece::Straight(lead)];
    pieces.extend(way);
    pieces.push(Piece::Straight(lead));
    Some((pieces, lead))
}

/// Units in a metre, for a track's radius in metres (`rail::u`).
const UNITS_PER_METRE: f64 = 1.0 / 0.35;
/// A track's route may be this much longer than the shortest at the
/// tightest bend any track takes, and this many units more, before it's
/// laid tighter than its line's speed takes.
const LONGER_AT_MOST: f32 = 1.25;
const LONGER_BY: f32 = 30.0;

/// The radius a route from `ends` bends round, before room is made for
/// the curve, and for a track bending tighter than its line's speed
/// takes, the speed it's then laid for. A road's is its least. A track's
/// is the tightest its line's speed takes, unless that route would be
/// much longer than one round the tightest bend any track takes (light
/// rail's): then it steps down 10 km/h at a time till it isn't, as a real
/// line slows for a curve where there's no room for a wide one.
fn route_radius(settings: &PathSettings, ends: &RouteEnds) -> (f32, Option<f32>) {
    let least = least_radius(settings);
    if settings.surface != Surface::Track {
        return (least, None);
    }
    let road = settings.span() + axcenity_procedural::road_shape::BEND_MARGIN;
    let at_speed = |speed: f64| {
        road.max((axcenity_procedural::rail::tightest_radius(speed) * UNITS_PER_METRE) as f32)
    };
    let length = |radius: f32| {
        route_way(ends, radius * ROOM).map(|(way, _)| way_length(&way, radius * ROOM))
    };
    let Some(shortest) = length(at_speed(0.0)) else {
        return (least, None);
    };
    let room = shortest * LONGER_AT_MOST + LONGER_BY;
    let line_speed = f64::from(settings.line_speed);
    let mut speed = line_speed;
    while speed > 0.0 {
        let radius = at_speed(speed);
        if length(radius).is_some_and(|l| l <= room) {
            let slower = (speed < line_speed).then_some(speed as f32);
            return (radius, slower);
        }
        speed = (speed - 10.0).floor();
    }
    let radius = at_speed(0.0);
    (
        radius,
        Some(axcenity_procedural::rail::fastest_for(f64::from(radius) / UNITS_PER_METRE) as f32),
    )
}

/// The ground ghost of `preview`, a route shown on shaped ground. (Takes
/// the field, so the Scene view can borrow it beside the rest.)
pub(super) fn ground_ghost_of(
    preview: &Option<RoutePreview>,
) -> Option<&crate::viewport::TerrainGhost> {
    let preview = preview.as_ref().filter(|p| p.shaped)?;
    match &preview.shaping {
        Some(Ok(shaping)) => Some(&shaping.ghost),
        _ => None,
    }
}

/// The route `points` from `ends` laid in a copy of `world`: its strip and
/// why it can't be built, if not.
fn route_in(
    world: &World,
    ends: RouteEnds,
    points: Vec<(Vec3, bool, f32)>,
    slower: Option<f32>,
    settings: &PathSettings,
) -> Option<RoutePreview> {
    let mut world = world.clone();
    lay_points(&mut world, &ends, &points)?;
    let check = super::road_reshape::ReshapeCheck::of(&world, ends.path)?;
    let blocked = check.problem_with_climb(&world);
    let line = axcenity_procedural::paths::road_line(&world, ends.path, 1.0)?;
    let middle = points[points.len() / 2].0;
    Some(RoutePreview {
        ends,
        slower,
        points,
        outline: Reshaping {
            line,
            half: settings.span(),
            point: middle,
            blocked,
        },
        shaping: None,
        shaped: false,
    })
}

/// The highest ground of the terrains in `world` at world `x`, `z`.
fn ground_y(world: &World, x: f32, z: f32) -> Option<f32> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Terrain)
        .into_iter()
        .filter_map(|id| {
            let placement = axcenity_terrain::Placement::of(world.get(id)?)?;
            placement.ground_y(world.terrain(id)?, x, z)
        })
        .reduce(f32::max)
}

/// Puts `points` (after the first, which is `ends.point`'s place) into
/// `path`'s Spline in `world`, beyond `ends.point`, its stretches straight
/// as they say, the last one at the other road's end; then the other
/// road's points carry it on and its Spline goes (as
/// [`EditorApp::take_in`], without what stood on it). Returns `path`'s
/// Spline.
fn lay_points(
    world: &mut World,
    ends: &RouteEnds,
    points: &[(Vec3, bool, f32)],
) -> Option<InstanceId> {
    let spline = world.get(ends.path)?.parent()?;
    let kept = crate::splines::points(world, spline);
    let at_start = kept.first() == Some(&ends.point);
    let straight = |world: &mut World, id: InstanceId, on: bool| {
        let _ = world.set_property(id, "Straight", Value::Bool(on));
    };
    // The stretch on from this road's end (outward).
    let mut from = ends.point;
    let mut from_straight = points.first().is_some_and(|p| p.1);
    for &(at, on, smoothing) in &points[1..] {
        let id = world.create(ClassName::SplinePoint).ok()?;
        let _ = world.set_property(
            id,
            "Position",
            Value::Vector3(Vector3::new(at.x, at.y, at.z)),
        );
        let _ = world.set_property(
            id,
            "Elevation",
            super::point_keys::elevation_value(axcenity_core::spline::Elevation::Automatic),
        );
        if (smoothing - 1.0).abs() > 1e-3 {
            let _ = world.set_property(id, "Smoothing", Value::Number(f64::from(smoothing)));
        }
        if at_start {
            world.set_parent_at(id, spline, 0).ok()?;
            // Drawn backwards: a stretch's flag is on its start, the
            // point nearer the road's first.
            straight(world, id, from_straight);
        } else {
            world.set_parent(id, Some(spline)).ok()?;
            straight(world, from, from_straight);
        }
        let name = tree::unique_name(world, spline, "Point");
        let _ = world.set_name(id, name);
        from = id;
        from_straight = on;
    }
    // The last new point is on the other road's end: that one goes, and
    // the rest of its points carry this road on.
    let other_spline = world.get(ends.other)?.parent()?;
    let mut theirs = crate::splines::points(world, other_spline);
    let their_first = theirs
        .first()
        .and_then(|&id| world.get(id)?.property("Position")?.as_vector3())
        .map(|p| Vec2::new(p.x, p.z));
    let from_their_start =
        their_first.is_some_and(|p| p.distance(Vec2::new(ends.theirs.x, ends.theirs.z)) < 0.25);
    if !from_their_start {
        theirs.reverse();
    }
    let (&joint, outward) = theirs.split_first()?;
    let _ = world.destroy(joint);
    for &point in outward {
        let moved = if at_start {
            world.set_parent_at(point, spline, 0)
        } else {
            world.set_parent(point, Some(spline))
        };
        if moved.is_ok() {
            let name = tree::unique_name(world, spline, "Point");
            let _ = world.set_name(point, name);
        }
    }
    let _ = world.destroy(other_spline);
    Some(spline)
}

impl EditorApp {
    /// "Finish the route to …" for the road selected (or its Spline or a
    /// point of it): another road's end of its kind in reach, unless the
    /// two are close enough straight on to join ("Join these two roads").
    pub(super) fn route_offer(&self) -> Option<RouteEnds> {
        if self.playing() || self.road_tool.is_some() || self.road_drag.is_some() {
            return None;
        }
        let path = roads::road_of(&self.world, self.selected?)?;
        if roads::track_join_for(&self.world, path).is_some() {
            return None;
        }
        route_ends_for(&self.world, path)
    }

    /// Works out the route from `ends`' road to the other's, and shows it.
    pub(super) fn preview_route(&mut self, ends: RouteEnds) {
        self.route_preview = self.plan_route(ends);
        if self.route_preview.is_none() {
            self.toasts
                .warning(tr("No route fits between these two ends."));
        }
    }

    /// Whether the ground along `pieces` (round `radius`, from `ends.at`)
    /// lies within [`EVEN_WITHIN`] of a straight slope from its height at
    /// one end to the other's, read every few units: then the route's
    /// points needn't follow it.
    fn even_ground_along(&self, ends: &RouteEnds, pieces: &[Piece], radius: f32) -> bool {
        let flat = |v: Vec3| Vec2::new(v.x, v.z);
        let fine = points_along(flat(ends.at), flat(ends.out), pieces, radius, 4.0);
        let heights: Vec<Option<f32>> = fine
            .iter()
            .map(|p| ground_y(&self.world, p.at.x, p.at.y))
            .collect();
        let (Some(Some(first)), Some(Some(last))) = (heights.first(), heights.last()) else {
            return false;
        };
        let mut along = vec![0.0];
        for pair in fine.windows(2) {
            along.push(along.last().unwrap() + pair[0].at.distance(pair[1].at));
        }
        let total = along.last().copied().unwrap_or(0.0).max(1e-3);
        heights.iter().zip(&along).all(|(height, &at)| {
            height.is_some_and(|h| (h - (first + (last - first) * at / total)).abs() <= EVEN_WITHIN)
        })
    }

    /// The shortest route the road's kind allows from `ends.at` to
    /// `ends.theirs`, its bends widened till its shape can be built.
    fn plan_route(&self, ends: RouteEnds) -> Option<RoutePreview> {
        let mut preview = self.plan_route_way(ends)?;
        if matches!(preview.outline.blocked, Some(Blocked::Steep { .. })) {
            let instance = self.world.get(ends.path)?;
            let settings = PathSettings::of(instance)?;
            let steepest = axcenity_procedural::PathPreset::of(instance)
                .map_or(f32::INFINITY, super::road_panel::steepest);
            let part = super::road_route_ground::route_part(
                &preview.outline.line,
                ends.at,
                ends.theirs,
            );
            let points: Vec<Vec3> = preview.points.iter().map(|&(at, ..)| at).collect();
            preview.shaping = Some(super::road_route_ground::shaping_for(
                &self.world,
                &part,
                (ends.at.y, Some(ends.theirs.y)),
                &points,
                &settings,
                steepest,
            ));
        }
        Some(preview)
    }

    /// The route on the ground shaped to fit it: shown, its strip checked
    /// again on the new ground, to build or cancel.
    pub(super) fn shape_route_ground(&mut self) {
        let Some(preview) = self.route_preview.take() else {
            return;
        };
        let Some(Ok(shaping)) = &preview.shaping else {
            self.route_preview = Some(preview);
            return;
        };
        let mut world = self.world.clone();
        super::road_route_ground::write_shaping(&mut world, shaping);
        let points: Vec<(Vec3, bool, f32)> = preview
            .points
            .iter()
            .zip(&shaping.heights)
            .enumerate()
            .map(|(i, (&(at, straight, smoothing), &y))| {
                // The ends stay where the roads are.
                let y = if i == 0 || i + 1 == preview.points.len() {
                    at.y
                } else {
                    y
                };
                (Vec3::new(at.x, y, at.z), straight, smoothing)
            })
            .collect();
        let shown = world
            .get(preview.ends.path)
            .and_then(PathSettings::of)
            .and_then(|settings| route_in(&world, preview.ends, points, preview.slower, &settings));
        match shown {
            Some(mut shown) => {
                shown.shaping = preview.shaping;
                shown.shaped = true;
                self.route_preview = Some(shown);
            }
            None => self.route_preview = Some(preview),
        }
    }

    fn plan_route_way(&self, ends: RouteEnds) -> Option<RoutePreview> {
        let settings = PathSettings::of(self.world.get(ends.path)?)?;
        let (least, slower) = route_radius(&settings, &ends);
        let flat = |v: Vec3| Vec2::new(v.x, v.z);
        let mut last = None;
        for widen in [1.0, 1.25, 1.6, 2.0] {
            let radius = least * ROOM * widen;
            let Some((pieces, _)) = route_way(&ends, radius) else {
                continue;
            };
            let longest = if self.even_ground_along(&ends, &pieces, radius) {
                f32::INFINITY
            } else {
                LONGEST_STRETCH
            };
            let flat_points = points_along(flat(ends.at), flat(ends.out), &pieces, radius, longest);
            let count = flat_points.len();
            let points: Vec<(Vec3, bool, f32)> = flat_points
                .into_iter()
                .enumerate()
                .map(|(i, point)| {
                    let p = point.at;
                    let y = if i == 0 {
                        ends.at.y
                    } else if i + 1 == count {
                        ends.theirs.y
                    } else {
                        ground_y(&self.world, p.x, p.y).unwrap_or_else(|| {
                            let t = i as f32 / (count - 1) as f32;
                            ends.at.y + (ends.theirs.y - ends.at.y) * t
                        })
                    };
                    (Vec3::new(p.x, y, p.y), point.straight, point.smoothing)
                })
                .collect();
            let preview = route_in(&self.world, ends, points, slower, &settings)?;
            // The curve through the points comes out a little tighter than
            // the bend where a bend meets a straight: wider till it keeps
            // to the least too.
            let tightest = axcenity_procedural::road_shape::tightest_bend(&preview.outline.line);
            if !matches!(preview.outline.blocked, Some(Blocked::Tight { .. }))
                && tightest >= least * KEPT_TO
            {
                return Some(preview);
            }
            last = Some((preview, tightest));
        }
        // Still tighter: a track's trains slow to what its curve takes.
        let (mut preview, tightest) = last?;
        if settings.surface == Surface::Track && tightest < least * KEPT_TO {
            let takes =
                axcenity_procedural::rail::fastest_for(f64::from(tightest) / UNITS_PER_METRE)
                    as f32;
            preview.slower = Some(preview.slower.map_or(takes, |s| s.min(takes)));
        }
        Some(preview)
    }

    /// Builds the route shown: its points go into the road and the other
    /// road carries it on, laid on the ground, one undo step.
    pub(super) fn build_route(&mut self) {
        let Some(preview) = self.route_preview.take() else {
            return;
        };
        if preview.outline.blocked.is_some() {
            return;
        }
        let before = self.world.clone();
        let ends = preview.ends;
        if preview.shaped
            && let Some(Ok(shaping)) = &preview.shaping
        {
            super::road_route_ground::write_shaping(&mut self.world, shaping);
        }
        if lay_points(&mut self.world, &ends, &preview.points).is_none() {
            self.world = before;
            return;
        }
        if let Some(settings) = self.world.get(ends.path).and_then(PathSettings::of) {
            let name = self
                .world
                .get(ends.path)
                .and_then(|p| p.parent())
                .and_then(|s| self.world.get(s))
                .map(|s| s.name().to_owned())
                .unwrap_or_default();
            self.apply_path_to_terrains(ends.path, &settings, &name);
        }
        self.history
            .record_world(&mut self.world, tr("Finish the route").to_owned(), before);
        self.selected = Some(ends.path);
        self.selection = vec![ends.path];
        self.toasts.success(tr(
            "Route finished: one road now. Drag its points to change it.",
        ));
        self.generate_frame();
    }

    /// The route shown goes, unbuilt.
    pub(super) fn cancel_route(&mut self) {
        self.route_preview = None;
    }

    /// Each frame: a route shown goes when its road isn't selected any
    /// more.
    pub(super) fn drop_stale_route(&mut self) {
        if let Some(preview) = &self.route_preview
            && self.selected.and_then(|id| roads::road_of(&self.world, id))
                != Some(preview.ends.path)
        {
            self.route_preview = None;
        }
    }

    /// What the Scene view shows of the offer or the route.
    pub(super) fn route_view(&self) -> Option<crate::viewport::RouteView> {
        if let Some(preview) = &self.route_preview {
            // The card stands beside the route, not on it: past the
            // road's side square to the route at its middle.
            let mid = preview.points.len() / 2;
            let (before, after) = (
                preview.points[mid.saturating_sub(1)].0,
                preview.points[(mid + 1).min(preview.points.len() - 1)].0,
            );
            let along = Vec2::new(after.x - before.x, after.z - before.z).normalize_or_zero();
            let across = Vec3::new(-along.y, 0.0, along.x) * (preview.outline.half + CARD_CLEAR);
            return Some(crate::viewport::RouteView {
                at: preview.outline.point,
                aside: [
                    preview.outline.point + across,
                    preview.outline.point - across,
                ],
                name: String::new(),
                outline: Some(preview.outline.clone()),
                slower: preview.slower,
                shape: preview.shaping.as_ref().map(|shaping| match shaping {
                    Ok(shaping) => Ok(crate::viewport::RouteShape {
                        shaped: preview.shaped,
                        cut: super::road_route_ground::length_text(shaping.deepest_cut),
                        bank: super::road_route_ground::length_text(shaping.highest_fill),
                    }),
                    Err(why) => Err(why.text()),
                }),
            });
        }
        let ends = self.route_offer()?;
        let name = self
            .world
            .get(ends.other)
            .and_then(|o| o.parent())
            .and_then(|s| self.world.get(s))
            .map(|s| s.name().to_owned())
            .unwrap_or_default();
        Some(crate::viewport::RouteView {
            at: (ends.at + ends.theirs) * 0.5,
            aside: [(ends.at + ends.theirs) * 0.5; 2],
            name,
            outline: None,
            slower: None,
            shape: None,
        })
    }
}
