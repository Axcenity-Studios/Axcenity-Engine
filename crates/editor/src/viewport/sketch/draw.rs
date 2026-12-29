//! What drawing a sketch shape needs besides the mouse: the points and
//! lines a new point snaps to and what it says it snapped to (Endpoint,
//! Midpoint, On edge, along an axis from the last point, square or
//! parallel to an edge as floor plan walls are, in line with another
//! point), sizes typed while
//! drawing (`3`, `3,4`, `30cm; 1.2m`), and the Arc tool's shape (an arc
//! closed by its chord, as Bezier stretches). Nothing here knows about the
//! world or the screen beyond a function that places a point on it.

use axcenity_core::spline::TangentMode;
use axcenity_editor_tools::pull::typed_distance;
use axcenity_locale::tr_key;
use axcenity_mesh_edit::profile::PathPoint;
use axcenity_render::glam::DVec2;
use eframe::egui;

/// What a point being drawn snapped to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// A corner of a shape, of the face drawn on, or a point drawn.
    Endpoint,
    /// Halfway along a straight edge.
    Midpoint,
    /// Somewhere along a straight edge.
    OnEdge,
    /// Straight along the plane's X from the point before it.
    AlongX,
    /// Straight along the plane's Z (the sketch's Y) from it.
    AlongZ,
    /// Somewhere along a guide line.
    OnGuide,
    /// Where two guide lines, or a guide line and an edge, cross; or a
    /// guide point.
    Crossing,
    /// From the point before, square to an edge: the edge before it
    /// first, else a slanted one (the floor plan's turn rule,
    /// `floor_plan::guides::follow`).
    Square,
    /// From the point before, parallel to a slanted edge.
    Parallel,
    /// Straight along the plane's X or Z from another point (`from`).
    InLine,
}

impl Hint {
    /// The word shown by the mouse (an English key: `tr` it to show).
    pub fn label(self) -> &'static str {
        match self {
            Hint::Endpoint => tr_key("Endpoint"),
            Hint::Midpoint => tr_key("Midpoint"),
            Hint::OnEdge => tr_key("On edge"),
            Hint::AlongX => tr_key("Along X"),
            Hint::AlongZ => tr_key("Along Z"),
            Hint::OnGuide => tr_key("On guide"),
            Hint::Crossing => tr_key("Crossing"),
            Hint::Square => tr_key("Square to edge"),
            Hint::Parallel => tr_key("Parallel to edge"),
            Hint::InLine => tr_key("In line"),
        }
    }
}

/// A point snapped to something, on the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    pub at: DVec2,
    pub hint: Hint,
    /// For a snap along an axis: the point it lines up with.
    pub from: Option<DVec2>,
}

/// The points and straight edges on a plane that a new point snaps to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guides {
    pub points: Vec<DVec2>,
    pub edges: Vec<[DVec2; 2]>,
    /// Guide lines on the plane: a point on each and its way, endless.
    pub lines: Vec<[DVec2; 2]>,
    /// Guide points, and where guide lines cross the plane.
    pub marks: Vec<DVec2>,
}

impl Guides {
    /// Where the guide lines cross each other and the edges.
    pub fn crossings(&self) -> Vec<DVec2> {
        let mut out = Vec::new();
        for (i, &[p, u]) in self.lines.iter().enumerate() {
            for &[q, v] in &self.lines[i + 1..] {
                if let Some(t) = crossing(p, u, q, v) {
                    out.push(p + u * t);
                }
            }
            for &[a, b] in &self.edges {
                let ab = b - a;
                if let Some(t) = crossing(a, ab, p, u)
                    && (0.0..=1.0).contains(&t)
                {
                    out.push(a + ab * t);
                }
            }
        }
        out
    }

    /// The corners of a closed loop and the edges between them.
    pub fn add_loop(&mut self, points: &[DVec2]) {
        let n = points.len();
        if n < 2 {
            self.points.extend_from_slice(points);
            return;
        }
        for i in 0..n {
            self.points.push(points[i]);
            self.edges.push([points[i], points[(i + 1) % n]]);
        }
    }
}

/// What the mouse at `pointer` (on the plane at `raw`) snaps to, nearest
/// first in this order: an endpoint or a midpoint within `point_reach`
/// screen points, an edge within `line_reach`, then from `anchor` (the
/// point drawn before) square to the edge before it within
/// [`TURN_DEGREES`](crate::viewport::floor_plan::guides::TURN_DEGREES),
/// straight along X or Z within `line_reach`, or square or parallel to a
/// slanted edge, and last in line along X or Z with another point within
/// `line_reach`. `screen` places a point of the plane on the screen.
pub fn infer(
    guides: &Guides,
    anchor: Option<DVec2>,
    pointer: egui::Pos2,
    raw: DVec2,
    screen: impl Fn(DVec2) -> Option<egui::Pos2>,
    (point_reach, line_reach): (f32, f32),
) -> Option<Snap> {
    let apart = |p: DVec2| screen(p).map(|s| s.distance(pointer));
    let nearest = |candidates: &mut dyn Iterator<Item = (DVec2, Option<DVec2>)>, reach: f32| {
        candidates
            .filter_map(|(p, from)| Some((apart(p)?, p, from)))
            .filter(|(d, _, _)| *d <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p, from)| (p, from))
    };
    let ends = guides
        .points
        .iter()
        .copied()
        .chain(guides.edges.iter().flat_map(|e| *e));
    if let Some((at, _)) = nearest(&mut ends.map(|p| (p, None)), point_reach) {
        return Some(Snap {
            at,
            hint: Hint::Endpoint,
            from: None,
        });
    }
    let crossings = guides.crossings();
    let marks = guides.marks.iter().chain(&crossings).map(|&p| (p, None));
    if let Some((at, _)) = nearest(&mut marks.into_iter(), point_reach) {
        return Some(Snap {
            at,
            hint: Hint::Crossing,
            from: None,
        });
    }
    let middles = guides.edges.iter().map(|[a, b]| ((*a + *b) / 2.0, None));
    if let Some((at, _)) = nearest(&mut middles.into_iter(), point_reach) {
        return Some(Snap {
            at,
            hint: Hint::Midpoint,
            from: None,
        });
    }
    let along = guides
        .edges
        .iter()
        .map(|&[a, b]| (closest_on(a, b, raw), None));
    if let Some((at, _)) = nearest(&mut along.into_iter(), line_reach) {
        return Some(Snap {
            at,
            hint: Hint::OnEdge,
            from: None,
        });
    }
    let on_guides = guides
        .lines
        .iter()
        .map(|&[point, way]| (point + way * (raw - point).dot(way), None));
    if let Some((at, _)) = nearest(&mut on_guides.into_iter(), line_reach) {
        return Some(Snap {
            at,
            hint: Hint::OnGuide,
            from: None,
        });
    }
    let anchor = anchor.filter(|a| raw.distance(*a) >= 1e-6);
    if let Some(anchor) = anchor {
        // Square or parallel to an edge, as floor plan walls follow walls.
        use crate::viewport::floor_plan::guides::{TURN_DEGREES, follow};
        let edges: Vec<[axcenity_render::glam::Vec2; 2]> = guides
            .edges
            .iter()
            .map(|[a, b]| [a.as_vec2(), b.as_vec2()])
            .collect();
        let turn = follow(
            &edges,
            anchor.as_vec2(),
            (raw - anchor).as_vec2(),
            TURN_DEGREES.to_radians(),
        )
        .map(|f| {
            let way = f.way.as_dvec2();
            let at = anchor + way * (raw - anchor).dot(way).max(0.0);
            let hint = if f.square {
                Hint::Square
            } else {
                Hint::Parallel
            };
            (
                f.before,
                Snap {
                    at,
                    hint,
                    from: None,
                },
            )
        });
        if let Some((true, snap)) = turn {
            return Some(snap);
        }
        let mut axes = [
            (DVec2::new(raw.x, anchor.y), Some(anchor)),
            (DVec2::new(anchor.x, raw.y), Some(anchor)),
        ]
        .into_iter();
        if let Some((at, from)) = nearest(&mut axes, line_reach) {
            let hint = if (at.y - anchor.y).abs() < 1e-12 {
                Hint::AlongX
            } else {
                Hint::AlongZ
            };
            return Some(Snap { at, hint, from });
        }
        if let Some((_, snap)) = turn {
            return Some(snap);
        }
    }
    // In line with another corner, along X or Z, as a floor plan's
    // corners line up.
    let others = guides
        .points
        .iter()
        .chain(guides.edges.iter().flatten())
        .copied()
        .filter(|p| anchor.is_none_or(|a| p.distance(a) > 1e-9))
        .flat_map(|p| {
            [
                (DVec2::new(raw.x, p.y), Some(p)),
                (DVec2::new(p.x, raw.y), Some(p)),
            ]
        });
    let (at, from) = nearest(&mut others.into_iter(), line_reach)?;
    Some(Snap {
        at,
        hint: Hint::InLine,
        from,
    })
}

/// How far along `u` from `p` the line through `q` along `v` crosses it,
/// if they aren't parallel.
fn crossing(p: DVec2, u: DVec2, q: DVec2, v: DVec2) -> Option<f64> {
    let across = u.perp_dot(v);
    if across.abs() < 1e-9 {
        return None;
    }
    Some((q - p).perp_dot(v) / across)
}

/// The point of the segment `a`-`b` nearest `p`.
fn closest_on(a: DVec2, b: DVec2, p: DVec2) -> DVec2 {
    let ab = b - a;
    let length = ab.length_squared();
    if length < 1e-18 {
        return a;
    }
    a + ab * ((p - a).dot(ab) / length).clamp(0.0, 1.0)
}

/// The lengths typed while drawing, in units: `wanted` of them. Two (a
/// rectangle's width and depth) are typed with a comma or a semicolon
/// between (`3,4`, `30cm; 1.2m`); one alone makes a square. One is the
/// whole text (`2,5` is then 2.5, as a decimal comma). `None` unless
/// every one is a length.
pub fn typed_lengths(text: &str, wanted: usize) -> Option<Vec<f64>> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let length = |part: &str| typed_distance(part.trim()).map(f64::from);
    if wanted < 2 {
        return Some(vec![length(text)?]);
    }
    let parts: Vec<&str> = if text.contains(';') {
        text.split(';').collect()
    } else {
        text.split(',').collect()
    };
    match parts.as_slice() {
        [one] => {
            let side = length(one)?;
            Some(vec![side; wanted])
        }
        parts if parts.len() == wanted => parts.iter().map(|p| length(p)).collect(),
        _ => None,
    }
}

/// How far `at` is from the line through `start` and `end`, to its left
/// (seen from `start` toward `end`) when more than 0: an arc's bulge.
pub fn bulge(start: DVec2, end: DVec2, at: DVec2) -> f64 {
    let way = (end - start).normalize_or_zero();
    way.perp_dot(at - start)
}

/// The Arc tool's shape: the arc from `start` to `end` that bulges
/// `bulge` off the line between them (to its left when more than 0, as
/// [`bulge`] measures), closed by that line. Its points are Free, each
/// stretch a Bezier curve no more than a quarter turn round; `None` when
/// it would have no area.
pub fn arc_points(start: DVec2, end: DVec2, bulge: f64) -> Option<Vec<PathPoint>> {
    let chord = end - start;
    let c = chord.length();
    if c < 1e-6 || bulge.abs() < 1e-6 {
        return None;
    }
    let s = bulge.abs();
    let side = bulge.signum();
    let left = chord.perp() / c;
    let radius = (c * c / 4.0 + s * s) / (2.0 * s);
    let apex = (start + end) / 2.0 + left * bulge;
    let center = apex - left * side * radius;
    // The whole turn: tan(turn / 4) = 2s / c.
    let turn = 4.0 * (2.0 * s / c).atan();
    // Round anticlockwise when the arc bulges to the right of the chord.
    let way = -side;
    let pieces = (turn / std::f64::consts::FRAC_PI_2).ceil().max(2.0) as usize;
    let step = turn / pieces as f64;
    let handle = 4.0 / 3.0 * (step / 4.0).tan() * radius;
    let first = (start - center).y.atan2((start - center).x);
    let mut points: Vec<PathPoint> = (0..=pieces)
        .map(|i| {
            let angle = first + way * step * i as f64;
            let out = DVec2::new(angle.cos(), angle.sin());
            let position = if i == 0 {
                start
            } else if i == pieces {
                end
            } else {
                center + out * radius
            };
            let along = out.perp() * way * handle;
            PathPoint {
                position,
                mode: TangentMode::Free,
                in_tangent: -along,
                out_tangent: along,
                radius: 0.0,
            }
        })
        .collect();
    // Back along the chord, straight: its handles a third of the way.
    let last = points.len() - 1;
    points[last].out_tangent = (start - end) / 3.0;
    points[0].in_tangent = (end - start) / 3.0;
    Some(points)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_mesh_edit::profile::{Shape, outline};

    /// A screen that shows the plane as it is, 10 points a unit.
    fn screen(p: DVec2) -> Option<egui::Pos2> {
        Some(egui::pos2(p.x as f32 * 10.0, p.y as f32 * 10.0))
    }

    fn square() -> Guides {
        let mut guides = Guides::default();
        guides.add_loop(&[
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(0.0, 4.0),
        ]);
        guides
    }

    fn at(raw: DVec2, anchor: Option<DVec2>) -> Option<Snap> {
        let pointer = screen(raw).unwrap();
        infer(&square(), anchor, pointer, raw, screen, (10.0, 6.0))
    }

    #[test]
    fn a_corner_comes_before_a_middle_an_edge_and_an_axis() {
        let snap = at(DVec2::new(3.9, 0.2), Some(DVec2::new(1.0, 0.0))).unwrap();
        assert_eq!((snap.at, snap.hint), (DVec2::new(4.0, 0.0), Hint::Endpoint));
        let snap = at(DVec2::new(2.3, 0.1), None).unwrap();
        assert_eq!((snap.at, snap.hint), (DVec2::new(2.0, 0.0), Hint::Midpoint));
        let snap = at(DVec2::new(3.0, 0.3), None).unwrap();
        assert_eq!(snap.hint, Hint::OnEdge);
        assert!((snap.at - DVec2::new(3.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn guide_lines_are_snapped_along_and_where_they_cross_an_edge() {
        let mut guides = square();
        // Across the square at Y = 1, and upright at X = 6 (outside it).
        guides.lines.push([DVec2::new(-10.0, 1.0), DVec2::X]);
        guides.lines.push([DVec2::new(6.0, 0.0), DVec2::Y]);
        let snap_at = |raw: DVec2| {
            infer(
                &guides,
                None,
                screen(raw).unwrap(),
                raw,
                screen,
                (10.0, 6.0),
            )
            .unwrap()
        };
        // Where the line at Y = 1 meets the square's left edge.
        let snap = snap_at(DVec2::new(0.3, 1.2));
        assert_eq!(snap.hint, Hint::Crossing);
        assert!((snap.at - DVec2::new(0.0, 1.0)).length() < 1e-9);
        // The two guide lines cross at (6, 1).
        let snap = snap_at(DVec2::new(5.8, 1.1));
        assert_eq!(snap.hint, Hint::Crossing);
        assert!((snap.at - DVec2::new(6.0, 1.0)).length() < 1e-9);
        // Along the upright one, away from everything else.
        let snap = snap_at(DVec2::new(6.4, 8.0));
        assert_eq!(snap.hint, Hint::OnGuide);
        assert!((snap.at - DVec2::new(6.0, 8.0)).length() < 1e-9);
    }

    #[test]
    fn away_from_edges_a_point_lines_up_with_the_last_one() {
        let anchor = DVec2::new(1.0, 1.0);
        let snap = at(DVec2::new(2.5, 1.3), Some(anchor)).unwrap();
        assert_eq!((snap.at, snap.hint), (DVec2::new(2.5, 1.0), Hint::AlongX));
        assert_eq!(snap.from, Some(anchor));
        let snap = at(DVec2::new(1.2, 2.5), Some(anchor)).unwrap();
        assert_eq!((snap.at, snap.hint), (DVec2::new(1.0, 2.5), Hint::AlongZ));
        assert_eq!(at(DVec2::new(2.5, 2.2), Some(anchor)), None);
        assert_eq!(at(DVec2::new(2.5, 1.3), None), None);
    }

    /// Paul 2026-12-25: guides "the same for all tools". A line drawn on
    /// from a slanted edge runs square to it, as a floor plan wall does
    /// from the wall before, and says so.
    #[test]
    fn a_line_on_from_a_slanted_edge_runs_square_to_it() {
        let mut guides = Guides::default();
        let (a, b) = (DVec2::new(10.0, 10.0), DVec2::new(14.0, 13.0));
        guides.edges.push([a, b]);
        // Square to (4, 3) is along (-3, 4); 2° off it, 5 out.
        let off = DVec2::from_angle(4f64.atan2(-3.0) + 2f64.to_radians()) * 5.0;
        let raw = b + off;
        let snap = infer(
            &guides,
            Some(b),
            screen(raw).unwrap(),
            raw,
            screen,
            (10.0, 6.0),
        )
        .unwrap();
        assert_eq!(snap.hint, Hint::Square);
        assert!((snap.at - b).dot(b - a).abs() < 1e-6, "{snap:?}");
        assert_eq!(axcenity_locale::tr(snap.hint.label()), "Square to edge");
    }

    #[test]
    fn a_point_lines_up_with_another_corner() {
        // Out right of the square, level with its top corners.
        let raw = DVec2::new(9.0, 4.3);
        let snap = at(raw, None).unwrap();
        assert_eq!(snap.hint, Hint::InLine);
        assert!((snap.at - DVec2::new(9.0, 4.0)).length() < 1e-9, "{snap:?}");
        assert_eq!(snap.from.map(|p| p.y), Some(4.0));
    }

    #[test]
    fn typed_sizes_are_one_length_or_two() {
        assert_eq!(typed_lengths("3", 1), Some(vec![3.0]));
        assert_eq!(typed_lengths("2,5", 1), Some(vec![2.5]));
        assert_eq!(typed_lengths("3,4", 2), Some(vec![3.0, 4.0]));
        assert_eq!(typed_lengths(" 3 ; 4 ", 2), Some(vec![3.0, 4.0]));
        assert_eq!(typed_lengths("3", 2), Some(vec![3.0, 3.0]));
        assert_eq!(typed_lengths("3,4,5", 2), None);
        assert_eq!(typed_lengths("wide", 1), None);
        assert_eq!(typed_lengths("", 1), None);
    }

    #[test]
    fn an_arc_runs_round_a_circle_through_its_ends_and_bulge_and_closes_straight() {
        let (start, end) = (DVec2::new(-2.0, 0.0), DVec2::new(2.0, 0.0));
        // Bulging 2 to the left of the chord: half a circle of radius 2.
        let points = arc_points(start, end, 2.0).unwrap();
        assert_eq!(points.len(), 3);
        assert_eq!(points[0].position, start);
        assert_eq!(points[2].position, end);
        assert!((points[1].position - DVec2::new(0.0, 2.0)).length() < 1e-9);
        let shape = outline(&Shape::Path(points));
        let area = shape
            .iter()
            .zip(shape.iter().cycle().skip(1))
            .map(|(a, b)| a.perp_dot(*b))
            .sum::<f64>()
            .abs()
            / 2.0;
        let half_circle = std::f64::consts::PI * 2.0;
        assert!((area - half_circle).abs() < 0.05, "{area}");
        for p in &shape {
            assert!(p.y > -1e-9, "nothing below the chord: {p}");
            assert!(p.length() < 2.0 + 0.01, "nothing outside the circle: {p}");
        }
        // A shallow arc to the right, under the chord.
        let shallow = arc_points(start, end, -0.5).unwrap();
        let shape = outline(&Shape::Path(shallow));
        let lowest = shape.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        assert!((lowest + 0.5).abs() < 0.01, "{lowest}");
        assert_eq!(arc_points(start, start, 1.0), None);
        assert_eq!(arc_points(start, end, 0.0), None);
    }

    #[test]
    fn the_bulge_is_how_far_off_the_chord_to_its_left() {
        let (start, end) = (DVec2::ZERO, DVec2::new(4.0, 0.0));
        assert_eq!(bulge(start, end, DVec2::new(1.0, 3.0)), 3.0);
        assert_eq!(bulge(start, end, DVec2::new(1.0, -2.0)), -2.0);
    }
}
