//! Solids turned round an axis (sketch modeling): a hole's drill shape
//! now, Revolve later. A section is a line in the (radius, height) plane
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
