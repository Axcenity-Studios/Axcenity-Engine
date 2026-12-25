//! Shapes and materials the roadside hardware shares (guardrails today;
//! the barrier, gantry and bridge kits after them): galvanized steel's
//! two material files, bevelled bars and I-sections, button-head bolts and
//! striped marker faces.
//!
//! Distances are in units (0.35 m); [`MM`] turns millimetres into them.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::add;

/// Units in a millimetre.
pub(crate) const MM: f64 = 1.0 / 350.0;

/// Hot-dip galvanized steel's material file in a project (written by the
/// editor the first time a road uses it): zinc spangle, soft mottling and
/// roughness that varies with them.
pub const GALVANIZED_MATERIAL: &str = "assets/materials/roadside/Galvanized steel.material.json";
/// The same zinc dulled with age, darker and evenly grey: a gabion
/// basket's wire mesh.
pub const DULL_GALVANIZED_MATERIAL: &str =
    "assets/materials/roadside/Dull galvanized steel.material.json";
/// The same zinc weathered: rusting along its texture's foot, which a
/// post's texture coordinates put at the ground ([`bar`]'s `v_from`).
pub const WEATHERED_MATERIAL: &str =
    "assets/materials/roadside/Weathered galvanized steel.material.json";
/// Sand-cast grey iron years in the street, as storm drains are: rusty
/// brown over dark iron, grimy in blotches, pitted (`cast_iron` maps).
pub const CAST_IRON_MATERIAL: &str = "assets/materials/roadside/Cast iron.material.json";
/// The same iron in the shadow of a grate's slots and sides: its maps,
/// darker.
pub const GRIMY_CAST_IRON_MATERIAL: &str =
    "assets/materials/roadside/Grimy cast iron.material.json";
/// The same iron where tyres and feet rub it: lighter, smoother, a dull
/// shine (`cast_iron_worn` maps).
pub const WORN_CAST_IRON_MATERIAL: &str =
    "assets/materials/roadside/Worn cast iron.material.json";

/// Units one copy of a material's texture covers.
const TILE: f64 = 8.0;

/// A straight bar from `from` to `to`: a rectangle across, `half` its
/// half-size along `side` (squared to the bar) and across both, tapering
/// to `half_to` at `to`, its four long edges bevelled `bevel` and capped
/// at both ends. Texture U runs round it and V down the picture as the
/// bar goes from `from` to `to`, starting `v_from` units in (so a post
/// rising from `v_from` units under the ground has the ground at V 0).
pub(crate) fn bar(
    from: DVec3,
    to: DVec3,
    side: DVec3,
    half: [f64; 2],
    half_to: [f64; 2],
    bevel: f64,
    v_from: f64,
) -> Body {
    let long = (to - from).normalize_or_zero();
    let side = (side - long * side.dot(long)).normalize_or_zero();
    let other = long.cross(side);
    let ring = |centre: DVec3, [hx, hy]: [f64; 2]| -> Vec<DVec3> {
        let b = bevel.min(hx * 0.45).min(hy * 0.45);
        let corners: Vec<(f64, f64)> = if b <= 0.0 {
            vec![(hx, -hy), (hx, hy), (-hx, hy), (-hx, -hy)]
        } else {
            vec![
                (hx, -hy + b),
                (hx, hy - b),
                (hx - b, hy),
                (-hx + b, hy),
                (-hx, hy - b),
                (-hx, -hy + b),
                (-hx + b, -hy),
                (hx - b, -hy),
            ]
        };
        corners
            .into_iter()
            .map(|(x, y)| centre + side * x + other * y)
            .collect()
    };
    let (start, end) = (ring(from, half), ring(to, half_to));
    let length = (to - from).length();
    let mut body = Body::default();
    let n = start.len();
    let mut round = 0.0;
    for k in 0..n {
        let j = (k + 1) % n;
        let quad = [start[k], start[j], end[j], end[k]];
        let middle = (quad[0] + quad[1] + quad[2] + quad[3]) / 4.0;
        let axis = from + long * (middle - from).dot(long);
        let normal = outward((quad[1] - quad[0]).cross(quad[3] - quad[0]), middle - axis);
        let width = (start[j] - start[k]).length();
        let uv = [
            [round, v_from],
            [round + width, v_from],
            [round + width, v_from + length],
            [round, v_from + length],
        ];
        face(&mut body, &quad, normal, &uv);
        round += width;
    }
    for (cap, normal, v) in [(&start, -long, v_from), (&end, long, v_from + length)] {
        let uv: Vec<[f64; 2]> = cap
            .iter()
            .map(|p| [(*p - from).dot(side), v + (*p - from).dot(other)])
            .collect();
        face(&mut body, cap, normal, &uv);
    }
    let hull = start
        .iter()
        .chain(&end)
        .map(|p| [p.x as f32, p.y as f32, p.z as f32])
        .collect();
    body.pieces.push(hull);
    body
}

/// An I-section (a W6×9 post, or a steel blockout cut from one) standing
/// from `bottom` to `top` units up at `at` (on the ground at `ground`):
/// `depth` across from its front flange at `at` out along `out`, flanges
/// `width` wide along the road, `flange` and `web` thick, every edge
/// bevelled a little.
#[allow(clippy::too_many_arguments)]
pub(crate) fn i_section(
    at: DVec3,
    out: DVec3,
    (bottom, top): (f64, f64),
    ground: f64,
    depth: f64,
    width: f64,
    flange: f64,
    web: f64,
) -> Body {
    let mut body = Body::default();
    let foot = |x: f64| at + out * x + DVec3::Y * bottom;
    let head = |x: f64| at + out * x + DVec3::Y * top;
    let bevel = 2.5 * MM;
    for x in [flange / 2.0, depth - flange / 2.0] {
        let half = [flange / 2.0, width / 2.0];
        add(
            &mut body,
            bar(foot(x), head(x), out, half, half, bevel, bottom - ground),
        );
    }
    let half = [depth / 2.0 - flange + 0.5 * MM, web / 2.0];
    let x = depth / 2.0;
    add(
        &mut body,
        bar(foot(x), head(x), out, half, half, 1.5 * MM, bottom - ground),
    );
    body
}

/// A button-head bolt's head at `at`, facing `out`: a low six-sided dome,
/// its texture coordinates at `uv` (one spot of the map, 0 to 1 across
/// and down it, so each bolt takes one shade of it).
pub(crate) fn bolt_head(at: DVec3, out: DVec3, radius: f64, proud: f64, uv: [f64; 2]) -> Body {
    let mut body = Body::default();
    let side = if out.y.abs() < 0.9 {
        DVec3::Y
    } else {
        DVec3::X
    };
    let u = out.cross(side).normalize_or_zero();
    let v = out.cross(u).normalize_or_zero();
    let ring = |r: f64, lift: f64| -> Vec<DVec3> {
        (0..6)
            .map(|k| {
                let angle = std::f64::consts::TAU * k as f64 / 6.0;
                at + out * lift + (u * angle.cos() + v * angle.sin()) * r
            })
            .collect()
    };
    let (base, top) = (ring(radius, 0.0), ring(radius * 0.55, proud));
    // In units, as `face` takes them (V down the picture).
    let spot = [[uv[0] * TILE, -uv[1] * TILE]; 4];
    for k in 0..6 {
        let j = (k + 1) % 6;
        let quad = [base[k], base[j], top[j], top[k]];
        let middle = (quad[0] + quad[1] + quad[2] + quad[3]) / 4.0;
        let normal = outward((quad[1] - quad[0]).cross(quad[3] - quad[0]), middle - at);
        face(&mut body, &quad, normal, &spot);
    }
    let cap = vec![spot[0]; 6];
    face(&mut body, &top, out, &cap);
    body
}

/// A flat rectangle's face striped in `count` diagonal bands of two
/// colours (the first band's colour first): centred on `centre`, `half`
/// its half-size along `u` and `v`, facing `normal`. Gives the two
/// colours' faces.
pub(crate) fn stripes(
    centre: DVec3,
    (u, v): (DVec3, DVec3),
    half: [f64; 2],
    normal: DVec3,
    count: usize,
) -> [Body; 2] {
    let corner = |a: f64, b: f64| centre + u * (a * half[0]) + v * (b * half[1]);
    let mut colours = [Body::default(), Body::default()];
    let square = [
        DVec2::new(-1.0, -1.0),
        DVec2::new(1.0, -1.0),
        DVec2::new(1.0, 1.0),
        DVec2::new(-1.0, 1.0),
    ];
    for k in 0..count {
        // Bands of a + b, each its share of -2..2, clipped to the face.
        let low = -2.0 + 4.0 * k as f64 / count as f64;
        let high = -2.0 + 4.0 * (k + 1) as f64 / count as f64;
        let band = clip(&clip(&square, 1.0, low), -1.0, -high);
        if band.len() < 3 {
            continue;
        }
        let points: Vec<DVec3> = band.iter().map(|q| corner(q.x, q.y)).collect();
        let uv = vec![[0.0, 0.0]; points.len()];
        face(&mut colours[k % 2], &points, normal, &uv);
    }
    colours
}

/// `polygon` (convex) with what has `sign × (x + y)` under `limit` cut
/// away.
pub(super) fn clip(polygon: &[DVec2], sign: f64, limit: f64) -> Vec<DVec2> {
    let inside = |p: DVec2| sign * (p.x + p.y) >= limit;
    let mut out = Vec::new();
    for k in 0..polygon.len() {
        let (p, q) = (polygon[k], polygon[(k + 1) % polygon.len()]);
        if inside(p) {
            out.push(p);
        }
        if inside(p) != inside(q) {
            let (fp, fq) = (sign * (p.x + p.y) - limit, sign * (q.x + q.y) - limit);
            out.push(p.lerp(q, fp / (fp - fq)));
        }
    }
    out
}

/// `normal` turned to point the way `away` does.
fn outward(normal: DVec3, away: DVec3) -> DVec3 {
    let normal = normal.normalize_or_zero();
    if normal.dot(away) < 0.0 {
        -normal
    } else {
        normal
    }
}

/// A flat convex polygon `points` facing `normal`, as a fan, its texture
/// coordinates `uv` in units (a copy every [`TILE`]).
pub(crate) fn face(body: &mut Body, points: &[DVec3], normal: DVec3, uv: &[[f64; 2]]) {
    let base = body.positions.len() as u32;
    for (p, t) in points.iter().zip(uv) {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([(t[0] / TILE) as f32, (-t[1] / TILE) as f32]);
    }
    // Which way the points turn, from the whole outline (its first three
    // can lie in a line, as a clipped stripe's do).
    let turning = (1..points.len() - 1)
        .map(|k| (points[k] - points[0]).cross(points[k + 1] - points[0]))
        .sum::<DVec3>()
        .dot(normal);
    for k in 1..points.len() as u32 - 1 {
        if turning > 0.0 {
            body.indices.extend([base, base + k, base + k + 1]);
        } else {
            body.indices.extend([base, base + k + 1, base + k]);
        }
    }
}
