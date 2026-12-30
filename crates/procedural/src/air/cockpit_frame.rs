//! The cockpit windows' frames, inside: round each window a reveal from
//! the skin in to the lining and a trim on the lining's face, so the
//! posts between the panes stand solid and the cut edges of the skin and
//! lining are covered; and the thick post between the two windscreen
//! panes in the middle. Metres, in the airliner's own space; distances
//! back are from the nose's tip, heights over BODY_Y.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::airliner::{BODY_Y, NOSE};
use super::airliner_skin::{angle_at, beside_middle, cockpit_outlines, skin_at, wound_to_normals};
use super::cabin_build::{lining_angle, lining_at};

/// How far each window's trim reaches out over the lining round it.
pub(super) const TRIM: f64 = 0.055;
/// How far the trim stands in off the lining (each window a little
/// more, so where two trims meet on a post they don't fight).
const TRIM_IN: f64 = 0.012;
/// The middle post's half width and how deep it reaches in.
pub(super) const MIDDLE_POST_HALF: f64 = 0.075;
const MIDDLE_POST_DEEP: f64 = 0.14;

/// The skin on `side` at (`d` back, `h` up).
fn on_skin(side: f64, d: f64, h: f64) -> DVec3 {
    let z = NOSE + d;
    skin_at(z, angle_at(z, BODY_Y + h, side))
}

/// The lining on `side` at (`d` back, `h` up), brought in by `more`.
fn on_lining(side: f64, d: f64, h: f64, more: f64) -> DVec3 {
    let z = NOSE + d;
    let a = lining_angle(z, BODY_Y + h);
    let a = if side > 0.0 {
        a
    } else {
        std::f64::consts::PI - a
    };
    lining_at(z, a, more)
}

/// The lining on `side` straight in from the skin at (`d` back, `h` up)
/// (at the same angle round, not the same height: near the roof the
/// lining at the same height lies far in), brought in by `more`.
fn in_from_skin(side: f64, d: f64, h: f64, more: f64) -> DVec3 {
    let z = NOSE + d;
    lining_at(z, angle_at(z, BODY_Y + h, side), more)
}

/// A flat four-cornered face added to `body`, facing the side `toward`
/// points (wound to match later).
fn face(body: &mut Body, p: [DVec3; 4], toward: DVec3) {
    let mut n = (p[1] - p[0]).cross(p[3] - p[0]);
    if n.length_squared() < 1e-14 {
        n = (p[2] - p[1]).cross(p[0] - p[1]);
    }
    let mut n = n.normalize_or_zero();
    if n.dot(toward) < 0.0 {
        n = -n;
    }
    let base = body.positions.len() as u32;
    for q in p {
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([q.z as f32, q.y as f32]);
    }
    body.indices
        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// The frames round the cockpit's windows on both sides: a reveal
/// from the skin straight in, and a trim from there out over the lining
/// past where the lining's hole is cut (at the window's heights).
pub(super) fn window_frames() -> Body {
    let mut body = Body::default();
    for side in [-1.0, 1.0] {
        for (k, outline) in cockpit_outlines(12).into_iter().enumerate() {
            let more = TRIM_IN + 0.003 * k as f64;
            let centre = outline
                .iter()
                .fold(DVec2::ZERO, |s, &(d, h)| s + DVec2::new(d, h))
                / outline.len() as f64;
            let middle = on_lining(side, centre.x, centre.y, 0.0);
            let n = outline.len();
            // Each point's way out of the window, across its outline.
            let out: Vec<DVec2> = (0..n)
                .map(|i| {
                    let (a, b) = (outline[(i + n - 1) % n], outline[(i + 1) % n]);
                    let along = DVec2::new(b.0 - a.0, b.1 - a.1).normalize_or_zero();
                    let mut o = DVec2::new(-along.y, along.x);
                    let here = DVec2::new(outline[i].0, outline[i].1);
                    if o.dot(here - centre) < 0.0 {
                        o = -o;
                    }
                    o
                })
                .collect();
            let at = |i: usize| {
                let (d, h) = outline[i % n];
                let o = out[i % n] * TRIM;
                // The reveal runs straight in from the skin; the trim
                // from there over the lining past the hole's edge.
                let skin = on_skin(side, d, h);
                let lip = in_from_skin(side, d, h, more);
                (
                    skin + (lip - skin).normalize_or_zero() * 0.003,
                    lip,
                    on_lining(side, d + o.x, h + o.y, more),
                    on_lining(side, d + o.x, h + o.y, 0.0),
                )
            };
            for i in 0..n {
                let (s0, l0, t0, e0) = at(i);
                let (s1, l1, t1, e1) = at(i + 1);
                let inward = middle - l0;
                // The reveal faces into the window; the trim and its
                // edge face into the cockpit.
                let into_cockpit = DVec3::new(-l0.x, 0.0, 0.0).normalize_or_zero()
                    + DVec3::Y * -0.2 * (l0.y - BODY_Y).signum();
                face(&mut body, [s0, s1, l1, l0], inward);
                face(&mut body, [l0, l1, t1, t0], into_cockpit);
                face(&mut body, [t0, t1, e1, e0], -inward);
            }
        }
    }
    shapes_add_middle_post(&mut body);
    wound_to_normals(body)
}

/// The thick post between the two windscreen panes, from the glareshield
/// to over the panes' tops: its face just inside the skin, reaching in.
fn shapes_add_middle_post(body: &mut Body) {
    let (low, high) = (0.47, 1.05);
    let rows = 10;
    let section = |h: f64| {
        let y = BODY_Y + h;
        // The skin at the post's edges is further back than at the
        // middle, so its face lies behind the skin all the way across.
        let edge = NOSE + beside_middle(1.0, h.clamp(0.53, 1.0), MIDDLE_POST_HALF) + 0.01;
        let deep = edge + MIDDLE_POST_DEEP;
        [
            DVec3::new(-MIDDLE_POST_HALF, y, edge),
            DVec3::new(MIDDLE_POST_HALF, y, edge),
            DVec3::new(MIDDLE_POST_HALF, y, deep),
            DVec3::new(-MIDDLE_POST_HALF, y, deep),
        ]
    };
    let sections: Vec<[DVec3; 4]> = (0..=rows)
        .map(|k| section(low + (high - low) * k as f64 / rows as f64))
        .collect();
    for pair in sections.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let middle = (a.iter().copied().sum::<DVec3>()) / 4.0;
        for e in 0..4 {
            let f = (e + 1) % 4;
            let out = (a[e] + a[f]) / 2.0 - middle;
            face(body, [a[e], a[f], b[f], b[e]], out);
        }
    }
    let (first, last) = (sections[0], sections[rows]);
    face(body, first, -DVec3::Y);
    face(body, last, DVec3::Y);
}
