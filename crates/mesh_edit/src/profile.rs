//! Sketch profiles (sketch modeling): closed shapes drawn on a flat plane
//! and the solids made from them, as a CAD program's sketch and Extrude.
//!
//! A [`Shape`] is flattened into one closed outline ([`outline`]): a
//! rectangle (its corners rounded or not), circle, polygon, slot, or a
//! path of Bezier stretches through its points, whose handles are made as
//! a Spline's are (`core::spline`'s tangent modes), sharp corners kept
//! exactly. Curves are cut finely enough to stay within [`TOLERANCE`] of
//! the true curve. [`arrange`] turns a sketch's outlines into the sides
//! of solid regions: an outline inside another is a hole in it, and one
//! inside that hole is an island again.
//!
//! [`extrude`] pushes the regions up off the plane into a closed solid,
//! holes and all, its sides leaning in by a taper, with smooth normals
//! round curves and sharp ones at corners, texture coordinates in units
//! over a tile, and convex pieces to collide as (the regions cut into
//! convex polygons, each pushed up the same way).
//!
//! The plane's X is the solid's X and the plane's Y is its Z; the solid
//! rises along Y.

use std::collections::HashMap;

mod cut;
mod extrude;
mod loft;
mod mouldings;
mod pattern;
mod revolve;
mod sweep;

pub use cut::{body_mesh, boxes_meet, cut};
pub use extrude::{Edge, Extrusion, Open, Shell, extrude};
pub use loft::loft;
pub use mouldings::Moulding;
pub use pattern::{MOST_COPIES, Pattern, Place};
pub use revolve::{DRILL_LIFT, HoleKind, hole_section, revolve, revolve_outline};
pub use sweep::{Joins, Sweep, flatten, sweep};

use axcenity_core::Vector3;
use axcenity_core::spline::{ControlPoint, TangentMode, bezier_controls};
use glam::{DVec2, DVec3};

/// How far, in units, a flattened curve may stray from the true one.
pub const TOLERANCE: f64 = 0.01;
/// The most straight steps one curve or arc is cut into.
const MAX_STEPS: usize = 64;
/// Corners whose sides turn by less than this many degrees are shaded
/// smoothly across: a flattened curve's, not a rectangle's or a hexagon's.
const SMOOTH_DEGREES: f64 = 40.0;
/// Points closer than this are the same point.
const SAME: f64 = 1e-7;

/// One point of a [`Shape::Path`], as a Spline's point but on the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathPoint {
    pub position: DVec2,
    pub mode: TangentMode,
    /// From the point to its incoming handle (Free only).
    pub in_tangent: DVec2,
    /// From the point to its outgoing handle (Free only).
    pub out_tangent: DVec2,
    /// How round the corner at the point is: the radius of the arc that
    /// takes its place (a sketch fillet). 0 keeps it sharp; an arc too
    /// big for the stretches either side is made as big as they allow.
    pub radius: f64,
}

impl PathPoint {
    /// A sharp corner at `position`.
    pub fn corner(position: DVec2) -> Self {
        Self {
            position,
            mode: TangentMode::Linear,
            in_tangent: DVec2::ZERO,
            out_tangent: DVec2::ZERO,
            radius: 0.0,
        }
    }

    /// A corner at `position` rounded by an arc of `radius`.
    pub fn rounded(position: DVec2, radius: f64) -> Self {
        Self {
            radius,
            ..Self::corner(position)
        }
    }
}

/// One closed shape on a sketch. Rotations are in degrees, round the
/// shape's center, anticlockwise from the plane's X toward its Y.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// `size` across and deep, its corners rounded by `corner_radius`
    /// (at most half its shorter side).
    Rectangle {
        center: DVec2,
        size: DVec2,
        corner_radius: f64,
        rotation: f64,
    },
    Circle {
        center: DVec2,
        radius: f64,
    },
    /// `sides` corners (3 or more), each `radius` from the center.
    Polygon {
        center: DVec2,
        radius: f64,
        sides: u32,
        rotation: f64,
    },
    /// A rectangle with round ends: `length` from end to end, `width`
    /// across.
    Slot {
        center: DVec2,
        length: f64,
        width: f64,
        rotation: f64,
    },
    /// Through its points in order and back to the first.
    Path(Vec<PathPoint>),
}

/// The closed outline `shape` makes, anticlockwise, without its first
/// point again at the end. Empty when it has no area (a zero size, fewer
/// than three points).
pub fn outline(shape: &Shape) -> Vec<DVec2> {
    let points = match *shape {
        Shape::Rectangle {
            center,
            size,
            corner_radius,
            rotation,
        } => rounded_rectangle(center, size.abs(), corner_radius, rotation),
        Shape::Circle { center, radius } => {
            let radius = radius.abs();
            // Four quarters of the same steps, so it's exactly as wide as
            // it's meant to be across both axes.
            let steps = 4 * arc_steps(radius, std::f64::consts::FRAC_PI_2).max(2);
            (0..steps)
                .map(|k| center + radius * angle(std::f64::consts::TAU * k as f64 / steps as f64))
                .collect()
        }
        Shape::Polygon {
            center,
            radius,
            sides,
            rotation,
        } => {
            let sides = sides.max(3);
            (0..sides)
                .map(|k| {
                    let turn =
                        rotation.to_radians() + std::f64::consts::TAU * k as f64 / sides as f64;
                    center + radius.abs() * angle(turn)
                })
                .collect()
        }
        Shape::Slot {
            center,
            length,
            width,
            rotation,
        } => {
            let (length, width) = (length.abs(), width.abs());
            rounded_rectangle(
                center,
                DVec2::new(length.max(width), width),
                width / 2.0,
                rotation,
            )
        }
        Shape::Path(ref points) => path(points),
    };
    tidy(points)
}

/// The plane's direction `radians` round from its X.
fn angle(radians: f64) -> DVec2 {
    DVec2::new(radians.cos(), radians.sin())
}

/// Steps an arc of `radius` turning `sweep` radians is cut into, so its
/// chords stray no more than [`TOLERANCE`] from it.
fn arc_steps(radius: f64, sweep: f64) -> usize {
    if radius <= TOLERANCE {
        return 1;
    }
    let step = 2.0 * (1.0 - TOLERANCE / radius).clamp(-1.0, 1.0).acos();
    ((sweep / step.max(1e-6)).ceil() as usize).clamp(1, MAX_STEPS)
}

fn rounded_rectangle(center: DVec2, size: DVec2, corner_radius: f64, rotation: f64) -> Vec<DVec2> {
    let half = size / 2.0;
    let radius = corner_radius.clamp(0.0, half.min_element());
    let turn = DVec2::from_angle(rotation.to_radians());
    let mut points = Vec::new();
    // Corners anticlockwise from the bottom right, each with the way its
    // arc starts.
    let corners = [
        (DVec2::new(half.x, -half.y), -std::f64::consts::FRAC_PI_2),
        (DVec2::new(half.x, half.y), 0.0),
        (DVec2::new(-half.x, half.y), std::f64::consts::FRAC_PI_2),
        (DVec2::new(-half.x, -half.y), std::f64::consts::PI),
    ];
    for (corner, start) in corners {
        if radius <= SAME {
            points.push(corner);
            continue;
        }
        let middle = corner - corner.signum() * radius;
        let steps = arc_steps(radius, std::f64::consts::FRAC_PI_2);
        for k in 0..=steps {
            let a = start + std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
            points.push(middle + radius * angle(a));
        }
    }
    points
        .into_iter()
        .map(|p| center + turn.rotate(p))
        .collect()
}

/// A path's stretches cut into straight steps, each sharp corner kept.
fn path(points: &[PathPoint]) -> Vec<DVec2> {
    let controls: Vec<ControlPoint> = points
        .iter()
        .map(|p| ControlPoint {
            position: on_plane(p.position),
            mode: p.mode,
            in_tangent: on_plane(p.in_tangent),
            out_tangent: on_plane(p.out_tangent),
            straight: false,
            smoothing: 1.0,
        })
        .collect();
    let mut out = Vec::new();
    let mut starts = Vec::new();
    for [a, b, c, d] in bezier_controls(&controls, true) {
        let [a, b, c, d] = [a, b, c, d].map(|v| DVec2::new(v.x.into(), v.z.into()));
        starts.push(out.len());
        out.push(a);
        // How far the curve bends: its control polygon's second
        // differences. A straight stretch (handles on its chord) needs
        // no steps between its ends.
        let bend = (a - 2.0 * b + c).length().max((b - 2.0 * c + d).length());
        let chord = d - a;
        let off_line = |p: DVec2| {
            let along = chord.length();
            if along <= SAME {
                (p - a).length()
            } else {
                (chord.perp_dot(p - a) / along).abs()
            }
        };
        if off_line(b) <= SAME && off_line(c) <= SAME {
            continue;
        }
        let steps = ((0.75 * bend / TOLERANCE).sqrt().ceil() as usize).clamp(2, MAX_STEPS);
        for k in 1..steps {
            let t = k as f64 / steps as f64;
            let u = 1.0 - t;
            out.push(a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + d * t * t * t);
        }
    }
    let radii: Vec<f64> = points
        .iter()
        .map(|p| {
            if p.radius.is_finite() {
                p.radius.max(0.0)
            } else {
                0.0
            }
        })
        .collect();
    if starts.len() == points.len() && radii.iter().any(|&r| r > SAME) {
        return rounded_corners(&out, &starts, &radii);
    }
    out
}

/// The flattened path `out` (each point's corner at `starts[k]`) with
/// each corner whose radius is above 0 replaced by an arc that leaves
/// and joins the stretches either side along their own directions. An
/// arc reaches at most half way along either stretch, so neighbouring
/// arcs never cross.
fn rounded_corners(out: &[DVec2], starts: &[usize], radii: &[f64]) -> Vec<DVec2> {
    let n = starts.len();
    // The run of points from each corner to the next, both included.
    let runs: Vec<Vec<DVec2>> = (0..n)
        .map(|k| {
            let end = if k + 1 < n { starts[k + 1] } else { out.len() };
            let mut run = out[starts[k]..end].to_vec();
            run.push(out[starts[(k + 1) % n] % out.len()]);
            run
        })
        .collect();
    let length = |run: &[DVec2]| run.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
    // How far back along each side of each corner its arc starts, the
    // way the path goes into the corner and out of it, and how far it
    // turns.
    let mut cuts = vec![(0.0, DVec2::ZERO, DVec2::ZERO, 0.0); n];
    for k in 0..n {
        let before = &runs[(k + n - 1) % n];
        let after = &runs[k];
        if radii[k] <= SAME || before.len() < 2 || after.len() < 2 {
            continue;
        }
        let into = (before[before.len() - 1] - before[before.len() - 2]).normalize_or_zero();
        let out_of = (after[1] - after[0]).normalize_or_zero();
        let turn = into.angle_to(out_of).abs();
        if !(1e-3..=std::f64::consts::PI - 1e-3).contains(&turn) {
            continue;
        }
        let back = (radii[k] * (turn / 2.0).tan())
            .min(length(before) / 2.0)
            .min(length(after) / 2.0);
        cuts[k] = (back, into, out_of, turn);
    }
    let mut rounded = Vec::new();
    for k in 0..n {
        let (back, into, out_of, turn) = cuts[k];
        let start = runs[k][0];
        if back > SAME {
            // A cubic Bezier between the two cut points, its handles
            // along the stretches: within a hair of a circle's arc.
            let radius = back / (turn / 2.0).tan();
            let from = start - into * back;
            let to = start + out_of * back;
            let reach = 4.0 / 3.0 * (turn / 4.0).tan() * radius;
            let (b, c) = (from + into * reach, to - out_of * reach);
            let steps = arc_steps(radius, turn).max(2);
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let u = 1.0 - t;
                rounded.push(
                    from * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + to * t * t * t,
                );
            }
        } else {
            rounded.push(start);
        }
        // The run between, cut back at both ends.
        let run = &runs[k];
        let (from, to) = (cuts[k].0, length(run) - cuts[(k + 1) % n].0);
        let mut walked = 0.0;
        for w in run.windows(2) {
            let step = w[0].distance(w[1]);
            if walked + step > from + SAME && walked + step < to - SAME {
                rounded.push(w[1]);
            }
            walked += step;
        }
    }
    rounded
}

fn on_plane(p: DVec2) -> Vector3 {
    Vector3::new(p.x as f32, 0.0, p.y as f32)
}

/// Without repeated points (the last against the first too), turned
/// anticlockwise; empty when what's left has no area.
fn tidy(points: Vec<DVec2>) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = Vec::with_capacity(points.len());
    for p in points {
        if !p.is_finite() {
            return Vec::new();
        }
        if out.last().is_none_or(|last| last.distance(p) > SAME) {
            out.push(p);
        }
    }
    while out.len() > 1 && out[0].distance(out[out.len() - 1]) <= SAME {
        out.pop();
    }
    if out.len() < 3 {
        return Vec::new();
    }
    let area = signed_area(&out);
    if area.abs() <= SAME {
        return Vec::new();
    }
    if area < 0.0 {
        out.reverse();
    }
    out
}

/// The area `points` close round, positive when anticlockwise.
pub fn signed_area(points: &[DVec2]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum::<f64>()
        / 2.0
}

/// The closed outline `points` moved `by` out from its inside (in, when
/// less than 0), each side kept parallel and each corner mitred, as the
/// Offset tool draws it; anticlockwise like an outline, without its
/// first point again. A corner sharper than about 30 degrees is cut off
/// square to its middle so it doesn't spike out. Empty when there is
/// nothing left: moved in so far that the outline turns inside out, or
/// fewer than three points.
pub fn offset(points: &[DVec2], by: f64) -> Vec<DVec2> {
    // Without repeated points, anticlockwise.
    let mut loop_points: Vec<DVec2> = Vec::with_capacity(points.len());
    for &p in points {
        if loop_points.last().is_none_or(|&q| q.distance(p) > 1e-9) {
            loop_points.push(p);
        }
    }
    while loop_points.len() > 1
        && loop_points[0].distance(loop_points[loop_points.len() - 1]) < 1e-9
    {
        loop_points.pop();
    }
    let n = loop_points.len();
    if n < 3 {
        return Vec::new();
    }
    let area = signed_area(&loop_points);
    if area.abs() < 1e-12 {
        return Vec::new();
    }
    if area < 0.0 {
        loop_points.reverse();
    }
    // Anticlockwise, the outside of each side is on its right.
    let out = |a: DVec2, b: DVec2| {
        let d = (b - a).normalize_or_zero();
        DVec2::new(d.y, -d.x)
    };
    let mut moved = Vec::with_capacity(n);
    // Where each corner's moved points start and end in `moved`.
    let mut spans = Vec::with_capacity(n);
    for i in 0..n {
        let first = moved.len();
        let (before, here, after) = (
            loop_points[(i + n - 1) % n],
            loop_points[i],
            loop_points[(i + 1) % n],
        );
        let (n0, n1) = (out(before, here), out(here, after));
        let sum = n0 + n1;
        let half = sum.length() / 2.0;
        if half < 0.26 {
            // About 30 degrees or sharper: two points, square to each side.
            moved.push(here + n0 * by);
            moved.push(here + n1 * by);
        } else {
            // The mitre: along the corner's middle, as far as keeps each side
            // `by` off.
            moved.push(here + sum.normalize() * (by / half));
        }
        spans.push((first, moved.len() - 1));
    }
    // Moved in too far, a side turns round, the outline crosses itself or
    // it turns over.
    let turned = (0..n).any(|i| {
        let j = (i + 1) % n;
        let side = moved[spans[j].0] - moved[spans[i].1];
        side.dot(loop_points[j] - loop_points[i]) <= 0.0
    });
    let kept = signed_area(&moved);
    if turned || kept <= 1e-12 || (by < 0.0 && kept >= area.abs()) || crosses(&moved) {
        return Vec::new();
    }
    moved
}

/// Whether two sides of the closed outline `points` that don't meet at a
/// corner cross.
fn crosses(points: &[DVec2]) -> bool {
    let n = points.len();
    let cross = |a: DVec2, b: DVec2, c: DVec2, d: DVec2| {
        let side = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p);
        let (d1, d2) = (side(c, d, a), side(c, d, b));
        let (d3, d4) = (side(a, b, c), side(a, b, d));
        d1 * d2 < 0.0 && d3 * d4 < 0.0
    };
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (points[i], points[(i + 1) % n]);
            let (c, d) = (points[j], points[(j + 1) % n]);
            if cross(a, b, c, d) {
                return true;
            }
        }
    }
    false
}

/// Triangles covering the solid regions `outlines` make (an outline
/// inside an odd number of others is a hole, as [`arrange`] says): the
/// points, and each triangle's corners as indices into them. For drawing
/// a flat shape filled.
pub fn filled(outlines: Vec<Vec<DVec2>>) -> (Vec<DVec2>, Vec<[u32; 3]>) {
    let mut points = Vec::new();
    let mut loops = Vec::new();
    for outline in arrange(outlines) {
        let first = points.len() as u32;
        loops.push((first..first + outline.len() as u32).collect());
        points.extend(outline);
    }
    if points.is_empty() {
        return (points, Vec::new());
    }
    let triangles = crate::fill::fill(&points, loops);
    (points, triangles)
}

/// True when `point` is inside the closed outline `points`.
pub fn contains(points: &[DVec2], point: DVec2) -> bool {
    let n = points.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if point.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The sides of solid regions `outlines` make: an outline inside an odd
/// number of others is a hole (turned clockwise), the rest outlines of
/// solid (anticlockwise), so the solid is always on a side's left.
/// Empty outlines are left out.
pub fn arrange(outlines: Vec<Vec<DVec2>>) -> Vec<Vec<DVec2>> {
    let outlines: Vec<Vec<DVec2>> = outlines
        .into_iter()
        .map(tidy)
        .filter(|o| !o.is_empty())
        .collect();
    let depths: Vec<usize> = outlines
        .iter()
        .enumerate()
        .map(|(i, outline)| {
            outlines
                .iter()
                .enumerate()
                .filter(|&(j, other)| j != i && inside_of(outline, other))
                .count()
        })
        .collect();
    outlines
        .into_iter()
        .zip(depths)
        .map(|(mut outline, depth)| {
            if depth % 2 == 1 {
                outline.reverse();
            }
            outline
        })
        .collect()
}

/// True when `inner` lies inside `outer`: its middle-most point does, a
/// vertex being unreliable where the two share one.
fn inside_of(inner: &[DVec2], outer: &[DVec2]) -> bool {
    if signed_area(inner).abs() >= signed_area(outer).abs() {
        return false;
    }
    // A point just inside `inner`'s first side: inside `inner` for sure,
    // and off any point the two outlines share.
    let (a, b) = (inner[0], inner[1]);
    let middle = (a + b) / 2.0;
    let left = (b - a).perp().normalize_or_zero();
    let probe = middle + left * SAME.sqrt();
    contains(outer, probe)
}

/// A solid's triangles and the convex pieces it collides as.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Body {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Anticlockwise seen from outside.
    pub indices: Vec<u32>,
    /// The corners of each convex piece.
    pub pieces: Vec<Vec<[f32; 3]>>,
}

impl Body {
    fn push(&mut self, position: DVec3, normal: DVec3, uv: DVec2) {
        self.positions
            .push([position.x as f32, position.y as f32, position.z as f32]);
        self.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        self.uvs.push([uv.x as f32, uv.y as f32]);
    }

    /// The volume it closes round (positive when its triangles face out).
    pub fn volume(&self) -> f64 {
        self.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]]
                    .map(|i| DVec3::from(self.positions[i as usize].map(f64::from)));
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }
}

/// `triangles` (anticlockwise, indices into `points`) joined into convex
/// polygons wherever the two sides of a shared edge make one
/// (Hertel and Mehlhorn), each listed by its corners anticlockwise.
fn convex_pieces(points: &[DVec2], triangles: &[[u32; 3]]) -> Vec<Vec<u32>> {
    let mut pieces: Vec<Option<Vec<u32>>> = triangles.iter().map(|t| Some(t.to_vec())).collect();
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    for (i, t) in triangles.iter().enumerate() {
        for k in 0..3 {
            owner.insert((t[k], t[(k + 1) % 3]), i);
        }
    }
    loop {
        let mut merged = false;
        for p in 0..pieces.len() {
            let Some(piece) = pieces[p].clone() else {
                continue;
            };
            for k in 0..piece.len() {
                let (a, b) = (piece[k], piece[(k + 1) % piece.len()]);
                let Some(&q) = owner.get(&(b, a)) else {
                    continue;
                };
                if q == p {
                    continue;
                }
                let Some(other) = pieces[q].clone() else {
                    continue;
                };
                let joined = join(&piece, &other, k, a, b);
                if !is_convex(points, &joined) {
                    continue;
                }
                for w in 0..joined.len() {
                    owner.insert((joined[w], joined[(w + 1) % joined.len()]), p);
                }
                pieces[q] = None;
                pieces[p] = Some(joined);
                merged = true;
                break;
            }
        }
        if !merged {
            break;
        }
    }
    pieces.into_iter().flatten().collect()
}

/// `piece` and `other` joined across `piece`'s side `k` (from `a` to `b`),
/// which `other` has from `b` to `a`.
fn join(piece: &[u32], other: &[u32], k: usize, a: u32, b: u32) -> Vec<u32> {
    let mut joined = Vec::with_capacity(piece.len() + other.len() - 2);
    // `piece` from `b` round to `a`...
    for w in 0..piece.len() {
        joined.push(piece[(k + 1 + w) % piece.len()]);
    }
    // ...then `other` from after `a` round to before `b`.
    let start = other.iter().position(|&v| v == a).unwrap_or(0);
    for w in 1..other.len() {
        let v = other[(start + w) % other.len()];
        if v == b {
            break;
        }
        joined.push(v);
    }
    joined
}

fn is_convex(points: &[DVec2], piece: &[u32]) -> bool {
    let n = piece.len();
    (0..n).all(|i| {
        let [a, b, c] = [i, (i + 1) % n, (i + 2) % n].map(|k| points[piece[k] as usize]);
        (b - a).perp_dot(c - b) >= -1e-9
    })
}
