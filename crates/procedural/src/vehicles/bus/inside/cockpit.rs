//! The bus's front end inside: the deep panel down from the ceiling over
//! the windscreen with its message sign, "stop requested" sign, speaker
//! and caution plates; the mirror under it; the driver's dash with its
//! instruments, side console and screen; and the farebox by the door.
//! Every word on them is made up.

use glam::DVec3;

use super::{CEILING, FLOOR, LINING, Solid, block, facing, metres};
use crate::signals::work_zone::glyph;
use crate::street_kit::shapes;
use crate::vehicles::shell;
use crate::vehicles::{Look, Mesh};

/// The panel over the windscreen: its bottom, its back face and how far
/// it reaches each side.
pub(super) const PANEL_LOW: f64 = 2.0;
pub(super) const PANEL_BACK: f64 = -5.7;
const PANEL_HALF: f64 = 0.98;

/// The windscreen's black band's top and how far across its flat part
/// (and so the blinds) reaches.
const WINDSCREEN_BAND: f64 = 1.4;
const WINDSCREEN_HALF: f64 = 1.04;

/// The message sign's words.
const NEXT_STOP: &str = "NEXT STOP: ELM AVE";

/// `text` in five-by-seven dots, `pitch` apart, each `dot` wide, centred
/// on `middle` in the plane of `right` and `down`, facing `out`.
pub(super) fn lettering(
    mesh: &mut Mesh,
    look: Look,
    middle: DVec3,
    (right, down, out): (DVec3, DVec3, DVec3),
    pitch: f64,
    dot: f64,
    text: &str,
) {
    let chars: Vec<char> = text.chars().collect();
    let cols = (chars.len() * 6).saturating_sub(1) as f64;
    let start = middle - right * (cols * pitch / 2.0) - down * (3.5 * pitch);
    for (k, &c) in chars.iter().enumerate() {
        for (row, bits) in glyph(c).into_iter().enumerate() {
            for b in 0..5 {
                if bits & (16 >> b) == 0 {
                    continue;
                }
                let corner = start
                    + right * ((k * 6 + b) as f64 * pitch + (pitch - dot) / 2.0)
                    + down * (row as f64 * pitch + (pitch - dot) / 2.0);
                mesh.add(
                    look,
                    facing(
                        corner,
                        corner + right * dot,
                        corner + right * dot + down * dot,
                        corner + down * dot,
                        out,
                    ),
                );
            }
        }
    }
}

/// A flat round disc at `middle` facing `out`.
pub(super) fn disc(mesh: &mut Mesh, look: Look, middle: DVec3, out: DVec3, radius: f64) {
    let out = out.normalize();
    let a = out.any_orthonormal_vector();
    let b = out.cross(a);
    let mut body = axcenity_mesh_edit::profile::Body::default();
    let n = 20;
    let first = shell::push(&mut body, middle, out, shell::uv(middle, out));
    for k in 0..n {
        let t = k as f64 / n as f64 * std::f64::consts::TAU;
        let p = middle + (a * t.cos() + b * t.sin()) * radius;
        shell::push(&mut body, p, out, shell::uv(p, out));
    }
    for k in 0..n as u32 {
        let (i, j) = (first + 1 + k, first + 1 + (k + 1) % n as u32);
        // Wound to face `out`.
        let (pi, pj) = (body.positions[i as usize], body.positions[j as usize]);
        let (pi, pj) = (
            DVec3::new(pi[0].into(), pi[1].into(), pi[2].into()),
            DVec3::new(pj[0].into(), pj[1].into(), pj[2].into()),
        );
        if (pi - middle).cross(pj - middle).dot(out) > 0.0 {
            body.indices.extend([first, i, j]);
        } else {
            body.indices.extend([first, j, i]);
        }
    }
    mesh.add(look, body);
}

/// A slab `thick` deep under the face from `a` to `b` (its edges along
/// X, `half_x` each side), rounded at its edges.
fn slab(mesh: &mut Mesh, look: Look, a: DVec3, b: DVec3, half_x: f64, thick: f64, up: DVec3) {
    let along = (b - a).normalize();
    let normal = DVec3::X.cross(along).normalize();
    let normal = if normal.dot(up) < 0.0 {
        -normal
    } else {
        normal
    };
    let middle = (a + b) / 2.0 - normal * (thick / 2.0);
    mesh.add(
        look,
        metres(shapes::bevel_box(
            middle / 0.35,
            [DVec3::X, along, normal],
            [
                half_x / 0.35,
                a.distance(b) / 2.0 / 0.35,
                thick / 2.0 / 0.35,
            ],
            0.008 / 0.35,
            false,
        )),
    );
}

/// A rounded box of `look` round `middle` along `axes`, `half` its half
/// sizes and `round` its edges' radius, in metres.
fn cushion(mesh: &mut Mesh, look: Look, middle: DVec3, axes: [DVec3; 3], half: DVec3, round: f64) {
    mesh.add(
        look,
        metres(shapes::bevel_box(
            middle / 0.35,
            axes,
            [half.x / 0.35, half.y / 0.35, half.z / 0.35],
            round / 0.35,
            false,
        )),
    );
}

/// The driver's seat, `hip` where the driver's hips go (it faces -Z): a
/// padded cushion and a back leaning 12° with bolsters each side, a
/// headrest on two posts, on a frame over its pedestal.
pub(super) fn driver_seat(mesh: &mut Mesh, solids: &mut Vec<Solid>, hip: DVec3) {
    let flat = [DVec3::X, DVec3::Y, DVec3::Z];
    let lean = 12f64.to_radians();
    let (up, back) = (
        DVec3::new(0.0, lean.cos(), lean.sin()),
        DVec3::new(0.0, -lean.sin(), lean.cos()),
    );
    let tilted = [DVec3::X, up, back];
    // The frame under the cushion.
    cushion(
        mesh,
        Look::BlackPlastic,
        hip + DVec3::new(0.0, -0.17, -0.05),
        flat,
        DVec3::new(0.21, 0.02, 0.22),
        0.01,
    );
    // The cushion, its front edge rolled, and its side bolsters.
    cushion(
        mesh,
        Look::SeatInsert,
        hip + DVec3::new(0.0, -0.105, -0.06),
        flat,
        DVec3::new(0.2, 0.05, 0.24),
        0.035,
    );
    for side in [-1.0, 1.0] {
        cushion(
            mesh,
            Look::SeatInsert,
            hip + DVec3::new(side * 0.215, -0.085, -0.04),
            flat,
            DVec3::new(0.04, 0.06, 0.22),
            0.03,
        );
    }
    // The back, from just behind the cushion up past the shoulders.
    let back_foot = hip + DVec3::new(0.0, -0.06, 0.2);
    cushion(
        mesh,
        Look::SeatInsert,
        back_foot + up * 0.33,
        tilted,
        DVec3::new(0.2, 0.33, 0.055),
        0.04,
    );
    for side in [-1.0, 1.0] {
        cushion(
            mesh,
            Look::SeatInsert,
            back_foot + up * 0.27 + back * -0.03 + DVec3::X * side * 0.215,
            tilted,
            DVec3::new(0.045, 0.25, 0.07),
            0.035,
        );
    }
    // The back's shell behind it.
    cushion(
        mesh,
        Look::BlackPlastic,
        back_foot + up * 0.32 + back * 0.065,
        tilted,
        DVec3::new(0.24, 0.32, 0.012),
        0.01,
    );
    // The headrest on its two posts.
    let head = back_foot + up * 0.76 + back * 0.01;
    cushion(
        mesh,
        Look::SeatInsert,
        head,
        tilted,
        DVec3::new(0.13, 0.08, 0.05),
        0.04,
    );
    for side in [-1.0, 1.0] {
        cushion(
            mesh,
            Look::BrushedSteel,
            back_foot + up * 0.67 + back * 0.01 + DVec3::X * side * 0.07,
            tilted,
            DVec3::new(0.007, 0.03, 0.007),
            0.003,
        );
    }
    solids.push((
        hip + DVec3::new(-0.26, -0.19, -0.3),
        hip + DVec3::new(0.26, -0.03, 0.19),
    ));
    let top = head + up * 0.08 + back * 0.05;
    solids.push((
        hip + DVec3::new(-0.26, -0.06, 0.13),
        DVec3::new(hip.x + 0.26, top.y, top.z),
    ));
}

/// The front end, added to `mesh` with its boxes in `solids`.
pub(super) fn cockpit(mesh: &mut Mesh, solids: &mut Vec<Solid>) {
    let p = DVec3::new;
    let back = DVec3::Z;
    let (right, down) = (DVec3::X, -DVec3::Y);
    let front = super::front_z(CEILING) + LINING;
    // The panel over the windscreen, dark on its windscreen side.
    block(
        mesh,
        solids,
        Look::Lining,
        p(-PANEL_HALF, PANEL_LOW, front),
        p(PANEL_HALF, CEILING, PANEL_BACK),
    );
    mesh.add(
        Look::BlackPlastic,
        facing(
            p(-PANEL_HALF, PANEL_LOW, front - 0.002),
            p(PANEL_HALF, PANEL_LOW, front - 0.002),
            p(PANEL_HALF, CEILING, front - 0.002),
            p(-PANEL_HALF, CEILING, front - 0.002),
            -DVec3::Z,
        ),
    );
    let face = PANEL_BACK + 0.001;
    // The message sign: amber dots in a black frame.
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::block(
            p(-0.56, 2.16, PANEL_BACK) / 0.35,
            p(0.56, 2.28, face + 0.024) / 0.35,
            0.004 / 0.35,
            false,
        )),
    );
    lettering(
        mesh,
        Look::SignAmber,
        p(0.0, 2.22, face + 0.026),
        (right, down, back),
        0.0097,
        0.0066,
        NEXT_STOP,
    );
    // The "stop requested" sign under it, lit red with white letters.
    mesh.add(
        Look::SignRed,
        metres(shapes::block(
            p(-0.24, 2.03, PANEL_BACK) / 0.35,
            p(0.24, 2.13, face + 0.014) / 0.35,
            0.006 / 0.35,
            false,
        )),
    );
    lettering(
        mesh,
        Look::GaugeLight,
        p(0.0, 2.08, face + 0.016),
        (right, down, back),
        0.0053,
        0.0051,
        "STOP REQUESTED",
    );
    // A speaker to its left, a caution plate at each end.
    disc(mesh, Look::Seam, p(-0.37, 2.08, face + 0.002), back, 0.045);
    disc(
        mesh,
        Look::BlackPlastic,
        p(-0.37, 2.08, face + 0.004),
        back,
        0.036,
    );
    for x in [-0.74, 0.74] {
        mesh.add(
            Look::StepEdge,
            facing(
                p(x - 0.08, 2.05, face + 0.002),
                p(x + 0.08, 2.05, face + 0.002),
                p(x + 0.08, 2.12, face + 0.002),
                p(x - 0.08, 2.12, face + 0.002),
                back,
            ),
        );
        lettering(
            mesh,
            Look::BlackPlastic,
            p(x, 2.1, face + 0.003),
            (right, down, back),
            0.0034,
            0.003,
            "CAUTION",
        );
        for (k, w) in [0.12, 0.1].into_iter().enumerate() {
            let y = 2.075 - k as f64 * 0.012;
            mesh.add(
                Look::BlackPlastic,
                facing(
                    p(x - w / 2.0, y - 0.003, face + 0.003),
                    p(x + w / 2.0, y - 0.003, face + 0.003),
                    p(x + w / 2.0, y, face + 0.003),
                    p(x - w / 2.0, y, face + 0.003),
                    back,
                ),
            );
        }
    }
    // The mirror under the panel, by the windscreen.
    let mirror_z = super::front_z(1.95) + LINING + 0.09;
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::bevel_box(
            p(-0.19, 1.92, mirror_z) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.17 / 0.35, 0.055 / 0.35, 0.018 / 0.35],
            0.012 / 0.35,
            false,
        )),
    );
    mesh.add(
        Look::Mirror,
        facing(
            p(-0.345, 1.875, mirror_z + 0.0185),
            p(-0.035, 1.875, mirror_z + 0.0185),
            p(-0.035, 1.965, mirror_z + 0.0185),
            p(-0.345, 1.965, mirror_z + 0.0185),
            back,
        ),
    );
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::block(
            p(-0.2, 1.97, mirror_z - 0.01) / 0.35,
            p(-0.18, PANEL_LOW + 0.01, mirror_z + 0.01) / 0.35,
            0.003 / 0.35,
            false,
        )),
    );
    // The windscreen's black band along its foot, inside the glass, and
    // a roller blind each side under the panel, the driver's half down.
    let on_glass = |y: f64, off: f64| p(0.0, y, super::front_z(y) + off);
    slab(
        mesh,
        Look::BlackPlastic,
        on_glass(super::super::BELT, 0.012),
        on_glass(WINDSCREEN_BAND, 0.012),
        WINDSCREEN_HALF,
        0.004,
        back,
    );
    for (x0, x1, foot) in [
        (-WINDSCREEN_HALF, -0.03, 1.76),
        (0.03, WINDSCREEN_HALF, 1.86),
    ] {
        let middle = (x0 + x1) / 2.0;
        let shift = DVec3::X * middle;
        slab(
            mesh,
            Look::Blind,
            on_glass(foot, 0.075) + shift,
            on_glass(PANEL_LOW, 0.075) + shift,
            (x1 - x0) / 2.0 - 0.01,
            0.004,
            back,
        );
        // The cassette it rolls into and the bar along its foot.
        block(
            mesh,
            solids,
            Look::BlackPlastic,
            on_glass(PANEL_LOW - 0.05, 0.055) + DVec3::X * x0,
            on_glass(PANEL_LOW, 0.11) + DVec3::X * x1,
        );
        block(
            mesh,
            solids,
            Look::BlackPlastic,
            on_glass(foot, 0.065) + DVec3::new(x0 + 0.01, -0.015, 0.0),
            on_glass(foot, 0.09) + DVec3::new(x1 - 0.01, 0.0, 0.0),
        );
    }
    // The dash: a body up to the knees, a sloping top under the
    // windscreen with the instruments facing the driver.
    let dash_front = super::front_z(1.0) + LINING;
    let (dash_low, dash_high) = (p(-1.2, FLOOR, dash_front), p(-0.25, 1.3, -5.55));
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::bevel_box(
            p(-0.725, (FLOOR + 0.98) / 2.0, (dash_front + -5.55) / 2.0) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [
                0.475 / 0.35,
                (0.98 - FLOOR) / 2.0 / 0.35,
                (-5.55 - dash_front) / 2.0 / 0.35,
            ],
            0.02 / 0.35,
            false,
        )),
    );
    let (top_a, top_b) = (p(-0.725, 0.98, -5.55), p(-0.725, 1.28, -5.88));
    slab(mesh, Look::DashSoft, top_a, top_b, 0.475, 0.05, DVec3::Y);
    let up_slope = (top_b - top_a).normalize();
    let top_out = DVec3::X.cross(up_slope).normalize();
    let top_out = if top_out.y < 0.0 { -top_out } else { top_out };
    let gauges = p(-0.72, top_a.y, top_a.z) + up_slope * 0.12 + top_out * 0.003;
    let (across, rise) = (DVec3::X * 0.17, up_slope * 0.065);
    mesh.add(
        Look::Screen,
        facing(
            gauges - across - rise,
            gauges + across - rise,
            gauges + across + rise,
            gauges - across + rise,
            top_out,
        ),
    );
    solids.push((dash_low, dash_high));
    // The dash's shelf on across under the windscreen to the door.
    let shelf_front = super::front_z(1.05) + LINING;
    block(
        mesh,
        solids,
        Look::BlackPlastic,
        p(-0.25, FLOOR, shelf_front),
        p(1.0, 1.05, -5.82),
    );
    // The side console by the driver's left hand, switches on its top.
    block(
        mesh,
        solids,
        Look::BlackPlastic,
        p(-1.22, FLOOR, -5.5),
        p(-1.02, 0.9, -4.92),
    );
    for row in 0..4 {
        for col in 0..3 {
            let (x, z) = (-1.18 + col as f64 * 0.055, -5.42 + row as f64 * 0.12);
            mesh.add(
                Look::Switch,
                metres(shapes::block(
                    p(x, 0.9, z) / 0.35,
                    p(x + 0.03, 0.915, z + 0.04) / 0.35,
                    0.002 / 0.35,
                    false,
                )),
            );
        }
    }
    // The driver's screen on a stalk, right of the wheel.
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::bevel_box(
            p(-0.38, 1.38, -5.66) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.1 / 0.35, 0.07 / 0.35, 0.02 / 0.35],
            0.008 / 0.35,
            false,
        )),
    );
    mesh.add(
        Look::Screen,
        facing(
            p(-0.47, 1.32, -5.639),
            p(-0.29, 1.32, -5.639),
            p(-0.29, 1.44, -5.639),
            p(-0.47, 1.32, -5.639) + p(0.0, 0.12, 0.0),
            back,
        ),
    );
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::block(
            p(-0.39, 1.2, -5.69) / 0.35,
            p(-0.37, 1.31, -5.67) / 0.35,
            0.003 / 0.35,
            false,
        )),
    );
    // The farebox: a pedestal, a dark head with a steel top, a card
    // reader and a note slot toward the door, a coin slot on top.
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::bevel_box(
            p(0.0, (FLOOR + 0.82) / 2.0, -5.34) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.09 / 0.35, (0.82 - FLOOR) / 2.0 / 0.35, 0.08 / 0.35],
            0.01 / 0.35,
            false,
        )),
    );
    mesh.add(
        Look::InteriorPlastic,
        metres(shapes::bevel_box(
            p(0.0, 0.97, -5.335) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.15 / 0.35, 0.15 / 0.35, 0.135 / 0.35],
            0.015 / 0.35,
            false,
        )),
    );
    mesh.add(
        Look::BrushedSteel,
        metres(shapes::bevel_box(
            p(0.0, 1.13, -5.335) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.145 / 0.35, 0.012 / 0.35, 0.13 / 0.35],
            0.006 / 0.35,
            false,
        )),
    );
    mesh.add(
        Look::Seam,
        facing(
            p(-0.06, 1.1425, -5.36),
            p(0.06, 1.1425, -5.36),
            p(0.06, 1.1425, -5.35),
            p(-0.06, 1.1425, -5.35),
            DVec3::Y,
        ),
    );
    let side = 0.151;
    mesh.add(
        Look::Screen,
        facing(
            p(side, 0.98, -5.42),
            p(side, 0.98, -5.3),
            p(side, 1.08, -5.3),
            p(side, 1.08, -5.42),
            DVec3::X,
        ),
    );
    mesh.add(
        Look::Seam,
        facing(
            p(side, 0.88, -5.43),
            p(side, 0.88, -5.25),
            p(side, 0.89, -5.25),
            p(side, 0.89, -5.43),
            DVec3::X,
        ),
    );
    solids.push((p(-0.15, FLOOR, -5.47), p(0.15, 1.145, -5.2)));
}
