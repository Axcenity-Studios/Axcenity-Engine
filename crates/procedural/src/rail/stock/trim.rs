//! What a car's shell carries: its windows in black frames, its doors,
//! the amber line, the cab's raised gangway surround, windscreens and
//! lamps, the skirt under the cab, the bellows at the gangway end and the
//! roof vents. Panels lie on the shell, following its lean.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{
    BODY_LENGTH, CAB_WRAP, HEIGHT, SOLE, WAIST, WINDOW_BOTTOM, WINDOW_TOP, face_at, face_normal,
};
use crate::street_kit::{Part, m, shapes};

const GLASS: Color3 = Color3::new(0.3, 0.36, 0.38);
const DARK_GLASS: Color3 = Color3::new(0.05, 0.07, 0.08);
const TRIM: Color3 = Color3::new(0.08, 0.08, 0.09);
const DOORS: Color3 = Color3::new(0.84, 0.85, 0.86);
const LINE: Color3 = Color3::new(0.9, 0.45, 0.08);
const SKIRT: Color3 = Color3::new(0.22, 0.22, 0.23);
const RUBBER: Color3 = Color3::new(0.06, 0.06, 0.06);
const VENTS: Color3 = Color3::new(0.45, 0.46, 0.47);
const HEADLIGHT: Color3 = Color3::new(0.92, 0.92, 0.88);
const TAIL_LIGHT: Color3 = Color3::new(0.55, 0.04, 0.03);

/// The middles of the two doors on each side, from the car's middle.
pub const DOOR_AT: f64 = BODY_LENGTH / 2.0 - 3.1;
pub const DOOR_HALF: f64 = 0.65;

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
    let thick = proud + 0.02;
    for s in [-1.0, 1.0] {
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
        (x - 0.81, x + 0.81)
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
    let (mut glass, mut trim, mut doors, mut line) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let mut dark = Body::default();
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
    // The doors, each two leaves with a window in each and a dark seam
    // where they meet.
    for c in [-DOOR_AT, DOOR_AT] {
        side_panel(
            &mut doors,
            (c - DOOR_HALF, c + DOOR_HALF),
            (1.12, 3.0),
            0.015,
        );
        side_panel(&mut trim, (c - 0.012, c + 0.012), (1.12, 3.0), 0.02);
        for leaf in [-1.0, 1.0] {
            let x = c + leaf * 0.33;
            framed(&mut dark, &mut trim, (x - 0.2, x + 0.2), (2.05, 2.8), 0.028);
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
            shapes::add(&mut rubber, shapes::tube(&points, m(0.045), 8));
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
        parts.push(Part::new(
            "CarHeadlights",
            white,
            Material::SmoothPlastic,
            HEADLIGHT,
        ));
        parts.push(Part::new(
            "CarTailLights",
            red,
            Material::SmoothPlastic,
            TAIL_LIGHT,
        ));
        // The skirt under the cab, down round the coupler.
        let mut skirt = Body::default();
        shapes::add(
            &mut skirt,
            shapes::mbox(
                [half - 1.2, 0.5, -1.25],
                [half - 0.02, SOLE + 0.25, 1.25],
                0.08,
                false,
            ),
        );
        parts.push(Part::new("CarSkirts", skirt, Material::Plastic, SKIRT));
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
    // Low hooded vents along the roof's crown.
    let mut vents = Body::default();
    for x in [-5.5, 0.5, 6.0] {
        shapes::add(
            &mut vents,
            shapes::mbox(
                [x - 0.45, HEIGHT - 0.06, -0.25],
                [x + 0.45, HEIGHT + 0.07, 0.25],
                0.04,
                false,
            ),
        );
    }
    parts.extend([
        Part::new("CarWindows", glass, Material::Glass, GLASS),
        Part::new("CarDarkGlass", dark, Material::SmoothPlastic, DARK_GLASS),
        Part::new("CarDoors", doors, Material::SmoothPlastic, DOORS),
        Part::new("CarLines", line, Material::SmoothPlastic, LINE),
        Part::new("CarTrim", trim, Material::Plastic, TRIM),
        Part::new("CarBellows", bellows, Material::Rubber, RUBBER),
        Part::new("CarRoofVents", vents, Material::Plastic, VENTS),
    ]);
    parts
}
