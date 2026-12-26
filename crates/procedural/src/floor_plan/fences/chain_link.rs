//! Chain link: galvanized wire woven into 2 inch diamonds, stretched
//! between round pipe posts under a pipe top rail, with a tension wire
//! along its foot. The fabric is real wire: each picket a flattened
//! spiral zigzagging up the fence, hooked through its neighbours' bends at
//! every knuckle, as the machines that weave it screw one spiral into the
//! next. Its tubes are a `Wire` solid's, which the renderer keeps a pixel
//! wide far away and fades, so a far run blends into an even haze.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use axcenity_mesh_edit::profile::Body;
use glam::{Vec2, Vec3};

use super::{MM, TILE, centred, triangle};

/// A picket's radius: 10 gauge wire, 3.4 mm across.
pub(super) const WIRE_RADIUS: f32 = 1.7 * MM;
/// A tie's radius (aluminium tie wire, 9 gauge).
const TIE_RADIUS: f32 = 1.9 * MM;
/// Between parallel wires (the mesh size): 2 inches.
const MESH: f32 = 50.8 * MM;
/// How far a picket's bend reaches past the middle between it and its
/// neighbour, so the two bends hook through each other.
const OVERLAP: f32 = 4.0 * MM;
/// How far in front of (and behind) the fabric's middle a picket runs
/// between its bends.
const DEPTH: f32 = 3.2 * MM;
/// How sharply a picket crosses from the front to the back at a bend
/// (smaller is sharper).
const FLIP: f32 = 0.2;
/// How round a bend is (1 is a sharp zigzag, 0 a sine).
const ROUNDED: f32 = 0.9;
/// Where round a bend a near picket has corners, in its turn's angle
/// from the bend's tip: enough to draw its hooked eye.
const BEND: [f32; 4] = [-0.55, -0.18, 0.18, 0.55];
/// The same, lighter, for a fence a road's length long: three points
/// round each bend, still reading as woven from a car. The middle one
/// keeps the bend's tip: with two, each bend's chord cut it short and
/// neighbouring pickets passed through each other at their knuckles.
const LIGHT_BEND: [f32; 3] = [-0.45, 0.0, 0.45];
/// How far round past its first and last bends a picket's end goes, in
/// its turn's angle: the knuckled selvage, each end hooked round its
/// neighbour's and stopped.
const CURL: f32 = 0.5;
/// Sides round a near picket, and a far one.
const NEAR_SIDES: usize = 3;
const FAR_SIDES: usize = 3;
/// Sides round a pipe or post.
const ROUND: usize = 16;

/// A diamond's height and width, corner to corner.
pub(super) const DIAMOND: f32 = MESH * std::f32::consts::SQRT_2;

/// A wire tie holding the fabric to a pipe: a loop `radius` round the
/// pipe's middle at `center`, which runs along `axis`, its ends hooked on
/// the fabric at `hook`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tie {
    pub center: Vec3,
    pub axis: Vec3,
    pub radius: f32,
    pub hook: Vec3,
}

/// Woven fabric from `from` to `to` along X, from `bottom` to `top` over
/// a line rising `slope` a unit along X from 0, in the plane Z = 0, with
/// `ties` holding it on (`pickets`): (near, far, haze), the far copy its
/// pickets straight between their bends, the haze a flat sheet over it
/// with the share of it the wire covers. In the fabric's own place (not
/// centred). `light` rounds each bend with fewer points ([`LIGHT_BEND`]).
pub(super) fn fabric(
    from: f32,
    to: f32,
    bottom: f32,
    top: f32,
    slope: f32,
    ties: &[Tie],
    light: bool,
) -> (Body, Body, (Body, f32)) {
    let mut near = Body::default();
    let mut far = Body::default();
    let mut wire = 0.0;
    let bends: &[f32] = if light { &LIGHT_BEND } else { &BEND };
    for (bent, straight) in pickets(from, to, bottom, top, slope, bends) {
        wire += bent.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        tube(&mut near, &bent, WIRE_RADIUS, NEAR_SIDES);
        tube(&mut far, &straight, WIRE_RADIUS, FAR_SIDES);
    }
    for tie in ties {
        let points = tie_points(tie);
        tube(&mut near, &points, TIE_RADIUS, NEAR_SIDES);
        tube(&mut far, &points, TIE_RADIUS, FAR_SIDES);
    }
    // It collides as a thin slab.
    let thin = 2.0 * MM;
    let corners = [
        Vec3::new(from, bottom + slope * from, 0.0),
        Vec3::new(to, bottom + slope * to, 0.0),
        Vec3::new(to, top + slope * to, 0.0),
        Vec3::new(from, top + slope * from, 0.0),
    ];
    near.pieces.push(
        corners
            .iter()
            .flat_map(|&p| [(p + Vec3::Z * thin).into(), (p - Vec3::Z * thin).into()])
            .collect(),
    );
    // Seen straight on, the share of the fabric its wire covers.
    let covered = (wire * WIRE_RADIUS * 2.0 / ((to - from) * (top - bottom)).max(1e-6)).min(1.0);
    let mut sheet = Body::default();
    for p in corners {
        sheet.positions.push(p.into());
        sheet.normals.push([0.0, 0.0, 1.0]);
        sheet.uvs.push([p.x, p.y]);
    }
    sheet.indices.extend([0, 1, 2, 0, 2, 3]);
    (near, far, (sheet, covered))
}

/// How light a far run of wire looks beside a flat sheet of its colour,
/// lit the same: a round wire's matte light falls off across it (π/4 lit
/// head on, less from the side), and its metal's share of diffuse light
/// is gone once its glints average away. Its picture is drawn matte.
pub(super) const TUBE_SHADE: f32 = 0.45;

/// `sheet` (a [`fabric`]'s haze from `from` to `to`, `bottom` to `top`
/// over a line rising `slope`) with texture coordinates of one diamond a
/// unit, as its pickets are woven, for [`diamonds`].
pub(super) fn diamond_coordinates(
    mut sheet: Body,
    from: f32,
    to: f32,
    bottom: f32,
    top: f32,
    slope: f32,
) -> Body {
    let (width, pitch) = weave(from, to, bottom, top);
    for (uv, p) in sheet.uvs.iter_mut().zip(&sheet.positions) {
        *uv = [
            (p[0] - from) / width,
            (p[1] - slope * p[0] - bottom) / pitch,
        ];
    }
    sheet
}

/// A diamond's width and height as [`pickets`] weaves them between
/// `from` and `to`, `bottom` and `top`.
fn weave(from: f32, to: f32, bottom: f32, top: f32) -> (f32, f32) {
    let length = (to - from).max(DIAMOND);
    let count = ((length / DIAMOND).round() as usize * 2).max(2);
    let tall = (top - bottom).max(DIAMOND / 2.0);
    let halves = ((tall / (DIAMOND / 2.0)).round() as usize).max(1);
    (2.0 * length / count as f32, tall * 2.0 / halves as f32)
}

/// One diamond of chain link seen straight on, the wire in its alpha (a
/// picket across each diagonal, anti-aliased, about 13% of it) and grey:
/// [`TUBE_SHADE`] of the wire's colour, as a round wire's matte shading
/// averages out across it. What a road's
/// chain link shows past its wire ([`crate::building::Haze::pattern`]). Made once.
pub(super) fn diamonds() -> std::sync::Arc<axcenity_assets::Image> {
    static PICTURE: std::sync::OnceLock<std::sync::Arc<axcenity_assets::Image>> =
        std::sync::OnceLock::new();
    PICTURE
        .get_or_init(|| {
            const SIZE: u32 = 128;
            // TUBE_SHADE in sRGB, as a colour picture is read.
            let grey = (1.055 * TUBE_SHADE.powf(1.0 / 2.4) - 0.055) * 255.0;
            let grey = grey.round() as u8;
            // The wire's width in pixels: 3.4 mm of a 72 mm diamond.
            let wire = WIRE_RADIUS * 2.0 / DIAMOND * SIZE as f32;
            let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
            for y in 0..SIZE {
                for x in 0..SIZE {
                    let (u, v) = (
                        (x as f32 + 0.5) / SIZE as f32,
                        (y as f32 + 0.5) / SIZE as f32,
                    );
                    // Distance in pixels to the nearer diagonal (both
                    // wrap, so copies join).
                    let across =
                        |d: f32| (d - d.round()).abs() * SIZE as f32 / std::f32::consts::SQRT_2;
                    let near = across(u + v).min(across(u - v));
                    let alpha = (wire / 2.0 + 0.5 - near).clamp(0.0, 1.0);
                    rgba.extend([grey, grey, grey, (alpha * 255.0).round() as u8]);
                }
            }
            std::sync::Arc::new(axcenity_assets::Image::new(SIZE, SIZE, rgba))
        })
        .clone()
}

/// The middle lines of the fabric's pickets (see [`fabric`]), each
/// (round its bends, straight between them): a picket half a picket's
/// spacing in from each end, an even count so bays side by side weave
/// on into each other.
fn pickets(
    from: f32,
    to: f32,
    bottom: f32,
    top: f32,
    slope: f32,
    bends: &[f32],
) -> Vec<(Vec<Vec3>, Vec<Vec3>)> {
    let length = (to - from).max(DIAMOND);
    let count = ((length / DIAMOND).round() as usize * 2).max(2);
    let spacing = length / count as f32;
    // Whole half diamonds up, a little taller or shorter to fit.
    let tall = (top - bottom).max(DIAMOND / 2.0);
    let halves = ((tall / (DIAMOND / 2.0)).round() as usize).max(1);
    let pitch = tall * 2.0 / halves as f32;
    let reach = spacing / 2.0 + OVERLAP;
    // The bends' tips: at the foot, then every half turn.
    let tip = |j: usize| FRAC_PI_2 + PI * j as f32;
    (0..count)
        .map(|k| {
            let middle = from + spacing * (k as f32 + 0.5);
            // Every other picket half a turn on, so each one's bends meet
            // its neighbours'.
            let turned = if k % 2 == 0 { 1.0 } else { -1.0 };
            let point = |angle: f32| {
                let x = middle + turned * reach * zigzag(angle);
                // Past its first or last bend it rounds its neighbour's
                // end, climbing less (and so clear of the neighbour's
                // next run).
                let ends = PI * halves as f32;
                let rise = (angle - FRAC_PI_2).clamp(0.0, ends);
                let past = angle - FRAC_PI_2 - rise;
                let y = bottom + (rise + past * 0.3) / TAU * pitch;
                let z = turned * DEPTH * crossing(angle);
                Vec3::new(x, y + slope * x, z)
            };
            let mut bent = vec![point(tip(0) - CURL)];
            let mut straight = vec![point(tip(0) - CURL)];
            for j in 0..=halves {
                bent.extend(
                    bends
                        .iter()
                        .map(|offset| tip(j) + offset)
                        .filter(|&angle| (tip(0) - CURL..=tip(halves) + CURL).contains(&angle))
                        .map(point),
                );
                straight.push(point(tip(j)));
            }
            bent.push(point(tip(halves) + CURL));
            straight.push(point(tip(halves) + CURL));
            (bent, straight)
        })
        .collect()
}

/// Across a picket at turn `angle`, from -1 to 1: straight between its
/// bends, round at them.
fn zigzag(angle: f32) -> f32 {
    (ROUNDED * angle.sin()).asin() / ROUNDED.asin()
}

/// In front of the fabric's middle (1) or behind it (-1) at turn
/// `angle`: a picket crosses over at each bend, round its neighbour.
fn crossing(angle: f32) -> f32 {
    let c = angle.cos();
    c / (c * c + FLIP * FLIP).sqrt() * (1.0 + FLIP * FLIP).sqrt()
}

/// A tie's wire: from its hook on the fabric round the pipe and back,
/// drifting along the pipe as it goes so it clears itself.
fn tie_points(tie: &Tie) -> Vec<Vec3> {
    let axis = tie.axis.normalize_or_zero();
    let out = tie.hook - tie.center;
    let u = (out - axis * out.dot(axis)).normalize_or(Vec3::Y);
    let v = axis.cross(u);
    let drift = 6.0 * MM;
    let mut points = vec![tie.hook - axis * drift * 0.5];
    let steps = 7;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let angle = 0.35 + t * (TAU - 0.7);
        points.push(
            tie.center
                + (u * angle.cos() + v * angle.sin()) * tie.radius
                + axis * drift * (t - 0.5),
        );
    }
    points.push(tie.hook + axis * drift * 0.5);
    points
}

/// A round tube `radius` round through `points`, `sides` round, each
/// corner's normal straight out from its middle (as the renderer's far
/// wires need), added to `body`.
pub(super) fn tube(body: &mut Body, points: &[Vec3], radius: f32, sides: usize) {
    if points.len() < 2 {
        return;
    }
    let first = body.positions.len() as u32;
    // Each ring's frame carried along from the last, so the tube doesn't
    // twist.
    let along = |i: usize| {
        let before = points[i.saturating_sub(1)];
        let after = points[(i + 1).min(points.len() - 1)];
        (after - before).normalize_or(Vec3::X)
    };
    let mut normal = along(0).any_orthonormal_vector();
    let mut length = 0.0;
    for (i, &p) in points.iter().enumerate() {
        let t = along(i);
        normal = (normal - t * normal.dot(t)).normalize_or(t.any_orthonormal_vector());
        let binormal = t.cross(normal);
        if i > 0 {
            length += p.distance(points[i - 1]);
        }
        for j in 0..sides {
            let angle = j as f32 / sides as f32 * TAU;
            let out = normal * angle.cos() + binormal * angle.sin();
            body.positions.push((p + out * radius).into());
            body.normals.push(out.into());
            body.uvs
                .push([j as f32 / sides as f32, length / (DIAMOND * 2.0)]);
        }
    }
    let sides = sides as u32;
    for i in 0..points.len() as u32 - 1 {
        for j in 0..sides {
            let at = |i: u32, j: u32| first + i * sides + j % sides;
            body.indices.extend([
                at(i, j),
                at(i, j + 1),
                at(i + 1, j),
                at(i, j + 1),
                at(i + 1, j + 1),
                at(i + 1, j),
            ]);
        }
    }
}

/// `body` mirrored front to back, still facing out.
pub(super) fn mirrored(mut body: Body) -> Body {
    let flip = |p: &mut [f32; 3]| p[2] = -p[2];
    body.positions.iter_mut().for_each(flip);
    body.normals.iter_mut().for_each(flip);
    body.pieces.iter_mut().flatten().for_each(flip);
    for triangle in body.indices.chunks_exact_mut(3) {
        triangle.swap(1, 2);
    }
    body
}

/// The middle of `body`'s box.
pub(super) fn middle_of(body: &Body) -> Vec3 {
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    (low + high) / 2.0
}

/// `body` moved by `-middle` (its near copy's box's middle, so the two
/// stay in step), as a model's is round its middle.
pub(super) fn moved_back(mut body: Body, middle: Vec3) -> Body {
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - middle).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    body
}

/// A round pipe `radius` round, `length` long along Z, round its middle.
pub(super) fn pipe(radius: f32, length: f32) -> Body {
    // Stood up, then laid along Z (a turn about X: Y to Z, Z to -Y).
    let mut body = round_stack(&[(radius, 0.0), (radius, length)]);
    let lay = |p: &mut [f32; 3]| *p = [p[0], -p[2], p[1]];
    body.positions.iter_mut().for_each(lay);
    body.normals.iter_mut().for_each(lay);
    body.pieces.iter_mut().flatten().for_each(lay);
    body
}

/// A round solid of rings stacked up, each (radius, height) from its
/// foot; a ring of no size is a point. Its sides are shaded smooth round
/// it (each ring to the next its own band), its ends flat. Its texture
/// runs up it.
pub(super) fn round_stack(section: &[(f32, f32)]) -> Body {
    let mut body = Body::default();
    let at = |i: usize, (r, y): (f32, f32)| {
        let t = i as f32 / ROUND as f32 * TAU;
        Vec3::new(t.cos() * r, y, -t.sin() * r)
    };
    let uv = |p: Vec3| [(p.x + p.z) / TILE, p.y / TILE];
    for w in section.windows(2) {
        let (low, high) = (w[0], w[1]);
        let (rise, grow) = (high.1 - low.1, high.0 - low.0);
        let first = body.positions.len() as u32;
        for i in 0..=ROUND {
            let t = i as f32 / ROUND as f32 * TAU;
            let out = Vec3::new(t.cos(), 0.0, -t.sin());
            let normal = (out * rise - Vec3::Y * grow).normalize_or(Vec3::Y);
            for ring in [low, high] {
                let p = at(i, ring);
                body.positions.push(p.into());
                body.normals.push(normal.into());
                body.uvs.push(uv(p));
            }
        }
        for i in 0..ROUND as u32 {
            let (l, h) = (first + i * 2, first + i * 2 + 1);
            let (nl, nh) = (l + 2, h + 2);
            if low.0 > 1e-6 {
                body.indices.extend([l, nl, nh]);
            }
            if high.0 > 1e-6 {
                body.indices.extend([l, nh, h]);
            }
        }
        let mut piece: Vec<[f32; 3]> = (0..ROUND).map(|i| at(i, low).into()).collect();
        piece.extend((0..ROUND).map(|i| <[f32; 3]>::from(at(i, high))));
        body.pieces.push(piece);
    }
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    if let Some(&last) = section.last().filter(|s| s.0 > 1e-6) {
        for i in 1..ROUND - 1 {
            triangle(&mut body, [at(0, last), at(i, last), at(i + 1, last)], flat);
        }
    }
    if let Some(&first) = section.first().filter(|s| s.0 > 1e-6) {
        for i in 1..ROUND - 1 {
            triangle(
                &mut body,
                [at(0, first), at(i + 1, first), at(i, first)],
                flat,
            );
        }
    }
    centred(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The least distance between the segments `a` and `b`, by sampling.
    fn apart(a: &[Vec3], b: &[Vec3]) -> f32 {
        let along = |line: &[Vec3]| -> Vec<Vec3> {
            line.windows(2)
                .flat_map(|w| (0..12).map(move |i| w[0].lerp(w[1], i as f32 / 12.0)))
                .collect()
        };
        let (a, b) = (along(a), along(b));
        a.iter()
            .flat_map(|p| b.iter().map(move |q| p.distance(*q)))
            .fold(f32::MAX, f32::min)
    }

    #[test]
    fn pickets_hook_through_their_neighbours_without_passing_through_them() {
        // The yard fence's bends and the road fence's lighter ones, whose
        // chords cut each bend short.
        for bend in [&BEND[..], &LIGHT_BEND[..]] {
            let pickets = pickets(0.0, 0.5, 0.0, 0.4, 0.0, bend);
            assert_eq!(pickets.len() % 2, 0);
            for w in pickets.windows(2) {
                let gap = apart(&w[0].0, &w[1].0);
                // Each 3.4 mm wire clears the other, a hair at most between.
                assert!(
                    gap > WIRE_RADIUS * 1.8 && gap < WIRE_RADIUS * 4.0,
                    "{} bends: {} mm",
                    bend.len(),
                    gap / MM
                );
                // And reaches past the middle between them: they're hooked.
                let reach = |line: &[Vec3], f: fn(f32, f32) -> f32| {
                    line.iter().map(|p| p.x).fold(line[0].x, f)
                };
                assert!(reach(&w[0].0, f32::max) > reach(&w[1].0, f32::min));
            }
        }
    }

    #[test]
    fn a_roads_diamond_picture_covers_what_the_wire_does_and_joins_its_copies() {
        let picture = diamonds();
        let alpha: Vec<u8> = picture.rgba().iter().skip(3).step_by(4).copied().collect();
        // A 3.4 mm wire each way across a 72 mm diamond: about a seventh.
        let covered = alpha.iter().map(|&a| f32::from(a) / 255.0).sum::<f32>() / alpha.len() as f32;
        assert!((0.1..0.2).contains(&covered), "{covered}");
        // Wire at the corners and middle (where the diagonals cross), none
        // halfway along an edge's middle.
        let size = 128;
        let at = |x: usize, y: usize| alpha[y * size + x];
        assert!(at(0, 0) > 200 && at(64, 64) > 200 && at(127, 127) > 200);
        assert_eq!(at(64, 0), 0);
        assert!(std::sync::Arc::ptr_eq(&picture, &diamonds()), "made once");
    }

    #[test]
    fn the_diamonds_are_two_inches_and_the_wire_three_to_four_millimetres() {
        let (from, to) = (0.0, 3.0);
        let pickets = pickets(from, to, 0.0, 1.2, 0.0, &BEND);
        let spacing = (to - from) / pickets.len() as f32;
        // Two pickets to a diamond, 2 inches between parallel wires.
        let mesh = spacing * 2.0 / std::f32::consts::SQRT_2;
        assert!((mesh / MM - 50.8).abs() < 2.0, "{}", mesh / MM);
        let (low, high) = pickets[0]
            .1
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
        let bends = pickets[0].1.len() - 2;
        let pitch = (high - low) / (bends - 1) as f32 * 2.0;
        assert!((pitch / DIAMOND - 1.0).abs() < 0.1, "{}", pitch / MM);
        let across = WIRE_RADIUS * 2.0 / MM;
        assert!((3.0..=4.0).contains(&across), "{across}");
    }

    #[test]
    fn a_tube_faces_out_from_its_middle() {
        let mut body = Body::default();
        let points = [
            Vec3::ZERO,
            Vec3::new(0.1, 0.05, 0.0),
            Vec3::new(0.2, 0.0, 0.02),
        ];
        tube(&mut body, &points, 0.01, 3);
        for t in body.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(body.positions[i as usize]));
            let face = (b - a).cross(c - a);
            let normal = Vec3::from(body.normals[t[0] as usize]);
            assert!(face.dot(normal) > 0.0, "a triangle faces in");
        }
    }
}
