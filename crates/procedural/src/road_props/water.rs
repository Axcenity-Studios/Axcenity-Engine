//! Water-filled plastic barriers: hollow moulded polyethylene segments
//! filled with water on site, 1.83 m long, 810 mm tall and 460 mm across
//! the foot, orange and white by turns. Each is stepped: a wide foot with
//! two fork pockets through it, a recessed middle with two round-cornered
//! windows right through and upright ribs beside them, and a thick top
//! rail notched in the middle, with a fill cap. The segments hook
//! together with knuckles out of their ends, interleaved with the next
//! one's, a steel pin dropped through them, and a short chain over each
//! joint. They don't flare: a work zone's line simply stops. The plastic
//! is worn ([`ORANGE_PLASTIC_MATERIAL`], [`WHITE_PLASTIC_MATERIAL`]). Sizes in millimetres; a unit
//! is 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use super::delineators::lathe;
use super::jersey::{Frame, Shape};
use super::steel::{self, GALVANIZED_MATERIAL, MM, WEATHERED_MATERIAL};
use super::{add, piece, point_at, put, right_of};
use crate::roads::Piece;

/// Worn moulded plastic, orange and white: a little uneven, scuffed and
/// grimy towards its foot (one set of near-white maps by
/// `assets/roads/hardware/make.py`, in [`PLASTIC_ORANGE`] and
/// [`PLASTIC_WHITE`]; a MeshPart's `Color` doesn't tint a material file).
pub const ORANGE_PLASTIC_MATERIAL: &str =
    "assets/materials/roadside/Orange moulded plastic.material.json";
pub const WHITE_PLASTIC_MATERIAL: &str =
    "assets/materials/roadside/White moulded plastic.material.json";
pub const PLASTIC_ORANGE: Color3 = Color3::new(0.93, 0.36, 0.06);
pub const PLASTIC_WHITE: Color3 = Color3::new(0.9, 0.9, 0.88);

/// The segment's outline across, as a whole (its depth and its top; the
/// shell itself is made by [`shell`]).
pub(super) const WATER_FILLED: Shape = Shape {
    across: 460.0,
    outline: [
        (0.0, 0.0),
        (0.0, 170.0),
        (55.0, 600.0),
        (55.0, 810.0),
        (405.0, 810.0),
        (405.0, 600.0),
        (460.0, 170.0),
        (460.0, 0.0),
    ],
    segment: 1830.0,
    joint: 60.0,
    precast: false,
    slots: &[],
};

/// A fill cap on each segment's top (radius, height over the top).
const CAP: &[(f64, f64)] = &[(70.0, -5.0), (70.0, 14.0), (62.0, 22.0), (0.0, 22.0)];
/// The shell's steps: the foot (its top, across from the toe), the
/// recessed middle, the top rail from its foot up (its sides).
const FOOT: [f64; 3] = [260.0, 0.0, 460.0];
const MIDDLE: [f64; 2] = [90.0, 370.0];
const RAIL: [f64; 3] = [600.0, 55.0, 405.0];
/// The fork pockets through the foot (long, high) and the windows through
/// the middle (long, from, to, corner radius), each pocket under a window
/// a quarter of the way in from each end.
const POCKET: [f64; 2] = [360.0, 170.0];
const WINDOW: [f64; 4] = [440.0, 310.0, 570.0, 75.0];
/// The upright ribs either side of each window: wide, standing out.
const RIB: [f64; 2] = [50.0, 25.0];
/// The notch in the middle of the top: long, deep.
const NOTCH: [f64; 2] = [240.0, 70.0];
/// How round the moulded edges are.
const ROUND: f64 = 30.0;
/// The knuckles at each end: (from, to up, which end: 0 its start, 1 its
/// end), so a segment's end knuckles sit between the next one's; their
/// width across, and how far they reach past the end.
const KNUCKLES: [(f64, f64, usize); 4] = [
    (180.0, 250.0, 1),
    (270.0, 340.0, 0),
    (640.0, 710.0, 1),
    (730.0, 800.0, 0),
];
const KNUCKLE: [f64; 2] = [160.0, 110.0];
/// Units the worn finish covers before it repeats (as `make.py` makes it).
const WORN_TILE: f64 = 8.0;
const PIN: f64 = 20.0;
/// The chain over each joint: its links, their length and width inside,
/// the wire, and where it's fixed on each segment's top (mm from the end).
const LINKS: usize = 3;
const LINK: [f64; 2] = [70.0, 30.0];
const WIRE: f64 = 5.0;
const CHAIN_FROM: f64 = 90.0;
/// How far over the top the chain's ends are held (by eye bolts), and
/// how far over it the pin's head stands.
const CHAIN_UP: f64 = 22.0;
const PIN_OVER: f64 = 30.0;

const CAP_DARK: Color3 = Color3::new(0.12, 0.12, 0.12);
const STEEL_TINT: Color3 = Color3::new(0.78, 0.79, 0.8);

/// Units the barrier takes across.
pub(super) fn depth() -> f64 {
    WATER_FILLED.depth()
}

/// One run, `from` to `to` along `open` (the whole ring if `closed`),
/// its road-side toe `face` units out on `sign`'s right, the ground
/// `foot` units over the line at an offset.
pub(super) struct Run<'a> {
    pub open: &'a [DVec3],
    pub from: f64,
    pub to: f64,
    pub closed: bool,
    pub face: f64,
    pub foot: &'a dyn Fn(f64) -> f64,
    pub sign: f64,
}

/// Lays `run` into `out`: WaterBarriersOrange and WaterBarriersWhite (by
/// turns), WaterBarrierCaps, WaterBarrierKnuckles, WaterBarrierPins and
/// WaterBarrierChains.
pub(super) fn lay(run: &Run, out: &mut Vec<Piece>) -> Result<(), String> {
    let shape = &WATER_FILLED;
    let segment = shape.segment * MM;
    let joint = shape.joint * MM;
    let length = run.to - run.from;
    if length < segment {
        return Ok(());
    }
    let count = (length / segment).round().max(1.0) as usize;
    let each = length / count as f64;
    let mut colours = [Body::default(), Body::default()];
    let mut caps = Body::default();
    let mut pins = Body::default();
    let mut chains = Body::default();
    let frames: Vec<Frame> = (0..count)
        .map(|k| {
            let a = run.from + each * k as f64;
            let b = a + each - joint;
            let end = |along: f64| {
                let (p, way) = point_at(run.open, along);
                let right = right_of(way) * run.sign;
                p + right * run.face + DVec3::Y * (run.foot)(run.face)
            };
            let (start, finish) = (end(a), end(b));
            let along = finish - start;
            let flat = DVec3::new(along.x, 0.0, along.z).normalize_or_zero();
            Frame {
                shape,
                start,
                along,
                right: DVec3::new(-flat.z, 0.0, flat.x) * run.sign,
                u_from: a,
            }
        })
        .collect();
    let middle = shape.across / 2.0;
    for (k, frame) in frames.iter().enumerate() {
        let mut shell = shell(frame);
        // Knuckles out of both ends into the joints, hooked between the
        // neighbours'.
        let forward = frame.forward();
        for (from, to, end) in KNUCKLES {
            if !run.closed && ((end == 0 && k == 0) || (end == 1 && k + 1 == count)) {
                continue;
            }
            let (share, way) = if end == 0 { (0.0, -1.0) } else { (1.0, 1.0) };
            let root = frame.at(share, middle, (from + to) / 2.0) - forward * (way * 40.0 * MM);
            let tip = root + forward * (way * (KNUCKLE[1] + 40.0) * MM);
            let half = [KNUCKLE[0] / 2.0 * MM, (to - from) / 2.0 * MM];
            add(
                &mut shell,
                steel::bar(root, tip, frame.right, half, half, 18.0 * MM, 0.0),
            );
        }
        wear(&mut shell, frame);
        add(&mut colours[k % 2], shell);
        // The fill cap over the first window.
        add(
            &mut caps,
            lathe(frame.at(0.25, middle, shape.top()), CAP, 12),
        );
        // At its far end: the pin through the knuckles and the chain over
        // the joint, unless it's the run's end.
        let next = if k + 1 < count {
            Some(&frames[k + 1])
        } else if run.closed {
            Some(&frames[0])
        } else {
            None
        };
        let Some(next) = next else { continue };
        let centre = frame.at(1.0, middle, 0.0) + forward * (joint / 2.0);
        add(
            &mut pins,
            steel::bar(
                centre + DVec3::Y * (80.0 * MM),
                centre + DVec3::Y * ((shape.top() + PIN_OVER) * MM),
                frame.right,
                [PIN / 2.0 * MM; 2],
                [PIN / 2.0 * MM; 2],
                3.0 * MM,
                0.0,
            ),
        );
        let from = frame.at(1.0, middle, shape.top() + CHAIN_UP) - forward * (CHAIN_FROM * MM);
        let to =
            next.at(0.0, middle, next.shape.top() + CHAIN_UP) + next.forward() * (CHAIN_FROM * MM);
        for (at, way) in [(from, forward), (to, -next.forward())] {
            add(&mut pins, eye_bolt(at, way, frame.right));
        }
        add(&mut chains, chain(from, to, frame.right)?);
    }
    let [orange, white] = colours;
    for (name, body, colour, file) in [
        (
            "WaterBarriersOrange",
            orange,
            PLASTIC_ORANGE,
            ORANGE_PLASTIC_MATERIAL,
        ),
        (
            "WaterBarriersWhite",
            white,
            PLASTIC_WHITE,
            WHITE_PLASTIC_MATERIAL,
        ),
    ] {
        let mut shells = piece(name, body, Material::Plastic, colour, true);
        shells.variant = file.to_owned();
        put(out, shells);
    }
    put(
        out,
        piece("WaterBarrierCaps", caps, Material::Plastic, CAP_DARK, false),
    );
    let mut pins = piece("WaterBarrierPins", pins, Material::Metal, STEEL_TINT, false);
    pins.variant = WEATHERED_MATERIAL.to_owned();
    put(out, pins);
    let mut chains = piece(
        "WaterBarrierChains",
        chains,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    chains.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, chains);
    Ok(())
}

/// A short chain from `from` to `to`, sagging between, its links turned
/// by turns flat and upright.
fn chain(from: DVec3, to: DVec3, side: DVec3) -> Result<Body, String> {
    let mut body = Body::default();
    let wire: Vec<DVec2> = (0..4)
        .map(|k| {
            let a = std::f64::consts::TAU * (k as f64 + 0.5) / 4.0;
            DVec2::new(a.cos(), a.sin()) * (WIRE / 2.0 * MM)
        })
        .collect();
    let span = to - from;
    // Hung over the joint between eye bolts on the tops, it hardly sags.
    let sag = (span.length() * 0.05).min(12.0 * MM);
    let point = |t: f64| from + span * t - DVec3::Y * (sag * 4.0 * t * (1.0 - t));
    for k in 0..LINKS {
        let t = (k as f64 + 0.5) / LINKS as f64;
        let centre = point(t);
        let along = (point(t + 0.02) - point(t - 0.02)).normalize_or_zero();
        let across = if k % 2 == 0 {
            side.normalize_or_zero()
        } else {
            along.cross(side).normalize_or_zero()
        };
        let (a, b) = ((LINK[0] + WIRE) / 2.0 * MM, (LINK[1] + WIRE) / 2.0 * MM);
        let ring: Vec<DVec3> = (0..8)
            .map(|j| {
                let turn = std::f64::consts::TAU * j as f64 / 8.0;
                centre + along * (a * turn.cos()) + across * (b * turn.sin())
            })
            .collect();
        let how = Sweep {
            closed: true,
            up: along.cross(across).normalize_or_zero(),
            tile: 8.0,
            ..Sweep::default()
        };
        add(&mut body, profile::sweep(&wire, &ring, &how)?);
    }
    Ok(body)
}

/// An eye bolt standing on a segment's top, its eye at `eye`, the
/// eye's ring facing `way` (along the barrier).
fn eye_bolt(eye: DVec3, way: DVec3, side: DVec3) -> Body {
    let mut body = steel::bar(
        eye - DVec3::Y * ((CHAIN_UP + 4.0) * MM),
        eye - DVec3::Y * (6.0 * MM),
        side,
        [5.0 * MM; 2],
        [5.0 * MM; 2],
        1.0 * MM,
        0.0,
    );
    add(
        &mut body,
        steel::bar(
            eye - way * (8.0 * MM),
            eye + way * (8.0 * MM),
            side,
            [4.0 * MM, 9.0 * MM],
            [4.0 * MM, 9.0 * MM],
            1.0 * MM,
            0.0,
        ),
    );
    body
}

/// One segment's moulded shell in `frame`: the foot round its pockets,
/// the middle with its windows and ribs, and the notched top rail. It
/// collides as one block of its outline.
fn shell(frame: &Frame) -> Body {
    let long = frame.along.length() / MM;
    let at = |s: f64, x: f64, y: f64| frame.at(s / long, x, y);
    let mut body = Body::default();
    // A block from `s[0]` to `s[1]` along, `x` across and `y` up, its
    // long edges (along it, or upright) rounded.
    let along = |body: &mut Body, s: [f64; 2], x: [f64; 2], y: [f64; 2], round: f64| {
        let (xm, ym) = ((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0);
        let half = [(x[1] - x[0]) / 2.0 * MM, (y[1] - y[0]) / 2.0 * MM];
        add(
            body,
            steel::bar(
                at(s[0], xm, ym),
                at(s[1], xm, ym),
                frame.right,
                half,
                half,
                round * MM,
                0.0,
            ),
        );
    };
    let upright = |body: &mut Body, s: [f64; 2], x: [f64; 2], y: [f64; 2], round: f64| {
        let (sm, xm) = ((s[0] + s[1]) / 2.0, (x[0] + x[1]) / 2.0);
        let half = [(x[1] - x[0]) / 2.0 * MM, (s[1] - s[0]) / 2.0 * MM];
        add(
            body,
            steel::bar(
                at(sm, xm, y[0]),
                at(sm, xm, y[1]),
                frame.right,
                half,
                half,
                round * MM,
                0.0,
            ),
        );
    };
    let centres = [long * 0.25, long * 0.75];
    // The foot: blocks between the pockets, a plate over them.
    let pocket = POCKET[0] / 2.0;
    let mut from = 0.0;
    for to in centres.iter().map(|c| c - pocket).chain([long]) {
        along(
            &mut body,
            [from, to],
            [FOOT[1], FOOT[2]],
            [0.0, POCKET[1]],
            ROUND,
        );
        from = to + POCKET[0];
    }
    along(
        &mut body,
        [0.0, long],
        [FOOT[1] + 12.0, FOOT[2] - 12.0],
        [POCKET[1], FOOT[0]],
        ROUND,
    );
    // The middle, its windows right through.
    middle(&mut body, frame, long, &centres);
    for c in centres {
        for way in [-1.0, 1.0] {
            let s = c + way * (WINDOW[0] / 2.0 + RIB[0] / 2.0 + 10.0);
            for x in [
                [MIDDLE[0] - RIB[1], MIDDLE[0] + 5.0],
                [MIDDLE[1] - 5.0, MIDDLE[1] + RIB[1]],
            ] {
                upright(
                    &mut body,
                    [s - RIB[0] / 2.0, s + RIB[0] / 2.0],
                    x,
                    [FOOT[0] - 5.0, RAIL[0] + 5.0],
                    10.0,
                );
            }
        }
    }
    // The top rail, notched in the middle.
    let (top, notch) = (frame.shape.top(), NOTCH[0] / 2.0);
    let rail = [RAIL[1], RAIL[2]];
    along(
        &mut body,
        [0.0, long / 2.0 - notch],
        rail,
        [RAIL[0], top],
        ROUND + 15.0,
    );
    along(
        &mut body,
        [long / 2.0 - notch, long / 2.0 + notch],
        rail,
        [RAIL[0], top - NOTCH[1]],
        ROUND + 15.0,
    );
    along(
        &mut body,
        [long / 2.0 + notch, long],
        rail,
        [RAIL[0], top],
        ROUND + 15.0,
    );
    // It collides as its outline swept from end to end.
    body.pieces.clear();
    body.pieces.push(
        [0.0, long]
            .iter()
            .flat_map(|&s| {
                frame.shape.outline.iter().map(move |&(x, y)| {
                    let p = at(s, x, y);
                    [p.x as f32, p.y as f32, p.z as f32]
                })
            })
            .collect(),
    );
    body
}

/// The shell's recessed middle from the foot to the rail: both faces with
/// the windows `long` mm along at `centres` cut through, round-cornered,
/// the windows' insides and the middle's two ends.
fn middle(body: &mut Body, frame: &Frame, long: f64, centres: &[f64; 2]) {
    let at = |s: f64, x: f64, y: f64| frame.at(s / long, x, y);
    let (low, high) = (FOOT[0] - 5.0, RAIL[0] + 5.0);
    let forward = frame.forward();
    for (k, &c) in centres.iter().enumerate() {
        // This window's share of the face, and the window in it.
        let cell = [long * k as f64 / 2.0, long * (k + 1) as f64 / 2.0];
        let hole = rounded(c, &WINDOW);
        let centre = DVec2::new(c, (WINDOW[1] + WINDOW[2]) / 2.0);
        let corners = [
            DVec2::new(cell[0], low),
            DVec2::new(cell[1], low),
            DVec2::new(cell[1], high),
            DVec2::new(cell[0], high),
        ];
        // Round from the window's middle: each of its points and each of
        // the cell's corners, the face between them in quads.
        let mut turns: Vec<f64> = hole
            .iter()
            .chain(&corners)
            .map(|p| (*p - centre).to_angle())
            .collect();
        turns.sort_by(f64::total_cmp);
        turns.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let rect = corners.to_vec();
        let rays: Vec<(DVec2, DVec2)> = turns
            .iter()
            .map(|&turn| {
                let way = DVec2::from_angle(turn);
                (hit(&hole, centre, way), hit(&rect, centre, way))
            })
            .collect();
        for (x, normal) in [(MIDDLE[0], -frame.right), (MIDDLE[1], frame.right)] {
            for j in 0..rays.len() {
                let (a, b) = (rays[j], rays[(j + 1) % rays.len()]);
                let quad = [a.0, a.1, b.1, b.0].map(|p| at(p.x, x, p.y));
                let uv = [[0.0; 2]; 4];
                steel::face(body, &quad, normal, &uv);
            }
        }
        // The window's inside, facing its middle.
        let middle = at(centre.x, (MIDDLE[0] + MIDDLE[1]) / 2.0, centre.y);
        for j in 0..hole.len() {
            let (a, b) = (hole[j], hole[(j + 1) % hole.len()]);
            let quad = [
                at(a.x, MIDDLE[0], a.y),
                at(b.x, MIDDLE[0], b.y),
                at(b.x, MIDDLE[1], b.y),
                at(a.x, MIDDLE[1], a.y),
            ];
            let edge = (quad[0] + quad[1]) / 2.0;
            let inward = middle - edge;
            let normal = (inward - frame.right * inward.dot(frame.right)).normalize_or_zero();
            steel::face(body, &quad, normal, &[[0.0; 2]; 4]);
        }
    }
    // Its two ends, in the joints.
    for (s, normal) in [(0.0, -forward), (long, forward)] {
        let quad = [
            at(s, MIDDLE[0], low),
            at(s, MIDDLE[1], low),
            at(s, MIDDLE[1], high),
            at(s, MIDDLE[0], high),
        ];
        steel::face(body, &quad, normal, &[[0.0; 2]; 4]);
    }
}

/// A window centred `c` mm along: (along, up) round its outline, its
/// corners rounded.
fn rounded(c: f64, window: &[f64; 4]) -> Vec<DVec2> {
    let [long, from, to, radius] = *window;
    let (hs, hy) = (long / 2.0 - radius, (to - from) / 2.0 - radius);
    let middle = DVec2::new(c, (from + to) / 2.0);
    let steps = 4;
    let mut points = Vec::new();
    for (k, corner) in [(hs, -hy), (hs, hy), (-hs, hy), (-hs, -hy)]
        .into_iter()
        .enumerate()
    {
        for j in 0..=steps {
            let turn = std::f64::consts::FRAC_PI_2 * (k as f64 - 1.0 + j as f64 / steps as f64);
            points.push(middle + DVec2::new(corner.0, corner.1) + DVec2::from_angle(turn) * radius);
        }
    }
    points
}

/// Where a ray from `from` (inside the convex `outline`) along `way`
/// leaves it.
fn hit(outline: &[DVec2], from: DVec2, way: DVec2) -> DVec2 {
    let mut best = f64::MAX;
    for j in 0..outline.len() {
        let (a, b) = (outline[j], outline[(j + 1) % outline.len()]);
        let edge = b - a;
        let cross = way.perp_dot(edge);
        if cross.abs() < 1e-12 {
            continue;
        }
        let t = (a - from).perp_dot(edge) / cross;
        let u = (a - from).perp_dot(way) / cross;
        if t > 0.0 && (-1e-9..=1.0 + 1e-9).contains(&u) {
            best = best.min(t);
        }
    }
    from + way * best
}

/// Lays the worn finish on a segment's shell: round it by how far along
/// and across, up it by height over its foot, the ground at the
/// picture's foot (as `make.py` makes it).
fn wear(body: &mut Body, frame: &Frame) {
    let forward = frame.forward();
    let flat = DVec3::new(frame.along.x, 0.0, frame.along.z)
        .length()
        .max(1e-9);
    for (uv, p) in body.uvs.iter_mut().zip(&body.positions) {
        let p = DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64) - frame.start;
        let (along, across) = (p.dot(forward), p.dot(frame.right));
        let high = p.y - frame.along.y * (along / flat);
        *uv = [
            ((along + across) / WORN_TILE) as f32,
            (-high / WORN_TILE) as f32,
        ];
    }
}
