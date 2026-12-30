//! Posts that mark a road's edges in the dark and in snow: flexible
//! delineator posts on a rubber base, banded with reflective sheeting, or
//! tall orange snow poles a plough's driver can see over the drifts.
//!
//! They stand just past the shoulder, or behind the curb, on sides with
//! no barrier (a barrier marks the edge itself), every
//! `DelineatorSpacing` units on the straight and closer on curves, as the
//! MUTCD spaces them, so a bend reads ahead. Sizes are real ones (a unit
//! is 0.35 m); each post is a few short turned shapes, so it's cheap.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{
    StreetLight, add, barrier_anchor, base, on_side, piece, point_at, put, reflective, side_cuts,
};
use crate::junctions::Cuts;
use crate::paths::PathSettings;
use crate::roads::{Piece, kept};

/// Millimetres in a unit.
const MM: f64 = 1.0 / 350.0;
/// The most posts a road stands, so a huge one stays cheap.
const MOST_POSTS: usize = 4000;
/// Units a post stands out past where a barrier's road side would be.
const POST_OUT: f64 = 0.5;
/// Units a post keeps from a streetlight's pole on the same side.
const CLEAR_OF_LIGHTS: f64 = 1.5;

/// What marks a road's edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Delineators {
    #[default]
    None,
    /// White flexible posts with silver-white reflective bands.
    WhitePosts,
    /// Yellow flexible posts with white reflective bands.
    YellowPosts,
    /// Tall orange fibreglass snow poles with a reflective band near the
    /// top.
    SnowPoles,
}

/// A flexible post: a 76 mm tube 1.2 m tall with a nearly flat cap
/// rounded at its edge, on a surface-mount rubber base 230 mm across,
/// three bands of sheeting near its top. (radius, height) in millimetres from the ground.
const POST: &[(f64, f64)] = &[
    (38.0, 40.0),
    (38.0, 1214.0),
    (36.0, 1222.0),
    (31.0, 1228.0),
    (0.0, 1230.0),
];
const POST_BANDS: [(f64, f64); 3] = [(880.0, 960.0), (1000.0, 1080.0), (1120.0, 1200.0)];
/// A flexible post's cap (radius and height in mm): a collar 3 mm proud
/// of the tube, domed 12 mm over the post's own top.
const POST_CAP: &[(f64, f64)] = &[
    (41.0, 1204.0),
    (41.0, 1220.0),
    (38.0, 1230.0),
    (28.0, 1238.0),
    (0.0, 1242.0),
];
const POST_BASE: &[(f64, f64)] = &[
    (115.0, -20.0),
    (115.0, 18.0),
    (96.0, 40.0),
    (52.0, 62.0),
    (44.0, 66.0),
];
/// A snow pole: a 16 mm fibreglass rod (drawn a little thicker than the
/// usual 13 mm, so it reads from afar) 1.83 m out of the ground, driven
/// 300 mm in, a band of sheeting near its top.
const POLE: &[(f64, f64)] = &[(8.0, -300.0), (8.0, 1822.0), (5.0, 1830.0), (0.0, 1832.0)];
const POLE_BANDS: [(f64, f64); 1] = [(1640.0, 1790.0)];
/// How far a band of sheeting stands proud of what it's wrapped round.
const SHEETING: f64 = 1.2;

const WHITE_POST: Color3 = Color3::new(0.9, 0.9, 0.88);
const SILVER_SHEETING: Color3 = Color3::new(0.66, 0.69, 0.72);
const YELLOW_POST: Color3 = Color3::new(0.95, 0.74, 0.08);
const WHITE_SHEETING: Color3 = Color3::new(0.93, 0.93, 0.91);
const ORANGE_POLE: Color3 = Color3::new(0.93, 0.33, 0.05);
const RUBBER_BLACK: Color3 = Color3::new(0.05, 0.05, 0.05);

/// The delineators along `open` (a road's line, `length` long), on each
/// side `sides` and `barrier_on` allow, less what `cuts` and `gaps`
/// leave out and clear of `lights`: DelineatorPosts, DelineatorBands and
/// (for flexible posts) DelineatorBases.
#[allow(clippy::too_many_arguments)]
pub(super) fn delineators(
    path: &PathSettings,
    kind: Delineators,
    sides: super::Sides,
    spacing: f64,
    barrier_on: impl Fn(usize) -> bool,
    open: &[DVec3],
    length: f64,
    cuts: &Cuts,
    gaps: &[(f64, f64)],
    lights: &[StreetLight],
    out: &mut Vec<Piece>,
) {
    if kind == Delineators::None || open.len() < 2 {
        return;
    }
    let mut posts = Body::default();
    let mut bands = Body::default();
    let mut bases = Body::default();
    let mut count = 0;
    for side in 0..2 {
        if !on_side(sides, side) || barrier_on(side) {
            continue;
        }
        let mut gone = side_cuts(cuts, side);
        gone.extend_from_slice(gaps);
        let stretches = kept(length, &[&gone]);
        let out_x = barrier_anchor(path) + POST_OUT;
        let foot_y = base(path, out_x);
        let sign = if side == 1 { -1.0 } else { 1.0 };
        let mut at = spacing / 2.0;
        while at <= length - 1.0 && count < MOST_POSTS {
            let here = spacing.min(curve_spacing(radius_at(open, at)));
            if stretches.iter().any(|&(a, b)| at >= a && at <= b) {
                let (p, way) = point_at(open, at);
                let out = super::right_of(way) * sign;
                let foot = p + out * out_x + DVec3::Y * foot_y;
                let clear = lights.iter().all(|light| {
                    let d = light.foot - foot;
                    DVec2::new(d.x, d.z).length() > CLEAR_OF_LIGHTS
                });
                if clear {
                    count += 1;
                    match kind {
                        Delineators::SnowPoles => {
                            add(&mut posts, lathe(foot, POLE, 8));
                            for band in POLE_BANDS {
                                add(&mut bands, lathe(foot, &band_outline(8.0, band), 8));
                            }
                        }
                        _ => {
                            let [post, post_bands, base] = flexible_post(foot);
                            add(&mut posts, post);
                            add(&mut bands, post_bands);
                            add(&mut bases, base);
                        }
                    }
                }
            }
            at += here;
        }
    }
    let (post, band) = match kind {
        Delineators::YellowPosts => (YELLOW_POST, WHITE_SHEETING),
        Delineators::SnowPoles => (ORANGE_POLE, WHITE_SHEETING),
        _ => (WHITE_POST, SILVER_SHEETING),
    };
    // A flexible post bends when it's hit and springs back, and a snow
    // pole snaps: neither stops a car.
    put(
        out,
        piece("DelineatorPosts", posts, Material::Plastic, post, false),
    );
    put(
        out,
        reflective(piece(
            "DelineatorBands",
            bands,
            Material::Plastic,
            band,
            false,
        )),
    );
    put(
        out,
        piece(
            "DelineatorBases",
            bases,
            Material::Rubber,
            RUBBER_BLACK,
            false,
        ),
    );
}

/// One flexible post standing at `foot`: its tube, its bands of sheeting
/// and its rubber base, each its own body (the edge posts here and a bike
/// lane's separators share it).
pub(crate) fn flexible_post(foot: DVec3) -> [Body; 3] {
    let mut bands = Body::default();
    for band in POST_BANDS {
        add(&mut bands, lathe(foot, &band_outline(38.0, band), 12));
    }
    [lathe(foot, POST, 12), bands, lathe(foot, POST_BASE, 12)]
}

/// A snap-on cap for a [`flexible_post`] standing at `foot`: a collar a
/// little wider than the tube over its top, domed (a bike lane's posts
/// wear one, so their tops read against the sky).
pub(crate) fn flexible_post_cap(foot: DVec3) -> Body {
    lathe(foot, POST_CAP, 12)
}

/// Units between delineators on a curve of `radius` units: the MUTCD's
/// 3√(R − 50) feet, at least 20 feet.
fn curve_spacing(radius: f64) -> f64 {
    const FOOT: f64 = 0.3048 / 0.35;
    let feet = radius / FOOT;
    3.0 * (feet - 50.0).max(0.0).sqrt().max(20.0 / 3.0) * FOOT
}

/// The radius (units, seen from above) the line bends round `along` it:
/// the circle through it and the points 6 units either side, infinite on
/// the straight.
fn radius_at(open: &[DVec3], along: f64) -> f64 {
    const REACH: f64 = 6.0;
    let flat = |along: f64| {
        let p = point_at(open, along).0;
        DVec2::new(p.x, p.z)
    };
    let (a, b, c) = (flat(along - REACH), flat(along), flat(along + REACH));
    let twice_area = (b - a).perp_dot(c - a).abs();
    if twice_area < 1e-9 {
        return f64::INFINITY;
    }
    (b - a).length() * (c - b).length() * (c - a).length() / (2.0 * twice_area)
}

/// A band of sheeting round a post of `radius` mm, `from` and `to` mm up
/// (its edges too thin to see).
fn band_outline(radius: f64, (from, to): (f64, f64)) -> Vec<(f64, f64)> {
    vec![(radius + SHEETING, from), (radius + SHEETING, to)]
}

/// A shape turned round the upright through `foot` from `outline` (radius
/// and height in millimetres, bottom to top), `sides` round: each step of
/// the outline is a band shaded flat up it and smooth round it. An outline
/// given top to bottom is turned round first, so it faces out either way.
pub(super) fn lathe(foot: DVec3, outline: &[(f64, f64)], sides: usize) -> Body {
    let mut body = Body::default();
    // Round the outline and back along the upright: anticlockwise (radius
    // to the right, height up) is bottom to top.
    let mut closed = outline.to_vec();
    if let (Some(&(_, first)), Some(&(_, last))) = (outline.first(), outline.last()) {
        closed.extend([(0.0, last), (0.0, first)]);
    }
    let turning: f64 = (0..closed.len())
        .map(|k| {
            let ((r0, y0), (r1, y1)) = (closed[k], closed[(k + 1) % closed.len()]);
            r0 * y1 - r1 * y0
        })
        .sum();
    let reversed: Vec<(f64, f64)>;
    let outline = if turning < 0.0 {
        reversed = outline.iter().rev().copied().collect();
        &reversed[..]
    } else {
        outline
    };
    for pair in outline.windows(2) {
        let ((r0, y0), (r1, y1)) = (pair[0], pair[1]);
        // Out and up across the step, square to it.
        let slope = DVec2::new(y1 - y0, r0 - r1).normalize_or_zero();
        let base = body.positions.len() as u32;
        for k in 0..=sides {
            let turn = std::f64::consts::TAU * k as f64 / sides as f64;
            let round = DVec3::new(turn.cos(), 0.0, turn.sin());
            let normal = (round * slope.x + DVec3::Y * slope.y).normalize_or_zero();
            for (r, y) in [(r0, y0), (r1, y1)] {
                let p = foot + (round * r + DVec3::Y * y) * MM;
                body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
                body.normals
                    .push([normal.x as f32, normal.y as f32, normal.z as f32]);
                body.uvs.push([
                    (turn * r.max(1.0) * MM / 8.0) as f32,
                    (-y * MM / 8.0) as f32,
                ]);
            }
        }
        for k in 0..sides as u32 {
            let (a, b) = (base + 2 * k, base + 2 * k + 2);
            // Anticlockwise from outside: round the turn is +Z from +X,
            // which seen from outside runs right to left.
            body.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delineators_space_out_on_the_straight_and_close_up_on_curves() {
        // 100 m radius (about 330 ft): 3√280 ≈ 50 ft, about 15 m.
        let tight = curve_spacing(100.0 / 0.35);
        assert!((tight * 0.35 - 15.3).abs() < 0.3, "{}", tight * 0.35);
        assert!(curve_spacing(f64::INFINITY).is_infinite());
        // Never closer than 20 feet.
        assert!((curve_spacing(10.0) * 0.35 - 6.1).abs() < 0.1);
        let ring: Vec<DVec3> = (0..=64)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / 64.0;
                DVec3::new(50.0 * a.cos(), 0.0, 50.0 * a.sin())
            })
            .collect();
        let r = radius_at(&ring, 40.0);
        assert!((r - 50.0).abs() < 1.0, "{r}");
    }

    #[test]
    fn a_turned_shape_faces_out() {
        let reversed: Vec<(f64, f64)> = POST.iter().rev().copied().collect();
        for outline in [
            POST,
            &reversed[..],
            &[(70.0, -5.0), (70.0, 14.0), (62.0, 22.0), (0.0, 22.0)][..],
        ] {
            faces_out(&lathe(DVec3::ZERO, outline, 12));
            let flipped: Vec<(f64, f64)> = outline.iter().rev().copied().collect();
            faces_out(&lathe(DVec3::ZERO, &flipped, 12));
        }
    }

    fn faces_out(body: &Body) {
        for tri in body.indices.chunks(3) {
            let p = |i: u32| DVec3::from(body.positions[i as usize].map(f64::from));
            let n = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            let middle = (p(tri[0]) + p(tri[1]) + p(tri[2])) / 3.0;
            let out = DVec3::new(middle.x, 0.0, middle.z);
            if n.length() > 1e-12 && out.length() > 1e-6 {
                assert!(n.dot(out) > -1e-12, "a face looks inward");
            }
        }
    }
}
