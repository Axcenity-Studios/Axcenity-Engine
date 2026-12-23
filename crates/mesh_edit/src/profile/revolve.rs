//! Solids turned round an axis (sketch modeling): a hole's drill shape,
//! and a Revolve's solid ([`revolve_outline`]). A section is a line in the (radius, height) plane
//! from a point on the axis at the top, out and down, back to a point on
//! the axis at the bottom; turning it round the Y axis makes a closed
//! solid.

use glam::{DVec2, DVec3};

use super::{Body, TOLERANCE, arc_steps};

/// How a [`hole_section`] is shaped at the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoleKind {
    /// A plain hole.
    Simple,
    /// A wider step `depth` deep and `diameter` across at the top.
    Counterbore { diameter: f64, depth: f64 },
    /// A cone `diameter` across at the face, its sides `angle` degrees
    /// apart.
    Countersink { diameter: f64, angle: f64 },
}

/// How far above its face a hole's drill starts, so the face is cut
/// cleanly rather than touched.
pub const DRILL_LIFT: f64 = 0.05;

/// The section of a hole `diameter` across and `depth` deep below the
/// plane (Y 0), shaped at the top as `kind` says: for [`revolve`].
pub fn hole_section(diameter: f64, depth: f64, kind: HoleKind) -> Vec<DVec2> {
    let r = (diameter / 2.0).max(TOLERANCE);
    let bottom = -depth.max(TOLERANCE);
    let top = DRILL_LIFT;
    let mut section = vec![DVec2::new(0.0, top)];
    match kind {
        HoleKind::Simple => section.push(DVec2::new(r, top)),
        HoleKind::Counterbore { diameter, depth } => {
            let head = (diameter / 2.0).max(r);
            let step = -depth.clamp(0.0, -bottom);
            section.push(DVec2::new(head, top));
            if head > r && step < 0.0 {
                section.push(DVec2::new(head, step));
                section.push(DVec2::new(r, step));
            }
        }
        HoleKind::Countersink { diameter, angle } => {
            let head = (diameter / 2.0).max(r);
            let half = (angle.clamp(10.0, 170.0) / 2.0).to_radians();
            // The cone meets the face at `head` and the hole's side at r.
            let drop = ((head - r) / half.tan()).min(-bottom);
            // Its line carried on up to the lifted top.
            let top_r = head + DRILL_LIFT * half.tan();
            section.push(DVec2::new(top_r, top));
            if drop > 0.0 {
                section.push(DVec2::new(r, -drop));
            }
        }
    }
    section.push(DVec2::new(r, bottom));
    section.push(DVec2::new(0.0, bottom));
    section
}

/// `section` (see the module) turned once round the Y axis into a closed
/// solid, its texture coordinates in units over `tile`. No collision
/// pieces: what it makes is a cutting tool, or collides as a hull.
pub fn revolve(section: &[DVec2], tile: f64) -> Result<Body, String> {
    if section.len() < 3 {
        return Err("its section needs at least three points".to_owned());
    }
    let widest = section.iter().map(|p| p.x).fold(0.0, f64::max);
    if widest <= TOLERANCE {
        return Err("its section has no width".to_owned());
    }
    let steps = (4 * arc_steps(widest, std::f64::consts::FRAC_PI_2)).max(8);
    let tile = tile.max(1e-6);
    let mut body = Body::default();
    let mut along = 0.0;
    for pair in section.windows(2) {
        let (p0, p1) = (pair[0], pair[1]);
        let d = p1 - p0;
        let length = d.length();
        if length < 1e-9 {
            continue;
        }
        // Outward in the (radius, height) plane, for a section going
        // out and down.
        let n2 = DVec2::new(-d.y, d.x) / length;
        let corner = |p: DVec2, i: usize| {
            let t = i as f64 / steps as f64 * std::f64::consts::TAU;
            let (sin, cos) = t.sin_cos();
            DVec3::new(p.x * cos, p.y, p.x * sin)
        };
        let normal = |i: usize| {
            let t = i as f64 / steps as f64 * std::f64::consts::TAU;
            let (sin, cos) = t.sin_cos();
            DVec3::new(n2.x * cos, n2.y, n2.x * sin)
        };
        for i in 0..steps {
            let quad = [
                corner(p0, i),
                corner(p0, i + 1),
                corner(p1, i + 1),
                corner(p1, i),
            ];
            let normals = [normal(i), normal(i + 1), normal(i + 1), normal(i)];
            let round = |p: DVec2| p.x * std::f64::consts::TAU / steps as f64;
            let uv = [
                [i as f64 * round(p0), along],
                [(i + 1) as f64 * round(p0), along],
                [(i + 1) as f64 * round(p1), along + length],
                [i as f64 * round(p1), along + length],
            ];
            let mut triangles: Vec<[usize; 3]> = Vec::new();
            if p0.x > 1e-9 && p1.x > 1e-9 {
                triangles.extend([[0, 1, 2], [0, 2, 3]]);
            } else if p0.x > 1e-9 {
                triangles.push([0, 1, 2]);
            } else if p1.x > 1e-9 {
                triangles.push([0, 2, 3]);
            }
            for mut t in triangles {
                let [a, b, c] = t.map(|k| quad[k]);
                // Anticlockwise seen from outside.
                if (b - a)
                    .cross(c - a)
                    .dot(normals[t[0]] + normals[t[1]] + normals[t[2]])
                    < 0.0
                {
                    t.swap(1, 2);
                }
                for k in t {
                    body.indices.push(body.positions.len() as u32);
                    body.positions.push(quad[k].as_vec3().to_array());
                    body.normals.push(normals[k].as_vec3().to_array());
                    body.uvs
                        .push([(uv[k][0] / tile) as f32, (uv[k][1] / tile) as f32]);
                }
            }
        }
        along += length;
    }
    Ok(body)
}

/// `outline` (a closed shape on a sketch's plane, as [`super::outline`]
/// gives it) turned `angle` degrees round the line through `axis_point`
/// along `axis_direction` on the same plane: a closed solid in the
/// sketch's frame (the plane's X is X, its Y is Z, up is Y), with caps
/// where a part-way turn starts and ends. Positive angles turn the
/// shape's side of the axis up off the plane. The shape must keep to one
/// side of the axis (touching it is fine). Made as a sweep round a
/// circle, so it has the sweep's normals, texture coordinates and
/// convex collision pieces.
pub fn revolve_outline(
    outline: &[DVec2],
    axis_point: DVec2,
    axis_direction: DVec2,
    angle: f64,
    tile: f64,
) -> Result<Body, String> {
    use super::sweep::{Joins, Sweep, sweep};
    let along = axis_direction
        .try_normalize()
        .ok_or("its axis has no direction")?;
    if outline.len() < 3 {
        return Err("it has no closed shape to revolve".to_owned());
    }
    let angle = angle.clamp(-360.0, 360.0);
    if angle.abs() < 0.5 {
        return Err("its angle is 0".to_owned());
    }
    // Each point as (distance out from the axis, distance along it).
    let out = along.perp();
    let mut section: Vec<DVec2> = outline
        .iter()
        .map(|&p| DVec2::new((p - axis_point).dot(out), (p - axis_point).dot(along)))
        .collect();
    let (low, high) = section
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.x), hi.max(p.x))
        });
    if low < -TOLERANCE && high > TOLERANCE {
        return Err("its shape crosses its axis".to_owned());
    }
    // The shape's side of the axis, in the plane, as a direction.
    let side = if high > TOLERANCE { out } else { -out };
    if high <= TOLERANCE {
        for p in &mut section {
            p.x = -p.x;
        }
    }
    let widest = section.iter().map(|p| p.x).fold(0.0, f64::max);
    if widest <= TOLERANCE {
        return Err("its shape has no width off its axis".to_owned());
    }
    let full = angle.abs() >= 360.0 - 1e-6;
    let turn = angle.to_radians();
    let steps = (arc_steps(widest, turn.abs()).max(if full { 12 } else { 2 }) * 2).min(256);
    // The circle the sweep follows: radius `widest`, round the axis, from
    // the plane, turning the shape's side up first.
    let to3 = |p: DVec2| DVec3::new(p.x, 0.0, p.y);
    let center = to3(axis_point);
    let axis = to3(along);
    let e1 = to3(side);
    let lift = DVec3::Y * if angle > 0.0 { 1.0 } else { -1.0 };
    // The circle's travel: e1 turns toward `lift`, so the axis it turns
    // round (right-handed) is e1 × lift's direction.
    let spin_axis = e1.cross(lift).normalize();
    let point = |t: f64| center + (e1 * t.cos() + lift * t.sin()) * widest;
    let count = if full { steps } else { steps + 1 };
    let path: Vec<DVec3> = (0..count)
        .map(|k| point(turn.abs() * k as f64 / steps as f64))
        .collect();
    let tangent = |t: f64| -e1 * t.sin() + lift * t.cos();
    let how = Sweep {
        closed: full,
        joins: Joins::Mitre,
        up: spin_axis,
        flip: false,
        tile,
        ends: (!full).then(|| [tangent(0.0), tangent(turn.abs())]),
    };
    // In the sweep's frame X is the path's right, which round this
    // circle is straight out from the axis (e1 at the start), and Y is
    // `up` (the spin axis), which runs along the sketch's axis one way or
    // the other.
    let upward = spin_axis.dot(axis).signum();
    let profile: Vec<DVec2> = section
        .iter()
        .map(|p| DVec2::new(p.x - widest, p.y * upward))
        .collect();
    sweep(&profile, &path, &how)
}
