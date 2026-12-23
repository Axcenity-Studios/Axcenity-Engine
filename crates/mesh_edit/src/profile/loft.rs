//! Lofting (sketch modeling): a solid through closed sections one after
//! another, such as a square base rising into a round top, as a CAD
//! program's Loft. Each section is resampled to the same number of points
//! by its length, turned to run the same way as the first and lined up
//! with the one before (the start that keeps corresponding points
//! closest), then neighbouring sections are joined by bands and the first
//! and last are capped.

use glam::{DVec2, DVec3};

use super::{Body, SMOOTH_DEGREES};

/// The most points a section is resampled to.
const MOST_POINTS: usize = 256;

/// The solid through `sections` (closed loops of points, without their
/// first point again at the end), in order, its texture coordinates in
/// units over `tile`, colliding as one hull per band. An error says why
/// it can't be made.
pub fn loft(sections: &[Vec<DVec3>], tile: f64) -> Result<Body, String> {
    if sections.len() < 2 {
        return Err("it needs at least two shapes to go through".to_owned());
    }
    if sections.iter().any(|s| s.len() < 3) {
        return Err("each of its shapes needs at least three points".to_owned());
    }
    let count = sections
        .iter()
        .map(|s| s.len())
        .max()
        .unwrap_or(3)
        .clamp(3, MOST_POINTS);
    // Every section the same way round as the first.
    let first_normal = newell(&sections[0]);
    if first_normal.length() < 1e-12 {
        return Err("its first shape has no area".to_owned());
    }
    let mut rings: Vec<Vec<DVec3>> = Vec::with_capacity(sections.len());
    for section in sections {
        let mut points = section.clone();
        if newell(&points).dot(first_normal) < 0.0 {
            points.reverse();
        }
        let mut ring = resample(&points, count);
        if let Some(before) = rings.last() {
            let best = (0..count)
                .min_by(|&a, &b| {
                    shift_cost(before, &ring, a).total_cmp(&shift_cost(before, &ring, b))
                })
                .unwrap_or(0);
            ring.rotate_left(best);
        }
        rings.push(ring);
    }
    let tile = if tile.is_finite() && tile > 0.0 {
        tile
    } else {
        8.0
    };

    let mut body = Body::default();
    let bands = rings.len() - 1;
    let middle = |ring: &[DVec3]| ring.iter().copied().sum::<DVec3>() / ring.len() as f64;
    let middles: Vec<DVec3> = rings.iter().map(|r| middle(r)).collect();
    // Round each ring, its length so far, for texture coordinates.
    let lengths: Vec<Vec<f64>> = rings
        .iter()
        .map(|ring| {
            let mut at = vec![0.0; count + 1];
            for j in 0..count {
                at[j + 1] = at[j] + ring[j].distance(ring[(j + 1) % count]);
            }
            at
        })
        .collect();
    // Each band's quad normals, and which way round makes them face out
    // (away from the sections' middles).
    let quad_normals: Vec<Vec<DVec3>> = (0..bands)
        .map(|b| {
            let (r0, r1) = (&rings[b], &rings[b + 1]);
            (0..count)
                .map(|j| {
                    let k = (j + 1) % count;
                    (r1[j] - r0[k])
                        .cross(r1[k] - r0[j])
                        .try_normalize()
                        .unwrap_or(DVec3::ZERO)
                })
                .collect()
        })
        .collect();
    let outness: f64 = (0..bands)
        .flat_map(|b| {
            let (r0, r1, quads) = (&rings[b], &rings[b + 1], &quad_normals[b]);
            let mid = (middles[b] + middles[b + 1]) / 2.0;
            (0..count).map(move |j| {
                let k = (j + 1) % count;
                let center = (r0[j] + r0[k] + r1[j] + r1[k]) / 4.0;
                quads[j].dot(center - mid)
            })
        })
        .sum();
    let out = if outness < 0.0 { -1.0 } else { 1.0 };
    let gentle = SMOOTH_DEGREES.to_radians().cos();
    let mut along = 0.0;
    for b in 0..bands {
        let (r0, r1) = (&rings[b], &rings[b + 1]);
        let quad_normal: Vec<DVec3> = quad_normals[b].iter().map(|n| *n * out).collect();
        let rise = (0..count).map(|j| r0[j].distance(r1[j])).sum::<f64>() / count as f64;
        // A corner shares its normal with the neighbouring quad round the
        // ring where the two turn gently.
        let corner = |j: usize, quad: usize| {
            let other = if j == quad {
                (quad + count - 1) % count
            } else {
                (quad + 1) % count
            };
            let (a, b) = (quad_normal[quad], quad_normal[other]);
            if a.dot(b) > gentle {
                (a + b).normalize_or_zero()
            } else {
                a
            }
        };
        for j in 0..count {
            let k = (j + 1) % count;
            let quad = [r0[j], r0[k], r1[k], r1[j]];
            let normals = [corner(j, j), corner(k, j), corner(k, j), corner(j, j)];
            let uvs = [
                DVec2::new(lengths[b][j], along),
                DVec2::new(lengths[b][j + 1], along),
                DVec2::new(lengths[b + 1][j + 1], along + rise),
                DVec2::new(lengths[b + 1][j], along + rise),
            ];
            for t in [[0, 1, 2], [0, 2, 3]] {
                emit(
                    &mut body,
                    t.map(|i| quad[i]),
                    t.map(|i| normals[i]),
                    t.map(|i| uvs[i]),
                    quad_normal[j],
                    tile,
                );
            }
        }
        along += rise;
        body.pieces.push(
            r0.iter()
                .chain(r1)
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect(),
        );
    }

    // The caps, each filled on its own plane, facing away from the band
    // beside it.
    for (ring, away) in [
        (&rings[0], middles[0] - middles[1]),
        (&rings[bands], middles[bands] - middles[bands - 1]),
    ] {
        let mut normal = newell(ring).normalize_or_zero();
        if normal.dot(away) < 0.0 {
            normal = -normal;
        }
        let u = normal.any_orthonormal_vector();
        let v = normal.cross(u);
        let flat: Vec<DVec2> = ring
            .iter()
            .map(|p| DVec2::new(p.dot(u), p.dot(v)))
            .collect();
        // Filled anticlockwise on the cap's own axes.
        let around: Vec<u32> = if super::signed_area(&flat) < 0.0 {
            (0..count as u32).rev().collect()
        } else {
            (0..count as u32).collect()
        };
        let triangles = crate::fill::fill(&flat, vec![around]);
        if triangles.is_empty() {
            return Err("one of its shapes can't be filled (does it cross itself?)".to_owned());
        }
        for t in triangles {
            emit(
                &mut body,
                t.map(|i| ring[i as usize]),
                [normal; 3],
                t.map(|i| flat[i as usize]),
                normal,
                tile,
            );
        }
    }
    Ok(body)
}

/// One triangle into `body`, wound anticlockwise seen from `facing`.
fn emit(
    body: &mut Body,
    corners: [DVec3; 3],
    normals: [DVec3; 3],
    uvs: [DVec2; 3],
    facing: DVec3,
    tile: f64,
) {
    let order = if (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .dot(facing)
        < 0.0
    {
        [0, 2, 1]
    } else {
        [0, 1, 2]
    };
    for i in order {
        body.indices.push(body.positions.len() as u32);
        body.push(corners[i], normals[i], uvs[i] / tile);
    }
}

/// The loop's area normal (Newell's method): its length is twice its area.
fn newell(points: &[DVec3]) -> DVec3 {
    let n = points.len();
    (0..n).fold(DVec3::ZERO, |sum, i| {
        let (a, b) = (points[i], points[(i + 1) % n]);
        sum + DVec3::new(
            (a.y - b.y) * (a.z + b.z),
            (a.z - b.z) * (a.x + b.x),
            (a.x - b.x) * (a.y + b.y),
        )
    })
}

/// `count` points evenly spaced round the closed loop `points`, its
/// corners kept where they fall on a sample.
fn resample(points: &[DVec3], count: usize) -> Vec<DVec3> {
    let n = points.len();
    let mut at = vec![0.0; n + 1];
    for i in 0..n {
        at[i + 1] = at[i] + points[i].distance(points[(i + 1) % n]);
    }
    let total = at[n];
    if n == count || total <= 1e-12 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(count);
    let mut i = 0;
    for k in 0..count {
        let d = total * k as f64 / count as f64;
        while i + 1 < n && at[i + 1] <= d {
            i += 1;
        }
        let span = at[i + 1] - at[i];
        let t = if span > 0.0 { (d - at[i]) / span } else { 0.0 };
        out.push(points[i].lerp(points[(i + 1) % n], t));
    }
    out
}

/// How far `ring` started at `shift` strays from `before`, point for point.
fn shift_cost(before: &[DVec3], ring: &[DVec3], shift: usize) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|j| before[j].distance_squared(ring[(j + shift) % n]))
        .sum()
}
