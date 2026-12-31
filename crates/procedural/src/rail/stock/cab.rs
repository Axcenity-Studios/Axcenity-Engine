//! A regional cab's front round its windscreens: the face itself, open
//! where each windscreen is; the glass set back in its black rubber, a
//! reveal round it; the cab behind (lined, with its desk, the driver's
//! seat and the sun blinds); the wipers parked on the glass; the lamps
//! (a bright reflector cup, a bulb that glows when lit and a domed lens
//! over it, each); the gangway door's own panel with its handle and lock;
//! and the seams where the yellow cab moulding meets the body and its
//! lower valance.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::{BODY_LENGTH, CAB, CAB_WRAP, CANT_RAIL, SOLE, WAIST, face_at, face_normal};
use crate::street_kit::{Part, m, shapes, stencil};

/// A windscreen's inner and outer edges across, and its bottom and top.
pub(super) const SCREEN_IN: f64 = 0.74;
pub(super) const SCREEN_OUT: f64 = 1.12;
pub(super) const SCREEN_LOW: f64 = 1.74;
pub(super) const SCREEN_HIGH: f64 = 2.86;
/// How far the glass is set back into the face, metres.
const SET_BACK: f64 = 0.04;
/// The cab's back wall (the saloon's end), metres along from the middle.
pub(super) const CAB_BACK: f64 = BODY_LENGTH / 2.0 - 1.5;
/// The cab's floor and ceiling, and its lining's inner sides.
const CAB_FLOOR: f64 = 1.15;
const CAB_CEILING: f64 = 3.08;
const CAB_SIDE: f64 = 1.2;

const GLASS: Color3 = Color3::new(0.32, 0.38, 0.4);
const LINING: Color3 = Color3::new(0.12, 0.125, 0.13);
const DESK: Color3 = Color3::new(0.05, 0.05, 0.055);
const SEAT: Color3 = Color3::new(0.08, 0.1, 0.15);
const BLIND: Color3 = Color3::new(0.06, 0.06, 0.07);
const DESK_TOP: Color3 = Color3::new(0.24, 0.25, 0.26);
const SCREEN_GLOW: Color3 = Color3::new(0.012, 0.035, 0.05);
const RECESS: Color3 = Color3::new(0.05, 0.05, 0.05);
const CHROME: Color3 = Color3::new(0.78, 0.78, 0.76);
const SEAM: Color3 = Color3::new(0.08, 0.07, 0.04);
const LAMP_GLASS: Color3 = Color3::new(0.9, 0.9, 0.86);
const TAIL_GLASS: Color3 = Color3::new(0.6, 0.06, 0.04);
const LIT: Color3 = Color3::new(1.0, 0.97, 0.88);
const TAIL_LIT: Color3 = Color3::new(1.0, 0.06, 0.03);
const BULB: Color3 = Color3::new(0.5, 0.5, 0.48);

/// A point on the face `z` across and `y` up, `proud` metres off it
/// along its normal, in units.
fn on(z: f64, y: f64, proud: f64) -> DVec3 {
    (DVec3::new(face_at(y), y, z) + face_normal(y) * proud) / 0.35
}

/// Pushes the point `p` (units) facing `normal`, its texture place `uv`.
fn vertex(body: &mut Body, p: DVec3, normal: DVec3, uv: DVec2) -> u32 {
    body.positions.push(p.as_vec3().to_array());
    body.normals.push(normal.as_vec3().to_array());
    body.uvs.push(uv.as_vec2().to_array());
    (body.positions.len() - 1) as u32
}

/// A triangle of `body`'s points, wound to face `toward`.
fn wind(body: &mut Body, t: [u32; 3], toward: DVec3) {
    let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
    if (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).dot(toward) >= 0.0 {
        body.indices.extend(t);
    } else {
        body.indices.extend([t[0], t[2], t[1]]);
    }
}

/// A flat quad through `corners` (units, in order round it), facing
/// `normal`.
fn quad(body: &mut Body, corners: [DVec3; 4], normal: DVec3) {
    let k = corners.map(|p| vertex(body, p, normal, DVec2::new(p.z, p.y) * 0.35));
    wind(body, [k[0], k[1], k[2]], normal);
    wind(body, [k[0], k[2], k[3]], normal);
}

/// The face's points (across, up) on the face itself, facing out.
fn face_vertex(body: &mut Body, p: DVec2, normal: DVec3) -> u32 {
    vertex(body, on(p.x, p.y, 0.0), normal, p)
}

/// The cuts across the face at a windscreen's edges that lie inside a
/// face `w` metres either side of its middle, from -`w` to `w`.
fn across(w: f64, inside: f64) -> Vec<f64> {
    let mut cuts = vec![-w];
    cuts.extend(
        [-SCREEN_OUT, -SCREEN_IN, SCREEN_IN, SCREEN_OUT]
            .into_iter()
            .filter(|c| c.abs() < inside - 0.005),
    );
    cuts.push(w);
    cuts
}

/// The cab's face inside its rounded rim, open at the windscreens.
/// `chain` is the rim (metres across and up, on the face) from the
/// bottom middle up the +Z side to the top middle; the face is mirrored
/// across. Between its foot and its cant rail it's strips across, cut at
/// the windscreens' edges; its foot and its domed top are each a fan.
pub(super) fn face(chain: &[DVec2]) -> Body {
    let mut body = Body::default();
    let (Some(low), Some(high)) = (
        chain.iter().position(|p| p.y > SOLE + 0.2),
        chain.iter().rposition(|p| p.y < CANT_RAIL - 0.1),
    ) else {
        return body;
    };
    let Some(&top) = chain.last() else {
        return body;
    };
    let side = &chain[low..=high];
    // The rim's half width at height `y` along its upright stretch.
    let w = |y: f64| {
        let k = side
            .windows(2)
            .position(|p| y <= p[1].y)
            .unwrap_or(side.len() - 2);
        let (a, b) = (side[k], side[k + 1]);
        a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y).max(1e-9)).clamp(0.0, 1.0)
    };
    let mut levels: Vec<f64> = side.iter().map(|p| p.y).collect();
    levels.extend([WAIST, SCREEN_LOW, SCREEN_HIGH]);
    levels.retain(|&y| y >= side[0].y && y <= side[side.len() - 1].y);
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    for pair in levels.windows(2) {
        let (ya, yb) = (pair[0], pair[1]);
        let normal = face_normal((ya + yb) / 2.0);
        let inside = w(ya).min(w(yb));
        let (ca, cb) = (across(w(ya), inside), across(w(yb), inside));
        let in_screens = (ya + yb) / 2.0 > SCREEN_LOW && (ya + yb) / 2.0 < SCREEN_HIGH;
        for k in 0..ca.len() - 1 {
            let middle = ((ca[k] + ca[k + 1]) / 2.0).abs();
            if in_screens && middle > SCREEN_IN && middle < SCREEN_OUT {
                continue;
            }
            let p = [
                DVec2::new(ca[k], ya),
                DVec2::new(ca[k + 1], ya),
                DVec2::new(cb[k + 1], yb),
                DVec2::new(cb[k], yb),
            ]
            .map(|p| face_vertex(&mut body, p, normal));
            wind(&mut body, [p[0], p[1], p[2]], normal);
            wind(&mut body, [p[0], p[2], p[3]], normal);
        }
    }
    let mirror = |p: DVec2| DVec2::new(-p.x, p.y);
    let mut fan = |centre: DVec2, ring: Vec<DVec2>| {
        let normal = face_normal(centre.y);
        let c = face_vertex(&mut body, centre, normal);
        let ring: Vec<u32> = ring
            .iter()
            .map(|&p| face_vertex(&mut body, p, normal))
            .collect();
        for k in 0..ring.len() {
            wind(&mut body, [c, ring[k], ring[(k + 1) % ring.len()]], normal);
        }
    };
    // The foot: up the +Z side, back across at the strips' bottom, down
    // the -Z side.
    let bottom = side[0].y;
    let mut ring: Vec<DVec2> = chain[..=low].to_vec();
    let cuts = across(w(bottom), w(bottom));
    ring.extend(
        cuts[1..cuts.len() - 1]
            .iter()
            .rev()
            .map(|&z| DVec2::new(z, bottom)),
    );
    ring.extend(chain[1..=low].iter().rev().map(|&p| mirror(p)));
    fan(DVec2::new(0.0, (chain[0].y + bottom) / 2.0), ring);
    // The domed top: up the +Z side to the middle, down the -Z side, back
    // across at the strips' top.
    let roof = side[side.len() - 1].y;
    let mut ring: Vec<DVec2> = chain[high..].to_vec();
    ring.extend(
        chain[high..chain.len() - 1]
            .iter()
            .rev()
            .map(|&p| mirror(p)),
    );
    let cuts = across(w(roof), w(roof));
    ring.extend(cuts[1..cuts.len() - 1].iter().map(|&z| DVec2::new(z, roof)));
    fan(DVec2::new(0.0, roof + 0.3 * (top.y - roof)), ring);
    body
}

/// Each windscreen's opening as (across from, across to, bottom, top).
fn screens() -> [(f64, f64, f64, f64); 2] {
    [-1.0, 1.0].map(|s: f64| {
        let (a, b) = (s * SCREEN_IN, s * SCREEN_OUT);
        (a.min(b), a.max(b), SCREEN_LOW, SCREEN_HIGH)
    })
}

/// Heights from `y0` to `y1` split at the face's bend.
fn spans(y0: f64, y1: f64) -> Vec<(f64, f64)> {
    if y0 < WAIST && WAIST < y1 {
        vec![(y0, WAIST), (WAIST, y1)]
    } else {
        vec![(y0, y1)]
    }
}

/// The reveal round each windscreen's opening, from the face back to
/// its glass and a little past (for the cab's yellow moulding).
pub(super) fn reveals() -> Body {
    let mut body = Body::default();
    let deep = SET_BACK + 0.01;
    for (z0, z1, y0, y1) in screens() {
        // Its bottom and top, facing up and down into the opening.
        for (y, up) in [(y0, 1.0), (y1, -1.0)] {
            let normal = DVec3::new(0.0, up, 0.0);
            quad(
                &mut body,
                [
                    on(z0, y, 0.0),
                    on(z1, y, 0.0),
                    on(z1, y, -deep),
                    on(z0, y, -deep),
                ],
                normal,
            );
        }
        // Its sides, facing across into it.
        for (z, inward) in [(z0, 1.0), (z1, -1.0)] {
            for (ya, yb) in spans(y0, y1) {
                let normal = DVec3::new(0.0, 0.0, inward);
                quad(
                    &mut body,
                    [
                        on(z, ya, 0.0),
                        on(z, yb, 0.0),
                        on(z, yb, -deep),
                        on(z, ya, -deep),
                    ],
                    normal,
                );
            }
        }
    }
    body
}

/// A block on the face from `z.0` to `z.1` across and `y.0` to `y.1` up,
/// from `back` to `front` metres off it, split where the face bends.
fn block(body: &mut Body, z: (f64, f64), y: (f64, f64), back: f64, front: f64) {
    for (ya, yb) in spans(y.0, y.1) {
        let (xa, xb) = (face_at(ya), face_at(yb));
        let up = DVec3::new(xb - xa, yb - ya, 0.0).normalize();
        let out = DVec3::new(up.y, -up.x, 0.0);
        let middle = DVec3::new((xa + xb) / 2.0, (ya + yb) / 2.0, (z.0 + z.1) / 2.0)
            + out * (back + front) / 2.0;
        let tall = ((xb - xa).powi(2) + (yb - ya).powi(2)).sqrt();
        shapes::add(
            body,
            shapes::bevel_box(
                middle / 0.35,
                [DVec3::Z, up, out],
                [m((z.1 - z.0) / 2.0), m(tall / 2.0), m((front - back) / 2.0)],
                m(0.004),
                false,
            ),
        );
    }
}

/// Each windscreen's black rubber: a band round its opening on the face,
/// and a lip round the glass inside it.
pub(super) fn rubbers(body: &mut Body) {
    let (band, lip) = (0.045, 0.018);
    for (z0, z1, y0, y1) in screens() {
        let (o0, o1, p0, p1) = (z0 - band, z1 + band, y0 - band, y1 + band);
        block(body, (o0, o1), (p0, y0 + 0.004), -0.01, 0.014);
        block(body, (o0, o1), (y1 - 0.004, p1), -0.01, 0.014);
        block(body, (o0, z0 + 0.004), (y0, y1), -0.01, 0.014);
        block(body, (z1 - 0.004, o1), (y0, y1), -0.01, 0.014);
        let (back, front) = (-SET_BACK - 0.004, -SET_BACK + 0.012);
        block(body, (z0, z1), (y0, y0 + lip), back, front);
        block(body, (z0, z1), (y1 - lip, y1), back, front);
        block(body, (z0, z0 + lip), (y0 + lip, y1 - lip), back, front);
        block(body, (z1 - lip, z1), (y0 + lip, y1 - lip), back, front);
    }
}

/// The windscreens' glass, set back in their openings.
fn glass() -> Body {
    let mut body = Body::default();
    for (z0, z1, y0, y1) in screens() {
        for (ya, yb) in spans(y0, y1) {
            let normal = face_normal((ya + yb) / 2.0);
            quad(
                &mut body,
                [
                    on(z0, ya, -SET_BACK),
                    on(z1, ya, -SET_BACK),
                    on(z1, yb, -SET_BACK),
                    on(z0, yb, -SET_BACK),
                ],
                normal,
            );
        }
    }
    body
}

/// The wipers, parked: each a spindle under its windscreen's middle, an
/// arm up the glass and the blade it holds against it.
pub(super) fn wipers() -> Body {
    let mut body = Body::default();
    for s in [-1.0, 1.0f64] {
        let spindle = (s * 0.95, SCREEN_LOW - 0.03);
        let normal = face_normal(2.2);
        shapes::add(
            &mut body,
            shapes::lathe(
                on(spindle.0, spindle.1, 0.012),
                face_normal(spindle.1),
                &[
                    (0.0, m(0.022)),
                    (m(0.025), m(0.02)),
                    (m(0.035), m(0.012)),
                    (m(0.04), 0.0),
                ],
                12,
                false,
            ),
        );
        // The arm leans in a little toward the door, standing off the
        // glass at its spindle and down onto the blade at its tip.
        let tip = (s * 0.87, 2.52);
        shapes::add(
            &mut body,
            shapes::bar(
                on(spindle.0, spindle.1, 0.04),
                on(tip.0, tip.1, -SET_BACK + 0.05),
                m(0.022),
                m(0.014),
                normal,
                m(0.004),
            ),
        );
        // The blade, its middle under the arm's tip, along the arm.
        let way = DVec2::new(tip.0 - spindle.0, tip.1 - spindle.1).normalize();
        let half = 0.36;
        let (a, b) = (
            DVec2::new(tip.0, tip.1) - way * half,
            DVec2::new(tip.0, tip.1) + way * (half - 0.08),
        );
        shapes::add(
            &mut body,
            shapes::bar(
                on(a.x, a.y, -SET_BACK + 0.022),
                on(b.x, b.y, -SET_BACK + 0.022),
                m(0.018),
                m(0.02),
                normal,
                m(0.003),
            ),
        );
        shapes::add(
            &mut body,
            shapes::bar(
                on(tip.0, tip.1, -SET_BACK + 0.034),
                on(tip.0, tip.1, -SET_BACK + 0.05),
                m(0.026),
                m(0.03),
                DVec3::Y,
                m(0.004),
            ),
        );
    }
    body
}

/// The cab behind the windscreens: its lining (floor, ceiling, sides
/// and back wall, so nothing of the outside shows through from within),
/// and its fittings: the desk under the windscreens, the driver's seat
/// on the left and a sun blind rolled up over each windscreen.
fn inside() -> [Body; 6] {
    let [
        mut lining,
        mut fittings,
        mut seat,
        mut blinds,
        mut top,
        mut glow,
    ] = [(); 6].map(|_| Body::default());
    let front = |y: f64| face_at(y) - 0.03;
    let slab = |body: &mut Body, a: [f64; 3], b: [f64; 3]| {
        shapes::add(body, shapes::mbox(a, b, 0.0, false));
    };
    // The floor, the ceiling, the back wall and each side.
    slab(
        &mut lining,
        [CAB_BACK, CAB_FLOOR - 0.02, -CAB_SIDE],
        [front(CAB_FLOOR), CAB_FLOOR, CAB_SIDE],
    );
    slab(
        &mut lining,
        [CAB_BACK, CAB_CEILING, -CAB_SIDE],
        [front(CAB_CEILING) - 0.05, CAB_CEILING + 0.02, CAB_SIDE],
    );
    slab(
        &mut lining,
        [CAB_BACK, CAB_FLOOR, -CAB_SIDE],
        [CAB_BACK + 0.02, CAB_CEILING, CAB_SIDE],
    );
    for s in [-1.0, 1.0] {
        let (a, b) = (s * CAB_SIDE, s * (CAB_SIDE + 0.02));
        slab(
            &mut lining,
            [CAB_BACK, CAB_FLOOR, a.min(b)],
            [front(CAB_CEILING) - 0.08, CAB_CEILING, a.max(b)],
        );
    }
    // The door through the back wall to the saloon: a darker leaf in a
    // frame, its window dark (the saloon behind it isn't drawn through),
    // and its handle.
    let (door_in, door_out) = (CAB_BACK + 0.02, CAB_BACK + 0.05);
    slab(
        &mut fittings,
        [door_in, CAB_FLOOR, -0.42],
        [door_out, CAB_FLOOR + 2.05, 0.42],
    );
    slab(
        &mut blinds,
        [door_out, CAB_FLOOR + 1.3, -0.2],
        [door_out + 0.01, CAB_FLOOR + 1.8, 0.2],
    );
    slab(
        &mut seat,
        [door_out, CAB_FLOOR + 1.0, 0.26],
        [door_out + 0.05, CAB_FLOOR + 1.04, 0.36],
    );
    // The desk: its body to just under the windscreens, its top sloping
    // down toward the driver.
    let desk_top = SCREEN_LOW - 0.06;
    slab(
        &mut fittings,
        [front(desk_top) - 0.62, CAB_FLOOR, -CAB_SIDE],
        [front(desk_top), desk_top - 0.1, CAB_SIDE],
    );
    // Its top in a paler grey, so it reads through the glass, with the
    // driver's two screens glowing dimly on it before the seat.
    let (back, ahead) = (
        DVec3::new(front(desk_top) - 0.62, desk_top - 0.1, 0.0),
        DVec3::new(front(desk_top), desk_top, 0.0),
    );
    shapes::add(
        &mut top,
        shapes::bar(
            back / 0.35,
            ahead / 0.35,
            m(2.0 * CAB_SIDE),
            m(0.05),
            DVec3::Y,
            m(0.01),
        ),
    );
    let slope = (ahead - back).normalize();
    let lift = DVec3::new(-slope.y, slope.x, 0.0) * 0.027;
    for z in [-0.82, -0.42] {
        let (a, b) = (back + slope * 0.2 + lift, back + slope * 0.45 + lift);
        shapes::add(
            &mut glow,
            shapes::bar(
                (a + DVec3::Z * z) / 0.35,
                (b + DVec3::Z * z) / 0.35,
                m(0.3),
                m(0.004),
                DVec3::Y,
                0.0,
            ),
        );
    }
    // The driver's seat, on the left looking out (-Z): its pedestal,
    // cushion, back and headrest.
    let (x, z) = (front(desk_top) - 1.0, -0.62);
    slab(
        &mut fittings,
        [x - 0.08, CAB_FLOOR, z - 0.08],
        [x + 0.08, 1.58, z + 0.08],
    );
    slab(
        &mut seat,
        [x - 0.24, 1.58, z - 0.25],
        [x + 0.24, 1.68, z + 0.25],
    );
    shapes::add(
        &mut seat,
        shapes::bar(
            DVec3::new(x - 0.26, 1.66, z) / 0.35,
            DVec3::new(x - 0.34, 2.3, z) / 0.35,
            m(0.5),
            m(0.1),
            DVec3::X,
            m(0.02),
        ),
    );
    slab(
        &mut seat,
        [x - 0.4, 2.36, z - 0.14],
        [x - 0.3, 2.56, z + 0.14],
    );
    // A blind rolled up over each windscreen.
    for (z0, z1, _, y1) in screens() {
        let x = front(y1) - 0.06;
        slab(&mut blinds, [x - 0.05, y1 - 0.02, z0], [x, y1 + 0.06, z1]);
    }
    [lining, fittings, seat, blinds, top, glow]
}

/// The gangway door's own panel, standing a little off the face inside
/// its rubber so its edges read as a door, with its handle and lock: a
/// dark recess, a bright lever in it, and the lock's barrel above.
fn door() -> (Body, Body, Body) {
    let (mut panel, mut recess, mut handles) = (Body::default(), Body::default(), Body::default());
    block(&mut panel, (-0.37, 0.37), (1.14, 3.08), -0.01, 0.008);
    let (z, y) = (0.25, 2.0);
    block(
        &mut recess,
        (z - 0.05, z + 0.05),
        (y - 0.07, y + 0.07),
        -0.01,
        0.01,
    );
    shapes::add(
        &mut handles,
        shapes::bar(
            on(z, y - 0.045, 0.02),
            on(z, y + 0.045, 0.02),
            m(0.024),
            m(0.02),
            face_normal(y),
            m(0.005),
        ),
    );
    shapes::add(
        &mut handles,
        shapes::lathe(
            on(z, y + 0.13, 0.006),
            face_normal(y),
            &[(0.0, m(0.018)), (m(0.01), m(0.016)), (m(0.012), 0.0)],
            12,
            false,
        ),
    );
    (panel, recess, handles)
}

/// The seams of the cab's yellow moulding: round the body where it meets
/// the silver sides and roof (`section`, the body's section, metres
/// across and up), and across the face under the lamps where its lower
/// valance joins, either side of the gangway's rubber.
fn seams(section: &[DVec2], rim: impl Fn(f64) -> f64) -> Body {
    let mut body = Body::default();
    let x = BODY_LENGTH / 2.0 - CAB_WRAP;
    let ring: Vec<DVec3> = section
        .iter()
        .filter(|p| p.y > SOLE + 0.06)
        .map(|p| {
            let out = DVec2::new(p.x, p.y - 2.0).normalize_or_zero() * 0.004;
            DVec3::new(m(x), m(p.y + out.y), m(p.x + out.x))
        })
        .collect();
    // From the foot of the +Z side over the roof to the -Z side's: the
    // section runs from its bottom middle round anticlockwise.
    shapes::add(&mut body, shapes::tube(&ring, m(0.006), 4));
    let y = VALANCE;
    for s in [-1.0, 1.0] {
        let line = [on(s * 0.7, y, 0.003), on(s * (rim(y) - 0.02), y, 0.003)];
        shapes::add(&mut body, shapes::tube(&line, m(0.006), 4));
    }
    body
}

/// Where the cab's lower valance meets its face, just over the plow.
const VALANCE: f64 = 1.27;

/// Unit `n`'s number (1 to [`super::UNITS`]) as painted on it: made
/// up, 245 101 on.
pub(super) fn number_text(n: u8) -> String {
    format!("245 {}", 100 + u32::from(n))
}

/// A unit's number `text` in black letters: on its cab's face under the
/// lamps on the left as you face it, and on each side just behind the
/// cab's yellow, over the amber line.
pub(super) fn number(text: &str) -> Body {
    let mut body = Body::default();
    let depth = m(0.004);
    // On the face (+X), reading toward -Z, up its upright foot, ending
    // well clear of the gangway's rubber (its outer rib is 0.68 m out).
    let tall = 0.064;
    let at = DVec3::new(face_at(VALANCE), VALANCE + 0.022, 1.13);
    shapes::add(
        &mut body,
        stencil::letters(text, m(tall), at / 0.35, -DVec3::Z, DVec3::Y, depth),
    );
    // On each side, ending a little short of the yellow: reading toward
    // the cab on the +Z side, away from it on the -Z.
    let tall = 0.09;
    let long = stencil::text_length(text) * tall;
    let end = BODY_LENGTH / 2.0 - CAB_WRAP - 0.25;
    for (s, start, right) in [(1.0, end - long, DVec3::X), (-1.0, end, -DVec3::X)] {
        let at = DVec3::new(start, 1.43, s * 1.352);
        shapes::add(
            &mut body,
            stencil::letters(text, m(tall), at / 0.35, right, DVec3::Y, depth),
        );
    }
    body
}

/// The destination display's box over the windscreen on the right as
/// you face the cab: across (Z) and up (Y), metres.
pub(super) const DESTINATION: ((f64, f64), (f64, f64)) = ((-1.08, -0.76), (2.93, 3.07));
/// Its box's black, and how far it stands proud of the face, metres.
const DESTINATION_BOX: Color3 = Color3::new(0.08, 0.08, 0.09);
pub(super) const DESTINATION_PROUD: f64 = 0.014;
/// Its lit letters' amber, as a platform board's.
pub(super) const DESTINATION_LIT: Color3 = Color3::new(1.0, 0.58, 0.1);

/// Where a train goes, `text`, in lit capitals across its destination
/// display's box, as tall as fits (to 7.5 cm).
pub(super) fn destination(text: &str) -> Body {
    let ((z0, z1), (y0, y1)) = DESTINATION;
    let text = text.trim().to_uppercase();
    let long = stencil::text_length(&text);
    if long <= 0.0 {
        return Body::default();
    }
    let tall = (0.29 / long).min(0.075);
    let (xa, xb) = (face_at(y0), face_at(y1));
    let up = DVec3::new(xb - xa, y1 - y0, 0.0).normalize();
    let out = DVec3::new(up.y, -up.x, 0.0);
    let middle = DVec3::new((xa + xb) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0)
        + out * (DESTINATION_PROUD + 0.002);
    // Reading toward -Z as you face it, its middle on the box's.
    let origin = middle + DVec3::Z * (long * tall / 2.0) - up * (tall / 2.0);
    stencil::letters(&text, m(tall), origin / 0.35, -DVec3::Z, up, m(0.002))
}

/// The parts of a regional cab's front that aren't on its face's skin:
/// see the module's doc. `section` is the body's section and `rim(y)`
/// the face's half width at height `y` (both metres).
pub(super) fn front(section: &[DVec2], rim: impl Fn(f64) -> f64) -> Vec<Part> {
    let [lining, fittings, seat, blinds, top, glow] = inside();
    let (panel, recess, handles) = door();
    vec![
        Part::new("CarWindscreens", glass(), Material::Glass, GLASS),
        Part::new("CarCabLining", lining, Material::SmoothPlastic, LINING),
        Part::new("CarCabDesks", fittings, Material::Plastic, DESK),
        Part::new("CarCabSeats", seat, Material::Fabric, SEAT),
        Part::new("CarCabBlinds", blinds, Material::Fabric, BLIND),
        Part::new("CarCabDeskTops", top, Material::Plastic, DESK_TOP),
        Part::new("CarCabScreens", glow, Material::Neon, SCREEN_GLOW),
        Part::new("CarCabDoors", panel, Material::SmoothPlastic, CAB),
        Part::new("CarFaceRecesses", recess, Material::SmoothPlastic, RECESS),
        Part::new("CarFaceHandles", handles, Material::Metal, CHROME),
        Part::new("CarCabSeams", seams(section, rim), Material::Plastic, SEAM),
    ]
}

/// A lamp at face point `at` (across, up), `radius` across, standing on
/// its black bezel `proud` off the face: a bright reflector cup with a
/// rim, the bulb in its middle (`bulbs`) and a domed glass lens over it
/// (`lenses`), so it has depth seen from the side and glows from inside
/// when lit.
fn lamp(cups: &mut Body, bulbs: &mut Body, lenses: &mut Body, at: DVec2, radius: f64, proud: f64) {
    let normal = face_normal(at.y);
    let base = on(at.x, at.y, proud);
    let r = |k: f64| m(radius * k);
    shapes::add(
        cups,
        shapes::lathe(
            base,
            normal,
            &[
                (0.0, r(1.14)),
                (m(0.022), r(1.08)),
                (m(0.028), r(0.98)),
                (m(0.026), r(0.9)),
                (m(0.01), r(0.6)),
                (m(0.003), r(0.3)),
                (m(0.002), 0.0),
            ],
            24,
            false,
        ),
    );
    shapes::add(
        bulbs,
        shapes::lathe(
            base + normal * m(0.004),
            normal,
            &[
                (0.0, r(0.55)),
                (m(0.009), r(0.48)),
                (m(0.014), r(0.28)),
                (m(0.017), 0.0),
            ],
            16,
            false,
        ),
    );
    shapes::add(
        lenses,
        shapes::lathe(
            base + normal * m(0.026),
            normal,
            &[
                (0.0, r(0.96)),
                (m(0.007), r(0.86)),
                (m(0.013), r(0.6)),
                (m(0.016), 0.0),
            ],
            24,
            false,
        ),
    );
}

/// A cab's lamps, in the car's own space, in their bezels low either
/// side of the gangway: a white headlight inboard and a red tail light
/// outboard each side, the headlights' bulbs glowing when `head` (its
/// end leads) and the tail lights' when `tail` (its end is last).
pub(super) fn lamps(head: bool, tail: bool) -> Vec<Part> {
    let mut cups = Body::default();
    let (mut white_bulbs, mut white) = (Body::default(), Body::default());
    let (mut red_bulbs, mut red) = (Body::default(), Body::default());
    for s in [-1.0, 1.0] {
        lamp(
            &mut cups,
            &mut white_bulbs,
            &mut white,
            DVec2::new(s * 0.83, 1.5),
            0.075,
            0.012,
        );
        lamp(
            &mut cups,
            &mut red_bulbs,
            &mut red,
            DVec2::new(s * 1.02, 1.5),
            0.068,
            0.012,
        );
    }
    // The destination display's box: here, with the lamps, so its lit
    // words (`destination`) keep the model's bounds whatever they say.
    let mut box_ = Body::default();
    let (z, y) = DESTINATION;
    super::trim::face_panel(&mut box_, z, y, DESTINATION_PROUD);
    let bulb = |name, body, lit: bool, glow: Color3| {
        if lit {
            Part::new(name, body, Material::Neon, glow)
        } else {
            Part::new(name, body, Material::SmoothPlastic, BULB)
        }
    };
    vec![
        Part::new("CarLampCups", cups, Material::Metal, CHROME),
        bulb("CarHeadlightBulbs", white_bulbs, head, LIT),
        bulb("CarTailLightBulbs", red_bulbs, tail, TAIL_LIT),
        Part::new("CarHeadlights", white, Material::Glass, LAMP_GLASS),
        Part::new("CarTailLights", red, Material::Glass, TAIL_GLASS),
        Part::new(
            "CarDestinationBoxes",
            box_,
            Material::SmoothPlastic,
            DESTINATION_BOX,
        ),
    ]
}
