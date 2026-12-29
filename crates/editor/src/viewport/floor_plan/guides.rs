//! Snapping guides for the Floor Plan tools (Paul 2026-12-24: "little
//! guidance or snap points while placing walls ... hard to line up walls,
//! windows or other items").
//!
//! - **Lining up.** A corner being placed lines up with the corners and
//!   middles of the plan's walls, railings and beams, the ends of its
//!   stairs and ramps, its columns and the corners of parts beside it: across
//!   and along the plan, and along and square to any wall that isn't. It
//!   goes onto such a line when it's within a few points of it on screen,
//!   and where two cross when it's near both. A wall being drawn stops
//!   where it crosses one, and a point on a wall goes where one crosses
//!   the wall. A dashed line runs from each thing it lined up with.
//! - **Turns.** A wall, railing or beam being drawn runs square to the
//!   line before it (any wall, railing or beam ending where it starts), or
//!   parallel or square to a slanted one, within [`TURN_DEGREES`], before
//!   its turn rounds to 15°; the line it follows is marked and named
//!   ("Square to railing"). Every Floor Plan tool that places points goes
//!   through the same snap, so they all line up the same way.
//! - **Openings.** A door or window being placed or slid goes to the
//!   middle of its wall, to the middle of the space between the openings
//!   either side of it, or in line with an opening in a wall parallel to
//!   it (middles, or edges when their widths differ). A sill or top being
//!   dragged matches another opening's sill or top or the wall's top ([`on_face`]). [`gaps`] are the
//!   spaces either side of it, drawn as it goes.
//!
//! Everything here works on the plan (its own X and Z, as `Vec2`), in
//! units; the caller turns screen points into units for `reach`.

use std::f32::consts::FRAC_PI_2;

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{JOIN, Plan, Wall};
use axcenity_render::glam::Vec2;

use super::WallEnd;

/// Degrees within which a wall being drawn runs square or parallel to
/// another wall.
pub const TURN_DEGREES: f32 = 4.0;

/// How far from parallel two lines must be (the sine of the angle between
/// them, about 10°) for where they cross to be worth snapping to.
const CROSSING: f32 = 0.17;

/// The most wall directions (other than the plan's own) lines run along.
const MOST_DIRECTIONS: usize = 6;

/// What kind of plan line a guide follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wall,
    Railing,
    Beam,
}

impl Kind {
    /// Its name in a guide's label ("Square to railing").
    pub fn name(self) -> &'static str {
        match self {
            Kind::Wall => "wall",
            Kind::Railing => "railing",
            Kind::Beam => "beam",
        }
    }
}

/// A straight line of the plan a new line can follow: a wall, a railing
/// or a beam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub id: InstanceId,
    pub kind: Kind,
    pub start: Vec2,
    pub end: Vec2,
}

impl Segment {
    fn direction(&self) -> Vec2 {
        (self.end - self.start).normalize_or_zero()
    }
}

/// The plan's walls, railings and beams, in that order.
pub fn segments(plan: &Plan) -> Vec<Segment> {
    let walls = plan
        .walls
        .iter()
        .map(|w| (w.id, Kind::Wall, w.start, w.end));
    let railings = plan
        .railings
        .iter()
        .map(|r| (r.id, Kind::Railing, r.start, r.end));
    let beams = plan
        .beams
        .iter()
        .map(|b| (b.id, Kind::Beam, b.start, b.end));
    walls
        .chain(railings)
        .chain(beams)
        .map(|(id, kind, start, end)| Segment {
            id,
            kind,
            start,
            end,
        })
        .collect()
}

/// What a snapped point follows, drawn so it's clear why it went there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guide {
    /// It lines up with `from` (a corner, a wall's middle, a part's
    /// corner): a dashed line from there to `to`.
    Line { from: Vec2, to: Vec2 },
    /// The line being drawn runs square to this wall, railing or beam.
    Square(InstanceId, Kind),
    /// The line being drawn runs parallel to this wall, railing or beam.
    Parallel(InstanceId, Kind),
}

impl Guide {
    /// What a turn guide's label says ("Square to railing"), if it's one.
    pub fn turn_text(&self) -> Option<String> {
        match self {
            Guide::Square(_, kind) => Some(format!("Square to {}", kind.name())),
            Guide::Parallel(_, kind) => Some(format!("Parallel to {}", kind.name())),
            Guide::Line { .. } => None,
        }
    }
}

/// Up to two guides for one point.
pub type Guides = [Option<Guide>; 2];
pub const NO_GUIDES: Guides = [None, None];

/// The points of `plan` a point lines up with: each wall's, railing's and
/// beam's ends and middle, the ends of stairs and ramps, columns, and the
/// corners of `parts` (outline edges seen from above). The wall ends in
/// `skip` (being moved) are left out, and so are the middles of their
/// walls.
pub fn points(plan: &Plan, skip: &[WallEnd], parts: &[[Vec2; 2]]) -> Vec<Vec2> {
    let mut points: Vec<Vec2> = Vec::new();
    let mut add = |at: Vec2| {
        if !points.iter().any(|p| p.distance(at) <= JOIN) {
            points.push(at);
        }
    };
    for wall in &plan.walls {
        let moving = skip.iter().any(|(id, _)| *id == wall.id);
        if !skip.contains(&(wall.id, true)) {
            add(wall.start);
        }
        if !skip.contains(&(wall.id, false)) {
            add(wall.end);
        }
        if !moving {
            add((wall.start + wall.end) / 2.0);
        }
    }
    for line in segments(plan).iter().filter(|l| l.kind != Kind::Wall) {
        add(line.start);
        add(line.end);
        add((line.start + line.end) / 2.0);
    }
    for stair in &plan.stairs {
        add(stair.start);
        add(stair.end);
    }
    for ramp in &plan.ramps {
        add(ramp.start);
        add(ramp.end);
    }
    for column in &plan.columns {
        add(column.at);
    }
    for &at in parts.iter().flatten() {
        add(at);
    }
    points
}

/// The ways lines run: across and along the plan, and along and square
/// to each wall, railing or beam that runs some other way (the first few).
pub fn directions(plan: &Plan) -> Vec<Vec2> {
    // Each way and the way square to it, as one angle under 90°.
    let mut angles = vec![0.0f32];
    for line in segments(plan) {
        let d = line.direction();
        if d == Vec2::ZERO || angles.len() > MOST_DIRECTIONS {
            continue;
        }
        let angle = d.y.atan2(d.x).rem_euclid(FRAC_PI_2);
        let known = angles.iter().any(|a| {
            let apart = (a - angle).abs();
            apart.min(FRAC_PI_2 - apart) < 0.5f32.to_radians()
        });
        if !known {
            angles.push(angle);
        }
    }
    angles
        .into_iter()
        .flat_map(|a| {
            let d = Vec2::from_angle(a);
            [d, d.perp()]
        })
        .collect()
}

/// A line through `through` (what it lines up with) along `along`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    through: Vec2,
    along: Vec2,
}

impl Line {
    /// How far `at` is from it.
    fn off(&self, at: Vec2) -> f32 {
        (at - self.through).perp_dot(self.along).abs()
    }

    /// Where it crosses `other`, unless they're nearly parallel.
    fn crossing(&self, other: &Line) -> Option<Vec2> {
        let sine = self.along.perp_dot(other.along);
        if sine.abs() < CROSSING {
            return None;
        }
        let s = (other.through - self.through).perp_dot(other.along) / sine;
        Some(self.through + self.along * s)
    }
}

fn lines<'a>(points: &'a [Vec2], ways: &'a [Vec2]) -> impl Iterator<Item = Line> + 'a {
    points
        .iter()
        .flat_map(move |&through| ways.iter().map(move |&along| Line { through, along }))
}

fn round_to(value: f32, step: f32) -> f32 {
    super::round_to(value, step)
}

/// A guide from `from` to `to`, unless they're the same point.
fn line_guide(from: Vec2, to: Vec2) -> Option<Guide> {
    (from.distance(to) > 1e-3).then_some(Guide::Line { from, to })
}

/// The point near `at` that lines up with `points` along `ways`, if one
/// of those lines is within `reach` of it: where two cross, if that's
/// near too, or on the nearest. On a line across or along the plan the
/// other way stays on the `grid`; on a slanted one, the distance from
/// what it lines up with does. And the guides to what it lined up with.
pub fn lined_up(
    at: Vec2,
    points: &[Vec2],
    ways: &[Vec2],
    reach: f32,
    grid: f32,
) -> Option<(Vec2, Guides)> {
    let mut near: Vec<(f32, Line)> = lines(points, ways)
        .map(|line| (line.off(at), line))
        .filter(|(off, _)| *off <= reach)
        .collect();
    if near.is_empty() {
        return None;
    }
    // The nearest line first, and of the points on it, the nearest.
    near.sort_by(|a, b| {
        a.0.total_cmp(&b.0).then(
            a.1.through
                .distance(at)
                .total_cmp(&b.1.through.distance(at)),
        )
    });
    let first = nearest_on(&near, near[0].1, at);
    let crossed = near
        .iter()
        .filter_map(|(_, line)| Some((first.crossing(line)?, *line)))
        .filter(|(x, _)| x.distance(at) <= reach * 1.5)
        .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
    if let Some((x, second)) = crossed {
        let second = nearest_on(&near, second, x);
        return Some((
            x,
            [line_guide(first.through, x), line_guide(second.through, x)],
        ));
    }
    let on = if first.along.x.abs() > 0.9999 {
        Vec2::new(round_to(at.x, grid), first.through.y)
    } else if first.along.y.abs() > 0.9999 {
        Vec2::new(first.through.x, round_to(at.y, grid))
    } else {
        let along = round_to((at - first.through).dot(first.along), grid);
        first.through + first.along * along
    };
    Some((on, [line_guide(first.through, on), None]))
}

/// Of the lines in `near` that are `line` (the same line through another
/// point), the one through the point nearest `to`.
fn nearest_on(near: &[(f32, Line)], line: Line, to: Vec2) -> Line {
    near.iter()
        .map(|(_, other)| *other)
        .filter(|other| other.along == line.along && line.off(other.through) < 1e-3)
        .min_by(|a, b| a.through.distance(to).total_cmp(&b.through.distance(to)))
        .unwrap_or(line)
}

/// Where the line from `origin` along `way`, between `span` units along
/// it, crosses a line through `points` along `ways` within `reach` of
/// `at`: the nearest such crossing, and the guide to what it lined up
/// with.
pub fn crossing(
    (origin, way): (Vec2, Vec2),
    span: (f32, f32),
    at: Vec2,
    points: &[Vec2],
    ways: &[Vec2],
    reach: f32,
) -> Option<(Vec2, Guide)> {
    let path = Line {
        through: origin,
        along: way,
    };
    lines(points, ways)
        .filter_map(|line| {
            let x = path.crossing(&line)?;
            let s = (x - origin).dot(way);
            let away = x.distance(at);
            (s >= span.0 && s <= span.1 && away <= reach).then_some((away, x, line.through))
        })
        .min_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then(a.2.distance(a.1).total_cmp(&b.2.distance(b.1)))
        })
        .and_then(|(_, x, through)| Some((x, line_guide(through, x)?)))
}

/// A way a new line can follow: along or square to one of the lines it
/// was given ([`follow`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    /// The way to run.
    pub way: Vec2,
    /// Which of the lines it follows.
    pub line: usize,
    /// Square to it (else parallel).
    pub square: bool,
    /// The line ends where the new one starts: it's the line before.
    pub before: bool,
}

/// Of `lines` (each its two ends), the way within `within` radians of
/// `run` (from `from`) that runs along or square to one: the line before
/// (one ending at `from`) first, then the nearest way. Lines across or
/// along the plane's own axes count only as the line before: the axes
/// and whole turns are enough for those, and naming every line they
/// happen to follow is noise. Every tool that draws lines by points
/// shares this, so they line up the same way.
pub fn follow(lines: &[[Vec2; 2]], from: Vec2, run: Vec2, within: f32) -> Option<Follow> {
    let run = run.try_normalize()?;
    lines
        .iter()
        .enumerate()
        .filter(|(_, [a, b])| a.distance(*b) > 0.01)
        .flat_map(|(line, &[a, b])| {
            let d = (b - a).normalize();
            let before = a.distance(from) <= JOIN || b.distance(from) <= JOIN;
            [(d, false), (-d, false), (d.perp(), true), (-d.perp(), true)]
                .into_iter()
                .filter(move |_| before || !on_axis(d))
                .map(move |(way, square)| Follow {
                    way,
                    line,
                    square,
                    before,
                })
        })
        .map(|f| (f.way.angle_to(run).abs(), f))
        .filter(|(angle, _)| *angle <= within)
        .min_by(|a, b| b.1.before.cmp(&a.1.before).then(a.0.total_cmp(&b.0)))
        .map(|(_, f)| f)
}

/// The way a line drawn from `from` along `run` goes: square to a wall,
/// railing or beam ending at `from` (the line before), else parallel or
/// square to another, slanted one, when within [`TURN_DEGREES`] of it
/// ([`follow`]), else `run`'s turn rounded to `step` degrees. And the line
/// it runs square or parallel to, if any. The lines in `skip` don't count.
pub fn turn(
    plan: &Plan,
    from: Vec2,
    run: Vec2,
    step: f32,
    skip: &[InstanceId],
) -> (Vec2, Option<Guide>) {
    let run = run.normalize_or_zero();
    let lines: Vec<Segment> = segments(plan)
        .into_iter()
        .filter(|line| !skip.contains(&line.id))
        .collect();
    let ends: Vec<[Vec2; 2]> = lines.iter().map(|l| [l.start, l.end]).collect();
    let guide = |f: Follow| {
        let line = &lines[f.line];
        if f.square {
            Guide::Square(line.id, line.kind)
        } else {
            Guide::Parallel(line.id, line.kind)
        }
    };
    if let Some(f) = follow(&ends, from, run, TURN_DEGREES.to_radians()) {
        return (f.way, Some(guide(f)));
    }
    let step = step.to_radians();
    let turned = (run.y.atan2(run.x) / step).round() * step;
    let way = Vec2::from_angle(turned);
    // A rounded turn that happens to follow a wall says so too.
    let followed = follow(&ends, from, way, 0.05f32.to_radians());
    (way, followed.map(guide))
}

/// Whether `way` runs across or along the plan.
fn on_axis(way: Vec2) -> bool {
    way.x.abs() > 0.9999 || way.y.abs() > 0.9999
}

/// Why an opening went where it did, for the label beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// In the middle of its wall.
    Middle,
    /// In the middle of the space between the openings either side.
    Between,
    /// In line with the middle of another opening, at this plan point.
    InLine(Vec2),
    /// An edge in line with an edge of another opening, whose middle is
    /// at this plan point.
    EdgeInLine(Vec2),
}

impl Spot {
    pub fn text(self) -> &'static str {
        match self {
            Spot::Middle => "Middle of wall",
            Spot::Between => "Centered between",
            Spot::InLine(_) => "In line",
            Spot::EdgeInLine(_) => "Edge in line",
        }
    }

    /// The other opening's middle it lines up with, if any.
    pub fn other(self) -> Option<Vec2> {
        match self {
            Spot::InLine(at) | Spot::EdgeInLine(at) => Some(at),
            _ => None,
        }
    }
}

/// Where the middle of a `width` wide opening goes on `wall` near
/// `along` (units from its start): onto a [`Spot`] within `reach`, else
/// `along` rounded to `step`. `skip` is the opening being moved.
pub fn opening_offset(
    plan: &Plan,
    wall: &Wall,
    width: f32,
    along: f32,
    (reach, step): (f32, f32),
    skip: Option<InstanceId>,
) -> (f32, Option<Spot>) {
    let length = wall.length();
    let d = wall.direction();
    let mut spots = vec![(length / 2.0, Spot::Middle)];
    // Between its neighbours on this wall.
    let holes = holes_on(plan, wall.id, skip);
    if !holes.is_empty() {
        let before = holes
            .iter()
            .filter(|(from, to)| (from + to) / 2.0 < along)
            .map(|(_, to)| *to)
            .fold(0.0f32, f32::max);
        let after = holes
            .iter()
            .filter(|(from, to)| (from + to) / 2.0 >= along)
            .map(|(from, _)| *from)
            .fold(length, f32::min);
        spots.push(((before + after) / 2.0, Spot::Between));
    }
    // In line with openings in walls parallel to it.
    let onto = |at: Vec2| (at - wall.start).dot(d);
    for other in &plan.openings {
        if Some(other.id) == skip || other.wall == Some(wall.id) {
            continue;
        }
        let (Some(hole), Some(theirs)) = (
            plan.hole(other),
            plan.walls.iter().find(|w| Some(w.id) == other.wall),
        ) else {
            continue;
        };
        let e = theirs.direction();
        if d.perp_dot(e).abs() > 0.02 {
            continue;
        }
        let middle = theirs.start + e * (hole.from + hole.to) / 2.0;
        spots.push((onto(middle), Spot::InLine(middle)));
        if ((hole.to - hole.from) - width).abs() > 0.01 {
            let (a, b) = (
                onto(theirs.start + e * hole.from),
                onto(theirs.start + e * hole.to),
            );
            let (low, high) = (a.min(b), a.max(b));
            spots.push((low + width / 2.0, Spot::EdgeInLine(middle)));
            spots.push((high - width / 2.0, Spot::EdgeInLine(middle)));
        }
    }
    spots
        .into_iter()
        .filter(|(at, _)| (at - along).abs() <= reach && (0.0..=length).contains(at))
        .min_by(|a, b| (a.0 - along).abs().total_cmp(&(b.0 - along).abs()))
        .map_or((round_to(along, step), None), |(at, spot)| (at, Some(spot)))
}

/// The holes (from and to along the wall) of the openings in the wall
/// `wall`, but `skip`.
fn holes_on(plan: &Plan, wall: InstanceId, skip: Option<InstanceId>) -> Vec<(f32, f32)> {
    plan.openings
        .iter()
        .filter(|o| o.wall == Some(wall) && Some(o.id) != skip)
        .filter_map(|o| plan.hole(o))
        .map(|hole| (hole.from, hole.to))
        .collect()
}

/// The space either side of a hole `from` to `to` along `wall`: to the
/// next opening's hole each way, or to the wall's end. `skip` is the
/// opening the hole is.
pub fn gaps(
    plan: &Plan,
    wall: &Wall,
    (from, to): (f32, f32),
    skip: Option<InstanceId>,
) -> (f32, f32) {
    let middle = (from + to) / 2.0;
    let holes = holes_on(plan, wall.id, skip);
    let before = holes
        .iter()
        .filter(|(a, b)| (a + b) / 2.0 < middle)
        .map(|(_, b)| *b)
        .fold(0.0f32, f32::max);
    let after = holes
        .iter()
        .filter(|(a, b)| (a + b) / 2.0 >= middle)
        .map(|(a, _)| *a)
        .fold(wall.length(), f32::min);
    ((from - before).max(0.0), (after - to).max(0.0))
}

/// What a height on a wall's face matched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    /// Another opening's sill; its middle on the plan.
    Sill(Vec2),
    /// Another opening's top; its middle on the plan.
    Top(Vec2),
    /// The wall's own top there.
    WallTop,
}

impl Level {
    pub fn text(self) -> &'static str {
        match self {
            Level::Sill(_) => "Same sill",
            Level::Top(_) => "Same top",
            Level::WallTop => "Wall top",
        }
    }
}

/// A point on a wall's face, snapped by [`on_face`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FacePoint {
    pub along: f32,
    pub up: f32,
    /// What `along` went to, if anything.
    pub along_spot: Option<Spot>,
    /// What `up` went to, if anything.
    pub up_level: Option<Level>,
}

/// A point on `wall`'s face, `along` it from its start and `up` from the
/// floor, snapped within `reach` units: `up` to another opening's sill or
/// top (any wall) or the wall's top, `along` to the wall's middle or in
/// line with openings in walls parallel to it. Otherwise each is rounded
/// to `step` (0: left as it is). `skip` is the opening the point is on.
/// For the Floor Plan's own handles and for other tools' points on a
/// wall (a window's shape).
pub fn on_face(
    plan: &Plan,
    wall: &Wall,
    (along, up): (f32, f32),
    (reach, step): (f32, f32),
    skip: Option<InstanceId>,
) -> FacePoint {
    let (along, along_spot) = opening_offset(plan, wall, 0.0, along, (reach, step), skip);
    let mut levels: Vec<(f32, Level)> = vec![(wall.top_at(along), Level::WallTop)];
    for other in plan.openings.iter().filter(|o| Some(o.id) != skip) {
        let (Some(hole), Some(theirs)) = (
            plan.hole(other),
            plan.walls.iter().find(|w| Some(w.id) == other.wall),
        ) else {
            continue;
        };
        let middle = theirs.start + theirs.direction() * (hole.from + hole.to) / 2.0;
        levels.push((hole.top, Level::Top(middle)));
        if hole.sill > 0.01 {
            levels.push((hole.sill, Level::Sill(middle)));
        }
    }
    let (up, up_level) = levels
        .into_iter()
        .filter(|(level, _)| (level - up).abs() <= reach)
        .min_by(|a, b| (a.0 - up).abs().total_cmp(&(b.0 - up).abs()))
        .map_or((round_to(up, step), None), |(level, what)| {
            (level, Some(what))
        });
    FacePoint {
        along,
        up,
        along_spot,
        up_level,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAYS: [Vec2; 2] = [Vec2::X, Vec2::Y];

    #[test]
    fn a_point_near_two_lines_goes_where_they_cross() {
        let points = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 6.0)];
        let (at, guides) = lined_up(Vec2::new(9.7, 0.4), &points, &WAYS, 1.0, 1.0).unwrap();
        assert_eq!(at, Vec2::new(10.0, 0.0));
        assert_eq!(
            guides,
            // The nearer line first.
            [
                Some(Guide::Line {
                    from: Vec2::new(10.0, 6.0),
                    to: at
                }),
                Some(Guide::Line {
                    from: Vec2::ZERO,
                    to: at
                }),
            ]
        );
    }

    #[test]
    fn a_point_near_one_line_goes_onto_it_and_stays_on_the_grid_along_it() {
        let points = [Vec2::new(3.3, 5.4)];
        let (at, guides) = lined_up(Vec2::new(8.2, 5.9), &points, &WAYS, 1.0, 1.0).unwrap();
        assert_eq!(at, Vec2::new(8.0, 5.4));
        assert!(matches!(guides, [Some(Guide::Line { .. }), None]));
        // Too far off every line: nothing.
        assert!(lined_up(Vec2::new(8.2, 7.9), &points, &WAYS, 1.0, 1.0).is_none());
    }

    #[test]
    fn a_run_stops_where_it_crosses_the_line_of_a_corner() {
        // A wall from (0, 0) along +X lines up with the corner at (7, 9).
        let points = [Vec2::new(7.0, 9.0)];
        let (at, guide) = crossing(
            (Vec2::ZERO, Vec2::X),
            (0.1, f32::INFINITY),
            Vec2::new(7.4, 0.3),
            &points,
            &WAYS,
            1.0,
        )
        .unwrap();
        assert!(at.distance(Vec2::new(7.0, 0.0)) < 1e-5, "{at}");
        assert_eq!(
            guide,
            Guide::Line {
                from: Vec2::new(7.0, 9.0),
                to: at
            }
        );
    }
}
