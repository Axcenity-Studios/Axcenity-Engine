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
mod loft;
mod mouldings;
mod revolve;
mod sweep;

pub use cut::{body_mesh, boxes_meet, cut};
pub use loft::loft;
pub use mouldings::Moulding;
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
}

impl PathPoint {
    /// A sharp corner at `position`.
    pub fn corner(position: DVec2) -> Self {
        Self {
            position,
            mode: TangentMode::Linear,
            in_tangent: DVec2::ZERO,
            out_tangent: DVec2::ZERO,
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
        })
        .collect();
    let mut out = Vec::new();
    for [a, b, c, d] in bezier_controls(&controls, true) {
        let [a, b, c, d] = [a, b, c, d].map(|v| DVec2::new(v.x.into(), v.z.into()));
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
    out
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

/// How an [`extrude`] pushes its regions off the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extrusion {
    /// Heights its bottom and top are at, in units off the plane.
    pub bottom: f64,
    pub top: f64,
    /// Degrees its sides lean in going away from the plane (out when
    /// negative): the plane's own outline is the true one.
    pub taper: f64,
    /// Units one copy of a texture covers.
    pub tile: f64,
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

/// The solid `sides` (from [`arrange`]) make pushed up as `extrusion`
/// says: a cap at its bottom and top, walls round every side, holes
/// through it. An error says why it can't be made (nothing to push, no
/// height, a taper so steep the shape turns inside out).
pub fn extrude(sides: &[Vec<DVec2>], extrusion: &Extrusion) -> Result<Body, String> {
    let sides: Vec<&Vec<DVec2>> = sides.iter().filter(|s| s.len() >= 3).collect();
    if sides.is_empty() {
        return Err("it has no closed shape to extrude".to_owned());
    }
    let (bottom, top) = if extrusion.bottom <= extrusion.top {
        (extrusion.bottom, extrusion.top)
    } else {
        (extrusion.top, extrusion.bottom)
    };
    if !(top - bottom).is_finite() || top - bottom <= SAME {
        return Err("its distance is 0".to_owned());
    }
    let slope = extrusion.taper.to_radians().tan();
    if !slope.is_finite() || extrusion.taper.abs() >= 89.0 {
        return Err("its taper is too steep".to_owned());
    }
    let mut heights = vec![bottom];
    if slope != 0.0 && bottom < 0.0 && top > 0.0 {
        heights.push(0.0);
    }
    heights.push(top);
    // Each side at each height: moved in (to its left, into the solid) by
    // how far the taper has leaned it there.
    let mut rings: Vec<Vec<Vec<DVec2>>> = Vec::new();
    for &h in &heights {
        let mut at = Vec::new();
        for side in &sides {
            let moved = offset(side, h.abs() * slope);
            if !same_way(side, &moved) {
                return Err(format!(
                    "its taper of {}° turns the shape inside out {} units from the sketch",
                    extrusion.taper,
                    h.abs()
                ));
            }
            at.push(moved);
        }
        rings.push(at);
    }

    // The caps: the regions filled on the plane, the same triangles at
    // the bottom and top heights.
    let flat: Vec<DVec2> = sides.iter().flat_map(|s| s.iter().copied()).collect();
    let mut loops = Vec::new();
    let mut first = 0u32;
    for side in &sides {
        loops.push((first..first + side.len() as u32).collect::<Vec<u32>>());
        first += side.len() as u32;
    }
    let triangles = crate::fill::fill(&flat, loops.clone());
    if triangles.is_empty() {
        return Err("its shapes can't be filled (do they cross?)".to_owned());
    }

    let tile = if extrusion.tile.is_finite() && extrusion.tile > 0.0 {
        extrusion.tile
    } else {
        8.0
    };
    let mut body = Body::default();
    let at3 = |p: DVec2, h: f64| DVec3::new(p.x, h, p.y);
    for (ring, h, facing) in [(0, bottom, -1.0), (heights.len() - 1, top, 1.0)] {
        let points: Vec<DVec2> = rings[ring].iter().flat_map(|s| s.iter().copied()).collect();
        let base = body.positions.len() as u32;
        for (k, &p) in points.iter().enumerate() {
            body.push(at3(p, h), DVec3::new(0.0, facing, 0.0), flat[k] / tile);
        }
        for &[a, b, c] in &triangles {
            // Anticlockwise on the plane faces down (-Y): the plane's Y
            // is the solid's Z.
            if facing < 0.0 {
                body.indices.extend([base + a, base + b, base + c]);
            } else {
                body.indices.extend([base + a, base + c, base + b]);
            }
        }
    }

    // The walls, band by band between heights, each side's stretch a
    // quad, smooth across corners that hardly turn.
    for (s, side) in sides.iter().enumerate() {
        let n = side.len();
        let smooth: Vec<bool> = (0..n)
            .map(|i| {
                let into = side[i] - side[(i + n - 1) % n];
                let out = side[(i + 1) % n] - side[i];
                into.angle_to(out).abs().to_degrees() < SMOOTH_DEGREES
            })
            .collect();
        let mut along = vec![0.0; n + 1];
        for i in 0..n {
            along[i + 1] = along[i] + side[i].distance(side[(i + 1) % n]);
        }
        for band in 0..heights.len() - 1 {
            let (h0, h1) = (heights[band], heights[band + 1]);
            let (low, high) = (&rings[band][s], &rings[band + 1][s]);
            let corner = |i: usize, upper: bool| {
                let i = i % n;
                if upper {
                    at3(high[i], h1)
                } else {
                    at3(low[i], h0)
                }
            };
            // Each stretch's own outward normal.
            let face: Vec<DVec3> = (0..n)
                .map(|i| {
                    let (a, b, c) = (corner(i, false), corner(i + 1, false), corner(i, true));
                    let normal = (c - a).cross(b - a).normalize_or_zero();
                    let edge = side[(i + 1) % n] - side[i];
                    let outward = DVec3::new(edge.y, 0.0, -edge.x);
                    if normal.dot(outward) < 0.0 {
                        -normal
                    } else {
                        normal
                    }
                })
                .collect();
            let normal_at = |i: usize, stretch: usize| {
                let i = i % n;
                if smooth[i] {
                    (face[(i + n - 1) % n] + face[i]).normalize_or_zero()
                } else {
                    face[stretch]
                }
            };
            for i in 0..n {
                let base = body.positions.len() as u32;
                let (u0, u1) = (along[i] / tile, along[i + 1] / tile);
                let (v0, v1) = (h0 / tile, h1 / tile);
                body.push(corner(i, false), normal_at(i, i), DVec2::new(u0, v0));
                body.push(
                    corner(i + 1, false),
                    normal_at(i + 1, i),
                    DVec2::new(u1, v0),
                );
                body.push(corner(i + 1, true), normal_at(i + 1, i), DVec2::new(u1, v1));
                body.push(corner(i, true), normal_at(i, i), DVec2::new(u0, v1));
                body.indices
                    .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
    }

    // Convex pieces: the cap's triangles joined into convex polygons,
    // each pushed up through the heights.
    for piece in convex_pieces(&flat, &triangles) {
        let mut corners = Vec::new();
        for (ring, &h) in heights.iter().enumerate() {
            let points: Vec<DVec2> = rings[ring].iter().flat_map(|s| s.iter().copied()).collect();
            for &k in &piece {
                let p = at3(points[k as usize], h);
                corners.push([p.x as f32, p.y as f32, p.z as f32]);
            }
        }
        body.pieces.push(corners);
    }
    Ok(body)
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

/// `side` with every point moved `by` units to its left (into the solid
/// for an arranged side), its corners mitred.
fn offset(side: &[DVec2], by: f64) -> Vec<DVec2> {
    if by == 0.0 {
        return side.to_vec();
    }
    let n = side.len();
    (0..n)
        .map(|i| {
            let into = (side[i] - side[(i + n - 1) % n]).normalize_or_zero();
            let out = (side[(i + 1) % n] - side[i]).normalize_or_zero();
            let (a, b) = (into.perp(), out.perp());
            let miter = (a + b).normalize_or_zero();
            let cos = miter.dot(a).max(0.25);
            side[i] + miter * (by / cos)
        })
        .collect()
}

/// True when every stretch of `moved` still runs the way `side`'s does.
fn same_way(side: &[DVec2], moved: &[DVec2]) -> bool {
    let n = side.len();
    (0..n).all(|i| {
        let j = (i + 1) % n;
        (side[j] - side[i]).dot(moved[j] - moved[i]) > 0.0
    })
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
