//! Water-filled plastic barriers: hollow polyethylene segments filled with
//! water on site, 1.83 m long, 810 mm tall and 460 mm across the foot,
//! orange and white by turns. Each has two fork pockets through its foot
//! and a fill cap on top; the segments hook together with knuckles at
//! their ends, a steel pin dropped through them, and a short chain slung
//! over each joint. They don't flare: a work zone's line simply stops.
//! Sizes in millimetres; a unit is 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use super::delineators::lathe;
use super::jersey::{self, Frame, Shape};
use super::steel::{self, GALVANIZED_MATERIAL, MM, WEATHERED_MATERIAL};
use super::{add, piece, point_at, put, right_of};
use crate::roads::Piece;

/// The segment's shape: a near-upright foot, faces leaning in to a round
/// shouldered top, two fork pockets through the foot.
pub(super) const WATER_FILLED: Shape = Shape {
    across: 460.0,
    outline: [
        (0.0, 0.0),
        (18.0, 250.0),
        (92.0, 765.0),
        (135.0, 810.0),
        (325.0, 810.0),
        (368.0, 765.0),
        (442.0, 250.0),
        (460.0, 0.0),
    ],
    segment: 1830.0,
    joint: 60.0,
    precast: false,
    slots: &[(0.27, 360.0, 170.0), (0.73, 360.0, 170.0)],
};

/// A fill cap on each segment's top (radius, height over the top).
const CAP: &[(f64, f64)] = &[(0.0, 22.0), (62.0, 22.0), (70.0, 14.0), (70.0, -5.0)];
/// The knuckles at each end: (height, which end: 0 its start, 1 its end),
/// so a segment's end knuckles sit between the next one's.
const KNUCKLES: [(f64, usize); 4] = [(120.0, 1), (330.0, 0), (540.0, 1), (700.0, 0)];
const KNUCKLE: [f64; 3] = [70.0, 90.0, 80.0];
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

const ORANGE: Color3 = Color3::new(0.93, 0.36, 0.06);
const WHITE: Color3 = Color3::new(0.9, 0.9, 0.88);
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
    let mut knuckles = [Body::default(), Body::default()];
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
        add(&mut colours[k % 2], jersey::segment_body(frame));
        add(
            &mut caps,
            lathe(frame.at(0.5, middle, shape.top()), CAP, 12),
        );
        // Knuckles out of both ends into the joints, hooked between the
        // neighbours'.
        let forward = frame.forward();
        for (high, end) in KNUCKLES {
            if (end == 0 && k == 0 && !run.closed) || (end == 1 && k + 1 == count && !run.closed) {
                continue;
            }
            let (share, way) = if end == 0 { (0.0, -1.0) } else { (1.0, 1.0) };
            let root = frame.at(share, middle, high) - forward * (way * 20.0 * MM);
            let tip = root + forward * (way * (KNUCKLE[0] + 20.0) * MM);
            add(
                &mut knuckles[k % 2],
                steel::bar(
                    root,
                    tip,
                    frame.right,
                    [KNUCKLE[1] / 2.0 * MM, KNUCKLE[2] / 2.0 * MM],
                    [KNUCKLE[1] / 2.0 * MM, KNUCKLE[2] / 2.0 * MM],
                    12.0 * MM,
                    0.0,
                ),
            );
        }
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
    let [orange_knuckles, white_knuckles] = knuckles;
    let mut orange = piece(
        "WaterBarriersOrange",
        orange,
        Material::Plastic,
        ORANGE,
        true,
    );
    add(&mut orange.body, orange_knuckles);
    put(out, orange);
    let mut white = piece("WaterBarriersWhite", white, Material::Plastic, WHITE, true);
    add(&mut white.body, white_knuckles);
    put(out, white);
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
