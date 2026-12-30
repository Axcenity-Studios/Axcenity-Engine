//! What stands on a regional car's roof: an air-conditioning unit near
//! each end with two fans under round guards and louvres down its sides,
//! the engine's exhaust stack over the engine, hooded vents and small
//! round vents along the crown, the cab's radio aerials, and the seams
//! where the roof's sheets meet.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::running_gear::add_box;
use super::{BODY_LENGTH, CAB_WRAP, CANT_RAIL, HEIGHT};
use crate::street_kit::{Part, m, shapes};

const UNIT: Color3 = Color3::new(0.4, 0.41, 0.42);
const GRILLE: Color3 = Color3::new(0.07, 0.07, 0.075);
const EXHAUST: Color3 = Color3::new(0.13, 0.12, 0.11);
const AERIAL: Color3 = Color3::new(0.06, 0.06, 0.06);
const SEAM: Color3 = Color3::new(0.2, 0.2, 0.21);

/// How far across the roof's arc runs from the middle at the cant rail.
const ARC_HALF: f64 = 1.24;
/// The air-conditioning units: their middles in from each end, half
/// their length and width, and how high they stand over the crown.
const UNIT_IN: f64 = 2.7;
const UNIT_HALF: f64 = 1.25;
const UNIT_WIDE: f64 = 0.7;
const UNIT_TALL: f64 = 0.27;
/// Where the exhaust stack stands: over the engine, off the middle.
const EXHAUST_AT: [f64; 2] = [-1.9, 0.32];

/// The roof's height `z` metres across from its middle (on the sheet).
pub(super) fn roof_at(z: f64) -> f64 {
    let c = (z.abs() / ARC_HALF).min(1.0);
    let s = (1.0 - c * c).sqrt();
    CANT_RAIL + (HEIGHT - CANT_RAIL) * s.powf(0.8) + 0.008
}

/// The middles of the air-conditioning units along a car whose cab (if
/// `cab`) is at +X.
pub(super) fn unit_middles(cab: bool) -> [f64; 2] {
    let half = BODY_LENGTH / 2.0;
    let front = if cab {
        half - CAB_WRAP - UNIT_HALF - 0.15
    } else {
        half - UNIT_IN
    };
    [-(half - UNIT_IN), front]
}

/// The roof's equipment for a car whose cab (if `cab`) is at +X.
pub fn gear(cab: bool) -> Vec<Part> {
    let half = BODY_LENGTH / 2.0;
    let (mut units, mut grilles, mut guards) = (Body::default(), Body::default(), Body::default());
    let crown = roof_at(0.0);
    let top = crown + UNIT_TALL;
    for x in unit_middles(cab) {
        // The casing, sunk into the arc at its edges, its ends sloped.
        let foot = roof_at(UNIT_WIDE) - 0.03;
        add_box(
            &mut units,
            [x - UNIT_HALF + 0.22, foot, -UNIT_WIDE],
            [x + UNIT_HALF - 0.22, top, UNIT_WIDE],
            0.07,
        );
        for end in [-1.0, 1.0] {
            let (low, high) = (x + end * UNIT_HALF, x + end * (UNIT_HALF - 0.3));
            shapes::add(
                &mut units,
                shapes::bar(
                    DVec3::new(m(low), m(foot + 0.06), 0.0),
                    DVec3::new(m(high), m(top - 0.04), 0.0),
                    m(2.0 * UNIT_WIDE - 0.04),
                    m(0.1),
                    DVec3::Y,
                    m(0.03),
                ),
            );
        }
        // Two fans in the lid, each a dark well with a hub, under a
        // guard of rings and spokes.
        for fan in [-0.5, 0.5] {
            let middle = DVec3::new(m(x + fan), m(top - 0.005), 0.0);
            shapes::add(
                &mut grilles,
                shapes::lathe(
                    middle,
                    DVec3::Y,
                    &[
                        (0.0, 0.0),
                        (0.0, m(0.36)),
                        (m(0.012), m(0.36)),
                        (m(0.012), 0.0),
                    ],
                    24,
                    false,
                ),
            );
            shapes::add(
                &mut units,
                shapes::lathe(
                    middle,
                    DVec3::Y,
                    &[
                        (0.0, 0.0),
                        (0.0, m(0.09)),
                        (m(0.03), m(0.08)),
                        (m(0.04), 0.0),
                    ],
                    12,
                    false,
                ),
            );
            let lift = m(0.03);
            for r in [0.14, 0.24, 0.34] {
                let ring: Vec<DVec3> = (0..=24)
                    .map(|k| {
                        let a = std::f64::consts::TAU * k as f64 / 24.0;
                        middle + DVec3::new(m(r) * a.cos(), lift, m(r) * a.sin())
                    })
                    .collect();
                shapes::add(&mut guards, shapes::tube(&ring, m(0.008), 4));
            }
            for k in 0..4 {
                let a = std::f64::consts::FRAC_PI_4 + std::f64::consts::FRAC_PI_2 * k as f64;
                let d = DVec3::new(a.cos(), 0.0, a.sin());
                shapes::add(
                    &mut guards,
                    shapes::tube(
                        &[
                            middle + d * m(0.09) + DVec3::Y * lift,
                            middle + d * m(0.36) + DVec3::Y * lift,
                        ],
                        m(0.008),
                        4,
                    ),
                );
            }
        }
        // Louvres down each side: a dark panel with slats over it.
        for side in [-1.0, 1.0] {
            let z = side * UNIT_WIDE;
            let (a, b) = (x - UNIT_HALF + 0.45, x + UNIT_HALF - 0.45);
            add_box(
                &mut grilles,
                [a, top - 0.2, z - 0.012],
                [b, top - 0.05, z + 0.012],
                0.0,
            );
            for k in 0..4 {
                let y = top - 0.18 + 0.038 * k as f64;
                add_box(
                    &mut units,
                    [a, y, z + side * 0.004 - 0.012],
                    [b, y + 0.016, z + side * 0.004 + 0.012],
                    0.0,
                );
            }
        }
    }
    // The exhaust stack: a plate on the roof, a pipe up from it cut
    // square, dark inside.
    let mut exhaust = Body::default();
    let [ex, ez] = EXHAUST_AT;
    let foot = roof_at(ez + 0.25) - 0.02;
    add_box(
        &mut exhaust,
        [ex - 0.35, foot, ez - 0.25],
        [ex + 0.35, roof_at(ez - 0.25) + 0.04, ez + 0.25],
        0.03,
    );
    let base = DVec3::new(m(ex), m(foot), m(ez));
    shapes::add(
        &mut exhaust,
        shapes::lathe(
            base,
            DVec3::Y,
            &[
                (0.0, m(0.11)),
                (m(0.12), m(0.11)),
                (m(0.15), m(0.08)),
                (m(0.36), m(0.08)),
                (m(0.36), m(0.065)),
                (m(0.2), m(0.065)),
                (m(0.2), 0.0),
            ],
            16,
            false,
        ),
    );
    // Hooded vents along the crown, each with slots down its sides, and
    // small round vents between them.
    let mut vents = Body::default();
    for x in [-5.0, 1.6, 5.2] {
        let foot = roof_at(0.3) - 0.02;
        add_box(
            &mut vents,
            [x - 0.42, foot, -0.27],
            [x + 0.42, crown + 0.1, 0.27],
            0.05,
        );
        for side in [-1.0, 1.0] {
            for k in 0..5 {
                let a = x - 0.3 + 0.13 * k as f64;
                add_box(
                    &mut grilles,
                    [a, crown + 0.01, side * 0.27 - 0.008],
                    [a + 0.07, crown + 0.07, side * 0.27 + 0.008],
                    0.0,
                );
            }
        }
    }
    for x in [-3.3, 3.4] {
        shapes::add(
            &mut vents,
            shapes::lathe(
                DVec3::new(m(x), m(crown - 0.02), 0.0),
                DVec3::Y,
                &[
                    (0.0, m(0.07)),
                    (m(0.06), m(0.07)),
                    (m(0.07), m(0.14)),
                    (m(0.12), m(0.13)),
                    (m(0.14), 0.0),
                ],
                16,
                false,
            ),
        );
    }
    let mut parts = vec![
        Part::new("CarRoofUnits", units, Material::Plastic, UNIT),
        Part::new("CarRoofGrilles", grilles, Material::Plastic, GRILLE),
        Part::new("CarFanGuards", guards, Material::Metal, GRILLE),
        Part::new("CarExhausts", exhaust, Material::Metal, EXHAUST),
        Part::new("CarRoofVents", vents, Material::Plastic, UNIT),
        Part::new("CarRoofSeams", seams(cab), Material::Plastic, SEAM),
    ];
    if cab {
        // A blade aerial leaning back and a round one, just behind the
        // cab's roof.
        let mut aerials = Body::default();
        let x = half - CAB_WRAP - 0.15;
        let y = roof_at(0.45);
        shapes::add(
            &mut aerials,
            shapes::bar(
                DVec3::new(m(x), m(y - 0.01), m(-0.45)),
                DVec3::new(m(x - 0.12), m(y + 0.2), m(-0.45)),
                m(0.025),
                m(0.12),
                DVec3::Z,
                m(0.01),
            ),
        );
        shapes::add(
            &mut aerials,
            shapes::lathe(
                DVec3::new(m(x - 0.05), m(y - 0.01), m(0.45)),
                DVec3::Y,
                &[
                    (0.0, m(0.08)),
                    (m(0.04), m(0.075)),
                    (m(0.07), m(0.04)),
                    (m(0.08), 0.0),
                ],
                14,
                false,
            ),
        );
        parts.push(Part::new("CarAerials", aerials, Material::Plastic, AERIAL));
    }
    parts
}

/// The joints between the roof's sheets: thin lines across the arc from
/// one cant rail to the other, about a sheet's width apart.
fn seams(cab: bool) -> Body {
    let half = BODY_LENGTH / 2.0;
    let end = if cab {
        half - CAB_WRAP - 0.05
    } else {
        half - 0.3
    };
    let mut body = Body::default();
    let count = 9;
    for k in 0..=count {
        let x = -half + 0.3 + (end + half - 0.3) * k as f64 / count as f64;
        let ring: Vec<DVec3> = (0..=16)
            .map(|j| {
                let z = -ARC_HALF + 2.0 * ARC_HALF * j as f64 / 16.0;
                DVec3::new(m(x), m(roof_at(z) + 0.004), m(z * 1.004))
            })
            .collect();
        shapes::add(&mut body, shapes::tube(&ring, m(0.006), 4));
    }
    body
}
