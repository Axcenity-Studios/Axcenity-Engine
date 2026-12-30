//! What a car's shell carries: its windows in black frames, its doors,
//! the amber line, the cab's raised gangway surround, windscreens and
//! lamps, the skirt under the cab and the bellows at the gangway end.
//! Panels lie on the shell, following its lean.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{
    BODY_LENGTH, CAB, CAB_WRAP, SOLE, WAIST, WINDOW_BOTTOM, WINDOW_TOP, face_at, face_normal,
};
use crate::street_kit::{Part, m, shapes};

const GLASS: Color3 = Color3::new(0.3, 0.36, 0.38);
const DARK_GLASS: Color3 = Color3::new(0.05, 0.07, 0.08);
const TRIM: Color3 = Color3::new(0.08, 0.08, 0.09);
const DOORS: Color3 = Color3::new(0.84, 0.85, 0.86);
const DOOR_INSIDES: Color3 = Color3::new(0.76, 0.76, 0.74);
const LINE: Color3 = Color3::new(0.9, 0.45, 0.08);
const RUBBER: Color3 = Color3::new(0.06, 0.06, 0.06);
const HEADLIGHT: Color3 = Color3::new(0.92, 0.92, 0.88);
const TAIL_LIGHT: Color3 = Color3::new(0.55, 0.04, 0.03);
const HEADLIGHT_LIT: Color3 = Color3::new(1.0, 0.97, 0.88);
const TAIL_LIGHT_LIT: Color3 = Color3::new(1.0, 0.06, 0.03);
const STEP: Color3 = Color3::new(0.45, 0.46, 0.47);
const NOSING: Color3 = Color3::new(0.95, 0.78, 0.1);

/// The middles of the two doors on each side, from the car's middle.
pub const DOOR_AT: f64 = BODY_LENGTH / 2.0 - 3.1;
pub const DOOR_HALF: f64 = 0.65;
/// The doorways' sill and head, metres over the rails.
pub const DOOR_BOTTOM: f64 = 1.12;
pub const DOOR_TOP: f64 = 3.0;
/// The step under each doorway: its tread's height and how far out from
/// the middle it reaches, metres (a platform's edge is 1.65 m out, 0.76
/// m up, and the floor 1.15 m up).
pub const STEP_AT: f64 = 0.95;
pub const STEP_OUT: f64 = 1.52;
/// How far a door's leaf stands out from the side when shut, metres.
const LEAF_PROUD: f64 = 0.015;

/// The side's distance out from the middle at height `y`, metres: the
/// section's sides between its rounded foot and its cant rail.
fn side_at(y: f64) -> f64 {
    const SIDE: [(f64, f64); 6] = [
        (1.03, 1.29),
        (1.1, 1.34),
        (1.22, 1.35),
        (WAIST, 1.35),
        (2.6, 1.33),
        (3.2, 1.24),
    ];
    let y = y.clamp(SIDE[0].0, SIDE[5].0);
    let k = SIDE.windows(2).position(|w| y <= w[1].0).unwrap_or(4);
    let ((y0, z0), (y1, z1)) = (SIDE[k], SIDE[k + 1]);
    z0 + (z1 - z0) * (y - y0) / (y1 - y0)
}

/// Heights between `y0` and `y1` split where the surface bends.
fn spans(y0: f64, y1: f64, bends: &[f64]) -> Vec<(f64, f64)> {
    let mut cuts = vec![y0];
    cuts.extend(bends.iter().copied().filter(|&b| b > y0 && b < y1));
    cuts.push(y1);
    cuts.windows(2).map(|w| (w[0], w[1])).collect()
}

/// A panel standing `proud` metres off both of the car's sides, from
/// `x0` to `x1` along it and `y0` to `y1` up it.
fn side_panel(body: &mut Body, x: (f64, f64), y: (f64, f64), proud: f64) {
    side_panel_on(body, x, y, proud, &[-1.0, 1.0]);
}

/// [`side_panel`] on the given sides only (1 is +Z).
fn side_panel_on(body: &mut Body, x: (f64, f64), y: (f64, f64), proud: f64, sides: &[f64]) {
    let thick = proud + 0.02;
    for &s in sides {
        for (ya, yb) in spans(y.0, y.1, &[1.1, 1.22, WAIST, 2.6]) {
            let (za, zb) = (side_at(ya), side_at(yb));
            let up = DVec3::new(0.0, yb - ya, s * (zb - za)).normalize();
            let out = DVec3::new(0.0, -s * up.z, s * up.y);
            let middle = DVec3::new((x.0 + x.1) / 2.0, (ya + yb) / 2.0, s * (za + zb) / 2.0)
                + out * (proud - thick / 2.0);
            shapes::add(
                body,
                shapes::bevel_box(
                    middle / 0.35,
                    [DVec3::X, up, out],
                    [
                        m((x.1 - x.0) / 2.0),
                        m(up_length(ya, yb, za, zb) / 2.0),
                        m(thick / 2.0),
                    ],
                    m(0.004),
                    false,
                ),
            );
        }
    }
}

fn up_length(ya: f64, yb: f64, za: f64, zb: f64) -> f64 {
    ((yb - ya).powi(2) + (zb - za).powi(2)).sqrt()
}

/// A panel standing `proud` metres off the cab's face, from `z0` to `z1`
/// across it and `y0` to `y1` up it.
fn face_panel(body: &mut Body, z: (f64, f64), y: (f64, f64), proud: f64) {
    let thick = proud + 0.02;
    for (ya, yb) in spans(y.0, y.1, &[WAIST]) {
        let (xa, xb) = (face_at(ya), face_at(yb));
        let up = DVec3::new(xb - xa, yb - ya, 0.0).normalize();
        let out = DVec3::new(up.y, -up.x, 0.0);
        let middle = DVec3::new((xa + xb) / 2.0, (ya + yb) / 2.0, (z.0 + z.1) / 2.0)
            + out * (proud - thick / 2.0);
        shapes::add(
            body,
            shapes::bevel_box(
                middle / 0.35,
                [DVec3::Z, up, out],
                [
                    m((z.1 - z.0) / 2.0),
                    m(up_length(ya, yb, xa, xb) / 2.0),
                    m(thick / 2.0),
                ],
                m(0.006),
                false,
            ),
        );
    }
}

/// The side windows over openings in the shell, each from `x0` to `x1`
/// along the car: seven between the doors and one beyond each door.
pub fn side_windows() -> Vec<(f64, f64)> {
    let half = BODY_LENGTH / 2.0;
    let pitch = (2.0 * (DOOR_AT - DOOR_HALF) - 0.6) / 7.0;
    let mut windows = vec![(-(half - 1.6) - 0.4, -(half - 1.6) + 0.4)];
    windows.extend((0..7).map(|k| {
        let x = -3.0 * pitch + k as f64 * pitch;
        (x - 0.9, x + 0.9)
    }));
    windows.push((half - 1.67 - 0.4, half - 1.67 + 0.4));
    windows
}

/// A closed outline round the gangway door on the cab's face, metres
/// (across, up): `w` out either side, from `bottom` to `top`, its top
/// corners rounded over `top_round` and its bottom ones `bottom_round`.
/// Its straight runs are stepped so it follows the face's bend.
fn surround(w: f64, bottom: f64, top: f64, top_round: f64, bottom_round: f64) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    let corner = |points: &mut Vec<(f64, f64)>, centre: (f64, f64), r: f64, from: f64| {
        for k in 0..=6 {
            let a = (from + 90.0 * k as f64 / 6.0).to_radians();
            points.push((centre.0 + r * a.cos(), centre.1 + r * a.sin()));
        }
    };
    let run = |points: &mut Vec<(f64, f64)>, a: (f64, f64), b: (f64, f64)| {
        let steps = ((b.1 - a.1).abs() / 0.1).ceil().max(1.0) as usize;
        for k in 1..steps {
            let t = k as f64 / steps as f64;
            points.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    };
    corner(
        &mut points,
        (w - bottom_round, bottom + bottom_round),
        bottom_round,
        -90.0,
    );
    run(
        &mut points,
        (w, bottom + bottom_round),
        (w, top - top_round),
    );
    corner(
        &mut points,
        (w - top_round, top - top_round),
        top_round,
        0.0,
    );
    corner(
        &mut points,
        (-w + top_round, top - top_round),
        top_round,
        90.0,
    );
    run(
        &mut points,
        (-w, top - top_round),
        (-w, bottom + bottom_round),
    );
    corner(
        &mut points,
        (-w + bottom_round, bottom + bottom_round),
        bottom_round,
        180.0,
    );
    points.push(points[0]);
    points
}

/// The stretches along a side clear of the doors (and of the cab's
/// yellow), from the gangway end to the front.
fn clear_runs(cab: bool, gangway_margin: f64) -> [(f64, f64); 3] {
    let half = BODY_LENGTH / 2.0;
    let front = if cab {
        half - CAB_WRAP - 0.02
    } else {
        half - gangway_margin
    };
    [
        (-half + gangway_margin, -DOOR_AT - DOOR_HALF - 0.02),
        (-DOOR_AT + DOOR_HALF + 0.02, DOOR_AT - DOOR_HALF - 0.02),
        (DOOR_AT + DOOR_HALF + 0.02, front),
    ]
}

/// The parts a car's shell carries, its cab at +X when `cab`.
pub fn dress(cab: bool) -> Vec<Part> {
    let half = BODY_LENGTH / 2.0;
    let (mut glass, mut trim, mut doors_dark, mut line) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let (mut dark, mut step, mut nosing) = (Body::default(), Body::default(), Body::default());
    // A side window: see-through glass over the shell's opening in a
    // black rubber frame round its edge.
    for (x0, x1) in side_windows() {
        let (y0, y1) = (WINDOW_BOTTOM, WINDOW_TOP);
        side_panel(&mut glass, (x0, x1), (y0, y1), 0.004);
        side_panel(
            &mut trim,
            (x0 - 0.04, x1 + 0.04),
            (y0 - 0.04, y0 + 0.012),
            0.01,
        );
        side_panel(
            &mut trim,
            (x0 - 0.04, x1 + 0.04),
            (y1 - 0.012, y1 + 0.04),
            0.01,
        );
        for x in [(x0 - 0.04, x0 + 0.012), (x1 - 0.012, x1 + 0.04)] {
            side_panel(&mut trim, x, (y0, y1), 0.01);
        }
    }
    // Dark glass where there's nothing behind to see: the cab's small
    // side window and the doors' windows, each in its frame.
    let framed = |dark: &mut Body, trim: &mut Body, x: (f64, f64), y: (f64, f64), proud: f64| {
        side_panel(
            trim,
            (x.0 - 0.04, x.1 + 0.04),
            (y.0 - 0.04, y.1 + 0.04),
            proud - 0.006,
        );
        side_panel(dark, x, y, proud);
    };
    if cab {
        framed(
            &mut dark,
            &mut trim,
            (half - 0.75, half - 0.36),
            (2.1, 2.8),
            0.014,
        );
    }
    // The amber line low along each side.
    for run in clear_runs(cab, 0.12) {
        side_panel(&mut line, run, (1.3, 1.36), 0.006);
    }
    // Each doorway (its leaves are their own models, [`door_leaf`]): a
    // dark reveal round it from the skin in to the saloon's wall, and a
    // step under it.
    for c in [-DOOR_AT, DOOR_AT] {
        let (x0, x1) = (c - DOOR_HALF, c + DOOR_HALF);
        for s in [-1.0, 1.0] {
            let z = |y: f64| s * side_at(y);
            for x in [x0, x1] {
                for (ya, yb) in spans(DOOR_BOTTOM, DOOR_TOP, &[1.22, WAIST, 2.6]) {
                    let (za, zb) = (z(ya), z(yb));
                    let inner = s * 1.22;
                    shapes::add(
                        &mut doors_dark,
                        shapes::mbox(
                            [x - 0.02, ya, za.min(zb).min(inner)],
                            [x + 0.02, yb, za.max(zb).max(inner)],
                            0.0,
                            false,
                        ),
                    );
                }
            }
            let inner = s * 1.22;
            let head = z(DOOR_TOP);
            shapes::add(
                &mut doors_dark,
                shapes::mbox(
                    [x0, DOOR_TOP - 0.02, head.min(inner)],
                    [x1, DOOR_TOP + 0.02, head.max(inner)],
                    0.0,
                    false,
                ),
            );
            let (za, zb) = (s * (super::HALF_WIDTH - 0.05), s * STEP_OUT);
            shapes::add(
                &mut step,
                shapes::mbox(
                    [x0 + 0.05, STEP_AT - 0.06, za.min(zb)],
                    [x1 - 0.05, STEP_AT, za.max(zb)],
                    0.01,
                    false,
                ),
            );
            // Its yellow nosing.
            let edge = s * (STEP_OUT - 0.04);
            shapes::add(
                &mut nosing,
                shapes::mbox(
                    [x0 + 0.05, STEP_AT - 0.005, edge.min(s * STEP_OUT)],
                    [x1 - 0.05, STEP_AT + 0.004, edge.max(s * STEP_OUT)],
                    0.0,
                    false,
                ),
            );
        }
    }
    let mut parts = Vec::new();
    if cab {
        // The gangway door's surround: thick ribbed rubber standing
        // off the face round the door, its top corners rounded.
        let mut rubber = Body::default();
        for rib in 0..4 {
            let o = 0.045 + 0.07 * rib as f64;
            let outline = surround(0.38 + o, 1.12 - o, 3.1 + o, 0.16 + o, 0.05 + o);
            let points: Vec<DVec3> = outline
                .iter()
                .map(|&(z, y)| (DVec3::new(face_at(y), y, z) + face_normal(y) * 0.05) / 0.35)
                .collect();
            shapes::add(&mut rubber, shapes::tube(&points, m(0.045), 6));
        }
        parts.push(Part::new(
            "CarGangwayRubber",
            rubber,
            Material::Rubber,
            RUBBER,
        ));
        // The windscreens either side, tall, set in black, each with its
        // wiper; a destination panel over one.
        let mut wipers = Body::default();
        for s in [-1.0, 1.0f64] {
            let z = |a: f64, b: f64| if s > 0.0 { (a, b) } else { (-b, -a) };
            face_panel(&mut trim, z(0.71, 1.16), (1.7, 2.9), 0.006);
            face_panel(&mut dark, z(0.74, 1.12), (1.74, 2.86), 0.012);
            face_panel(&mut trim, z(0.72, 1.12), (1.38, 1.62), 0.01);
            let on_face =
                |z: f64, y: f64| (DVec3::new(face_at(y), y, s * z) + face_normal(y) * 0.03) / 0.35;
            shapes::add(
                &mut wipers,
                shapes::bar(
                    on_face(0.8, 1.8),
                    on_face(1.0, 2.55),
                    m(0.025),
                    m(0.02),
                    face_normal(2.0),
                    m(0.005),
                ),
            );
        }
        face_panel(&mut trim, (-1.08, -0.76), (2.93, 3.07), 0.014);
        parts.push(Part::new("CarWipers", wipers, Material::Plastic, TRIM));
        // The plow under the cab in its warning yellow: two halves raking
        // forward to a shallow point either side of a gap the coupler
        // shows through, their bottoms low over the rails.
        let mut skirt = Body::default();
        for side in [-1.0, 1.0] {
            // Its sides lean in toward its foot, so it reads as a plow
            // and not a box from the side.
            let (inner, outer, foot) = (side * PLOW_GAP, side * 1.25, side * 0.92);
            let back = half - 1.2;
            let (top, low_in, low_out) = (SOLE + 0.25, 0.3, 0.4);
            let p = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
            corners8(
                &mut skirt,
                [
                    p(back, low_in, inner),
                    p(half + 0.18, low_in, inner),
                    p(half - 0.4, low_out, foot),
                    p(back + 0.3, low_out, foot),
                    p(back, top, inner),
                    p(half + 0.06, top, inner),
                    p(half - 0.3, top, outer),
                    p(back, top, outer),
                ],
            );
        }
        // Behind the gap, the dark well the coupler stands in.
        shapes::add(
            &mut dark,
            shapes::mbox(
                [half - 0.6, 0.62, -PLOW_GAP],
                [half - 0.4, SOLE + 0.2, PLOW_GAP],
                0.0,
                false,
            ),
        );
        parts.push(Part::new("CarSkirts", skirt, Material::SmoothPlastic, CAB));
    }
    // The bellows of the gangway to the next car, ribbed.
    let mut bellows = Body::default();
    shapes::add(
        &mut bellows,
        shapes::mbox(
            [-half - 0.34, 1.12, -0.55],
            [-half + 0.02, 3.05, 0.55],
            0.05,
            false,
        ),
    );
    for k in 0..4 {
        let x = -half - 0.05 - 0.08 * k as f64;
        shapes::add(
            &mut bellows,
            shapes::mbox(
                [x - 0.015, 1.1, -0.58],
                [x + 0.015, 3.08, 0.58],
                0.01,
                false,
            ),
        );
    }
    parts.extend([
        Part::new("CarWindows", glass, Material::Glass, GLASS),
        Part::new("CarDarkGlass", dark, Material::SmoothPlastic, DARK_GLASS),
        Part::new("CarDoorways", doors_dark, Material::SmoothPlastic, TRIM),
        Part::new("CarSteps", step, Material::Metal, STEP),
        Part::new("CarStepEdges", nosing, Material::SmoothPlastic, NOSING),
        Part::new("CarLines", line, Material::SmoothPlastic, LINE),
        Part::new("CarTrim", trim, Material::Plastic, TRIM),
        Part::new("CarBellows", bellows, Material::Rubber, RUBBER),
    ]);
    parts
}

/// Half a door's width: each doorway is shut by two leaves.
pub const LEAF_HALF: f64 = DOOR_HALF / 2.0;

/// One leaf of a sliding plug door, shut, on the car's +Z side with its
/// middle at X = 0: a panel following the side's lean, a clear window in
/// a black frame, and a rubber edge down each side where it meets the
/// other leaf or the doorway. It collides, so a shut door shuts its
/// doorway. Every leaf is this one moved (and turned half round for the
/// car's other side).
pub fn door_leaf() -> Vec<Part> {
    let (mut panel, mut glass, mut rubber) = (Body::default(), Body::default(), Body::default());
    let x = (-LEAF_HALF, LEAF_HALF);
    let y = (DOOR_BOTTOM, DOOR_TOP);
    // The window, (along, up) from and to, and its rubber round it.
    let (w0, w1, h0, h1) = (-0.2, 0.2, 2.05, 2.8);
    let (f0, f1, g0, g1) = (w0 - 0.04, w1 + 0.04, h0 - 0.04, h1 + 0.04);
    // The leaf's panel round the window's rubber, and its window clear
    // glass so riders see out through it.
    for (a, b) in [
        ((x.0, y.0), (x.1, g0)),
        ((x.0, g1), (x.1, y.1)),
        ((x.0, g0), (f0, g1)),
        ((f1, g0), (x.1, g1)),
    ] {
        side_panel_on(&mut panel, (a.0, b.0), (a.1, b.1), LEAF_PROUD, &[1.0]);
    }
    for (a, b) in [
        ((f0, g0), (f1, h0)),
        ((f0, h1), (f1, g1)),
        ((f0, h0), (w0, h1)),
        ((w1, h0), (f1, h1)),
    ] {
        side_panel_on(
            &mut rubber,
            (a.0, b.0),
            (a.1, b.1),
            LEAF_PROUD + 0.007,
            &[1.0],
        );
    }
    side_panel_on(&mut glass, (w0, w1), (h0, h1), LEAF_PROUD - 0.004, &[1.0]);
    side_panel_on(
        &mut rubber,
        (x.0, x.0 + 0.014),
        y,
        LEAF_PROUD + 0.005,
        &[1.0],
    );
    side_panel_on(
        &mut rubber,
        (x.1 - 0.014, x.1),
        y,
        LEAF_PROUD + 0.005,
        &[1.0],
    );
    // A grab handle by its inner edge.
    side_panel_on(
        &mut rubber,
        (-0.27, -0.25),
        (1.55, 1.85),
        LEAF_PROUD + 0.02,
        &[1.0],
    );
    // Its inside: a pale panel round the window, a reveal from it out to
    // the glass, and a handle.
    let mut inside = Body::default();
    let (z0, z1) = (side_at(WAIST) - 0.115, side_at(WAIST) - 0.11);
    for (a, b) in [
        ([x.0, y.0], [x.1, h0]),
        ([x.0, h1], [x.1, y.1]),
        ([x.0, h0], [w0, h1]),
        ([w1, h0], [x.1, h1]),
    ] {
        shapes::add(
            &mut inside,
            shapes::mbox([a[0], a[1], z0], [b[0], b[1], z1], 0.0, false),
        );
    }
    let out = side_at(WAIST) - 0.02;
    for (a, b) in [
        ([w0, h0 - 0.01], [w1, h0]),
        ([w0, h1], [w1, h1 + 0.01]),
        ([w0 - 0.01, h0 - 0.01], [w0, h1 + 0.01]),
        ([w1, h0 - 0.01], [w1 + 0.01, h1 + 0.01]),
    ] {
        shapes::add(
            &mut inside,
            shapes::mbox([a[0], a[1], z1], [b[0], b[1], out], 0.0, false),
        );
    }
    shapes::add(
        &mut rubber,
        shapes::mbox([-0.27, 1.55, z0 - 0.03], [-0.25, 1.85, z0], 0.005, false),
    );
    let mut solid = Body::default();
    solid.pieces.extend(
        shapes::mbox(
            [x.0, y.0, side_at(WAIST) - 0.12],
            [x.1, y.1, side_at(WAIST) + LEAF_PROUD],
            0.0,
            true,
        )
        .pieces,
    );
    vec![
        Part::new("CarDoors", panel, Material::SmoothPlastic, DOORS),
        Part::new("CarDoorGlass", glass, Material::Glass, GLASS),
        Part::new("CarDoorRubber", rubber, Material::Rubber, RUBBER),
        Part::new(
            "CarDoorInsides",
            inside,
            Material::SmoothPlastic,
            DOOR_INSIDES,
        ),
        Part::new("CarDoorLeaf", solid, Material::SmoothPlastic, DOORS).colliding(),
    ]
}

/// A cab's lamps, in the car's own space: its two white headlights, lit
/// when `head` (its end leads), and its two red tail lights, lit when
/// `tail` (its end is last).
pub fn lamps(head: bool, tail: bool) -> Vec<Part> {
    let (mut white, mut red) = (Body::default(), Body::default());
    for s in [-1.0, 1.0] {
        for (z, lens) in [(0.83, &mut white), (1.02, &mut red)] {
            let base = DVec3::new(m(face_at(1.5) + 0.005), m(1.5), m(s * z));
            shapes::add(
                lens,
                shapes::lathe(
                    base,
                    DVec3::X,
                    &[(0.0, m(0.075)), (m(0.025), m(0.075)), (m(0.03), 0.0)],
                    20,
                    false,
                ),
            );
        }
    }
    let lens = |name, body, lit: bool, dark: Color3, glow: Color3| {
        if lit {
            Part::new(name, body, Material::Neon, glow)
        } else {
            Part::new(name, body, Material::SmoothPlastic, dark)
        }
    };
    vec![
        lens("CarHeadlights", white, head, HEADLIGHT, HEADLIGHT_LIT),
        lens("CarTailLights", red, tail, TAIL_LIGHT, TAIL_LIGHT_LIT),
    ]
}

/// Half the gap in the cab's plow the coupler shows through, metres.
const PLOW_GAP: f64 = 0.32;

/// A solid with six flat four-cornered faces, its `corners` (metres)
/// the bottom four round and then the top four above them, added to
/// `body` in units, each face facing out.
fn corners8(body: &mut Body, corners: [DVec3; 8]) {
    let middle = corners.iter().copied().sum::<DVec3>() / 8.0;
    let faces = [
        [0, 1, 2, 3],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ];
    for face in faces {
        let q = face.map(|k| corners[k]);
        let mut normal = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
        let mut order = [0, 1, 2, 3];
        if normal.dot((q[0] + q[2]) / 2.0 - middle) < 0.0 {
            normal = -normal;
            order = [0, 3, 2, 1];
        }
        let start = body.positions.len() as u32;
        for &k in &order {
            let p = q[k] / 0.35;
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs
                .push([(p.x / 4.0) as f32, ((p.y + p.z) / 4.0) as f32]);
        }
        body.indices
            .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    }
}
