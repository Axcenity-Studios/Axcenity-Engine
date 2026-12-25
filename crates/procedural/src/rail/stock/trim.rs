//! What a car's shell carries: its windows in black frames, its doors,
//! the amber line, the cab's raised gangway surround, windscreens and
//! lamps, the skirt under the cab, the bellows at the gangway end and the
//! roof vents. Panels lie on the shell, following its lean.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{BODY_LENGTH, CAB_WRAP, HEIGHT, SOLE, WAIST, face_at};
use crate::street_kit::{Part, m, shapes};

const GLASS: Color3 = Color3::new(0.05, 0.07, 0.08);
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
const DOOR_HALF: f64 = 0.65;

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
    // A side window: its pane in a black rubber frame a little bigger.
    let window = |glass: &mut Body, trim: &mut Body, x: (f64, f64), y: (f64, f64), proud: f64| {
        side_panel(
            trim,
            (x.0 - 0.04, x.1 + 0.04),
            (y.0 - 0.04, y.1 + 0.04),
            proud - 0.006,
        );
        side_panel(glass, x, y, proud);
    };
    // The windows: seven between the doors, one beyond each door, and the
    // cab's small side window.
    let pitch = (2.0 * (DOOR_AT - DOOR_HALF) - 0.6) / 7.0;
    for k in 0..7 {
        let x = -3.0 * pitch + k as f64 * pitch;
        window(
            &mut glass,
            &mut trim,
            (x - 0.81, x + 0.81),
            (2.04, 2.8),
            0.014,
        );
    }
    for x in [-(half - 1.6), half - 1.67] {
        window(
            &mut glass,
            &mut trim,
            (x - 0.4, x + 0.4),
            (2.04, 2.8),
            0.014,
        );
    }
    if cab {
        window(
            &mut glass,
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
            window(
                &mut glass,
                &mut trim,
                (x - 0.2, x + 0.2),
                (2.05, 2.8),
                0.028,
            );
        }
    }
    let mut parts = Vec::new();
    if cab {
        // The raised surround of the gangway door in the middle of the
        // cab's face, real depth standing 0.12 m off it.
        for z in [(-0.62, -0.42), (0.42, 0.62)] {
            face_panel(&mut trim, z, (1.08, 3.3), 0.12);
        }
        face_panel(&mut trim, (-0.62, 0.62), (3.12, 3.3), 0.12);
        face_panel(&mut trim, (-0.62, 0.62), (1.08, 1.22), 0.12);
        // The windscreens either side, set in black.
        for s in [-1.0, 1.0f64] {
            let z = |a: f64, b: f64| if s > 0.0 { (a, b) } else { (-b, -a) };
            face_panel(&mut trim, z(0.64, 1.14), (2.08, 2.99), 0.006);
            face_panel(&mut glass, z(0.68, 1.1), (2.12, 2.95), 0.012);
            face_panel(&mut trim, z(0.72, 1.12), (1.38, 1.62), 0.01);
        }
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
        Part::new("CarWindows", glass, Material::SmoothPlastic, GLASS),
        Part::new("CarDoors", doors, Material::SmoothPlastic, DOORS),
        Part::new("CarLines", line, Material::SmoothPlastic, LINE),
        Part::new("CarTrim", trim, Material::Plastic, TRIM),
        Part::new("CarBellows", bellows, Material::Rubber, RUBBER),
        Part::new("CarRoofVents", vents, Material::Plastic, VENTS),
    ]);
    parts
}
