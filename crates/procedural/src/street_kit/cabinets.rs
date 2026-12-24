//! Utility boxes on the ground: a pad-mounted transformer on its concrete
//! pad, a telecom pedestal, a low splice box, a handhole flush in the
//! ground and a signal control cabinet, each at its real size, in the
//! kit's own space (Y up, front toward -Z, origin at the middle of its
//! foot on the ground).
//!
//! Painted steel and weathered aluminium are Plastic (a satin finish:
//! SmoothPlastic mirrors the sky, Metal reads as polished steel), bolts
//! and hinges Metal, pads and frames Concrete.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::shapes::{bar, bevel_box, lathe, tube};
use super::{Fixture, Part, m, put};

/// Pad-mount green (Munsell 7GY 3.29/1.5, the colour utilities paint
/// them), a little lighter so it reads under Plastic's grain.
const PAD_GREEN: Color3 = Color3::new(0.25, 0.39, 0.28);
/// A telecom pedestal's and splice box's moulded green, paler.
const PEDESTAL_GREEN: Color3 = Color3::new(0.34, 0.47, 0.35);
/// Poured concrete, weathered.
const PAD_CONCRETE: Color3 = Color3::new(0.63, 0.62, 0.59);
/// A polymer concrete lid, darker than the frame round it.
const LID: Color3 = Color3::new(0.44, 0.44, 0.42);
/// Natural aluminium, weathered dull (Plastic: Metal's photograph reads
/// it as dark polished steel).
const ALUMINIUM: Color3 = Color3::new(0.7, 0.71, 0.7);
/// Bolts, hinges and handles: galvanized.
const STEEL: Color3 = Color3::new(0.6, 0.62, 0.62);
/// A warning label's yellow and its black.
const LABEL_YELLOW: Color3 = Color3::new(0.93, 0.76, 0.1);
const LABEL_BLACK: Color3 = Color3::new(0.04, 0.04, 0.04);
/// A white number plate.
const PLATE: Color3 = Color3::new(0.86, 0.86, 0.84);
/// Holes and slots: near black.
const HOLE: Color3 = Color3::new(0.03, 0.03, 0.03);

const AXES: [DVec3; 3] = [DVec3::X, DVec3::Y, DVec3::Z];

/// A box between the corners `a` and `b`, its edges bevelled by `bevel`.
fn block(a: DVec3, b: DVec3, bevel: f64, collides: bool) -> Body {
    let (min, max) = (a.min(b), a.max(b));
    let half = (max - min) / 2.0;
    bevel_box(
        (min + max) / 2.0,
        AXES,
        [half.x, half.y, half.z],
        bevel,
        collides,
    )
}

/// A warning label on a face looking toward -Z at `z`: a yellow card
/// `w` by `h` centred at (`x`, `y`) with a black border and a black
/// flash across it, as the high-voltage stickers are.
fn warning_label(x: f64, y: f64, z: f64, w: f64, h: f64, parts: &mut Vec<Part>) {
    let t = m(0.001);
    put(
        parts,
        Part::new(
            "StreetKitLabels",
            block(
                DVec3::new(x - w / 2.0, y - h / 2.0, z - t),
                DVec3::new(x + w / 2.0, y + h / 2.0, z),
                0.0,
                false,
            ),
            Material::SmoothPlastic,
            LABEL_YELLOW,
        ),
    );
    let mut ink = Body::default();
    let line = m(0.008);
    let zi = z - t - m(0.0005);
    // The border.
    for (a, b) in [
        ((-1.0, -1.0), (1.0, -1.0)),
        ((1.0, -1.0), (1.0, 1.0)),
        ((1.0, 1.0), (-1.0, 1.0)),
        ((-1.0, 1.0), (-1.0, -1.0)),
    ] {
        let p = |(sx, sy): (f64, f64)| {
            DVec3::new(x + sx * (w / 2.0 - line), y + sy * (h / 2.0 - line), zi)
        };
        super::shapes::add(&mut ink, bar(p(a), p(b), line, m(0.001), DVec3::Z, 0.0));
    }
    // A triangle and the flash in it.
    let (tw, th) = (w * 0.32, h * 0.42);
    let top = DVec3::new(x, y + th / 2.0 + h * 0.08, zi);
    let left = DVec3::new(x - tw, y - th / 2.0 + h * 0.08, zi);
    let right = DVec3::new(x + tw, y - th / 2.0 + h * 0.08, zi);
    for (a, b) in [(top, left), (left, right), (right, top)] {
        super::shapes::add(&mut ink, bar(a, b, line * 0.9, m(0.001), DVec3::Z, 0.0));
    }
    super::shapes::add(
        &mut ink,
        bar(
            DVec3::new(x + tw * 0.15, y + th * 0.35, zi),
            DVec3::new(x - tw * 0.2, y - th * 0.3, zi),
            line * 0.8,
            m(0.001),
            DVec3::Z,
            0.0,
        ),
    );
    // Two lines of print under it.
    for row in [0.0, 1.0] {
        let yr = y - h * 0.3 - row * h * 0.1;
        super::shapes::add(
            &mut ink,
            bar(
                DVec3::new(x - w * 0.36, yr, zi),
                DVec3::new(x + w * (0.36 - 0.12 * row), yr, zi),
                line * 0.6,
                m(0.001),
                DVec3::Z,
                0.0,
            ),
        );
    }
    put(
        parts,
        Part::new(
            "StreetKitLabelInk",
            ink,
            Material::SmoothPlastic,
            LABEL_BLACK,
        ),
    );
}

/// A poured concrete pad `w` by `d`, its top `rise` above the ground and
/// as far again below it.
fn pad(w: f64, d: f64, rise: f64, parts: &mut Vec<Part>) {
    put(
        parts,
        Part::new(
            "StreetKitPads",
            block(
                DVec3::new(-w / 2.0, -rise, -d / 2.0),
                DVec3::new(w / 2.0, rise, d / 2.0),
                m(0.015),
                true,
            ),
            Material::Concrete,
            PAD_CONCRETE,
        )
        .colliding(),
    );
}

/// A door handle sticking out of a face looking toward -Z at `z`: a
/// short bent bar, `long` tall, at (`x`, `y`).
fn handle(x: f64, y: f64, z: f64, long: f64, hardware: &mut Body) {
    let out = m(0.035);
    let points = [
        DVec3::new(x, y - long / 2.0, z),
        DVec3::new(x, y - long / 2.0, z - out),
        DVec3::new(x, y + long / 2.0, z - out),
        DVec3::new(x, y + long / 2.0, z),
    ];
    super::shapes::add(hardware, tube(&points, m(0.008), 6));
}

/// A hinge knuckle up a door's outer edge, from `y0` to `y1` at (`x`, `z`).
fn hinge(x: f64, z: f64, y0: f64, y1: f64, hardware: &mut Body) {
    super::shapes::add(
        hardware,
        lathe(
            DVec3::new(x, y0, z),
            DVec3::Y,
            &[(0.0, m(0.012)), (y1 - y0, m(0.012))],
            8,
            false,
        ),
    );
}

/// A three-phase pad-mounted transformer (as a 300 kVA unit): a green
/// steel cabinet 1.7 m wide, 1.4 m deep and 1.35 m tall, its front two
/// doors meeting in the middle, on a 2.1 by 1.8 m concrete pad 0.1 m
/// above the ground.
pub fn pad_mount() -> Fixture {
    let mut parts = Vec::new();
    let mut hardware = Body::default();
    let rise = m(0.1);
    pad(m(2.1), m(1.8), rise, &mut parts);
    let (w, d, h) = (m(1.7), m(1.4), m(1.35));
    let (x0, x1, z0, z1) = (-w / 2.0, w / 2.0, -d / 2.0 + m(0.1), d / 2.0 + m(0.1));
    let base = rise;
    let mut paint = Body::default();
    // The sill it stands on, a little wider, and the body.
    super::shapes::add(
        &mut paint,
        block(
            DVec3::new(x0 - m(0.01), base, z0 - m(0.01)),
            DVec3::new(x1 + m(0.01), base + m(0.06), z1 + m(0.01)),
            m(0.005),
            false,
        ),
    );
    super::shapes::add(
        &mut paint,
        block(
            DVec3::new(x0, base, z0),
            DVec3::new(x1, base + h - m(0.03), z1),
            m(0.012),
            true,
        ),
    );
    // The lid, overhanging a little, its front edge rounded over.
    super::shapes::add(
        &mut paint,
        block(
            DVec3::new(x0 - m(0.02), base + h - m(0.04), z0 - m(0.025)),
            DVec3::new(x1 + m(0.02), base + h, z1 + m(0.02)),
            m(0.015),
            false,
        ),
    );
    // The two front doors, standing 4 mm proud with a 6 mm gap between.
    let door_bottom = base + m(0.09);
    let door_top = base + h - m(0.09);
    let proud = m(0.004);
    for side in [-1.0, 1.0] {
        let inner = side * m(0.003);
        let outer = side * (w / 2.0 - m(0.05));
        let (a, b) = if side < 0.0 {
            (outer, inner)
        } else {
            (inner, outer)
        };
        super::shapes::add(
            &mut paint,
            block(
                DVec3::new(a, door_bottom, z0 - proud),
                DVec3::new(b, door_top, z0 + m(0.001)),
                m(0.004),
                false,
            ),
        );
        // A stiffening rib across each door, a third of the way up.
        let rib_y = door_bottom + (door_top - door_bottom) * 0.62;
        super::shapes::add(
            &mut paint,
            block(
                DVec3::new(a + m(0.06), rib_y - m(0.02), z0 - proud - m(0.006)),
                DVec3::new(b - m(0.06), rib_y + m(0.02), z0 - proud),
                m(0.004),
                false,
            ),
        );
        // Hinges up its outer edge, a handle by the middle.
        for (y0, y1) in [
            (door_bottom + m(0.12), door_bottom + m(0.24)),
            (door_top - m(0.24), door_top - m(0.12)),
        ] {
            hinge(
                outer + side * m(0.012),
                z0 - proud - m(0.006),
                y0,
                y1,
                &mut hardware,
            );
        }
        handle(
            side * m(0.09),
            door_bottom + (door_top - door_bottom) * 0.45,
            z0 - proud,
            m(0.14),
            &mut hardware,
        );
    }
    // The dark gap where the doors meet.
    put(
        &mut parts,
        Part::new(
            "StreetKitHoles",
            block(
                DVec3::new(-m(0.003), door_bottom, z0 - m(0.001)),
                DVec3::new(m(0.003), door_top, z0),
                0.0,
                false,
            ),
            Material::SmoothPlastic,
            HOLE,
        ),
    );
    // The penta-head bolt and padlock hasp that lock the doors.
    let lock_y = door_bottom + (door_top - door_bottom) * 0.3;
    super::shapes::add(
        &mut hardware,
        lathe(
            DVec3::new(0.0, lock_y, z0 - proud),
            -DVec3::Z,
            &[(0.0, m(0.022)), (m(0.012), m(0.022)), (m(0.018), m(0.014))],
            5,
            false,
        ),
    );
    super::shapes::add(
        &mut hardware,
        block(
            DVec3::new(-m(0.012), lock_y + m(0.05), z0 - proud - m(0.03)),
            DVec3::new(m(0.012), lock_y + m(0.1), z0 - proud),
            m(0.003),
            false,
        ),
    );
    // Lifting lugs at the lid's four corners.
    for sx in [-1.0, 1.0] {
        for sz in [z0 + m(0.08), z1 - m(0.08)] {
            super::shapes::add(
                &mut paint,
                block(
                    DVec3::new(sx * (w / 2.0) - m(0.025), base + h - m(0.14), sz - m(0.03)),
                    DVec3::new(sx * (w / 2.0) + m(0.025), base + h - m(0.04), sz + m(0.03)),
                    m(0.005),
                    false,
                ),
            );
        }
    }
    put(
        &mut parts,
        Part::new("PadMountCabinets", paint, Material::Plastic, PAD_GREEN).colliding(),
    );
    put(
        &mut parts,
        Part::new("StreetKitHardware", hardware, Material::Metal, STEEL),
    );
    // A high-voltage label on the right door, a number plate on the left.
    warning_label(
        w * 0.25,
        door_top - m(0.2),
        z0 - proud,
        m(0.25),
        m(0.18),
        &mut parts,
    );
    put(
        &mut parts,
        Part::new(
            "StreetKitPlates",
            block(
                DVec3::new(-w * 0.32, door_top - m(0.16), z0 - proud - m(0.002)),
                DVec3::new(-w * 0.16, door_top - m(0.08), z0 - proud),
                m(0.002),
                false,
            ),
            Material::SmoothPlastic,
            PLATE,
        ),
    );
    Fixture {
        parts,
        points: Vec::new(),
    }
}

/// A telecom pedestal (the cable or phone company's): a moulded green
/// box 0.3 m wide, 0.28 m deep and 0.95 m tall with a hipped cap, its
/// cover lifting off a base staked into the ground.
pub fn pedestal() -> Fixture {
    let mut parts = Vec::new();
    let mut shell = Body::default();
    let mut hardware = Body::default();
    let (w, d, h) = (m(0.3), m(0.28), m(0.95));
    // The base, dug in, and the cover over it from 0.2 m up.
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0 - m(0.01), -m(0.15), -d / 2.0 - m(0.01)),
            DVec3::new(w / 2.0 + m(0.01), m(0.2), d / 2.0 + m(0.01)),
            m(0.008),
            false,
        ),
    );
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0, m(0.2), -d / 2.0),
            DVec3::new(w / 2.0, h - m(0.08), d / 2.0),
            m(0.012),
            true,
        ),
    );
    // The hipped cap: a lip, then a low pyramid turned four-sided.
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0 - m(0.012), h - m(0.1), -d / 2.0 - m(0.012)),
            DVec3::new(w / 2.0 + m(0.012), h - m(0.07), d / 2.0 + m(0.012)),
            m(0.006),
            false,
        ),
    );
    let mut cap = lathe(
        DVec3::new(0.0, h - m(0.07), 0.0),
        DVec3::Y,
        &[(0.0, w * 0.72), (m(0.07), w * 0.12), (m(0.075), 0.0)],
        4,
        false,
    );
    // Turned a quarter of a side, so the pyramid's edges meet the corners,
    // and squashed to the box's depth.
    let (s, c) = (
        std::f64::consts::FRAC_PI_4.sin(),
        std::f64::consts::FRAC_PI_4.cos(),
    );
    for p in cap.positions.iter_mut().chain(cap.normals.iter_mut()) {
        let (x, z) = (f64::from(p[0]), f64::from(p[2]));
        p[0] = (x * c - z * s) as f32;
        p[2] = ((x * s + z * c) * d / w) as f32;
    }
    super::shapes::add(&mut shell, cap);
    // Ribs moulded into the front and back for stiffness.
    for z in [-d / 2.0, d / 2.0] {
        for x in [-w * 0.25, w * 0.25] {
            let out = if z < 0.0 { -m(0.006) } else { m(0.006) };
            let (za, zb) = if z < 0.0 { (z + out, z) } else { (z, z + out) };
            super::shapes::add(
                &mut shell,
                block(
                    DVec3::new(x - m(0.012), m(0.28), za),
                    DVec3::new(x + m(0.012), h - m(0.18), zb),
                    m(0.004),
                    false,
                ),
            );
        }
    }
    // The cover's locking bolt, low on the front.
    super::shapes::add(
        &mut hardware,
        lathe(
            DVec3::new(0.0, m(0.26), -d / 2.0),
            -DVec3::Z,
            &[(0.0, m(0.016)), (m(0.012), m(0.016)), (m(0.016), m(0.01))],
            5,
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("TelecomPedestals", shell, Material::Plastic, PEDESTAL_GREEN).colliding(),
    );
    put(
        &mut parts,
        Part::new("StreetKitHardware", hardware, Material::Metal, STEEL),
    );
    warning_label(0.0, h - m(0.3), -d / 2.0, m(0.14), m(0.1), &mut parts);
    Fixture {
        parts,
        points: Vec::new(),
    }
}

/// A splice box (a low moulded green enclosure over buried cable), 0.45 m
/// square and 0.28 m tall, its lid lipped over the box with two lift
/// handles.
pub fn splice_box() -> Fixture {
    let mut parts = Vec::new();
    let mut shell = Body::default();
    let mut hardware = Body::default();
    let (w, h) = (m(0.45), m(0.28));
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0, -m(0.08), -w / 2.0),
            DVec3::new(w / 2.0, h - m(0.05), w / 2.0),
            m(0.02),
            true,
        ),
    );
    // The lid: a lip past the box, then its top, crowned a little.
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0 - m(0.015), h - m(0.07), -w / 2.0 - m(0.015)),
            DVec3::new(w / 2.0 + m(0.015), h - m(0.035), w / 2.0 + m(0.015)),
            m(0.012),
            false,
        ),
    );
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0 + m(0.01), h - m(0.035), -w / 2.0 + m(0.01)),
            DVec3::new(w / 2.0 - m(0.01), h, w / 2.0 - m(0.01)),
            m(0.015),
            false,
        ),
    );
    // Four ribs down each side.
    for (axis, sign) in [(0, -1.0), (0, 1.0), (2, -1.0), (2, 1.0)] {
        for k in [-1.0, 1.0] {
            let along = k * w * 0.22;
            let face = sign * (w / 2.0 + m(0.006));
            let (min, max) = if axis == 0 {
                (
                    DVec3::new(face.min(sign * w / 2.0), 0.0, along - m(0.01)),
                    DVec3::new(face.max(sign * w / 2.0), h - m(0.08), along + m(0.01)),
                )
            } else {
                (
                    DVec3::new(along - m(0.01), 0.0, face.min(sign * w / 2.0)),
                    DVec3::new(along + m(0.01), h - m(0.08), face.max(sign * w / 2.0)),
                )
            };
            super::shapes::add(&mut shell, block(min, max, m(0.003), false));
        }
    }
    // Two lift handles sunk in the lid, front and back.
    for z in [-w * 0.3, w * 0.3] {
        let points = [
            DVec3::new(-m(0.06), h, z),
            DVec3::new(-m(0.06), h + m(0.012), z),
            DVec3::new(m(0.06), h + m(0.012), z),
            DVec3::new(m(0.06), h, z),
        ];
        super::shapes::add(&mut hardware, tube(&points, m(0.006), 6));
    }
    put(
        &mut parts,
        Part::new("SpliceBoxes", shell, Material::Plastic, PEDESTAL_GREEN).colliding(),
    );
    put(
        &mut parts,
        Part::new("StreetKitHardware", hardware, Material::Metal, STEEL),
    );
    Fixture {
        parts,
        points: Vec::new(),
    }
}

/// A fiber handhole (a pull box under the sidewalk): a polymer concrete
/// lid 0.76 by 0.43 m in a frame 0.95 by 0.62 m, flush with the ground
/// but for 1 cm, the lid's top chequered with a raised grid, with two pick
/// slots and two hold-down bolts.
pub fn handhole() -> Fixture {
    let mut parts = Vec::new();
    let (fw, fd) = (m(0.95), m(0.62));
    let (lw, ld) = (m(0.76), m(0.43));
    let top = m(0.012);
    // The frame: four sides round the lid, standing a little proud.
    let mut frame = Body::default();
    for (min, max) in [
        (
            DVec3::new(-fw / 2.0, -m(0.1), -fd / 2.0),
            DVec3::new(fw / 2.0, top, -ld / 2.0 - m(0.004)),
        ),
        (
            DVec3::new(-fw / 2.0, -m(0.1), ld / 2.0 + m(0.004)),
            DVec3::new(fw / 2.0, top, fd / 2.0),
        ),
        (
            DVec3::new(-fw / 2.0, -m(0.1), -ld / 2.0 - m(0.004)),
            DVec3::new(-lw / 2.0 - m(0.004), top, ld / 2.0 + m(0.004)),
        ),
        (
            DVec3::new(lw / 2.0 + m(0.004), -m(0.1), -ld / 2.0 - m(0.004)),
            DVec3::new(fw / 2.0, top, ld / 2.0 + m(0.004)),
        ),
    ] {
        super::shapes::add(&mut frame, block(min, max, m(0.008), false));
    }
    put(
        &mut parts,
        Part::new("HandholeFrames", frame, Material::Concrete, PAD_CONCRETE),
    );
    // The lid, a hair lower than the frame, the gap a dark line.
    let lid_top = top - m(0.003);
    let mut lid = block(
        DVec3::new(-lw / 2.0, -m(0.06), -ld / 2.0),
        DVec3::new(lw / 2.0, lid_top, ld / 2.0),
        m(0.004),
        true,
    );
    // The raised grid over its top, but for a plain band round the edge
    // and a plate in the middle where the owner's name is cast.
    let step = m(0.03);
    let (nx, nz) = ((lw / step) as i32 - 2, (ld / step) as i32 - 2);
    for i in 0..nx {
        for j in 0..nz {
            let x = -lw / 2.0 + step * (f64::from(i) + 1.5);
            let z = -ld / 2.0 + step * (f64::from(j) + 1.5);
            if x.abs() < m(0.16) && z.abs() < m(0.06) {
                continue;
            }
            super::shapes::add(
                &mut lid,
                block(
                    DVec3::new(x - m(0.009), lid_top, z - m(0.009)),
                    DVec3::new(x + m(0.009), lid_top + m(0.003), z + m(0.009)),
                    0.0,
                    false,
                ),
            );
        }
    }
    super::shapes::add(
        &mut lid,
        block(
            DVec3::new(-m(0.15), lid_top, -m(0.05)),
            DVec3::new(m(0.15), lid_top + m(0.002), m(0.05)),
            m(0.002),
            false,
        ),
    );
    put(
        &mut parts,
        Part::new("HandholeLids", lid, Material::Concrete, LID).colliding(),
    );
    // Pick slots and bolt heads, sunk dark into the lid's ends.
    let mut holes = Body::default();
    for x in [-lw / 2.0 + m(0.05), lw / 2.0 - m(0.05)] {
        super::shapes::add(
            &mut holes,
            block(
                DVec3::new(x - m(0.012), lid_top - m(0.001), -m(0.035)),
                DVec3::new(x + m(0.012), lid_top + m(0.0005), m(0.035)),
                0.0,
                false,
            ),
        );
    }
    let mut bolts = Body::default();
    for (x, z) in [
        (-lw / 2.0 + m(0.05), ld / 2.0 - m(0.05)),
        (lw / 2.0 - m(0.05), -ld / 2.0 + m(0.05)),
    ] {
        super::shapes::add(
            &mut bolts,
            lathe(
                DVec3::new(x, lid_top - m(0.002), z),
                DVec3::Y,
                &[(0.0, m(0.014)), (m(0.004), m(0.014)), (m(0.005), m(0.01))],
                6,
                false,
            ),
        );
    }
    put(
        &mut parts,
        Part::new("StreetKitHoles", holes, Material::SmoothPlastic, HOLE),
    );
    put(
        &mut parts,
        Part::new("StreetKitHardware", bolts, Material::Metal, STEEL),
    );
    Fixture {
        parts,
        points: Vec::new(),
    }
}

/// A traffic signal control cabinet (as a NEMA base-mounted one): natural
/// aluminium, 0.75 m wide, 0.45 m deep and 1.25 m tall under a rain cap
/// sloping to the back, its door louvred low, on a 0.95 by 0.65 m
/// concrete base 0.15 m above the ground.
pub fn control_cabinet() -> Fixture {
    let mut parts = Vec::new();
    let mut shell = Body::default();
    let mut hardware = Body::default();
    let rise = m(0.15);
    pad(m(0.95), m(0.65), rise, &mut parts);
    let (w, d, h) = (m(0.75), m(0.45), m(1.25));
    let (z0, z1) = (-d / 2.0, d / 2.0);
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0, rise, z0),
            DVec3::new(w / 2.0, rise + h, z1),
            m(0.006),
            true,
        ),
    );
    // The rain cap: overhanging, front higher than the back.
    let cap_front = rise + h + m(0.02);
    let cap_back = rise + h;
    let mut cap = block(
        DVec3::new(-w / 2.0 - m(0.03), 0.0, z0 - m(0.04)),
        DVec3::new(w / 2.0 + m(0.03), m(0.012), z1 + m(0.03)),
        m(0.003),
        false,
    );
    let span = (z1 + m(0.03)) - (z0 - m(0.04));
    for p in cap.positions.iter_mut() {
        let t = (f64::from(p[2]) - (z0 - m(0.04))) / span;
        p[1] += (cap_front + (cap_back - cap_front) * t) as f32;
    }
    super::shapes::add(&mut shell, cap);
    // Its door, 3 mm proud, with a louvred vent low down.
    let (door_bottom, door_top) = (rise + m(0.06), rise + h - m(0.06));
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(-w / 2.0 + m(0.03), door_bottom, z0 - m(0.003)),
            DVec3::new(w / 2.0 - m(0.03), door_top, z0),
            m(0.003),
            false,
        ),
    );
    let mut vents = Body::default();
    for k in 0..7 {
        let y = door_bottom + m(0.06) + f64::from(k) * m(0.028);
        super::shapes::add(
            &mut vents,
            bar(
                DVec3::new(-w * 0.3, y, z0 - m(0.003)),
                DVec3::new(w * 0.3, y, z0 - m(0.003)),
                m(0.018),
                m(0.004),
                DVec3::new(0.0, 0.7, -0.7),
                0.0,
            ),
        );
    }
    super::shapes::add(&mut shell, vents);
    // Hinges up the left, a handle and lock on the right, and the
    // police panel (the small door officers open) higher on the right.
    for (y0, y1) in [
        (door_bottom + m(0.1), door_bottom + m(0.2)),
        (door_top - m(0.2), door_top - m(0.1)),
    ] {
        hinge(-w / 2.0 + m(0.025), z0 - m(0.008), y0, y1, &mut hardware);
    }
    handle(
        w / 2.0 - m(0.08),
        door_bottom + (door_top - door_bottom) * 0.5,
        z0 - m(0.003),
        m(0.16),
        &mut hardware,
    );
    super::shapes::add(
        &mut shell,
        block(
            DVec3::new(w / 2.0 - m(0.24), door_top - m(0.3), z0 - m(0.006)),
            DVec3::new(w / 2.0 - m(0.06), door_top - m(0.1), z0 - m(0.003)),
            m(0.002),
            false,
        ),
    );
    super::shapes::add(
        &mut hardware,
        lathe(
            DVec3::new(w / 2.0 - m(0.15), door_top - m(0.2), z0 - m(0.006)),
            -DVec3::Z,
            &[(0.0, m(0.01)), (m(0.008), m(0.01))],
            8,
            false,
        ),
    );
    // Anchor bolts through the cabinet's foot flange.
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            super::shapes::add(
                &mut hardware,
                lathe(
                    DVec3::new(sx * (w / 2.0 + m(0.03)), rise, sz * (d / 2.0 - m(0.06))),
                    DVec3::Y,
                    &[(0.0, m(0.014)), (m(0.02), m(0.014)), (m(0.035), m(0.008))],
                    6,
                    false,
                ),
            );
        }
        super::shapes::add(
            &mut shell,
            block(
                DVec3::new(sx * w / 2.0 - m(0.0), rise, z0 + m(0.02)),
                DVec3::new(sx * (w / 2.0 + m(0.05)), rise + m(0.006), z1 - m(0.02)),
                0.0,
                false,
            ),
        );
    }
    put(
        &mut parts,
        Part::new("ControlCabinets", shell, Material::Plastic, ALUMINIUM).colliding(),
    );
    put(
        &mut parts,
        Part::new("StreetKitHardware", hardware, Material::Metal, STEEL),
    );
    warning_label(
        -w * 0.1,
        door_top - m(0.16),
        z0 - m(0.003),
        m(0.16),
        m(0.11),
        &mut parts,
    );
    Fixture {
        parts,
        points: Vec::new(),
    }
}
