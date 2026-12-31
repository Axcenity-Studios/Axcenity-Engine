//! A car's two bogies (the wheel frames): each side frame a deep welded
//! box beam with flanges, high over the axleboxes and dipping round the transom, with
//! horn guides either side of each axlebox and a coil spring on it; the
//! transom across with a brake unit to each axle's two discs; a fat air
//! spring and a yaw damper each side carrying the body; axlebox covers
//! with the speed sensor's cable; a sandbox at each end with its pipe
//! down to the rail; and lifeguards before the leading wheels.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::running_gear::add_box;
use super::{TREAD, WHEEL};
use crate::street_kit::{Part, m, shapes};

const FRAME: Color3 = Color3::new(0.3, 0.27, 0.24);
const GEAR: Color3 = Color3::new(0.24, 0.22, 0.2);
const SPRINGS: Color3 = Color3::new(0.42, 0.38, 0.32);
const RUBBER: Color3 = Color3::new(0.09, 0.09, 0.09);
const WHEELS: Color3 = Color3::new(0.33, 0.29, 0.25);
const DISCS: Color3 = Color3::new(0.3, 0.29, 0.28);
const LINES: Color3 = Color3::new(0.08, 0.08, 0.08);

/// How far out the bogies' side frames are, outside the wheels.
pub(super) const SIDE_FRAME: f64 = TREAD + 0.25;
/// Half a side frame's length.
const FRAME_HALF: f64 = 1.85;
/// Half the side frame's web's depth and the flanges' width across.
const WEB_HALF: f64 = 0.13;
const FLANGE: f64 = 0.24;
/// The side frame's line's height over the axleboxes and between them.
const HIGH: f64 = 0.8;
const LOW: f64 = 0.64;

/// The side frame's middle line (along from the bogie's middle, up):
/// high over the axleboxes, low between them round the transom.
const LINE: [(f64, f64); 6] = [
    (-FRAME_HALF, HIGH),
    (-0.95, HIGH),
    (-0.6, LOW),
    (0.6, LOW),
    (0.95, HIGH),
    (FRAME_HALF, HIGH),
];

/// A bar from `a` to `b` (metres), `width` across and `depth` deep,
/// its width turned square to `up`.
fn beam(body: &mut Body, a: DVec3, b: DVec3, width: f64, depth: f64, up: DVec3) {
    shapes::add(
        body,
        shapes::bar(a * m(1.0), b * m(1.0), m(width), m(depth), up, 0.0),
    );
}

/// A disc or drum turned about Z at `middle` (metres): `rings` are
/// (along Z from `middle`, radius) pairs.
fn turned(body: &mut Body, middle: DVec3, axis: DVec3, rings: &[(f64, f64)], sides: usize) {
    let rings: Vec<(f64, f64)> = rings.iter().map(|&(a, r)| (m(a), m(r))).collect();
    shapes::add(
        body,
        shapes::lathe(middle * m(1.0), axis, &rings, sides, false),
    );
}

/// A car's two bogies, their middles `centres` either side of the car's,
/// each with two wheelsets `wheelbase` either side of its middle on
/// wheels of radius `wheel` (metres); their frames and springs sit as
/// much lower than the regional car's as their wheels are smaller. If
/// `guarded` (+1 or -1), the bogie at that end has lifeguards before
/// its outer wheels.
pub(super) fn bogies(centres: f64, wheelbase: f64, wheel: f64, guarded: Option<f64>) -> Vec<Part> {
    build(&[-centres, centres], wheelbase, wheel, guarded)
}

/// One bogie of [`bogies`], the one at the car's front (+X, `centres`
/// ahead of its middle), with lifeguards when `guarded`, moved so its own
/// middle is at X 0 (its outer end toward +X): a running train turns
/// each bogie to the track under it (`train.rs`), and draws the one at a
/// car's back as this one turned round.
pub(super) fn bogie(centres: f64, wheelbase: f64, wheel: f64, guarded: bool) -> Vec<Part> {
    let mut parts = build(&[centres], wheelbase, wheel, guarded.then_some(1.0));
    let back = m(centres) as f32;
    for part in &mut parts {
        for p in &mut part.body.positions {
            p[0] -= back;
        }
        for piece in &mut part.body.pieces {
            for p in piece {
                p[0] -= back;
            }
        }
    }
    parts
}

/// The bogies of [`bogies`] whose middles are at each of `middles`
/// (metres along the car).
fn build(middles: &[f64], wheelbase: f64, wheel: f64, guarded: Option<f64>) -> Vec<Part> {
    let lift = wheel - WHEEL;
    let mut frames = Body::default();
    let mut gear = Body::default();
    let mut springs = Body::default();
    let mut air = Body::default();
    let mut wheels = Body::default();
    let mut discs = Body::default();
    let mut lines = Body::default();
    for &bogie in middles {
        let at = |x: f64, y: f64, z: f64| DVec3::new(bogie + x, y + lift, z);
        for z in [-SIDE_FRAME, SIDE_FRAME] {
            let out = z.signum();
            // The side frame: a web with a flange along its top and its
            // bottom, each piece along the line, and a plate shutting
            // each end.
            for w in LINE.windows(2) {
                let (a, b) = (at(w[0].0, w[0].1, z), at(w[1].0, w[1].1, z));
                beam(&mut frames, a, b, 0.14, 2.0 * WEB_HALF, DVec3::Z);
                for y in [-WEB_HALF, WEB_HALF] {
                    let up = DVec3::Y * y;
                    beam(&mut frames, a + up, b + up, FLANGE, 0.03, DVec3::Y);
                }
            }
            for end in [-1.0, 1.0] {
                let x = end * FRAME_HALF;
                add_box(
                    &mut frames,
                    [bogie + x - 0.03, HIGH - WEB_HALF + lift, z - FLANGE / 2.0],
                    [bogie + x + 0.03, HIGH + WEB_HALF + lift, z + FLANGE / 2.0],
                    0.005,
                );
                // A sandbox on the frame's end, its pipe down to just
                // before the wheel's tread.
                let sx = end * (FRAME_HALF - 0.25);
                add_box(
                    &mut gear,
                    [bogie + sx - 0.14, 0.62 + lift, z - out * 0.32],
                    [bogie + sx + 0.14, 0.82 + lift, z - out * 0.12],
                    0.02,
                );
                let wx = end * (wheelbase + wheel + 0.06);
                let pipe = [
                    at(sx, 0.62, z - out * 0.22),
                    at(sx, 0.4, z - out * 0.22),
                    at(wx, 0.14, out * TREAD),
                    at(wx, 0.08, out * TREAD),
                ];
                shapes::add(
                    &mut lines,
                    shapes::tube(&pipe.map(|p| p * m(1.0)), m(0.02), 5),
                );
            }
            // An air spring on the frame's low middle carrying the body,
            // and a yaw damper outside it.
            let top = LOW + WEB_HALF + 0.015;
            turned(
                &mut air,
                at(0.0, top, z * 0.97),
                DVec3::Y,
                &[
                    (0.0, 0.0),
                    (0.0, 0.2),
                    (0.03, 0.26),
                    (0.1, 0.3),
                    (0.16, 0.27),
                    (0.2, 0.22),
                    (0.2, 0.0),
                ],
                20,
            );
            let side = out * (SIDE_FRAME + 0.15);
            beam(
                &mut gear,
                at(0.95, 0.9, side),
                at(-0.35, 0.74, side),
                0.07,
                0.07,
                DVec3::Z,
            );
            turned(
                &mut gear,
                at(0.95, 0.9, side),
                DVec3::Z,
                &[(-0.05, 0.05), (0.05, 0.05)],
                8,
            );
            for axle in [-wheelbase, wheelbase] {
                // The axlebox, a horn guide either side of it hanging
                // from the frame, and a coil spring on it under the frame.
                add_box(
                    &mut frames,
                    [bogie + axle - 0.17, wheel - 0.13, z - 0.11],
                    [bogie + axle + 0.17, wheel + 0.12, z + 0.11],
                    0.03,
                );
                for g in [-1.0, 1.0] {
                    let gx = bogie + axle + g * 0.215;
                    add_box(
                        &mut gear,
                        [gx - 0.035, wheel - 0.02, z - 0.09],
                        [gx + 0.035, HIGH - WEB_HALF + lift, z + 0.09],
                        0.01,
                    );
                }
                let coil_from = wheel + 0.12;
                let coil_to = HIGH - WEB_HALF - 0.015 + lift;
                let coil: Vec<(f64, f64)> = (0..=10)
                    .map(|k| {
                        let y = (coil_to - coil_from) * k as f64 / 10.0;
                        (y, if k % 2 == 0 { 0.1 } else { 0.082 })
                    })
                    .collect();
                turned(
                    &mut springs,
                    DVec3::new(bogie + axle, coil_from, z),
                    DVec3::Y,
                    &coil,
                    14,
                );
                // The axlebox's round cover on its outer face, and the
                // speed sensor's cable from it up into the frame.
                let face = z + out * 0.11;
                turned(
                    &mut gear,
                    DVec3::new(bogie + axle, wheel, face),
                    DVec3::Z * out,
                    &[
                        (0.0, 0.0),
                        (0.0, 0.13),
                        (0.04, 0.13),
                        (0.05, 0.09),
                        (0.07, 0.0),
                    ],
                    16,
                );
                let tip = DVec3::new(bogie + axle, wheel, face + out * 0.06);
                let cable = [
                    tip,
                    tip + DVec3::new(0.0, 0.05, out * 0.05),
                    tip + DVec3::new(-0.1, 0.2, out * 0.05),
                    tip + DVec3::new(-0.25, 0.3, out * 0.0),
                    DVec3::new(bogie + axle - 0.3, HIGH - WEB_HALF + lift, z + out * 0.08),
                ];
                shapes::add(
                    &mut lines,
                    shapes::tube(&cable.map(|p| p * m(1.0)), m(0.012), 5),
                );
            }
        }
        // The transom across between the side frames, with a brake unit
        // reaching out from it to each disc.
        add_box(
            &mut frames,
            [bogie - 0.24, LOW - 0.08 + lift, -SIDE_FRAME + 0.07],
            [bogie + 0.24, LOW + 0.1 + lift, SIDE_FRAME - 0.07],
            0.02,
        );
        for axle in [-wheelbase, wheelbase] {
            let x = bogie + axle;
            let toward = -axle.signum();
            for z in [-0.36, 0.36] {
                // A disc each side of the axle's middle, vented (two
                // plates and a gap), and its caliper on the transom side.
                turned(
                    &mut discs,
                    DVec3::new(x, wheel, z - 0.04),
                    DVec3::Z,
                    &[
                        (0.0, 0.11),
                        (0.0, 0.29),
                        (0.03, 0.29),
                        (0.03, 0.27),
                        (0.05, 0.27),
                        (0.05, 0.29),
                        (0.08, 0.29),
                        (0.08, 0.11),
                    ],
                    24,
                );
                let cx = x + toward * 0.27;
                add_box(
                    &mut gear,
                    [cx - 0.07, wheel - 0.05, z - 0.1],
                    [cx + 0.07, wheel + 0.15, z + 0.1],
                    0.02,
                );
                beam(
                    &mut gear,
                    DVec3::new(cx, wheel + 0.1, z),
                    DVec3::new(bogie - toward * 0.24, 0.7 + lift, z),
                    0.1,
                    0.08,
                    DVec3::Y,
                );
            }
            for z in [-1.0, 1.0] {
                // A wheel turned about the axle, its flange inside the
                // rail and its tread on the rail's head.
                turned(
                    &mut wheels,
                    DVec3::new(x, wheel, z * (TREAD - 0.07)),
                    DVec3::Z * z,
                    &[
                        (0.0, wheel * 0.4),
                        (0.0, wheel + 0.03),
                        (0.03, wheel + 0.03),
                        (0.035, wheel),
                        (0.135, wheel - 0.01),
                        (0.135, wheel * 0.4),
                    ],
                    24,
                );
            }
            turned(
                &mut wheels,
                DVec3::new(x, wheel, -SIDE_FRAME),
                DVec3::Z,
                &[(0.0, 0.09), (2.0 * SIDE_FRAME, 0.09)],
                12,
            );
        }
        // Lifeguards: a plate hung before each outer wheel, low over the
        // rail, on the bogie at the cab's end.
        if guarded.is_some_and(|end| end * bogie > 0.0) {
            let x = bogie + bogie.signum() * (FRAME_HALF + 0.05);
            for z in [-TREAD, TREAD] {
                add_box(
                    &mut gear,
                    [x - 0.025, 0.12, z - 0.13],
                    [x + 0.025, HIGH + lift, z + 0.13],
                    0.01,
                );
            }
            add_box(
                &mut gear,
                [x - 0.06, 0.78 + lift, -SIDE_FRAME],
                [x + 0.06, 0.9 + lift, SIDE_FRAME],
                0.01,
            );
        }
    }
    vec![
        Part::new("CarBogies", frames, Material::Plastic, FRAME),
        Part::new("CarBogieGear", gear, Material::Plastic, GEAR),
        Part::new("CarSprings", springs, Material::Metal, SPRINGS),
        Part::new("CarAirSprings", air, Material::Rubber, RUBBER),
        Part::new("CarWheels", wheels, Material::Metal, WHEELS),
        Part::new("CarBrakeDiscs", discs, Material::Metal, DISCS),
        Part::new("CarPipes", lines, Material::Rubber, LINES),
    ]
}
