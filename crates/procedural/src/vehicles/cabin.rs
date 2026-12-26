//! The sedan's cabin: the dashboard with its instrument screen, centre
//! screen and vents, the centre console with its selector and armrest,
//! two front seats and the rear bench with headrests, door armrests,
//! pedals, the rear-view mirror, sun visors, the parcel shelf, and the
//! steering wheel (its own part, to turn with the steering). The door
//! cards, pillar trims, headliner and carpet are the body's lining
//! (`sedan::lining`). The driver sits on the left (-X).

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shell::push;
use super::trim::blob;
use super::wheel::beam;
use super::{Look, Mesh};

/// Where the driver's hips go (on the seat cushion, near its back), and
/// the rear left passenger's.
pub const DRIVER_HIP: DVec3 = DVec3::new(-0.37, 0.50, 0.04);
pub const REAR_HIP: DVec3 = DVec3::new(-0.38, 0.53, 0.92);
/// The steering wheel's middle and how far its rim reaches.
const WHEEL_AT: DVec3 = DVec3::new(-0.37, 0.90, -0.40);
const WHEEL_RADIUS: f64 = 0.185;

/// Axes turned `pitch` degrees about X (positive tips +Y back toward +Z).
fn pitched(pitch: f64) -> [DVec3; 3] {
    let (s, c) = pitch.to_radians().sin_cos();
    [DVec3::X, DVec3::new(0.0, c, s), DVec3::new(0.0, -s, c)]
}

/// A flat rectangle facing `out`.
fn plate(center: DVec3, right: DVec3, up: DVec3, half: DVec2) -> Body {
    let mut body = Body::default();
    let out = right.cross(up).normalize_or_zero();
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        push(
            &mut body,
            center + right * (sx * half.x) + up * (sy * half.y),
            out,
            [(sx + 1.0) / 2.0, (sy + 1.0) / 2.0],
        );
    }
    body.indices.extend([0, 1, 2, 0, 2, 3]);
    body
}

/// A surface swept across the car (along X) through a section of (z, y)
/// points, each segment of the section in its own look. The section runs
/// so that the cabin is on its left (seen from +X): its first segment's
/// cabin side is up, say, when it runs toward the back. `section(x)` may
/// change along the way.
fn across(xs: &[f64], section: impl Fn(f64) -> Vec<DVec2>, looks: &[Look]) -> Mesh {
    let rows: Vec<Vec<DVec2>> = xs.iter().map(|&x| section(x)).collect();
    let m = rows[0].len();
    let mut mesh = Mesh::default();
    for j in 0..m - 1 {
        let look = looks[j.min(looks.len() - 1)];
        let mut body = Body::default();
        for (row, &x) in rows.iter().zip(xs) {
            for jj in [j, j + 1] {
                // The way the section runs here, and square to it on the
                // cabin side.
                let t = row[(jj + 1).min(m - 1)] - row[jj.saturating_sub(1)];
                let n = DVec3::new(0.0, t.x, -t.y).normalize_or_zero();
                let p = row[jj];
                push(&mut body, DVec3::new(x, p.y, p.x), n, [x, p.x + p.y]);
            }
        }
        for i in 0..rows.len() as u32 - 1 {
            let (a, d, b, c) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
            body.indices.extend([a, c, b, a, d, c]);
        }
        mesh.add(look, body);
    }
    mesh
}

/// The dashboard's section at `x` (z, y), from under the windshield to
/// the footwell: a soft top, a rounded edge, the face, the knee roll.
fn dash_section(x: f64) -> Vec<DVec2> {
    let v = DVec2::new;
    // The passenger's side reaches a little further back for the glove box.
    let reach = if x > 0.15 { 0.02 } else { 0.0 };
    vec![
        v(-0.93, 0.95),
        v(-0.80, 0.935),
        v(-0.67, 0.91),
        v(-0.585 + reach, 0.888),
        v(-0.545 + reach, 0.866),
        v(-0.53 + reach, 0.83),
        v(-0.53 + reach, 0.76),
        v(-0.55 + reach, 0.70),
        v(-0.6 + reach, 0.64),
        v(-0.635, 0.53),
        v(-0.7, 0.45),
        v(-0.82, 0.40),
        v(-0.92, 0.385),
        v(-0.95, 0.20),
    ]
}

/// One front seat, its middle across at `x`.
fn front_seat(x: f64, mesh: &mut Mesh) {
    let cushion = pitched(8.0);
    mesh.add(
        Look::Upholstery,
        blob(
            DVec3::new(x, 0.43, -0.15),
            cushion,
            [0.22, 0.055, 0.25],
            3.4,
            32,
        ),
    );
    for side in [-1.0, 1.0] {
        mesh.add(
            Look::Upholstery,
            blob(
                DVec3::new(x + side * 0.215, 0.465, -0.14),
                cushion,
                [0.05, 0.055, 0.24],
                3.0,
                24,
            ),
        );
    }
    let back = pitched(19.0);
    let back_at = DVec3::new(x, 0.82, 0.19);
    mesh.add(
        Look::Upholstery,
        blob(back_at, back, [0.22, 0.33, 0.06], 3.4, 32),
    );
    for side in [-1.0, 1.0] {
        mesh.add(
            Look::Upholstery,
            blob(
                back_at + DVec3::new(side * 0.215, -0.04, -0.03),
                back,
                [0.055, 0.29, 0.075],
                3.0,
                24,
            ),
        );
    }
    // The back of the seat, hard plastic.
    mesh.add(
        Look::InteriorPlastic,
        blob(
            back_at + back[2] * 0.045,
            back,
            [0.25, 0.33, 0.035],
            3.0,
            24,
        ),
    );
    // The headrest on two posts.
    let head = DVec3::new(x, 1.19, 0.32);
    mesh.add(
        Look::Upholstery,
        blob(head, pitched(12.0), [0.13, 0.09, 0.055], 3.0, 24),
    );
    for side in [-0.06, 0.06] {
        let top = head + DVec3::new(side, -0.07, 0.0);
        mesh.add(
            Look::Chrome,
            beam(
                &[top, top + DVec3::new(0.0, -0.08, -0.03)],
                &|_| 0.012,
                0.012,
                DVec3::Z,
            ),
        );
    }
    // The frame and rails under it.
    mesh.add(
        Look::InteriorPlastic,
        blob(
            DVec3::new(x, 0.33, -0.1),
            pitched(0.0),
            [0.2, 0.05, 0.25],
            4.0,
            20,
        ),
    );
}

/// The cabin's fittings, both sides.
pub fn sedan_cabin() -> Mesh {
    let mut mesh = Mesh::default();
    let xs: Vec<f64> = (0..=32).map(|k| -0.80 + 1.60 * k as f64 / 32.0).collect();
    mesh.extend(across(
        &xs,
        dash_section,
        &[
            Look::DashSoft,
            Look::DashSoft,
            Look::DashSoft,
            Look::DashSoft,
            Look::GlossBlack,
            Look::InteriorPlastic,
            Look::InteriorPlastic,
            Look::InteriorPlastic,
            Look::InteriorPlastic,
            Look::InteriorPlastic,
            Look::Carpet,
            Look::Carpet,
            Look::Carpet,
        ],
    ));
    // The hood over the instruments and the instrument screen under it.
    mesh.add(
        Look::DashSoft,
        blob(
            DVec3::new(-0.37, 0.885, -0.62),
            pitched(0.0),
            [0.2, 0.05, 0.12],
            3.0,
            28,
        ),
    );
    let face = DVec3::new(0.0, 0.17, 1.0).normalize();
    let up = DVec3::new(0.0, 1.0, -0.17).normalize();
    mesh.add(
        Look::Screen,
        plate(
            DVec3::new(-0.37, 0.845, -0.523),
            DVec3::X,
            up,
            DVec2::new(0.15, 0.045),
        ),
    );
    // The centre screen standing on the dash, in a gloss black frame.
    let screen_at = DVec3::new(0.02, 0.97, -0.6);
    let tilt = DVec3::new(0.0, 1.0, -0.25).normalize();
    mesh.add(
        Look::GlossBlack,
        blob(
            screen_at - face * 0.012,
            [DVec3::X, tilt, tilt.cross(DVec3::X).normalize() * -1.0],
            [0.14, 0.085, 0.012],
            5.0,
            20,
        ),
    );
    mesh.add(
        Look::Screen,
        plate(
            screen_at + face * 0.001,
            DVec3::X,
            tilt,
            DVec2::new(0.125, 0.07),
        ),
    );
    // Air vents across the face.
    for x in [-0.68, -0.09, 0.13, 0.69] {
        mesh.add(
            Look::GlossBlack,
            plate(
                DVec3::new(x, 0.795, -0.527),
                DVec3::X,
                DVec3::Y,
                DVec2::new(0.06, 0.025),
            ),
        );
    }
    // The centre console, its selector and the armrest.
    mesh.add(
        Look::InteriorPlastic,
        blob(
            DVec3::new(0.0, 0.42, -0.3),
            pitched(0.0),
            [0.125, 0.15, 0.32],
            4.0,
            28,
        ),
    );
    mesh.add(
        Look::InteriorPlastic,
        blob(
            DVec3::new(0.0, 0.62, -0.55),
            pitched(30.0),
            [0.12, 0.13, 0.06],
            4.0,
            24,
        ),
    );
    mesh.add(
        Look::Upholstery,
        blob(
            DVec3::new(0.0, 0.61, 0.1),
            pitched(0.0),
            [0.1, 0.045, 0.2],
            3.0,
            24,
        ),
    );
    mesh.add(
        Look::GlossBlack,
        blob(
            DVec3::new(0.0, 0.585, -0.28),
            pitched(0.0),
            [0.1, 0.01, 0.14],
            5.0,
            20,
        ),
    );
    mesh.add(
        Look::Chrome,
        blob(
            DVec3::new(0.0, 0.63, -0.25),
            pitched(-10.0),
            [0.022, 0.045, 0.03],
            2.6,
            16,
        ),
    );
    // The seats.
    front_seat(DRIVER_HIP.x, &mut mesh);
    front_seat(-DRIVER_HIP.x, &mut mesh);
    let bench = pitched(6.0);
    mesh.add(
        Look::Upholstery,
        blob(
            DVec3::new(0.0, 0.45, 0.78),
            bench,
            [0.66, 0.07, 0.25],
            3.6,
            40,
        ),
    );
    let back = pitched(24.0);
    mesh.add(
        Look::Upholstery,
        blob(
            DVec3::new(0.0, 0.78, 1.14),
            back,
            [0.66, 0.27, 0.07],
            3.6,
            40,
        ),
    );
    for x in [-0.38, 0.0, 0.38] {
        mesh.add(
            Look::Upholstery,
            blob(
                DVec3::new(x, 1.03, 1.22),
                pitched(20.0),
                [0.12, 0.065, 0.045],
                3.0,
                20,
            ),
        );
    }
    // The parcel shelf under the rear glass.
    mesh.add(
        Look::Carpet,
        blob(
            DVec3::new(0.0, 0.985, 1.42),
            pitched(-4.0),
            [0.72, 0.016, 0.17],
            6.0,
            24,
        ),
    );
    // Door armrests and pulls.
    for side in [-1.0, 1.0] {
        for (z0, z1) in [(-0.55, -0.05), (0.32, 0.78)] {
            mesh.add(
                Look::DashSoft,
                blob(
                    DVec3::new(side * 0.80, 0.63, (z0 + z1) / 2.0),
                    pitched(0.0),
                    [0.045, 0.03, (z1 - z0) / 2.0],
                    3.0,
                    24,
                ),
            );
        }
    }
    // Pedals: the accelerator and the brake.
    for (x, half) in [
        (-0.27, DVec2::new(0.035, 0.09)),
        (-0.42, DVec2::new(0.06, 0.05)),
    ] {
        mesh.add(
            Look::InteriorPlastic,
            plate(
                DVec3::new(x, 0.38, -0.86),
                DVec3::X,
                DVec3::new(0.0, 0.8, 0.6).normalize(),
                half,
            ),
        );
    }
    // The rear-view mirror and the sun visors.
    mesh.add(
        Look::BlackPlastic,
        blob(
            DVec3::new(0.0, 1.29, -0.30),
            pitched(0.0),
            [0.12, 0.035, 0.018],
            3.0,
            20,
        ),
    );
    mesh.add(
        Look::BlackPlastic,
        beam(
            &[DVec3::new(0.0, 1.32, -0.30), DVec3::new(0.0, 1.38, -0.27)],
            &|_| 0.02,
            0.02,
            DVec3::Z,
        ),
    );
    for x in [-0.36, 0.36] {
        mesh.add(
            Look::Headliner,
            blob(
                DVec3::new(x, 1.375, -0.12),
                pitched(6.0),
                [0.17, 0.012, 0.09],
                4.0,
                16,
            ),
        );
    }
    mesh
}

/// The steering wheel (rim, three spokes, the hub with its airbag cover,
/// the column back to the dash), its middle and the way its column
/// points (toward the driver).
pub fn steering_wheel() -> (Mesh, DVec3, DVec3) {
    let axis = DVec3::new(0.0, 0.42, 1.0).normalize();
    let right = DVec3::X;
    let up = axis.cross(right).normalize() * -1.0;
    let up = if up.y < 0.0 { -up } else { up };
    let mut mesh = Mesh::default();
    // The rim: a ring of round section, flattened a little at the bottom.
    let mut rim = Body::default();
    let (around, tube) = (64usize, 14usize);
    for k in 0..=around {
        let a = k as f64 / around as f64 * std::f64::consts::TAU;
        let r = WHEEL_RADIUS * if a.sin() < -0.6 { 0.97 } else { 1.0 };
        let center = WHEEL_AT + (right * a.cos() + up * a.sin()) * r;
        let radial = (right * a.cos() + up * a.sin()).normalize();
        for t in 0..=tube {
            let b = t as f64 / tube as f64 * std::f64::consts::TAU;
            let n = radial * b.cos() + axis * b.sin();
            push(&mut rim, center + n * 0.017, n, [k as f64, t as f64]);
        }
    }
    let w = tube as u32 + 1;
    for k in 0..around as u32 {
        for t in 0..tube as u32 {
            let (a, b, c, d) = (
                k * w + t,
                k * w + t + 1,
                (k + 1) * w + t + 1,
                (k + 1) * w + t,
            );
            rim.indices.extend([a, c, b, a, d, c]);
        }
    }
    mesh.add(Look::DashSoft, rim);
    // The hub: the airbag cover.
    mesh.add(
        Look::DashSoft,
        blob(
            WHEEL_AT - axis * 0.02,
            [right, up, axis],
            [0.085, 0.07, 0.035],
            3.4,
            28,
        ),
    );
    // Three spokes: left, right and down.
    for dir in [right, -right, -up] {
        let from = WHEEL_AT - axis * 0.03 + dir * 0.07;
        let to = WHEEL_AT - axis * 0.01 + dir * (WHEEL_RADIUS - 0.01);
        mesh.add(
            Look::InteriorPlastic,
            beam(&[from, to], &|_| 0.05, 0.018, axis),
        );
    }
    // The column back into the dash.
    let column_from = WHEEL_AT - axis * 0.05;
    mesh.add(
        Look::InteriorPlastic,
        beam(
            &[column_from, column_from - axis * 0.2],
            &|_| 0.07,
            0.07,
            up,
        ),
    );
    (mesh, WHEEL_AT, axis)
}
