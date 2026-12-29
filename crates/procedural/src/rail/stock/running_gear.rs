//! What hangs under a car: the solebars, headstocks and couplers; the
//! engine, its cooler group, the fuel tank, equipment boxes and air
//! reservoirs packed down to about axle height between the bogies, and
//! the cardan shaft to the driven axle; and the two bogies, each with its
//! side frames outside the wheels over coil springs on the axleboxes, a
//! transom, air springs under the body and yaw dampers.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{BODY_LENGTH, BOGIE_CENTRES, SOLE, TREAD, WHEEL, WHEELBASE};
use crate::street_kit::{Part, m, shapes};

const UNDER: Color3 = Color3::new(0.12, 0.12, 0.12);
const EQUIPMENT: Color3 = Color3::new(0.2, 0.2, 0.21);
const SPRINGS: Color3 = Color3::new(0.3, 0.28, 0.26);
const RUBBER: Color3 = Color3::new(0.05, 0.05, 0.05);
const COUPLERS: Color3 = Color3::new(0.5, 0.5, 0.5);
const WHEELS: Color3 = Color3::new(0.25, 0.22, 0.2);

/// How far out the bogies' side frames are, outside the wheels.
const SIDE_FRAME: f64 = TREAD + 0.25;

pub(super) fn add_box(body: &mut Body, a: [f64; 3], b: [f64; 3], bevel: f64) {
    shapes::add(body, shapes::mbox(a, b, bevel, false));
}

/// A round drum along X, metres: its middle, radius and length.
pub(super) fn drum(body: &mut Body, middle: [f64; 3], radius: f64, length: f64) {
    let base = DVec3::new(m(middle[0] - length / 2.0), m(middle[1]), m(middle[2]));
    let (r, l) = (m(radius), m(length));
    shapes::add(
        body,
        shapes::lathe(
            base,
            DVec3::X,
            &[
                (0.0, 0.0),
                (0.0, r * 0.9),
                (r * 0.1, r),
                (l - r * 0.1, r),
                (l, r * 0.9),
                (l, 0.0),
            ],
            16,
            false,
        ),
    );
}

/// The parts under a car whose cab (if `cab`) is at +X.
pub fn under(cab: bool) -> Vec<Part> {
    let half = BODY_LENGTH / 2.0;
    let (mut frame, mut couplers) = (Body::default(), Body::default());
    // Solebars along the body's foot, and at each end the headstock (set
    // back under the cab's skirt) and coupler.
    for z in [-1.0, 1.0] {
        add_box(
            &mut frame,
            [-half + 0.4, 0.82, z * 1.08 - 0.06],
            [half - 0.4, SOLE, z * 1.08 + 0.06],
            0.01,
        );
    }
    for sign in [-1.0, 1.0] {
        let x = sign * (half - if cab && sign > 0.0 { 0.5 } else { 0.35 });
        add_box(
            &mut frame,
            [x - 0.35, 0.75, -1.1],
            [x + 0.35, SOLE, 1.1],
            0.02,
        );
        let tip = sign * (half + 0.3);
        add_box(
            &mut frame,
            [tip.min(x), 0.78, -0.18],
            [tip.max(x), 0.98, 0.18],
            0.02,
        );
        // The automatic coupler's head, bright steel, its face square
        // across the track.
        add_box(
            &mut couplers,
            [tip - 0.1, 0.7, -0.22],
            [tip + 0.1, 1.04, 0.22],
            0.04,
        );
        add_box(
            &mut couplers,
            [tip.min(tip + sign * 0.06), 0.74, -0.12],
            [tip.max(tip + sign * 0.06), 1.0, 0.12],
            0.02,
        );
    }
    // The equipment between the bogies, down to about axle height.
    let mut kit = Body::default();
    // Cooler group with its grille slats.
    add_box(&mut kit, [-5.6, 0.52, -1.1], [-3.7, 0.98, 1.1], 0.03);
    for k in 0..8 {
        let x = -5.45 + 0.22 * k as f64;
        for z in [-1.0, 1.0] {
            add_box(
                &mut kit,
                [x - 0.03, 0.56, z * 1.1 - 0.02],
                [x + 0.03, 0.94, z * 1.1 + 0.02],
                0.005,
            );
        }
    }
    // The engine, its sump and its exhaust silencer.
    add_box(&mut kit, [-3.4, 0.55, -0.8], [-0.4, 0.98, 0.8], 0.06);
    add_box(&mut kit, [-3.0, 0.45, -0.5], [-0.9, 0.56, 0.5], 0.03);
    drum(&mut kit, [-1.9, 0.72, 1.0], 0.17, 1.6);
    // The fuel tank on one side, equipment boxes on the other, the
    // gearbox, battery box and air reservoirs beyond.
    add_box(&mut kit, [0.2, 0.5, -1.14], [3.2, 0.96, -0.15], 0.12);
    add_box(&mut kit, [0.2, 0.6, 0.2], [1.55, 0.97, 1.14], 0.03);
    add_box(&mut kit, [1.75, 0.6, 0.2], [3.2, 0.97, 1.14], 0.03);
    add_box(&mut kit, [3.5, 0.55, -0.5], [4.6, 0.95, 0.5], 0.05);
    add_box(&mut kit, [3.5, 0.62, -1.12], [5.4, 0.97, -0.6], 0.03);
    drum(&mut kit, [4.6, 0.75, 0.88], 0.2, 1.6);
    // The cardan shaft from the gearbox to the inner axle of the bogie.
    let axle = BOGIE_CENTRES - WHEELBASE;
    shapes::add(
        &mut kit,
        shapes::bar(
            DVec3::new(m(4.6), m(0.7), 0.0),
            DVec3::new(m(axle - 0.2), m(WHEEL), 0.0),
            m(0.11),
            m(0.11),
            DVec3::Y,
            m(0.02),
        ),
    );
    let mut parts = vec![
        Part::new("CarFrames", frame, Material::Plastic, UNDER),
        Part::new("CarCouplers", couplers, Material::Metal, COUPLERS),
        Part::new("CarEquipment", kit, Material::Plastic, EQUIPMENT),
    ];
    parts.extend(bogies(BOGIE_CENTRES, WHEELBASE, WHEEL));
    parts
}

/// A car's two bogies, their middles `centres` either side of the car's,
/// each with two wheelsets `wheelbase` either side of its middle on
/// wheels of radius `wheel` (metres); their frames and springs sit as
/// much lower than the regional car's as their wheels are smaller.
pub(super) fn bogies(centres: f64, wheelbase: f64, wheel: f64) -> [Part; 4] {
    let lift = wheel - WHEEL;
    let (mut bogies, mut springs, mut air, mut wheels) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    for bogie in [-centres, centres] {
        for z in [-SIDE_FRAME, SIDE_FRAME] {
            // The side frame: over the springs at each end, dipping in
            // the middle round the transom.
            let line = [
                (-1.75, 0.8),
                (-0.95, 0.8),
                (-0.6, 0.62),
                (0.6, 0.62),
                (0.95, 0.8),
                (1.75, 0.8),
            ];
            for w in line.windows(2) {
                shapes::add(
                    &mut bogies,
                    shapes::bar(
                        DVec3::new(m(bogie + w[0].0), m(w[0].1 + lift), m(z)),
                        DVec3::new(m(bogie + w[1].0), m(w[1].1 + lift), m(z)),
                        m(0.18),
                        m(0.14),
                        DVec3::Z,
                        m(0.02),
                    ),
                );
            }
            // An air spring on it carrying the body, and a yaw damper.
            let base = DVec3::new(m(bogie), m(0.72 + lift), m(z * 0.96));
            let r = m(0.2);
            shapes::add(
                &mut air,
                shapes::lathe(
                    base,
                    DVec3::Y,
                    &[
                        (0.0, 0.0),
                        (0.0, r * 0.8),
                        (m(0.06), r),
                        (m(0.17), r),
                        (m(0.23), r * 0.8),
                        (m(0.23), 0.0),
                    ],
                    20,
                    false,
                ),
            );
            let side = z.signum() * (SIDE_FRAME + 0.12);
            shapes::add(
                &mut bogies,
                shapes::bar(
                    DVec3::new(m(bogie + 0.9), m(0.88 + lift), m(side)),
                    DVec3::new(m(bogie - 0.35), m(0.72 + lift), m(side)),
                    m(0.07),
                    m(0.07),
                    DVec3::Z,
                    m(0.01),
                ),
            );
            for axle in [-wheelbase, wheelbase] {
                let x = bogie + axle;
                // The axlebox, and a coil spring on it under the frame.
                add_box(
                    &mut bogies,
                    [x - 0.17, wheel - 0.13, z - 0.1],
                    [x + 0.17, wheel + 0.12, z + 0.1],
                    0.03,
                );
                let coil: Vec<(f64, f64)> = (0..=10)
                    .map(|k| {
                        (
                            m(0.024 * k as f64),
                            m(if k % 2 == 0 { 0.095 } else { 0.08 }),
                        )
                    })
                    .collect();
                shapes::add(
                    &mut springs,
                    shapes::lathe(
                        DVec3::new(m(x), m(wheel + 0.12), m(z)),
                        DVec3::Y,
                        &coil,
                        14,
                        false,
                    ),
                );
            }
        }
        // The transom across between the side frames.
        add_box(
            &mut bogies,
            [bogie - 0.22, 0.52 + lift, -SIDE_FRAME],
            [bogie + 0.22, 0.7 + lift, SIDE_FRAME],
            0.02,
        );
        for axle in [-wheelbase, wheelbase] {
            let x = bogie + axle;
            for z in [-1.0, 1.0] {
                // A wheel turned about the axle, its flange inside the
                // rail and its tread on the rail's head.
                let base = DVec3::new(m(x), m(wheel), m(z * (TREAD - 0.07)));
                shapes::add(
                    &mut wheels,
                    shapes::lathe(
                        base,
                        DVec3::Z * z,
                        &[
                            (0.0, m(wheel * 0.4)),
                            (0.0, m(wheel + 0.03)),
                            (m(0.03), m(wheel + 0.03)),
                            (m(0.035), m(wheel)),
                            (m(0.135), m(wheel - 0.01)),
                            (m(0.135), m(wheel * 0.4)),
                        ],
                        24,
                        false,
                    ),
                );
            }
            shapes::add(
                &mut wheels,
                shapes::lathe(
                    DVec3::new(m(x), m(wheel), m(-SIDE_FRAME)),
                    DVec3::Z,
                    &[(0.0, m(0.09)), (m(2.0 * SIDE_FRAME), m(0.09))],
                    12,
                    false,
                ),
            );
        }
    }
    [
        Part::new("CarBogies", bogies, Material::Plastic, UNDER),
        Part::new("CarSprings", springs, Material::Metal, SPRINGS),
        Part::new("CarAirSprings", air, Material::Rubber, RUBBER),
        Part::new("CarWheels", wheels, Material::Metal, WHEELS),
    ]
}
