//! A metro car's windows as the real ones are: an opening with large
//! rounded corners in a thick black rubber band, the band turned back as
//! a reveal to the glass. The body and the saloon walls are cut with
//! square openings; this fills each opening's corners with the surface
//! round it and lays the rubber in the rounded opening, so the same
//! dressing serves the outside skin, the saloon's walls and the door
//! leaves.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

/// Steps round each rounded corner.
const STEPS: usize = 8;

/// One window's dressing on side `s` (+1 is +Z): the square opening `x`
/// along by `y` up the car, its corners rounded over `round`, on a
/// surface `face(y)` out from the car's middle that faces `toward` (+1
/// out of the car, -1 into it). The corners' fill goes in `fill`, the
/// rubber (a band `band` wide round the opening and its reveal back to
/// `glass(y)` out from the middle) in `rubber`.
#[allow(clippy::too_many_arguments)]
pub(super) fn surround(
    fill: &mut Body,
    rubber: &mut Body,
    s: f64,
    (x, y): ((f64, f64), (f64, f64)),
    face: &dyn Fn(f64) -> f64,
    glass: &dyn Fn(f64) -> f64,
    toward: f64,
    (round, band): (f64, f64),
) {
    let at = |p: DVec2, depth: f64| DVec3::new(p.x, p.y, s * depth);
    let on_face = |p: DVec2| at(p, face(p.y));
    let out = DVec3::Z * s * toward;
    let centre = DVec2::new((x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0);
    // The rounded outline inset `inset` from the opening's edge, a list
    // of points per corner (each from one side's straight to the next).
    let outline = |inset: f64| -> Vec<Vec<DVec2>> {
        let r = (round - inset).max(0.02);
        let (a, b) = (
            DVec2::new(x.0 + inset + r, y.0 + inset + r),
            DVec2::new(x.1 - inset - r, y.1 - inset - r),
        );
        [
            (DVec2::new(b.x, a.y), -90.0),
            (DVec2::new(b.x, b.y), 0.0),
            (DVec2::new(a.x, b.y), 90.0),
            (DVec2::new(a.x, a.y), 180.0),
        ]
        .iter()
        .map(|&(c, from)| {
            (0..=STEPS)
                .map(|k| {
                    let t = (from + 90.0 * k as f64 / STEPS as f64).to_radians();
                    c + DVec2::new(t.cos(), t.sin()) * r
                })
                .collect()
        })
        .collect()
    };
    let corners = [
        DVec2::new(x.1, y.0),
        DVec2::new(x.1, y.1),
        DVec2::new(x.0, y.1),
        DVec2::new(x.0, y.0),
    ];
    // Each corner of the square opening filled out to the round.
    let edge = outline(0.0);
    for (corner, arc) in corners.iter().zip(&edge) {
        for w in arc.windows(2) {
            triangle(fill, [on_face(*corner), on_face(w[0]), on_face(w[1])], out);
        }
    }
    // The band, then its reveal back to the glass.
    let inner = outline(band);
    let ring = |o: &Vec<Vec<DVec2>>| o.iter().flatten().copied().collect::<Vec<_>>();
    let (o, i) = (ring(&edge), ring(&inner));
    let n = o.len();
    for k in 0..n {
        let j = (k + 1) % n;
        triangle(rubber, [on_face(o[k]), on_face(o[j]), on_face(i[j])], out);
        triangle(rubber, [on_face(o[k]), on_face(i[j]), on_face(i[k])], out);
        let (a, b) = (i[k], i[j]);
        let inward = (centre - (a + b) / 2.0).normalize_or_zero();
        let normal = DVec3::new(inward.x, inward.y, 0.0);
        triangle(rubber, [on_face(a), on_face(b), at(b, glass(b.y))], normal);
        triangle(
            rubber,
            [on_face(a), at(b, glass(b.y)), at(a, glass(a.y))],
            normal,
        );
    }
}

/// A flat triangle (metres) wound and lit to face `out`.
fn triangle(body: &mut Body, c: [DVec3; 3], out: DVec3) {
    let mut normal = (c[1] - c[0]).cross(c[2] - c[0]);
    if normal.length() < 1e-12 {
        return;
    }
    let flip = normal.dot(out) < 0.0;
    if flip {
        normal = -normal;
    }
    let normal = normal.normalize();
    let start = body.positions.len() as u32;
    for p in c {
        let q = p / 0.35;
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs
            .push([q.x as f32 / 4.0, (q.y + q.z.abs()) as f32 / 4.0]);
    }
    if flip {
        body.indices.extend([start, start + 2, start + 1]);
    } else {
        body.indices.extend([start, start + 1, start + 2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_s_corners_are_filled_round_and_its_rubber_reaches_the_glass() {
        let (mut fill, mut rubber) = (Body::default(), Body::default());
        surround(
            &mut fill,
            &mut rubber,
            1.0,
            ((0.0, 0.8), (2.0, 3.0)),
            &|_| 1.5,
            &|_| 1.45,
            1.0,
            (0.12, 0.04),
        );
        let points = |b: &Body| -> Vec<DVec3> {
            b.positions
                .iter()
                .map(|p| DVec3::from(p.map(f64::from)) * 0.35)
                .collect()
        };
        // The fill reaches each square corner and stays within the round.
        let fill = points(&fill);
        assert!(
            fill.iter()
                .any(|p| p.distance(DVec3::new(0.0, 2.0, 1.5)) < 1e-5)
        );
        assert!(fill.iter().all(|p| p.x >= -1e-5 && p.x <= 0.8 + 1e-5));
        // The rubber lies on the face and goes back to the glass, facing
        // out of the car on the face.
        let rubber_points = points(&rubber);
        assert!(rubber_points.iter().any(|p| (p.z - 1.45).abs() < 1e-5));
        assert!(rubber.normals.iter().any(|n| n[2] > 0.99));
        assert!(rubber.normals.iter().all(|n| n[2] > -1e-6));
    }
}
