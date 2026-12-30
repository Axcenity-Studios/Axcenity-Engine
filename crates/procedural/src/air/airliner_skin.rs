//! What's laid on the airliner's skin: the cockpit's windscreen and side
//! windows, a row of cabin windows down each side, the passenger doors,
//! overwing exits and cargo doors as thin seams; on the wings the flaps',
//! ailerons' and spoilers' seams, the flap track fairings under them and
//! a fence at each tip; the rudder's and elevators' seams; and its lights
//! (red to the left, green to the right, white strobes, red beacons).
//! The seams and windows are thin sheets just over the skin, the way
//! paint is laid on a road.

use std::f64::consts::PI;

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::{
    BELLY, BODY_Y, DARK, HALF_SPAN, NOSE, NOSE_ENDS, ROUND_POWER, TAIL, TAILPLANE_THICK, WING_GREY,
    aerofoil, facing_out, fin_at, fuselage_at, in_units, round_point, tailplane_at, wing_lead_z,
    wing_point, wing_surface, wing_trail_z,
};
use crate::street_kit::{Part, put, shapes};

/// The seams' grey, and how far over the skin the sheets lie.
const SEAM: Color3 = Color3::new(0.45, 0.47, 0.5);
const LIFT: f64 = 0.012;
/// The cabin windows' glass, seen from outside.
const GLASS: Color3 = Color3::new(0.2, 0.24, 0.28);
/// The passenger doors: how far back from the nose's tip each starts,
/// how long each is, and its sill's height over BODY_Y.
pub(super) const DOORS: [f64; 2] = [5.12, 29.6];
pub(super) const DOOR_LONG: f64 = 0.93;
pub(super) const DOOR_SILL: f64 = -0.38;
pub(super) const DOOR_TOP: f64 = 1.6;

/// Where the front door on the left (-X) opens: the middle of its sill
/// on the skin, metres in the airliner's own space.
pub(crate) fn front_door() -> DVec3 {
    let z = NOSE + DOORS[0] + DOOR_LONG / 2.0;
    skin_at(z, angle_at(z, BODY_Y + DOOR_SILL, -1.0))
}

/// The cabin windows: the first's and last's distance back from the nose,
/// their spacing, size and how high their middles are over BODY_Y.
const WINDOWS_FROM: f64 = 6.9;
const WINDOWS_TO: f64 = 28.8;
const WINDOW_PITCH: f64 = 0.533;
pub(super) const WINDOW_WIDE: f64 = 0.23;
pub(super) const WINDOW_TALL: f64 = 0.33;
pub(super) const WINDOW_Y: f64 = 0.68;
/// Which windows the two overwing exits are round (counted from the
/// first), a window apart, so a row of seats fits between their ways
/// out.
const EXIT_WINDOWS: [usize; 2] = [19, 21];

/// Where each cabin window's middle is along the body (Z, metres).
pub(super) fn window_middles() -> Vec<f64> {
    let count = ((WINDOWS_TO - WINDOWS_FROM) / WINDOW_PITCH).round() as usize;
    (0..=count)
        .map(|k| NOSE + WINDOWS_FROM + k as f64 * WINDOW_PITCH)
        .collect()
}

/// Where each overwing exit's middle is along the body (Z, metres).
pub(super) fn exit_middles() -> [f64; 2] {
    let windows = window_middles();
    EXIT_WINDOWS.map(|k| windows[k.min(windows.len() - 1)])
}

/// How long each overwing exit is, and its sill's and top's heights over
/// BODY_Y.
pub(super) const EXIT_LONG: f64 = 0.52;
pub(super) const EXIT_SILL: f64 = 0.2;
pub(super) const EXIT_TOP: f64 = 1.12;

/// The skin at `z`, `angle` round its section (0 along +X, a quarter
/// turn at the top).
pub(super) fn skin_at(z: f64, angle: f64) -> DVec3 {
    let (top, bottom, wide) = fuselage_at(z);
    let (x, y) = round_point(angle, wide, (top - bottom) / 2.0);
    DVec3::new(x, (top + bottom) / 2.0 + y, z)
}

/// Which way the skin faces at `z`, `angle` round.
fn skin_normal(z: f64, angle: f64) -> DVec3 {
    let (da, dz) = (1e-3, 1e-3);
    let round = skin_at(z, angle + da) - skin_at(z, angle - da);
    let along = skin_at(z + dz, angle) - skin_at(z - dz, angle);
    round.cross(along).normalize_or_zero()
}

/// The angle round the section at `z` where the skin on `side` is
/// `y` high.
pub(super) fn angle_at(z: f64, y: f64, side: f64) -> f64 {
    let (top, bottom, _) = fuselage_at(z);
    let s = ((y - (top + bottom) / 2.0) / ((top - bottom) / 2.0)).clamp(-1.0, 1.0);
    let a = s.signum() * s.abs().powf(1.0 / ROUND_POWER).asin();
    if side > 0.0 { a } else { PI - a }
}

/// A sheet over the skin, from `z0` to `z1` along and from `b` -1 to 1
/// round, `place(z, b)` the angle there; its corners rounded (a
/// superellipse of power `k`: 2 an ellipse, higher squarer). Faces out.
fn sheet(z0: f64, z1: f64, k: f64, place: impl Fn(f64, f64) -> f64) -> Body {
    let (middle, half) = ((z0 + z1) / 2.0, (z1 - z0) / 2.0);
    let point = |b: f64, a: f64| {
        let b = 2.0 * b - 1.0;
        let a = 2.0 * a - 1.0;
        let reach = (1.0 - b.abs().powf(k)).max(0.0).powf(1.0 / k);
        let z = middle + half * a * reach;
        let angle = place(z, b);
        skin_at(z, angle) + skin_normal(z, angle) * LIFT
    };
    // Finer round than along: a tall seam bends with the body's
    // shoulder, its facets kept off the skin.
    facing_skin(shapes::surface(16, 8, point))
}

/// `body` (a sheet on the skin) facing the skin's way out, each triangle
/// wound to match.
fn facing_skin(mut body: Body) -> Body {
    for (p, n) in body.positions.iter().zip(body.normals.iter_mut()) {
        let z = f64::from(p[2]);
        let (top, bottom, _) = fuselage_at(z);
        let y = f64::from(p[1]) - (top + bottom) / 2.0;
        let out = DVec3::new(f64::from(p[0]), y, 0.0);
        let v = DVec3::from(n.map(f64::from));
        if v.dot(out) < 0.0 {
            *n = n.map(|c| -c);
        }
    }
    wound_to_normals(body)
}

/// `body` with each triangle wound to face the way its corners'
/// normals point.
pub(super) fn wound_to_normals(mut body: Body) -> Body {
    let at = |i: u32| DVec3::from(body.positions[i as usize].map(f64::from));
    let mut indices = body.indices.clone();
    for t in indices.chunks_exact_mut(3) {
        let face = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
        let n: DVec3 = t
            .iter()
            .map(|&i| DVec3::from(body.normals[i as usize].map(f64::from)))
            .sum();
        if face.dot(n) < 0.0 {
            t.swap(1, 2);
        }
    }
    body.indices = indices;
    body
}

/// A sheet on `side` from `z0` to `z1` along and `y0` to `y1` high.
fn sheet_high(side: f64, z0: f64, z1: f64, y0: f64, y1: f64, k: f64) -> Body {
    sheet(z0, z1, k, |z, b| {
        angle_at(z, (y0 + y1) / 2.0 + b * (y1 - y0) / 2.0, side)
    })
}

/// The belly's light grey sheet: under the body from behind the nose to
/// the tail cone, 42° either side of the bottom.
fn belly_sheet() -> Body {
    let (from, to) = (NOSE + 1.4, TAIL - 1.5);
    facing_skin(shapes::surface(160, 12, |u, v| {
        let z = from + (to - from) * u;
        let angle = (-90.0 + 42.0 * (2.0 * v - 1.0)).to_radians();
        skin_at(z, angle) + skin_normal(z, angle) * LIFT * 0.5
    }))
}

/// A seam round a door or hatch on `side`: four thin strips round its
/// edge, `wide` across.
fn outline(side: f64, z0: f64, z1: f64, y0: f64, y1: f64) -> Vec<Body> {
    let w = 0.025;
    vec![
        sheet_high(side, z0, z0 + w, y0, y1, 20.0),
        sheet_high(side, z1 - w, z1, y0, y1, 20.0),
        sheet_high(side, z0, z1, y0, y0 + w, 20.0),
        sheet_high(side, z0, z1, y1 - w, y1, 20.0),
    ]
}

/// How far back from the nose's tip its top comes to `h` over BODY_Y.
fn where_top_is(h: f64) -> f64 {
    let (mut near, mut far) = (0.0, NOSE_ENDS - NOSE);
    for _ in 0..40 {
        let d = (near + far) / 2.0;
        if fuselage_at(NOSE + d).0 - BODY_Y < h {
            near = d;
        } else {
            far = d;
        }
    }
    (near + far) / 2.0
}

/// How far back from the nose's tip the skin on `side` at `h` over
/// BODY_Y is `x` out from the middle: where the windscreen meets its
/// middle post.
pub(super) fn beside_middle(side: f64, h: f64, x: f64) -> f64 {
    let at = |d: f64| {
        let z = NOSE + d;
        skin_at(z, angle_at(z, BODY_Y + h, side)).x.abs()
    };
    let (mut near, mut far) = (where_top_is(h), where_top_is(h) + 1.5);
    for _ in 0..40 {
        let d = (near + far) / 2.0;
        if at(d) < x {
            near = d;
        } else {
            far = d;
        }
    }
    (near + far) / 2.0
}

/// A sheet on `side` of the skin, `at(u, v)` giving its distance back from
/// the nose's tip and its height over BODY_Y for `u` (up it) and `v`
/// (back along it) from 0 to 1.
fn pane(side: f64, at: impl Fn(f64, f64) -> (f64, f64)) -> Body {
    facing_skin(shapes::surface(16, 24, |u, v| {
        let (d, h) = at(u, v);
        let z = NOSE + d;
        let angle = angle_at(z, BODY_Y + h, side);
        skin_at(z, angle) + skin_normal(z, angle) * LIFT
    }))
}

/// A four-cornered pane: its corners' (distance back, height) at the
/// bottom front, bottom back, top back and top front.
fn corners(side: f64, c: [(f64, f64); 4]) -> Body {
    pane(side, |u, v| {
        let lerp =
            |a: (f64, f64), b: (f64, f64), t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let bottom = lerp(c[0], c[1], v);
        let top = lerp(c[3], c[2], v);
        lerp(bottom, top, u)
    })
}

/// The band the cockpit's windows lie in, over BODY_Y, and how far back
/// from the nose's tip it runs: holes go through the skin and the
/// cockpit's lining over it, and what isn't window is filled back in.
pub(super) const COCKPIT_BAND: (f64, f64) = (0.46, 1.005);
const COCKPIT_TO: f64 = 3.7;

/// The windscreen's front edge (by the middle post), back from the tip,
/// at heights up the band, from a table worked out once.
pub(super) fn windscreen_front(h: f64) -> f64 {
    static TABLE: std::sync::OnceLock<Vec<f64>> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (0..=32)
            .map(|k| beside_middle(1.0, 0.53 + 0.47 * k as f64 / 32.0, 0.035))
            .collect()
    });
    let f = ((h - 0.53) / 0.47 * 32.0).clamp(0.0, 32.0);
    let k = (f.floor() as usize).min(31);
    table[k] + (table[k + 1] - table[k]) * (f - k as f64)
}

/// How far back from the tip the cockpit's band runs.
pub(super) fn cockpit_span() -> (f64, f64) {
    let front = (0..=16)
        .map(|k| windscreen_front(0.53 + 0.47 * k as f64 / 16.0))
        .fold(f64::INFINITY, f64::min);
    (front - 0.03, COCKPIT_TO)
}

/// The side window's and the one behind it's corners: (distance back,
/// height) at the bottom front, bottom back, top back and top front.
const SIDE_WINDOWS: [[(f64, f64); 4]; 2] = [
    [(2.18, 0.55), (3.03, 0.51), (2.95, 1.0), (2.53, 1.0)],
    [(3.12, 0.5), (3.68, 0.47), (3.61, 0.98), (3.12, 0.99)],
];

/// The windscreen's back edge (the slanted post), back from the tip, at
/// `h` over BODY_Y.
pub(super) fn windscreen_back(h: f64) -> f64 {
    2.11 + (h - 0.54) / 0.46 * 0.36
}

/// The cockpit's windows' outlines (the same on both sides), each a loop
/// of (distance back, height over BODY_Y) points, `per_edge` along each
/// edge: the windscreen, the sliding window and the one behind it.
pub(super) fn cockpit_outlines(per_edge: usize) -> Vec<Vec<(f64, f64)>> {
    let n = per_edge.max(1);
    let t = |k: usize| k as f64 / n as f64;
    let (low, high) = (0.53, 1.0);
    let mut windscreen = Vec::new();
    // Along the bottom, up the back, back along the top, down the front.
    for k in 0..n {
        let d = windscreen_front(low) + (windscreen_back(low) - windscreen_front(low)) * t(k);
        windscreen.push((d, low));
    }
    for k in 0..n {
        let h = low + (high - low) * t(k);
        windscreen.push((windscreen_back(h), h));
    }
    for k in 0..n {
        let d = windscreen_back(high) + (windscreen_front(high) - windscreen_back(high)) * t(k);
        windscreen.push((d, high));
    }
    for k in 0..n {
        let h = high + (low - high) * t(k);
        windscreen.push((windscreen_front(h), h));
    }
    let mut outlines = vec![windscreen];
    for c in SIDE_WINDOWS {
        let mut loop_ = Vec::new();
        for e in 0..4 {
            let (a, b) = (c[e], c[(e + 1) % 4]);
            for k in 0..n {
                loop_.push((a.0 + (b.0 - a.0) * t(k), a.1 + (b.1 - a.1) * t(k)));
            }
        }
        outlines.push(loop_);
    }
    outlines
}

/// Whether (`d` back, `h` over BODY_Y) is in one of the cockpit's windows
/// (the same on both sides).
pub(super) fn in_cockpit_window(d: f64, h: f64) -> bool {
    let windscreen = (0.53..=1.0).contains(&h) && d > windscreen_front(h) && d < windscreen_back(h);
    let in_quad = |c: &[(f64, f64); 4]| {
        (0..4).all(|k| {
            let (a, b) = (c[k], c[(k + 1) % 4]);
            (b.0 - a.0) * (h - a.1) - (b.1 - a.1) * (d - a.0) >= 0.0
        })
    };
    windscreen || SIDE_WINDOWS.iter().any(in_quad)
}

/// The cockpit's windows on `side`, traced from a side photo: one low
/// band, its bottom edge nearly level 0.5 m over BODY_Y and its top 1 m,
/// with thin posts between. The windscreen's pane runs from a post by the
/// middle back to a slanted post; the sliding window and the window
/// behind it step a little lower towards the back.
pub(super) fn cockpit(side: f64) -> Vec<Body> {
    let windscreen = pane(side, |u, v| {
        let h = 0.53 + 0.47 * u;
        let front = beside_middle(side, h, 0.035);
        let back = windscreen_back(h);
        (front + (back - front) * v, h)
    });
    vec![
        windscreen,
        corners(side, SIDE_WINDOWS[0]),
        corners(side, SIDE_WINDOWS[1]),
    ]
}

/// The windows, doors and hatches on the fuselage.
/// The skin's sheets; with `door_open`, none round the open front door
/// on the left (its frame lines the opening).
pub(super) fn skin(parts: &mut Vec<Part>, door_open: bool) {
    let mut windows = Vec::new();
    let mut glass = Vec::new();
    let mut seams = Vec::new();
    let z = |d: f64| NOSE + d;
    for side in [-1.0, 1.0] {
        // The cockpit's: glass, holes behind them (see window_holes).
        glass.extend(cockpit(side));
        // The cabin windows: glass where daylight comes in through a
        // hole behind (see window_holes), dark where a galley or toilet
        // stands behind.
        let lit = super::window_holes::lit_windows();
        for middle in window_middles() {
            let into = if lit.contains(&middle) {
                &mut glass
            } else {
                &mut windows
            };
            into.push(sheet_high(
                side,
                middle - WINDOW_WIDE / 2.0,
                middle + WINDOW_WIDE / 2.0,
                BODY_Y + WINDOW_Y - WINDOW_TALL / 2.0,
                BODY_Y + WINDOW_Y + WINDOW_TALL / 2.0,
                4.0,
            ));
        }
        // The passenger doors, front and back, each with a small window
        // high towards its back.
        for d in DOORS {
            if door_open && side < 0.0 && d == DOORS[0] {
                continue;
            }
            seams.extend(outline(
                side,
                z(d),
                z(d + DOOR_LONG),
                BODY_Y + DOOR_SILL,
                BODY_Y + DOOR_TOP,
            ));
            windows.push(sheet_high(
                side,
                z(d + 0.7),
                z(d + 0.86),
                BODY_Y + 0.69,
                BODY_Y + 0.86,
                2.0,
            ));
        }
        // Two overwing exits round windows over the wing's middle.
        for middle in exit_middles() {
            seams.extend(outline(
                side,
                middle - EXIT_LONG / 2.0,
                middle + EXIT_LONG / 2.0,
                BODY_Y + EXIT_SILL,
                BODY_Y + EXIT_TOP,
            ));
        }
    }
    put(
        parts,
        Part::new(
            "AirlinerBelly",
            in_units(belly_sheet()),
            Material::SmoothPlastic,
            BELLY,
        ),
    );
    // The cargo doors, low on the right.
    for d in [8.4, 23.8] {
        seams.extend(outline(1.0, z(d), z(d + 1.8), BODY_Y - 1.75, BODY_Y - 0.5));
    }
    for body in windows {
        put(
            parts,
            Part::new(
                "AirlinerWindows",
                in_units(body),
                Material::SmoothPlastic,
                DARK,
            ),
        );
    }
    for body in glass {
        put(
            parts,
            Part::new(
                "AirlinerWindowGlass",
                in_units(body),
                Material::Glass,
                GLASS,
            ),
        );
    }
    for body in seams {
        put(
            parts,
            Part::new(
                "AirlinerSeams",
                in_units(body),
                Material::SmoothPlastic,
                SEAM,
            ),
        );
    }
}

/// A thin strip over a lifting surface's top from `a` to `b` (points
/// on it), `up` the way its top faces.
fn strip(a: DVec3, b: DVec3, up: DVec3) -> Body {
    let up = up.normalize();
    let along = (b - a).normalize_or_zero();
    let across = up.cross(along).normalize_or_zero() * 0.0125;
    let lift = up * LIFT;
    let mut body = shapes::surface(1, 1, |u, v| {
        a + (b - a) * u + across * (2.0 * v - 1.0) + lift
    });
    for n in &mut body.normals {
        *n = [up.x as f32, up.y as f32, up.z as f32];
    }
    wound_to_normals(body)
}

/// The flaps', ailerons' and spoilers' seams on each wing, the flap
/// track fairings under it and the fence at its tip; the elevators' and
/// rudder's seams.
pub(super) fn wings(parts: &mut Vec<Part>) {
    let mut seams = Vec::new();
    let mut grey = Vec::new();
    for side in [-1.0, 1.0] {
        let top = |s: f64, x: f64| wing_point(side, s, x, true);
        let up = DVec3::new(-side * 0.09, 1.0, 0.0);
        // Spanwise: the flaps' and ailerons' hinge line, the spoilers'
        // front edge.
        let (flaps, ailerons) = ((2.2, 13.4), (13.4, 16.9));
        for (s0, s1, x) in [
            (flaps.0, flaps.1, 0.78),
            (ailerons.0, ailerons.1, 0.8),
            (2.6, 12.2, 0.64),
        ] {
            let steps = 8;
            for k in 0..steps {
                let (a, b) = (
                    s0 + (s1 - s0) * k as f64 / steps as f64,
                    s0 + (s1 - s0) * (k + 1) as f64 / steps as f64,
                );
                seams.push(strip(top(a, x), top(b, x), up));
            }
        }
        // Chordwise: the flap and aileron ends, and between the spoilers.
        for s in [2.2, 6.3, 13.4, 16.9] {
            seams.push(strip(top(s, 0.78), top(s, 0.99), up));
        }
        let mut s = 2.6;
        while s <= 12.25 {
            seams.push(strip(top(s, 0.64), top(s, 0.78), up));
            s += 1.6;
        }
        // The flap track fairings: long, narrow canoes under the trailing
        // edge.
        for s in [7.8, 10.6, 13.3] {
            let trail = wing_trail_z(s);
            let under = wing_point(side, s, 0.85, false);
            let mut canoe = shapes::lathe(
                DVec3::new(side * s, under.y - 0.06, trail - 1.7),
                DVec3::Z,
                &[
                    (0.0, 0.0),
                    (0.25, 0.14),
                    (0.9, 0.22),
                    (1.9, 0.22),
                    (2.8, 0.0),
                ],
                16,
                false,
            );
            // Squeezed narrow across.
            for p in &mut canoe.positions {
                p[0] = (side * s + (f64::from(p[0]) - side * s) * 0.45) as f32;
            }
            for n in &mut canoe.normals {
                let v = DVec3::new(f64::from(n[0]) / 0.45, f64::from(n[1]), f64::from(n[2]))
                    .normalize();
                *n = [v.x as f32, v.y as f32, v.z as f32];
            }
            grey.push(canoe);
        }
        // The fence at the tip: a thin blade above and below it, its
        // front edge swept.
        let tip = wing_point(side, HALF_SPAN - 0.02, 0.0, true);
        let chord = wing_trail_z(HALF_SPAN) - wing_lead_z(HALF_SPAN);
        let fence = wing_surface(
            |u| {
                let h = -0.5 + 1.4 * u;
                DVec3::new(tip.x, tip.y + h, tip.z - 0.35 + 0.55 * h.abs())
            },
            |u| {
                let h = -0.5 + 1.4 * u;
                (chord + 0.35) * (1.0 - h.abs() / if h < 0.0 { 0.55 } else { 0.95 }).max(0.05)
            },
            |_| 0.08,
            DVec3::X,
            12,
        );
        grey.push(fence);
        // The elevator's hinge line and ends on the tailplane.
        let tail = |u: f64, x: f64| {
            let (lead, chord, across) = tailplane_at(side, u);
            lead + DVec3::Z * (x * chord) + across * aerofoil(x, TAILPLANE_THICK) * chord
        };
        let across = tailplane_at(side, 0.0).2;
        for k in 0..6 {
            let (a, b) = (0.08 + 0.15 * k as f64, 0.08 + 0.15 * (k + 1) as f64);
            seams.push(strip(tail(a, 0.72), tail(b, 0.72), across));
        }
        for u in [0.08, 0.98] {
            seams.push(strip(tail(u, 0.72), tail(u, 0.99), across));
        }
        // The rudder's hinge line, each face of the fin.
        let fin_side = |u: f64, x: f64| {
            let (lead, chord, thick) = fin_at(u);
            lead + DVec3::Z * (x * chord) + DVec3::X * (side * aerofoil(x, thick) * chord)
        };
        let base = 0.12;
        for k in 0..6 {
            let (a, b) = (base + 0.14 * k as f64, base + 0.14 * (k + 1) as f64);
            let x = |u: f64| 1.0 - 0.3 * fin_at(u).1.min(6.2) / fin_at(u).1;
            seams.push(strip(fin_side(a, x(a)), fin_side(b, x(b)), DVec3::X * side));
        }
    }
    for body in seams {
        put(
            parts,
            Part::new(
                "AirlinerSeams",
                in_units(body),
                Material::SmoothPlastic,
                SEAM,
            ),
        );
    }
    for body in grey {
        put(
            parts,
            Part::new(
                "AirlinerWings",
                in_units(facing_out(body)),
                Material::SmoothPlastic,
                WING_GREY,
            ),
        );
    }
}

/// A small round lamp of `radius` at `at`.
fn lamp(at: DVec3, radius: f64) -> Body {
    let rings: Vec<(f64, f64)> = (0..=8)
        .map(|k| {
            let a = PI * k as f64 / 8.0;
            (radius * (1.0 - a.cos()), radius * a.sin())
        })
        .collect();
    shapes::lathe(at - DVec3::Y * radius, DVec3::Y, &rings, 12, false)
}

/// The lights: red on the left wing's tip, green on the right's, white
/// strobes behind each and at the tail's end, a red beacon on top of the
/// body and one under it.
pub(super) fn lights(parts: &mut Vec<Part>) {
    let red = Color3::new(1.0, 0.12, 0.08);
    let green = Color3::new(0.1, 1.0, 0.3);
    let white = Color3::new(1.0, 0.98, 0.95);
    let mut add = |name: &'static str, body: Body, color: Color3| {
        put(
            parts,
            Part::new(name, in_units(body), Material::Neon, color),
        );
    };
    for (side, color, name) in [
        (-1.0, red, "AirlinerLightsRed"),
        (1.0, green, "AirlinerLightsGreen"),
    ] {
        let front = wing_point(side, HALF_SPAN - 0.1, 0.12, true);
        add(name, lamp(front + DVec3::X * side * 0.08, 0.07), color);
        let back = wing_point(side, HALF_SPAN - 0.1, 0.9, true);
        add(
            "AirlinerLightsWhite",
            lamp(back + DVec3::X * side * 0.08, 0.06),
            white,
        );
    }
    let (top, _, _) = fuselage_at(TAIL - 0.3);
    add(
        "AirlinerLightsWhite",
        lamp(DVec3::new(0.0, top - 0.25, TAIL - 0.05), 0.06),
        white,
    );
    let beacon_z = -1.5;
    let (roof, _, _) = fuselage_at(beacon_z);
    add(
        "AirlinerLightsRed",
        lamp(DVec3::new(0.0, roof + 0.02, beacon_z), 0.1),
        red,
    );
    let belly_z = 3.7;
    let (_, belly, _) = fuselage_at(belly_z);
    add(
        "AirlinerLightsRed",
        lamp(DVec3::new(0.0, belly - 0.02, belly_z), 0.1),
        red,
    );
}
