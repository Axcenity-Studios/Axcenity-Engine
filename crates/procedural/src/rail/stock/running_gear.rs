//! What hangs under a car: the solebars, headstocks and couplers; the
//! engine, its cooler group, the fuel tank, equipment boxes and air
//! reservoirs packed down to about axle height between the bogies (the
//! boxes' covers seamed, with handles), the pipes along the solebars and
//! the cardan shaft to the driven axle; and the two bogies (`bogies`).

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{BODY_LENGTH, BOGIE_CENTRES, SOLE, WHEEL, WHEELBASE, bogies};
use crate::street_kit::{Part, m, shapes};

const UNDER: Color3 = Color3::new(0.15, 0.15, 0.15);
const EQUIPMENT: Color3 = Color3::new(0.24, 0.24, 0.25);
const COUPLERS: Color3 = Color3::new(0.5, 0.5, 0.5);
const PALE: Color3 = Color3::new(0.4, 0.4, 0.39);
const BLACK: Color3 = Color3::new(0.08, 0.08, 0.085);
const HANDLES: Color3 = Color3::new(0.45, 0.45, 0.44);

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
    // The equipment between the bogies, down to about axle height: dark
    // engine and cooler, pale boxes with seamed covers and handles, a
    // black fuel tank on straps.
    let (mut kit, mut pale, mut black) = (Body::default(), Body::default(), Body::default());
    let (mut seams, mut handles, mut pipes) = (Body::default(), Body::default(), Body::default());
    // Cooler group with its grille slats.
    add_box(&mut black, [-5.6, 0.52, -1.1], [-3.7, 0.98, 1.1], 0.03);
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
    // The engine, its sump and its exhaust silencer with the pipe from
    // it up into the body.
    add_box(&mut kit, [-3.4, 0.55, -0.8], [-0.4, 0.98, 0.8], 0.06);
    add_box(&mut kit, [-3.0, 0.45, -0.5], [-0.9, 0.56, 0.5], 0.03);
    drum(&mut kit, [-1.9, 0.72, 1.0], 0.17, 1.6);
    for x in [-2.5, -1.3] {
        strap(&mut kit, [x, 0.72, 1.0], 0.17);
    }
    let pipe = [
        DVec3::new(-2.7, 0.72, 1.0),
        DVec3::new(-2.95, 0.74, 0.95),
        DVec3::new(-3.1, 0.85, 0.85),
        DVec3::new(-3.12, 1.0, 0.85),
    ];
    shapes::add(
        &mut kit,
        shapes::tube(&pipe.map(|p| p * m(1.0)), m(0.06), 10),
    );
    // The fuel tank on one side on two straps, its filler and gauge
    // on its outer face.
    add_box(&mut black, [0.2, 0.5, -1.14], [3.2, 0.96, -0.15], 0.12);
    for x in [0.9, 2.5] {
        add_box(
            &mut kit,
            [x - 0.04, 0.48, -1.16],
            [x + 0.04, 0.98, -0.13],
            0.01,
        );
    }
    shapes::add(
        &mut kit,
        shapes::lathe(
            DVec3::new(m(2.9), m(0.86), m(-1.14)),
            -DVec3::Z,
            &[
                (0.0, m(0.07)),
                (m(0.05), m(0.07)),
                (m(0.05), m(0.09)),
                (m(0.08), m(0.09)),
                (m(0.09), 0.0),
            ],
            14,
            false,
        ),
    );
    add_box(&mut pale, [1.6, 0.6, -1.155], [1.7, 0.9, -1.14], 0.005);
    // Equipment boxes on the other side, the gearbox, the battery box
    // ribbed, and the air reservoirs on straps.
    let doors = [([0.2, 1.55], [0.6, 0.97]), ([1.75, 3.2], [0.6, 0.97])];
    for ([x0, x1], [y0, y1]) in doors {
        add_box(&mut pale, [x0, y0, 0.2], [x1, y1, 1.14], 0.03);
        covered(&mut seams, &mut handles, [x0, x1], [y0, y1], 1.14);
    }
    add_box(&mut kit, [3.5, 0.55, -0.5], [4.6, 0.95, 0.5], 0.05);
    add_box(&mut pale, [3.5, 0.62, -1.12], [5.4, 0.97, -0.6], 0.03);
    for k in 0..7 {
        let x = 3.62 + 0.27 * k as f64;
        add_box(
            &mut pale,
            [x - 0.025, 0.64, -1.14],
            [x + 0.025, 0.95, -1.11],
            0.005,
        );
    }
    covered(&mut seams, &mut handles, [3.5, 5.4], [0.62, 0.97], -1.12);
    drum(&mut black, [4.6, 0.75, 0.88], 0.2, 1.6);
    for x in [4.1, 5.1] {
        strap(&mut kit, [x, 0.75, 0.88], 0.2);
    }
    // Brake and main reservoir pipes along inside each solebar between
    // the bogies.
    let run = BOGIE_CENTRES - 2.0;
    for z in [-0.92, 0.92] {
        for y in [0.93, 0.885] {
            let line = [DVec3::new(-run, y, z), DVec3::new(run, y, z)];
            shapes::add(
                &mut pipes,
                shapes::tube(&line.map(|p| p * m(1.0)), m(0.02), 5),
            );
        }
    }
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
        Part::new("CarEquipmentPale", pale, Material::Plastic, PALE),
        Part::new("CarEquipmentBlack", black, Material::Plastic, BLACK),
        Part::new("CarKitSeams", seams, Material::Plastic, BLACK),
        Part::new("CarHandles", handles, Material::Metal, HANDLES),
        Part::new("CarUnderPipes", pipes, Material::Plastic, BLACK),
    ];
    parts.extend(bogies::bogies(
        BOGIE_CENTRES,
        WHEELBASE,
        WHEEL,
        cab.then_some(1.0),
    ));
    parts
}

/// A band round a drum along X (see `drum`) of `radius` at `middle`.
fn strap(body: &mut Body, middle: [f64; 3], radius: f64) {
    let r = radius + 0.012;
    let base = DVec3::new(m(middle[0] - 0.03), m(middle[1]), m(middle[2]));
    shapes::add(
        body,
        shapes::lathe(
            base,
            DVec3::X,
            &[(0.0, 0.0), (0.0, m(r)), (m(0.06), m(r)), (m(0.06), 0.0)],
            16,
            false,
        ),
    );
}

/// A box's cover on its face at `z` (metres): a seam round it inset
/// from the box's edges and a split down its middle, and a handle on
/// each half.
fn covered(seams: &mut Body, handles: &mut Body, [x0, x1]: [f64; 2], [y0, y1]: [f64; 2], z: f64) {
    let out = z.signum() * 0.006;
    let (a, b, c, d) = (x0 + 0.06, x1 - 0.06, y0 + 0.05, y1 - 0.05);
    let p = |x: f64, y: f64| DVec3::new(m(x), m(y), m(z + out));
    let ring = [p(a, c), p(b, c), p(b, d), p(a, d), p(a, c)];
    shapes::add(seams, shapes::tube(&ring, m(0.006), 4));
    let mid = (a + b) / 2.0;
    shapes::add(seams, shapes::tube(&[p(mid, c), p(mid, d)], m(0.006), 4));
    let y = (c + d) / 2.0;
    for x in [mid - 0.12, mid + 0.12] {
        let lift = DVec3::Z * z.signum() * m(0.04);
        let (top, bottom) = (p(x, y + 0.06), p(x, y - 0.06));
        shapes::add(
            handles,
            shapes::tube(&[top, top + lift, bottom + lift, bottom], m(0.01), 5),
        );
    }
}
