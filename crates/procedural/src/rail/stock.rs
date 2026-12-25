//! Rolling stock (trains stage R8): the cars a train is made of, at their
//! real sizes, each in its own space (metres made units: X along the car
//! towards its front, Y up from the rails' tops, Z across, its origin on
//! the rails under its middle).
//!
//! The first is a two-car regional diesel unit shaped after the British
//! Rail Class 158 (shape only: no operator's colours or marks). Each car's
//! body is 22.2 m long, 2.7 m wide at its waist and 3.81 m tall over the
//! rails; its sides stand upright to the waist and lean in above it
//! (tumblehome) to a curved roof; its floor 1.1 m up on two bogies 16 m
//! apart, each with two wheelsets 2.6 m apart on 840 mm wheels. Its cab
//! end leans back 10 degrees above the waist and every edge of it is
//! rounded over 0.3 m; its other end is flat for the gangway to the next
//! car.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use crate::street_kit::{Fixture, Part, m, shapes};

/// A car's body: its length, half its width at the waist, its height.
pub const BODY_LENGTH: f64 = 22.2;
pub const HALF_WIDTH: f64 = 1.35;
pub const HEIGHT: f64 = 3.81;
/// Metres between the middles of two cars coupled together.
pub const CAR_SPACING: f64 = 22.9;
/// The bogies' middles either side of the car's, their wheelsets either
/// side of theirs, and the wheels' radius.
pub const BOGIE_CENTRES: f64 = 8.0;
const WHEELBASE: f64 = 1.3;
const WHEEL: f64 = 0.42;
/// Where a wheel's tread meets the rail, out from the middle.
const TREAD: f64 = 0.75;
/// The body's bottom edge, its waist and its cant rail (where the roof
/// begins) over the rails.
const SOLE: f64 = 1.0;
const WAIST: f64 = 1.95;
const CANT_RAIL: f64 = 3.2;
/// How far the cab end leans back above the waist, and how round its
/// edges are.
const RAKE: f64 = 10.0;
const ROUND: f64 = 0.3;
/// The rings an end's flat face closes in with.
const CAP_RINGS: usize = 5;

const BODY: Color3 = Color3::new(0.62, 0.63, 0.64);
const UNDER: Color3 = Color3::new(0.12, 0.12, 0.12);
const WHEELS: Color3 = Color3::new(0.25, 0.22, 0.2);

/// The body's section, metres (across, up), anticlockwise seen from the
/// front: upright sides with rounded feet, leaning in above the waist, a
/// curved roof.
fn section() -> Vec<DVec2> {
    let mut right = vec![
        DVec2::new(1.18, SOLE),
        DVec2::new(1.29, SOLE + 0.03),
        DVec2::new(1.34, SOLE + 0.1),
        DVec2::new(HALF_WIDTH, SOLE + 0.22),
        DVec2::new(HALF_WIDTH, WAIST),
        DVec2::new(1.33, 2.6),
        DVec2::new(1.24, CANT_RAIL),
    ];
    // The roof: an arc from the cant rail to the middle.
    let (a, b) = (DVec2::new(1.24, CANT_RAIL), DVec2::new(0.0, HEIGHT));
    for k in 1..=8 {
        let t = k as f64 / 8.0;
        let angle = t * std::f64::consts::FRAC_PI_2;
        right.push(DVec2::new(
            a.x * angle.cos(),
            a.y + (b.y - a.y) * angle.sin().powf(0.8),
        ));
    }
    right.pop();
    let mut all = vec![DVec2::new(0.0, SOLE)];
    all.extend(right.iter().copied());
    all.push(b);
    all.extend(right.iter().rev().map(|p| DVec2::new(-p.x, p.y)));
    all
}

/// The point of `section` `inset` metres in along its inward normal at
/// corner `i`.
fn inset(section: &[DVec2], i: usize, by: f64) -> DVec2 {
    let n = section.len();
    let (prev, here, next) = (section[(i + n - 1) % n], section[i], section[(i + 1) % n]);
    let normal = |a: DVec2, b: DVec2| {
        let d = (b - a).normalize_or_zero();
        // Anticlockwise: inward is to the left.
        DVec2::new(-d.y, d.x)
    };
    let inward = (normal(prev, here) + normal(here, next)).normalize_or_zero();
    here + inward * by
}

/// A car of the unit: its body, the frame under it and its bogies, with
/// its cab at its front (+X) when `cab`.
pub fn regional_car(cab: bool) -> Fixture {
    let section = section();
    let n = section.len();
    let half = BODY_LENGTH / 2.0;
    let mut body = Body::default();
    let at = |x: f64, p: DVec2| DVec3::new(m(x), m(p.y), m(p.x));
    // An end's rings: rounded over `round` from the body's sides at `x`,
    // leaning back `rake` degrees above the waist, then closed flat.
    let end = |front: f64, round: f64, rake: f64| -> Vec<Vec<DVec3>> {
        let lean = rake.to_radians().tan();
        let mut rings = Vec::new();
        for k in 0..=6 {
            let theta = k as f64 / 6.0 * std::f64::consts::FRAC_PI_2;
            let rings_at: Vec<DVec3> = (0..n)
                .map(|i| {
                    let p = inset(&section, i, round * (1.0 - theta.cos()));
                    let x = half - round + round * theta.sin() - lean * (p.y - WAIST).max(0.0);
                    at(front * x, p)
                })
                .collect();
            rings.push(rings_at);
        }
        // Then the end itself, closed in rings shrinking to its middle on
        // the same leaning face, so it shades as one smooth face.
        let rim: Vec<DVec2> = (0..n).map(|i| inset(&section, i, round)).collect();
        let centre = rim.iter().copied().sum::<DVec2>() / n as f64;
        for k in 1..=CAP_RINGS {
            let s = k as f64 / CAP_RINGS as f64;
            let ring = rim
                .iter()
                .map(|&q| {
                    let p = centre + (q - centre) * (1.0 - s);
                    at(front * (half - lean * (p.y - WAIST).max(0.0)), p)
                })
                .collect();
            rings.push(ring);
        }
        rings
    };
    let front = end(
        1.0,
        if cab { ROUND } else { 0.08 },
        if cab { RAKE } else { 0.0 },
    );
    let back = end(-1.0, 0.08, 0.0);
    // The sides from one end's first ring to the other's and over both
    // ends, one smooth skin.
    let mut rings: Vec<Vec<DVec3>> = back.into_iter().rev().collect();
    rings.extend(front);
    skin(&mut body, &rings);
    // The ends' own faces are flat (the cab's bent back at its waist):
    // give them their true normals, not ones averaged round the points
    // they close in to.
    let lean = if cab { RAKE.to_radians().tan() } else { 0.0 };
    for (r, ring) in rings.iter().enumerate() {
        let normal = |p: DVec3| {
            if r < CAP_RINGS {
                -DVec3::X
            } else if p.y > m(WAIST) {
                DVec3::new(1.0, lean, 0.0).normalize()
            } else {
                DVec3::X
            }
        };
        if r < CAP_RINGS || r >= rings.len() - CAP_RINGS {
            for (i, &p) in ring.iter().enumerate() {
                let out = normal(p);
                body.normals[r * n + i] = [out.x as f32, out.y as f32, out.z as f32];
            }
        }
    }
    if cab {
        // The skirt under the cab front, down round the coupler.
        shapes::add(
            &mut body,
            shapes::mbox(
                [half - 1.2, 0.5, -1.25],
                [half - 0.02, SOLE + 0.25, 1.25],
                0.08,
                false,
            ),
        );
    }
    let mut parts = vec![Part::new("CarBodies", body, Material::SmoothPlastic, BODY)];
    // The frame under the floor: the equipment between the bogies, and
    // the headstock and coupler at each end.
    let mut under = Body::default();
    shapes::add(
        &mut under,
        shapes::mbox(
            [(-6.2), (0.42), (-1.1)],
            [(6.2), (SOLE), (1.1)],
            0.02,
            false,
        ),
    );
    for sign in [-1.0, 1.0] {
        // Set back under the cab's skirt, flush at the gangway end.
        let x = sign * (half - if cab && sign > 0.0 { 0.5 } else { 0.35 });
        shapes::add(
            &mut under,
            shapes::mbox([x - 0.35, 0.75, -1.1], [x + 0.35, SOLE, 1.1], 0.02, false),
        );
        let tip = sign * (half + 0.3);
        shapes::add(
            &mut under,
            shapes::mbox(
                [(tip.min(x)), (0.78), (-0.18)],
                [(tip.max(x)), (0.98), (0.18)],
                0.02,
                false,
            ),
        );
    }
    parts.push(Part::new("CarFrames", under, Material::Plastic, UNDER));
    // Each bogie: its two side frames, and two wheelsets.
    let (mut frames, mut wheels) = (Body::default(), Body::default());
    for bogie in [-BOGIE_CENTRES, BOGIE_CENTRES] {
        for z in [-1.0, 1.0] {
            shapes::add(
                &mut frames,
                shapes::mbox(
                    [(bogie - 1.6), (0.38), (z * TREAD - 0.12)],
                    [(bogie + 1.6), (0.68), (z * TREAD + 0.12)],
                    0.03,
                    false,
                ),
            );
        }
        shapes::add(
            &mut frames,
            shapes::mbox(
                [(bogie - 0.25), (0.45), (-TREAD)],
                [(bogie + 0.25), (0.65), (TREAD)],
                0.02,
                false,
            ),
        );
        for axle in [-WHEELBASE, WHEELBASE] {
            let x = bogie + axle;
            for z in [-1.0, 1.0] {
                // A wheel turned about the axle, its flange inside.
                let base = DVec3::new(m(x), m(WHEEL), m(z * (TREAD - 0.07)));
                shapes::add(
                    &mut wheels,
                    shapes::lathe(
                        base,
                        DVec3::Z * z,
                        &[
                            (0.0, m(WHEEL + 0.03)),
                            (m(0.03), m(WHEEL + 0.03)),
                            (m(0.035), m(WHEEL)),
                            (m(0.135), m(WHEEL - 0.01)),
                        ],
                        24,
                        false,
                    ),
                );
            }
            shapes::add(
                &mut wheels,
                shapes::lathe(
                    DVec3::new(m(x), m(WHEEL), m(-TREAD - 0.15)),
                    DVec3::Z,
                    &[(0.0, m(0.09)), (m(2.0 * TREAD + 0.3), m(0.09))],
                    12,
                    false,
                ),
            );
        }
    }
    parts.push(Part::new("CarBogies", frames, Material::Plastic, UNDER));
    parts.push(Part::new("CarWheels", wheels, Material::Metal, WHEELS));
    Fixture {
        parts,
        points: Vec::new(),
        lights: Vec::new(),
    }
}

/// A smooth skin through `rings` (each round the car, the same number of
/// points), wound to face out: each point's normal the average of the
/// faces round it.
fn skin(body: &mut Body, rings: &[Vec<DVec3>]) {
    let n = rings[0].len();
    let start = body.positions.len() as u32;
    let mut normals = vec![DVec3::ZERO; rings.len() * n];
    let index = |r: usize, i: usize| r * n + i % n;
    let p = |k: usize| rings[k / n][k % n];
    let corners = |r: usize, i: usize| {
        [
            index(r, i),
            index(r, i + 1),
            index(r + 1, i + 1),
            index(r + 1, i),
        ]
    };
    // A face's normal as it's wound, (0, 1, 2) and (0, 2, 3).
    let normal_of = |c: [usize; 4]| {
        (p(c[1]) - p(c[0])).cross(p(c[2]) - p(c[0])) + (p(c[2]) - p(c[0])).cross(p(c[3]) - p(c[0]))
    };
    // One winding for the whole skin, from a face on its widest side
    // halfway along, which must face out.
    let middle = rings.len() / 2 - 1;
    let widest = (0..n)
        .max_by(|&a, &b| rings[middle][a].z.total_cmp(&rings[middle][b].z))
        .unwrap_or(0);
    let flip = normal_of(corners(middle, widest)).z < 0.0;
    let mut faces = Vec::new();
    for r in 0..rings.len() - 1 {
        for i in 0..n {
            let c = corners(r, i);
            let normal = normal_of(c);
            let normal = if flip { -normal } else { normal };
            for &k in &c {
                normals[k] += normal;
            }
            faces.push(c);
        }
    }
    for ring in rings {
        for p in ring {
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.uvs.push([0.0, 0.0]);
        }
    }
    for normal in normals {
        let n = normal.normalize_or_zero();
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
    }
    for c in faces {
        let c = c.map(|k| start + k as u32);
        if flip {
            body.indices.extend([c[0], c[2], c[1], c[0], c[3], c[2]]);
        } else {
            body.indices.extend([c[0], c[1], c[2], c[0], c[2], c[3]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The signed volume a body's triangles close: positive when they face
    /// out.
    fn volume(body: &Body) -> f64 {
        body.indices
            .chunks(3)
            .map(|t| {
                let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
                p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0
            })
            .sum()
    }

    #[test]
    fn a_cars_body_is_closed_and_faces_out() {
        let car = regional_car(true);
        let body = &car.parts[0].body;
        let v = volume(body) * 0.35f64.powi(3);
        eprintln!("volume {v}");
        // About its length by its width by its height, less its rounding.
        assert!(
            v > 0.8 * BODY_LENGTH * 2.0 * HALF_WIDTH * (HEIGHT - SOLE) * 0.85,
            "{v}"
        );
    }
}
