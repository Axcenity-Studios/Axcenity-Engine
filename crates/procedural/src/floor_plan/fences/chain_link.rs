//! Chain link: galvanized wire woven into 2 inch diamonds, stretched
//! between round pipe posts under a pipe top rail, with a tension wire
//! along its foot. The fabric is one see-through sheet a bay, its wire
//! a picture with the diamonds' middles cut out (`Cutout::ChainLink`):
//! real wires would be thousands of triangles a bay.

use std::f32::consts::{SQRT_2, TAU};
use std::sync::{Arc, OnceLock};

use axcenity_assets::Image;
use axcenity_mesh_edit::profile::Body;
use glam::{Vec2, Vec3};

use super::{MM, centred, extrude, triangle};

/// Across one diamond, wire middle to wire middle: 2 inches.
pub(super) const DIAMOND: f32 = 50.8 * MM;
/// Diamonds across the picture, each way.
const PER_PICTURE: f32 = 2.0;
/// The picture's pixels each way.
const PIXELS: usize = 128;
/// Half a wire's thickness, as a share of a diamond: 11 1/2 gauge is
/// about 3 mm; drawn a little thicker so it holds up at a distance.
const WIRE: f32 = 0.045;
/// Sides round a pipe.
const ROUND: usize = 12;

/// The woven wire, `PER_PICTURE` diamonds each way (it repeats
/// seamlessly): white, shaded round each wire and darker where one
/// passes under another, its alpha 0 between the wires. A part's Color
/// tints it (galvanized grey, or black for vinyl-coated fabric).
pub(crate) fn picture() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| Arc::new(weave(PIXELS))).clone()
}

fn weave(n: usize) -> Image {
    // A pixel's width, in diamonds.
    let pixel = PER_PICTURE / n as f32;
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f32 + 0.5) * pixel, (y as f32 + 0.5) * pixel);
            // The two runs of wire: lines u + v and u - v whole, their
            // crossings the diamonds' corners.
            let (a, b) = (u + v, u - v);
            let da = (a - a.round()).abs() / SQRT_2;
            let db = (b - b.round()).abs() / SQRT_2;
            // At a crossing one wire is over the other, turn about.
            let over_a = (a.round() as i32 + b.round() as i32).rem_euclid(2) == 0;
            let (near, under) = match (da < WIRE, db < WIRE) {
                (true, true) if over_a => (da, false),
                (true, true) => (db, false),
                (true, false) => (da, db < WIRE * 2.0 && over_a),
                (false, true) => (db, da < WIRE * 2.0 && !over_a),
                (false, false) => (da.min(db), false),
            };
            let coverage = ((WIRE - near) / pixel + 0.5).clamp(0.0, 1.0);
            // Round: lit across its middle, darker to its edges.
            let across = (near / WIRE).min(1.0);
            let round = (1.0 - across * across).max(0.0).sqrt();
            let shade = 0.62 + 0.38 * round - if under { 0.18 } else { 0.0 };
            let speck = crate::signs::finish::hash(x as i32, y as i32, 41) * 0.05;
            let c = ((shade - speck).clamp(0.0, 1.0) * 255.0) as u8;
            rgba.extend([c, c, c, (coverage * 255.0) as u8]);
        }
    }
    Image::new(n as u32, n as u32, rgba)
}

/// A sheet of fabric `length` along X (from 0), from `bottom` to `top`
/// above a line rising `rise` along it, round its box's middle; seen
/// from both sides, its picture's diamonds upright and 2 inches across.
/// It collides as a thin slab.
pub(super) fn sheet(length: f32, bottom: f32, top: f32, rise: f32) -> Body {
    let mut body = Body::default();
    let corners = [
        Vec3::new(0.0, bottom, 0.0),
        Vec3::new(length, bottom + rise, 0.0),
        Vec3::new(length, top + rise, 0.0),
        Vec3::new(0.0, top, 0.0),
    ];
    let scale = DIAMOND * PER_PICTURE;
    for p in corners {
        body.positions.push(p.into());
        body.normals.push([0.0, 0.0, 1.0]);
        body.uvs.push([p.x / scale, p.y / scale]);
    }
    body.indices.extend([0, 1, 2, 0, 2, 3]);
    let thin = 2.0 * MM;
    body.pieces.push(
        corners
            .iter()
            .flat_map(|&p| [(p + Vec3::Z * thin).into(), (p - Vec3::Z * thin).into()])
            .collect(),
    );
    centred(body)
}

/// A round pipe `radius` round, `length` long along Z, round its middle.
pub(super) fn pipe(radius: f32, length: f32) -> Body {
    extrude(&circle(radius), length)
}

/// The points round a circle `radius` round, anticlockwise.
fn circle(radius: f32) -> Vec<Vec2> {
    (0..ROUND)
        .map(|i| {
            let t = i as f32 / ROUND as f32 * TAU;
            Vec2::new(t.cos(), t.sin()) * radius
        })
        .collect()
}

/// A round solid of rings stacked up, each (radius, height) from its
/// foot; a ring of no size is a point. Its texture runs up it.
pub(super) fn round_stack(section: &[(f32, f32)]) -> Body {
    let mut body = Body::default();
    let ring = |(r, y): (f32, f32)| -> Vec<Vec3> {
        circle(r)
            .into_iter()
            .map(|p| Vec3::new(p.x, y, -p.y))
            .collect()
    };
    let face = |p: Vec3| Vec2::new(p.x + p.z, p.y);
    for w in section.windows(2) {
        let (low, high) = (ring(w[0]), ring(w[1]));
        for i in 0..ROUND {
            let j = (i + 1) % ROUND;
            if w[0].0 > 1e-6 {
                triangle(&mut body, [low[i], low[j], high[j]], face);
            }
            if w[1].0 > 1e-6 {
                triangle(&mut body, [low[i], high[j], high[i]], face);
            }
        }
        let mut piece: Vec<[f32; 3]> = low.iter().map(|&p| p.into()).collect();
        piece.extend(high.iter().map(|&p| <[f32; 3]>::from(p)));
        body.pieces.push(piece);
    }
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    if let Some(&last) = section.last().filter(|s| s.0 > 1e-6) {
        let top = ring(last);
        for i in 1..ROUND - 1 {
            triangle(&mut body, [top[0], top[i], top[i + 1]], flat);
        }
    }
    if let Some(&first) = section.first().filter(|s| s.0 > 1e-6) {
        let foot = ring(first);
        for i in 1..ROUND - 1 {
            triangle(&mut body, [foot[0], foot[i + 1], foot[i]], flat);
        }
    }
    centred(body)
}
