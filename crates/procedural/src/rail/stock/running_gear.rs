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
    // Packed between the bogies' frames, hanging to about axle height
    // and out nearly to the body's side, with small gaps between: the
    // cooler group at one end, then the engine with its silencer, the
    // equipment boxes and the gearbox on one side, the fuel tank and the
    // battery box on the other, and the air reservoirs at the far end.
    let (low, top, out) = (0.44, 0.98, 1.16);
    // Cooler group with its grille slats, the whole width.
    add_box(&mut black, [-5.95, low, -out], [-4.0, top, out], 0.03);
    for k in 0..8 {
        let x = -5.8 + 0.235 * k as f64;
        for z in [-1.0, 1.0] {
            add_box(
                &mut kit,
                [x - 0.035, low + 0.05, z * out - 0.02],
                [x + 0.035, top - 0.05, z * out + 0.02],
                0.005,
            );
        }
    }
    // The engine between, its sump below, and its side covers.
    add_box(&mut kit, [-3.92, 0.5, -0.75], [-0.45, top, 0.75], 0.06);
    add_box(&mut kit, [-3.4, 0.4, -0.5], [-1.0, 0.52, 0.5], 0.03);
    add_box(
        &mut kit,
        [-3.92, low + 0.04, -out],
        [-2.3, top, -0.78],
        0.04,
    );
    covered(
        &mut seams,
        &mut handles,
        [-3.92, -2.3],
        [low + 0.04, top],
        -out,
    );
    add_box(
        &mut kit,
        [-2.22, low + 0.04, -out],
        [-0.45, top, -0.78],
        0.04,
    );
    covered(
        &mut seams,
        &mut handles,
        [-2.22, -0.45],
        [low + 0.04, top],
        -out,
    );
    // The silencer, big and on straps, and the pipe from it up into the
    // body; a box behind it.
    drum(&mut black, [-2.15, 0.7, 0.9], 0.26, 2.9);
    for x in [-3.1, -1.2] {
        strap(&mut kit, [x, 0.7, 0.9], 0.26);
    }
    add_box(&mut kit, [-3.92, 0.82, 0.6], [-0.45, top, out - 0.05], 0.02);
    let pipe = [
        DVec3::new(-3.6, 0.7, 0.9),
        DVec3::new(-3.8, 0.74, 0.85),
        DVec3::new(-3.86, 0.86, 0.8),
        DVec3::new(-3.87, 1.0, 0.8),
    ];
    shapes::add(
        &mut kit,
        shapes::tube(&pipe.map(|p| p * m(1.0)), m(0.07), 10),
    );
    // The fuel tank, on two straps, its filler and gauge on its face.
    add_box(
        &mut black,
        [-0.37, low, -out],
        [3.2, top - 0.02, -0.12],
        0.12,
    );
    for x in [0.4, 2.4] {
        add_box(
            &mut kit,
            [x - 0.04, low - 0.02, -out - 0.02],
            [x + 0.04, top, -0.1],
            0.01,
        );
    }
    shapes::add(
        &mut kit,
        shapes::lathe(
            DVec3::new(m(2.9), m(0.84), m(-out)),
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
    add_box(
        &mut pale,
        [1.4, 0.58, -out - 0.015],
        [1.5, 0.88, -out],
        0.005,
    );
    // Equipment boxes, and the gearbox, on the other side.
    for [x0, x1] in [[-0.37, 1.25], [1.33, 2.95]] {
        add_box(&mut pale, [x0, low, 0.15], [x1, top, out], 0.03);
        covered(&mut seams, &mut handles, [x0, x1], [low, top], out);
    }
    add_box(&mut kit, [3.03, 0.48, -0.05], [4.3, 0.96, out - 0.06], 0.05);
    // The battery box, ribbed, beyond the tank.
    add_box(&mut pale, [3.28, low + 0.06, -out], [5.0, top, -0.5], 0.03);
    for k in 0..6 {
        let x = 3.42 + 0.29 * k as f64;
        add_box(
            &mut pale,
            [x - 0.025, low + 0.08, -out - 0.02],
            [x + 0.025, top - 0.02, -out + 0.01],
            0.005,
        );
    }
    covered(
        &mut seams,
        &mut handles,
        [3.28, 5.0],
        [low + 0.06, top],
        -out,
    );
    // Two air reservoirs side by side, on straps, at the far end.
    for z in [-0.6, 0.6] {
        drum(&mut black, [5.15, 0.68, z], 0.22, 1.5);
        for x in [4.7, 5.6] {
            strap(&mut kit, [x, 0.68, z], 0.22);
        }
    }
    add_box(&mut kit, [5.08, 0.86, -0.3], [5.92, top, 0.3], 0.02);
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
            DVec3::new(m(4.3), m(0.7), 0.3),
            DVec3::new(m(axle - 0.2), m(WHEEL), 0.3),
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
