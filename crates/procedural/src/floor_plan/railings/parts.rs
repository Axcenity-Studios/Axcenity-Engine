//! The pieces of a railing at real sizes (1 unit is 0.35 m), as a porch or
//! deck railing is built: a cap rail on a sub-rail at the top, a bottom
//! rail held a hand's width off the floor, square balusters between them
//! with gaps a 100 mm ball can't pass, and posts with a base trim, a
//! collar and a bevelled cap. Every edge is eased (a little round, as
//! sanded wood is), the grain runs along each piece, and each piece's
//! tone and grain are a little different from the next one's.

use std::f32::consts::FRAC_PI_2;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;
use glam::DVec2;

use super::super::*;
use crate::building::{Swept, TexturePlace};

/// Units in a millimetre.
pub(super) const MM: f32 = 1.0 / 350.0;

/// The cap rail on top: 120 mm across and 32 mm thick, its top a little
/// crowned to shed rain.
const CAP: (f32, f32) = (120.0 * MM, 32.0 * MM);
/// The sub-rail under the cap that the balusters stand up into: 64 mm
/// across and 45 mm tall.
const SUB_RAIL: (f32, f32) = (64.0 * MM, 45.0 * MM);
/// How far a post's base trim stands out from its post.
const BASE_OUT: f32 = 18.0 * MM;
/// Half of a post's foot across, base trim and all: how far its middle
/// stands in from the edge of a step it stands on.
pub(super) const FOOT: f32 = super::POST / 2.0 + BASE_OUT;
/// How deep the top rail is, cap and sub-rail together, under its line.
pub(super) const TOP_DEPTH: f32 = CAP.1 + SUB_RAIL.1;
/// The bottom rail: a 2x4 laid flat (89 by 38 mm), its top crowned.
pub(super) const BOTTOM: (f32, f32) = (89.0 * MM, 38.0 * MM);
/// The gap under the bottom rail: 64 mm (building codes want under
/// 100 mm), so rain and leaves sweep out under it.
pub(super) const BOTTOM_GAP: f32 = 64.0 * MM;
/// The longest a bottom rail runs before a block holds it up off the
/// floor in the middle.
pub(super) const SUPPORTED: f32 = 5.0;
/// How far balusters reach into the rails over and under them, so no
/// sliver of light shows at their ends.
pub(super) const INTO_RAIL: f32 = 3.0 * MM;
/// How round an edge is eased.
const EASE: f64 = (3.0 * MM) as f64;
/// Corners of a rounded edge, from one side to the next.
const ARC: usize = 3;
/// Corners of a post's or baluster's eased (or round) corner: a round
/// section has four times this many sides.
const RING_ARC: usize = 6;
/// Bands meeting at less than about 40° are shaded smooth across.
const SMOOTH_COS: f32 = 0.766;
/// [`EASE`] in units, for sections.
const EASE_F: f32 = 3.0 * MM;
/// The units one copy of a texture covers, as the sweeps' default.
const TILE: f32 = 8.0;

/// The top rail's profile across its line (X to the right, Y up): the
/// line is the middle of the cap's top, the sub-rail hangs under the cap.
pub(super) fn top_rail_profile() -> Vec<DVec2> {
    let (c, t) = (f64::from(CAP.0) / 2.0, f64::from(CAP.1));
    let (s, h) = (f64::from(SUB_RAIL.0) / 2.0, f64::from(SUB_RAIL.1));
    let crown = f64::from(2.0 * MM);
    let edge = 2.0 * EASE;
    rounded(&[
        (DVec2::new(-s, -t - h), EASE),
        (DVec2::new(s, -t - h), EASE),
        (DVec2::new(s, -t), 0.0),
        (DVec2::new(c, -t), EASE),
        (DVec2::new(c, -crown), edge),
        (DVec2::new(0.0, 0.0), 0.0),
        (DVec2::new(-c, -crown), edge),
        (DVec2::new(-c, -t), EASE),
        (DVec2::new(-s, -t), 0.0),
    ])
}

/// The bottom rail's profile across its line: the line is the middle of
/// its underside.
pub(super) fn bottom_rail_profile() -> Vec<DVec2> {
    let (w, t) = (f64::from(BOTTOM.0) / 2.0, f64::from(BOTTOM.1));
    let crown = f64::from(2.0 * MM);
    rounded(&[
        (DVec2::new(-w, 0.0), EASE / 2.0),
        (DVec2::new(w, 0.0), EASE / 2.0),
        (DVec2::new(w, t - crown), 2.0 * EASE),
        (DVec2::new(0.0, t), 0.0),
        (DVec2::new(-w, t - crown), 2.0 * EASE),
    ])
}

/// `corners` (anticlockwise, each with how round it's eased) as an
/// outline, each corner with a radius cut round on an arc of [`ARC`]
/// stretches.
pub(super) fn rounded(corners: &[(DVec2, f64)]) -> Vec<DVec2> {
    let n = corners.len();
    let mut out = Vec::with_capacity(n * (ARC + 1));
    for i in 0..n {
        let (p, r) = corners[i];
        let before = corners[(i + n - 1) % n].0;
        let after = corners[(i + 1) % n].0;
        let (a, b) = ((before - p).normalize(), (after - p).normalize());
        let half = a.angle_to(b).abs() / 2.0;
        // How far along each side the arc starts: no more than half of
        // the shorter side.
        let reach = (r / half.tan())
            .min(before.distance(p) / 2.0)
            .min(after.distance(p) / 2.0);
        if r <= 0.0 || half < 1e-3 || reach < 1e-6 {
            out.push(p);
            continue;
        }
        let (from, to) = (p + a * reach, p + b * reach);
        // The arc's middle is out along the corner's bisector.
        let radius = reach * half.tan();
        let middle = p + (a + b).normalize() * (radius / half.sin());
        let (start, end) = (from - middle, to - middle);
        let turn = start.angle_to(end);
        for k in 0..=ARC {
            let t = k as f64 / ARC as f64;
            out.push(middle + DVec2::from_angle(turn * t).rotate(start));
        }
    }
    out
}

/// A rounded square `half` across each way from its middle, its corners
/// eased by `ease`: its points anticlockwise seen from above (X, Z), each
/// with the way it faces out.
fn ring(half: f32, ease: f32) -> Vec<(Vec2, Vec2)> {
    // Eased as far as `half`, it's round.
    let ease = ease.min(half);
    let inner = half - ease;
    let mut out = Vec::with_capacity(4 * (RING_ARC + 1));
    for corner in 0..4 {
        let start = corner as f32 * FRAC_PI_2;
        // The corners at (+,+), (-,+), (-,-), (+,-) going round, each arc
        // a quarter turn from facing +X (or +Z, ...) to the next side.
        let middle = Vec2::from_angle(start + std::f32::consts::FRAC_PI_4) * inner * 2f32.sqrt();
        for k in 0..=RING_ARC {
            let a = start + FRAC_PI_2 * k as f32 / RING_ARC as f32;
            let facing = Vec2::from_angle(a);
            out.push((middle + facing * ease, facing));
        }
    }
    out
}

/// A square post standing on `0` (its foot) with its top at `top`, as a
/// list of (half across, height, how round its corners are) from foot
/// to top: a base trim, the post, a collar under its cap and a cap
/// bevelled up to a low point.
pub(super) fn post_section(half: f32, top: f32) -> Vec<(f32, f32, f32)> {
    let base = (half + BASE_OUT, (90.0 * MM).min(top * 0.2));
    let collar = half + 9.0 * MM;
    let cap = half + 21.0 * MM;
    let cap_from = top - 75.0 * MM;
    vec![
        (base.0, 0.0, EASE_F),
        (base.0, base.1, EASE_F),
        (half, base.1 + 12.0 * MM, EASE_F),
        (half, cap_from - 30.0 * MM, EASE_F),
        (collar, cap_from - 18.0 * MM, EASE_F),
        (collar, cap_from, EASE_F),
        (cap, cap_from, EASE_F),
        (cap, cap_from + 28.0 * MM, EASE_F),
        (half * 0.45, top, EASE_F),
    ]
}

/// The body of an upright solid standing on its foot at the origin, its
/// `section` (half across, height, how round, from foot to top; see
/// [`post_section`]): each step of its section a band of its own (sharp
/// where the section turns, round at the eased corners), closed top and
/// bottom. Its texture runs U up it and V round it, as a sweep's runs
/// along and round its path.
pub(super) fn upright_body(section: &[(f32, f32, f32)]) -> Body {
    let mut body = Body::default();
    let push = |body: &mut Body, p: Vec3, n: Vec3, uv: Vec2| {
        body.indices.push(body.positions.len() as u32);
        body.positions.push(p.into());
        body.normals.push(n.into());
        body.uvs.push((uv / TILE).into());
    };
    let rings: Vec<Vec<(Vec2, Vec2)>> = section
        .iter()
        .map(|&(h, _, ease)| ring(h, ease.min(h)))
        .collect();
    // Each point's way round the ring, for its V.
    let round = |ring: &[(Vec2, Vec2)]| {
        let mut along = vec![0.0];
        for w in ring.windows(2) {
            along.push(along.last().copied().unwrap_or(0.0) + w[0].0.distance(w[1].0));
        }
        along
    };
    // How each band leans: facing out (x) and up or down (y).
    let leans: Vec<Vec2> = section
        .windows(2)
        .map(|w| Vec2::new(w[1].1 - w[0].1, -(w[1].0 - w[0].0)).normalize_or_zero())
        .collect();
    // Where two bands meet at a gentle bend (a turned curve), shaded
    // smooth across it; at a sharp one (a step, a cap's edge), sharp.
    let smooth = |a: Vec2, b: Vec2| {
        if a.dot(b) > SMOOTH_COS {
            (a + b).normalize_or_zero()
        } else {
            a
        }
    };
    for k in 0..section.len() - 1 {
        let ((_, y0, _), (_, y1, _)) = (section[k], section[k + 1]);
        let (low, high) = (&rings[k], &rings[k + 1]);
        let lean = leans[k];
        let lean0 = k.checked_sub(1).map_or(lean, |b| smooth(lean, leans[b]));
        let lean1 = leans.get(k + 1).map_or(lean, |&a| smooth(lean, a));
        let (round0, round1) = (round(low), round(high));
        let m = low.len();
        for j in 0..m {
            let j1 = (j + 1) % m;
            let corner =
                |ring: &[(Vec2, Vec2)], i: usize, y: f32| Vec3::new(ring[i].0.x, y, ring[i].0.y);
            let normal = |i: usize, lean: Vec2| {
                let f = low[i].1;
                Vec3::new(f.x * lean.x, lean.y, f.y * lean.x).normalize_or_zero()
            };
            // The seam's last point carries on round, not back to 0.
            let v = |along: &[f32], i: usize, wraps: bool| {
                if wraps && i == 0 {
                    along[m - 1] + low[m - 1].0.distance(low[0].0)
                } else {
                    along[i]
                }
            };
            let wraps = j1 == 0;
            let quad = [
                (
                    corner(low, j, y0),
                    normal(j, lean0),
                    Vec2::new(y0, v(&round0, j, false)),
                ),
                (
                    corner(high, j, y1),
                    normal(j, lean1),
                    Vec2::new(y1, v(&round1, j, false)),
                ),
                (
                    corner(high, j1, y1),
                    normal(j1, lean1),
                    Vec2::new(y1, v(&round1, j1, wraps)),
                ),
                (
                    corner(low, j1, y0),
                    normal(j1, lean0),
                    Vec2::new(y0, v(&round0, j1, wraps)),
                ),
            ];
            // Anticlockwise seen from outside: up the band, then round.
            for t in [[0, 1, 2], [0, 2, 3]] {
                for i in t {
                    push(&mut body, quad[i].0, quad[i].1, quad[i].2);
                }
            }
        }
    }
    // The top and the foot, flat.
    for (ring, y, up) in [
        (&rings[rings.len() - 1], section[section.len() - 1].1, true),
        (&rings[0], 0.0, false),
    ] {
        let n = if up { Vec3::Y } else { Vec3::NEG_Y };
        let middle = Vec3::new(0.0, y, 0.0);
        for j in 0..ring.len() {
            let a = Vec3::new(ring[j].0.x, y, ring[j].0.y);
            let b = ring[(j + 1) % ring.len()].0;
            let b = Vec3::new(b.x, y, b.y);
            let uv = |p: Vec3| Vec2::new(p.x, p.z);
            let corners = if up { [middle, b, a] } else { [middle, a, b] };
            for p in corners {
                push(&mut body, p, n, uv(p));
            }
        }
    }
    // Collision: each band of the section as a hull of its two rings.
    for k in 0..section.len() - 1 {
        let mut piece = Vec::new();
        for (ring, y) in [(&rings[k], section[k].1), (&rings[k + 1], section[k + 1].1)] {
            piece.extend(ring.iter().map(|(p, _)| [p.x, y, p.y]));
        }
        body.pieces.push(piece);
    }
    body
}

/// An upright solid of `section` (see [`upright_body`]) drawn in
/// `material`, `color` and `variant`: its look, with its body round its
/// box's middle, that middle (from its foot) and its size.
pub(super) fn upright_solid(
    section: &[(f32, f32, f32)],
    material: Material,
    color: Color3,
    variant: Option<String>,
) -> (Look, Vec3, Vec3) {
    let mut body = upright_body(section);
    // Round the middle of its box, as a MeshPart's model is.
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let middle = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - middle).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    let mut swept = Swept {
        body,
        path: vec![
            Vec3::new(0.0, low.y - middle.y, 0.0),
            Vec3::new(0.0, high.y - middle.y, 0.0),
        ],
        closed: false,
        material,
        color,
        variant,
        transparency: 0.0,
        wire: None,
        dull: false,
    };
    // A material file's grain runs up its maps (V), but this body lays V
    // round it: turn them to run up it (as `sweeps::swept` does a rail's).
    if swept.variant.is_some() {
        for uv in &mut swept.body.uvs {
            *uv = [uv[1], -uv[0]];
        }
    }
    grain_along(&mut swept);
    (
        Look::Swept(Arc::new(swept)),
        middle,
        (high - low).max(Vec3::splat(0.01)),
    )
}

/// A post of `section` (from its foot up: see [`upright_body`])
/// standing at `at` on `foot`, drawn as `look` says, square to `facing`
/// on the plan: a solid when `look` is a plain part, else a box.
pub(super) fn post(
    at: Vec2,
    foot: f32,
    section: &[(f32, f32, f32)],
    facing: Vec2,
    look: &Look,
) -> Block {
    let rotation = turn(facing.try_normalize().unwrap_or(Vec2::X));
    let tall = section.last().map_or(0.0, |s| s.1).max(0.05);
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        // As wide as the middle of its shaft.
        let half = section.get(section.len() / 2).map_or(0.1, |s| s.0);
        return Block {
            name: "Post",
            center: Vec3::new(at.x, foot + tall / 2.0, at.y),
            rotation,
            size: Vec3::new(half * 2.0, tall, half * 2.0),
            look: look.clone(),
        };
    };
    let (look, middle, size) =
        upright_solid(section, *material, tone(*color, at, 0), variant.clone());
    Block {
        name: "Post",
        center: Vec3::new(at.x, foot, at.y) + middle,
        rotation,
        size,
        look,
    }
}

/// A flat panel (a glass pane) through `corners` (a four-sided outline,
/// going round), `thick` thick square to it, drawn as `look`: a solid
/// with a flat face each side and an edge all round, or a box when
/// `look` isn't a plain part.
pub(super) fn panel(
    name: &'static str,
    corners: [Vec3; 4],
    thick: f32,
    look: &Look,
) -> Option<Block> {
    let Look::Part {
        material,
        color,
        transparency,
        variant,
        ..
    } = look
    else {
        return None;
    };
    let normal = (corners[1] - corners[0])
        .cross(corners[3] - corners[0])
        .try_normalize()?;
    let half = normal * thick / 2.0;
    let front: Vec<Vec3> = corners.iter().map(|&c| c + half).collect();
    let back: Vec<Vec3> = corners.iter().map(|&c| c - half).collect();
    let mut body = Body::default();
    let quad = |body: &mut Body, q: [Vec3; 4]| {
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or_zero();
        let (u, v) = (
            (q[1] - q[0]).normalize_or_zero(),
            n.cross((q[1] - q[0]).normalize_or_zero()),
        );
        for i in [0, 1, 2, 0, 2, 3] {
            let p = q[i];
            body.indices.push(body.positions.len() as u32);
            body.positions.push(p.into());
            body.normals.push(n.into());
            body.uvs
                .push([(p - q[0]).dot(u) / TILE, (p - q[0]).dot(v) / TILE]);
        }
    };
    quad(&mut body, [front[0], front[1], front[2], front[3]]);
    quad(&mut body, [back[3], back[2], back[1], back[0]]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        quad(&mut body, [back[i], back[j], front[j], front[i]]);
    }
    body.pieces
        .push(front.iter().chain(&back).map(|&p| p.into()).collect());
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let middle = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - middle).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    Some(Block {
        name,
        center: middle,
        rotation: Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: vec![corners[0] - middle, corners[1] - middle],
            closed: false,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: *transparency,
            wire: None,
            dull: false,
        })),
    })
}

/// `color` a little lighter or darker, warmer or cooler, for the piece at
/// `at` (`k` telling apart pieces in one place): no two boards from a
/// yard are quite the same.
pub(super) fn tone(color: Color3, at: Vec2, k: u32) -> Color3 {
    let mut hash = DefaultHasher::new();
    (at.x.to_bits(), at.y.to_bits(), k).hash(&mut hash);
    let bits = hash.finish();
    let unit = |shift: u32| ((bits >> shift) & 0xffff) as f32 / 65535.0 - 0.5;
    let light = 1.0 + unit(0) * 0.1;
    let warm = unit(16) * 0.04;
    let mix = |c: f32, w: f32| (c * light * (1.0 + w)).clamp(0.0, 1.0);
    Color3::new(mix(color.r, warm), mix(color.g, 0.0), mix(color.b, -warm))
}

/// Where the texture sits on the baluster at `at`: its grain shifted, so
/// no two show the same streaks.
pub(super) fn grain_shift(at: Vec2) -> TexturePlace {
    let mut hash = DefaultHasher::new();
    (at.x.to_bits(), at.y.to_bits()).hash(&mut hash);
    let bits = hash.finish();
    let unit = |shift: u32| ((bits >> shift) & 0xffff) as f32 / 65535.0;
    TexturePlace {
        degrees: 0.0,
        offset: Vec2::new(unit(0), unit(16)) * TILE,
    }
}

/// The built-in Wood's grain runs up its texture (V), but a sweep lays V
/// round its profile, so a rail would show its grain as rings. Turns its
/// texture to run along the rail, as the floor plan does for a material
/// file's (whose turn happens when the model is made).
pub(super) fn grain_along(swept: &mut Swept) {
    if swept.material == Material::Wood && swept.variant.is_none() {
        for uv in &mut swept.body.uvs {
            *uv = [uv[1], -uv[0]];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_mesh_edit::profile::signed_area;

    #[test]
    fn rail_profiles_are_closed_anticlockwise_and_their_real_size() {
        for (profile, (w, h)) in [
            (top_rail_profile(), (CAP.0, TOP_DEPTH)),
            (bottom_rail_profile(), BOTTOM),
        ] {
            assert!(signed_area(&profile) > 0.0);
            let (low, high) = profile.iter().fold(
                (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                |(l, h), &p| (l.min(p), h.max(p)),
            );
            let size = high - low;
            assert!((size.x as f32 - w).abs() < 1e-4, "{size:?}");
            assert!((size.y as f32 - h).abs() < 1e-4, "{size:?}");
        }
    }

    #[test]
    fn a_post_is_a_closed_solid_with_its_cap_wider_than_it() {
        let body = upright_body(&post_section(0.2, 3.3));
        assert!(body.volume() > 0.0, "{}", body.volume());
        let widest = |from: f32, to: f32| {
            body.positions
                .iter()
                .filter(|p| p[1] >= from && p[1] <= to)
                .map(|p| p[0].abs().max(p[2].abs()))
                .fold(0.0f32, f32::max)
        };
        // The cap and base trim stand out of the post; the post is 140 mm.
        assert!(
            (widest(0.28, 3.0) - 0.2).abs() < 1e-4,
            "{}",
            widest(0.28, 3.0)
        );
        assert!(widest(3.1, 3.17) > 0.25, "{}", widest(3.1, 3.17));
        assert!(widest(0.0, 0.1) > 0.24);
        // Its normals face out of it.
        let mut out = 0;
        for (p, n) in body.positions.iter().zip(&body.normals) {
            let side = Vec3::new(p[0], 0.0, p[2]);
            if Vec3::from(*n).dot(side) >= -1e-4 || side.length() < 1e-3 {
                out += 1;
            }
        }
        assert_eq!(out, body.positions.len());
    }
}
