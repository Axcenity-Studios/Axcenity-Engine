//! The sedan's door mirrors, after the photos: a black base on the sail
//! (the black corner ahead of the front side glass), a short black arm,
//! and a housing whose cap is painted over a black lower shell, with a
//! turn lamp along its outer edge and a rim round the glass. The two
//! housings are the same, mirrored; each glass is tipped inside its rim
//! so the driver, sitting on the left, sees back along that side.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::super::cabin::DRIVER_EYE;
use super::super::sedan::{self, Zone};
use super::super::shell::push;
use super::super::wheel::beam;
use super::super::{Look, Mesh};
use super::blob;

/// The right housing's middle, in the plane where its cap meets its rim.
const CENTRE: DVec3 = DVec3::new(0.915, 0.99, -0.845);
/// Half its length outward, half its height.
const HALF: DVec2 = DVec2::new(0.115, 0.066);
/// How far its cap bulges forward, and how deep the rim round the glass is.
const DEPTH: f64 = 0.075;
const RIM: f64 = 0.03;
/// How far its back (the glass's side) turns in from facing straight
/// back, in degrees: between what the two glasses need, so each tips
/// only a few degrees inside it.
const YAW: f64 = 18.6;
/// Where the black lower shell meets the painted cap, as a share of half
/// the height below the middle, and how tall the turn lamp is above it.
const PARTING: f64 = -0.34;
const LAMP: f64 = 0.013;
/// The glass's size against the rim, and how far into the rim its middle
/// sits.
const GLASS: f64 = 0.86;
const GLASS_IN: f64 = 0.016;
/// Which way the driver looks in each mirror: back along the car, a
/// little out from its side.
const LOOK_OUT: f64 = 0.05;

/// The right housing's axes: outward along it, up, and back (the way its
/// glass faces).
fn axes() -> [DVec3; 3] {
    let (s, c) = YAW.to_radians().sin_cos();
    let back = DVec3::new(-s, 0.0, c);
    [DVec3::Y.cross(back), DVec3::Y, back]
}

/// `v` raised to `e`, keeping its sign: a superellipse's corner.
fn sp(v: f64, e: f64) -> f64 {
    v.signum() * v.abs().powf(e)
}

/// The rim's outline at `w` round it (0 the outer end, a quarter turn
/// the top), across the housing and up: a rounded oblong, a little
/// taller and higher at its outer end.
fn outline(w: f64) -> DVec2 {
    let (si, co) = w.sin_cos();
    let along = HALF.x * sp(co, 0.5);
    let tall = HALF.y * (0.92 + 0.08 * along / HALF.x);
    DVec2::new(along, 0.006 * along / HALF.x + tall * sp(si, 0.7))
}

/// A surface over a grid, `f(u, v)` both 0..1, with its normals turned
/// away from `inside` and each triangle wound to face that way.
fn surface(cols: usize, rows: usize, f: &dyn Fn(f64, f64) -> DVec3, inside: DVec3) -> Body {
    let mut body = Body::default();
    for r in 0..=rows {
        for c in 0..=cols {
            let (u, v) = (c as f64 / cols as f64, r as f64 / rows as f64);
            let p = f(u, v);
            let e = 1e-4;
            let du = f(u + e, v) - f(u - e, v);
            let dv = f(u, (v + e).min(1.0)) - f(u, (v - e).max(0.0));
            let mut n = du.cross(dv).normalize_or_zero();
            if n == DVec3::ZERO {
                n = (p - inside).normalize_or_zero();
            }
            if n.dot(p - inside) < 0.0 {
                n = -n;
            }
            push(&mut body, p, n, [u, v]);
        }
    }
    let w = cols as u32 + 1;
    for r in 0..rows as u32 {
        for c in 0..cols as u32 {
            let q = [
                r * w + c,
                r * w + c + 1,
                (r + 1) * w + c + 1,
                (r + 1) * w + c,
            ];
            for [a, b, cc] in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                face(&mut body, a, b, cc);
            }
        }
    }
    body
}

/// Adds triangle `a b c`, wound to face the way its corners' normals do.
fn face(body: &mut Body, a: u32, b: u32, c: u32) {
    let p = |i: u32| DVec3::from_array(body.positions[i as usize].map(f64::from));
    let n = |i: u32| DVec3::from_array(body.normals[i as usize].map(f64::from));
    let along = (p(b) - p(a)).cross(p(c) - p(a));
    if along.dot(n(a) + n(b) + n(c)) >= 0.0 {
        body.indices.extend([a, b, c]);
    } else {
        body.indices.extend([a, c, b]);
    }
}

/// A flat fan through `ring` about its middle, facing `out`.
fn fan(ring: &[DVec3], out: DVec3) -> Body {
    let mut body = Body::default();
    let middle = ring.iter().sum::<DVec3>() / ring.len() as f64;
    let m = push(&mut body, middle, out, [0.5, 0.5]);
    for p in ring {
        push(&mut body, *p, out, [0.5, 0.5]);
    }
    for k in 0..ring.len() as u32 {
        let next = (k + 1) % ring.len() as u32;
        face(&mut body, m, m + 1 + k, m + 1 + next);
    }
    body
}

/// Cuts `body` where `side` (signed, positive on one side) is zero: the
/// triangles and the pieces of them where it's positive, then those where
/// it isn't. So a parting line is exactly where it's asked for, however
/// the grid runs.
fn split(body: &Body, side: &dyn Fn(DVec3) -> f64) -> (Body, Body) {
    let mut halves = (Body::default(), Body::default());
    let at = |i: u32| {
        let i = i as usize;
        let p = DVec3::from_array(body.positions[i].map(f64::from));
        let n = DVec3::from_array(body.normals[i].map(f64::from));
        (p, n)
    };
    for t in body.indices.chunks(3) {
        let corners = [at(t[0]), at(t[1]), at(t[2])];
        let s = corners.map(|(p, _)| side(p));
        for (positive, half) in [(true, &mut halves.0), (false, &mut halves.1)] {
            // Clip the triangle to this side (Sutherland and Hodgman).
            let keep = |v: f64| if positive { v > 0.0 } else { v <= 0.0 };
            let mut kept: Vec<(DVec3, DVec3)> = Vec::new();
            for k in 0..3 {
                let (a, b) = (k, (k + 1) % 3);
                if keep(s[a]) {
                    kept.push(corners[a]);
                }
                if keep(s[a]) != keep(s[b]) {
                    let f = s[a] / (s[a] - s[b]);
                    let (pa, na) = corners[a];
                    let (pb, nb) = corners[b];
                    kept.push((pa.lerp(pb, f), na.lerp(nb, f).normalize_or_zero()));
                }
            }
            if kept.len() < 3 {
                continue;
            }
            let base = half.positions.len() as u32;
            for (p, n) in &kept {
                push(half, *p, *n, [0.0, 0.0]);
            }
            for k in 1..kept.len() as u32 - 1 {
                face(half, base, base + k, base + k + 1);
            }
        }
    }
    halves
}

/// Moves a body built about the right housing's middle, on its axes, to
/// where it goes on the car.
fn placed(mut body: Body) -> Body {
    let [o, u, b] = axes();
    let to = |v: [f32; 3]| {
        let v = DVec3::from_array(v.map(f64::from));
        o * v.x + u * v.y + b * v.z
    };
    for p in &mut body.positions {
        let q = CENTRE + to(*p);
        *p = [q.x as f32, q.y as f32, q.z as f32];
    }
    for n in &mut body.normals {
        let q = to(*n);
        *n = [q.x as f32, q.y as f32, q.z as f32];
    }
    body
}

/// The right mirror's housing, base and arm (the left is their mirror
/// image): everything but the glass.
pub fn housing() -> Mesh {
    housing_on(sedan::surface(Zone::Side(-0.9), 10.45))
}

/// The housings, their arms from the base on the body at `sail` (a point
/// and the way out there).
pub fn housing_on((sail, out): (DVec3, DVec3)) -> Mesh {
    let mut mesh = Mesh::default();
    let inside = DVec3::new(0.0, 0.0, -0.02);
    let round = std::f64::consts::TAU;
    // The cap: a dome forward from the rim's outline.
    let cap = surface(
        64,
        14,
        &|u, v| {
            let p = outline(u * round);
            let phi = v * std::f64::consts::FRAC_PI_2;
            let k = phi.cos().powf(0.75);
            DVec3::new(p.x * k, p.y * k, -DEPTH * phi.sin().powf(0.9))
        },
        inside,
    );
    // The rim: straight back from the cap's edge round the glass.
    let rim = surface(
        64,
        2,
        &|u, v| {
            let p = outline(u * round);
            DVec3::new(p.x, p.y, RIM * v)
        },
        inside,
    );
    let parting = HALF.y * PARTING;
    for shell in [cap, rim] {
        let (painted, lower) = split(&shell, &|p| p.y - parting);
        // The turn lamp: a strip above the parting on the outer half of
        // the front, ending short of the outer tip's rim.
        let (above, strip) = split(&painted, &|p| p.y - parting - LAMP);
        let (lamp, rest) = split(&strip, &|p| (p.x - 0.1 * HALF.x).min(-p.z - 0.012));
        mesh.add(Look::Paint, placed(above));
        mesh.add(Look::Paint, placed(rest));
        mesh.add(Look::AmberLens, placed(lamp));
        mesh.add(Look::BlackPlastic, placed(lower));
    }
    // A black back inside the rim, behind the glass.
    let ring: Vec<DVec3> = (0..64)
        .map(|k| {
            let p = outline(k as f64 / 64.0 * round);
            DVec3::new(p.x, p.y, 0.002)
        })
        .collect();
    mesh.add(Look::BlackPlastic, placed(fan(&ring, DVec3::Z)));
    // The base: a black pad on the sail, and the arm from it up into the
    // housing's inner end under the cap.
    let along = DVec3::Y.cross(out).normalize();
    let up = out.cross(along).normalize();
    mesh.add(
        Look::BlackPlastic,
        blob(sail, [out, up, along], [0.012, 0.04, 0.06], 3.0, 24),
    );
    let [o, u, b] = axes();
    let inner = CENTRE + o * (-0.72 * HALF.x) + u * (-0.45 * HALF.y) + b * (-0.03);
    mesh.add(
        Look::BlackPlastic,
        beam(
            &[sail + out * 0.008, sail.lerp(inner, 0.5) + u * 0.006, inner],
            &|t| 0.055 - 0.012 * t,
            0.034,
            DVec3::Y,
        ),
    );
    mesh
}

/// A mirror's glass: its middle, which way it faces, and its outline.
pub struct MirrorGlass {
    pub middle: DVec3,
    pub facing: DVec3,
    pub outline: Vec<DVec3>,
}

/// The way a ray along `d` leaves a mirror facing `n`.
pub fn reflect(d: DVec3, n: DVec3) -> DVec3 {
    d - n * (2.0 * d.dot(n))
}

/// Both glasses, left then right, each aimed from the driver's eyes back
/// along its side.
pub fn glasses() -> [MirrorGlass; 2] {
    [-1.0, 1.0].map(|side: f64| {
        let flip = DVec3::new(side, 1.0, 1.0);
        let [o, u, b] = axes().map(|a| a * flip);
        let middle = CENTRE * flip + b * GLASS_IN;
        let toward = (middle - DRIVER_EYE).normalize();
        let back = DVec3::new(side * LOOK_OUT, 0.0, 1.0).normalize();
        let facing = (back - toward).normalize();
        // The glass's own axes: up as near Y as it faces, and outward.
        let up = (u - facing * u.dot(facing)).normalize();
        let mut across = up.cross(facing);
        if across.dot(o) < 0.0 {
            across = -across;
        }
        let outline = (0..64)
            .map(|k| {
                let p = outline(k as f64 / 64.0 * std::f64::consts::TAU) * GLASS;
                middle + across * p.x + up * p.y
            })
            .collect();
        MirrorGlass {
            middle,
            facing,
            outline,
        }
    })
}

/// Both glasses' meshes.
pub fn glass() -> Mesh {
    let mut mesh = Mesh::default();
    for glass in glasses() {
        mesh.add(Look::Mirror, fan(&glass.outline, glass.facing));
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However each glass is tipped, all of it is inside its rim: in
    /// front of the black back and short of the rim's edge.
    #[test]
    fn each_glass_sits_inside_its_rim() {
        for (glass, side) in glasses().iter().zip([-1.0, 1.0]) {
            let back = axes()[2] * DVec3::new(side, 1.0, 1.0);
            let centre = CENTRE * DVec3::new(side, 1.0, 1.0);
            for p in &glass.outline {
                let depth = (*p - centre).dot(back);
                assert!(
                    depth > 0.003 && depth < RIM - 0.001,
                    "glass {depth:.4} into a {RIM} rim"
                );
            }
        }
    }
}
