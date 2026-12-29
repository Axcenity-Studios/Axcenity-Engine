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
/// Where the driver's eyes are, sitting there: what the door mirrors are
/// aimed from.
pub const DRIVER_EYE: DVec3 = DVec3::new(DRIVER_HIP.x, DRIVER_HIP.y + 0.66, DRIVER_HIP.z + 0.08);
pub const REAR_HIP: DVec3 = DVec3::new(-0.38, 0.53, 0.92);
/// The steering wheel's middle and how far its rim reaches.
const WHEEL_AT: DVec3 = DVec3::new(-0.37, 0.87, -0.40);
const WHEEL_RADIUS: f64 = 0.185;

/// Axes turned `pitch` degrees about X (positive tips +Y back toward +Z).
fn pitched(pitch: f64) -> [DVec3; 3] {
    let (s, c) = pitch.to_radians().sin_cos();
    [DVec3::X, DVec3::new(0.0, c, s), DVec3::new(0.0, -s, c)]
}

/// The way the steering column points, toward the driver.
fn column_axis() -> DVec3 {
    DVec3::new(0.0, 0.42, 1.0).normalize()
}

/// A thin ring round `center` in the plane of `right` and `up`, `tube`
/// thick.
fn ring(center: DVec3, right: DVec3, up: DVec3, radius: f64, tube: f64, around: usize) -> Body {
    let mut body = Body::default();
    let axis = right.cross(up).normalize_or_zero();
    let sides = 8usize;
    for k in 0..=around {
        let a = k as f64 / around as f64 * std::f64::consts::TAU;
        let radial = right * a.cos() + up * a.sin();
        for t in 0..=sides {
            let b = t as f64 / sides as f64 * std::f64::consts::TAU;
            let n = radial * b.cos() + axis * b.sin();
            push(
                &mut body,
                center + radial * radius + n * tube,
                n,
                [k as f64, t as f64],
            );
        }
    }
    let w = sides as u32 + 1;
    for k in 0..around as u32 {
        for t in 0..sides as u32 {
            let (a, b, c, d) = (
                k * w + t,
                k * w + t + 1,
                (k + 1) * w + t + 1,
                (k + 1) * w + t,
            );
            body.indices.extend([a, c, b, a, d, c]);
        }
    }
    body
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
    // Toward the doors the top drops and comes back, under the
    // windshield's corners.
    let corner = ((x.abs() - 0.5) / 0.3).clamp(0.0, 1.0);
    vec![
        v(-0.93 + 0.1 * corner, 0.918 - 0.03 * corner),
        v(-0.80 + 0.05 * corner, 0.93 - 0.02 * corner),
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
        v(-0.95, 0.255),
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
    let xs: Vec<f64> = (0..=32).map(|k| -0.77 + 1.54 * k as f64 / 32.0).collect();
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
            DVec3::new(-0.37, 0.965, -0.62),
            pitched(0.0),
            [0.2, 0.065, 0.12],
            3.0,
            28,
        ),
    );
    let face = DVec3::new(0.0, 0.17, 1.0).normalize();
    let up = DVec3::new(0.0, 1.0, -0.17).normalize();
    let cluster = DVec3::new(-0.37, 0.955, -0.497);
    mesh.add(
        Look::Screen,
        plate(cluster, DVec3::X, up, DVec2::new(0.15, 0.05)),
    );
    // Its two dials, a ring of marks each with a needle, either side of
    // a small screen.
    for (dx, sweep) in [(-0.085f64, 0.35f64), (0.085, 0.6)] {
        let middle = cluster + DVec3::X * dx + face * 0.002;
        mesh.add(
            Look::GaugeLight,
            ring(middle, DVec3::X, up, 0.04, 0.0016, 48),
        );
        for k in 0..=10 {
            let a = (225.0 - 270.0 * k as f64 / 10.0).to_radians();
            let dir = DVec3::X * a.cos() + up * a.sin();
            mesh.add(
                Look::GaugeLight,
                beam(
                    &[middle + dir * 0.031, middle + dir * 0.037],
                    &|_| 0.0022,
                    0.001,
                    face,
                ),
            );
        }
        let a = (225.0 - 270.0 * sweep).to_radians();
        let dir = DVec3::X * a.cos() + up * a.sin();
        mesh.add(
            Look::TailGlow,
            beam(
                &[middle - dir * 0.006, middle + dir * 0.034],
                &|_| 0.003,
                0.0015,
                face,
            ),
        );
        mesh.add(
            Look::Switch,
            blob(
                middle + face * 0.002,
                [DVec3::X, up, face],
                [0.007, 0.007, 0.003],
                2.0,
                12,
            ),
        );
    }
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
    // The screen's soft keys along its foot and a status line on top.
    let screen_up = tilt;
    for k in 0..5 {
        let x = -0.08 + 0.04 * k as f64;
        mesh.add(
            Look::GaugeLight,
            plate(
                screen_at + face * 0.002 + DVec3::X * x - screen_up * 0.052,
                DVec3::X,
                screen_up,
                DVec2::new(0.008, 0.006),
            ),
        );
    }
    mesh.add(
        Look::GaugeLight,
        plate(
            screen_at + face * 0.002 + screen_up * 0.062,
            DVec3::X,
            screen_up,
            DVec2::new(0.11, 0.0015),
        ),
    );
    // Air vents across the face: a bright surround, a dark throat and
    // slats across it.
    for x in [-0.68, -0.09, 0.13, 0.69] {
        let at = DVec3::new(x, 0.795, -0.527);
        mesh.add(
            Look::Chrome,
            plate(
                at - DVec3::Z * 0.002,
                DVec3::X,
                DVec3::Y,
                DVec2::new(0.066, 0.031),
            ),
        );
        mesh.add(
            Look::GlossBlack,
            plate(at, DVec3::X, DVec3::Y, DVec2::new(0.06, 0.025)),
        );
        for k in 0..4 {
            let y = -0.018 + 0.012 * k as f64;
            mesh.add(
                Look::Switch,
                beam(
                    &[
                        at + DVec3::new(-0.058, y, 0.004),
                        at + DVec3::new(0.058, y, 0.004),
                    ],
                    &|_| 0.004,
                    0.012,
                    DVec3::new(0.0, 1.0, -0.4).normalize(),
                ),
            );
        }
    }
    // Climate buttons under the centre vents, with a knob at each end.
    for k in 0..6 {
        let x = -0.075 + 0.03 * k as f64;
        mesh.add(
            Look::Switch,
            blob(
                DVec3::new(x, 0.735, -0.526),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.012, 0.007, 0.005],
                4.0,
                12,
            ),
        );
    }
    for x in [-0.125, 0.125] {
        mesh.add(
            Look::Chrome,
            blob(
                DVec3::new(x, 0.735, -0.522),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.02, 0.02, 0.01],
                2.4,
                20,
            ),
        );
    }
    // The stalks either side of the column (they stay put as the wheel
    // turns).
    let column = WHEEL_AT - column_axis() * 0.13;
    for side in [-1.0, 1.0] {
        mesh.add(
            Look::Switch,
            beam(
                &[
                    column + DVec3::new(side * 0.035, 0.0, 0.0),
                    column + DVec3::new(side * 0.15, -0.01, 0.03),
                ],
                &|t| 0.014 - 0.004 * t,
                0.012,
                DVec3::Y,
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
    // The gear lever: a stem out of its gate, a leather knob with a bright
    // ring, and buttons beside it.
    mesh.add(
        Look::Switch,
        beam(
            &[DVec3::new(0.0, 0.59, -0.26), DVec3::new(0.0, 0.655, -0.245)],
            &|_| 0.018,
            0.018,
            DVec3::Z,
        ),
    );
    mesh.add(
        Look::Chrome,
        ring(
            DVec3::new(0.0, 0.656, -0.244),
            DVec3::X,
            DVec3::Z,
            0.017,
            0.003,
            20,
        ),
    );
    mesh.add(
        Look::DashSoft,
        blob(
            DVec3::new(0.0, 0.685, -0.24),
            pitched(-8.0),
            [0.026, 0.034, 0.032],
            2.4,
            20,
        ),
    );
    for (x, z) in [(-0.06, -0.33), (-0.06, -0.29), (0.06, -0.33), (0.06, -0.29)] {
        mesh.add(
            Look::Switch,
            blob(
                DVec3::new(x, 0.597, z),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.016, 0.005, 0.012],
                4.0,
                12,
            ),
        );
    }
    // Seat belts: each front one stowed down its B-pillar from the
    // height adjuster, the rear ones down the bench back from the parcel
    // shelf, and a buckle by each seat.
    for side in [-1.0, 1.0] {
        let points = [
            DVec3::new(side * 0.64, 1.19, 0.03),
            DVec3::new(side * 0.7, 0.95, 0.045),
            DVec3::new(side * 0.74, 0.7, 0.06),
            DVec3::new(side * 0.76, 0.44, 0.065),
        ];
        mesh.add(Look::Belt, beam(&points, &|_| 0.046, 0.003, DVec3::X));
        mesh.add(
            Look::Switch,
            blob(
                points[0] + DVec3::new(-side * 0.008, 0.02, 0.0),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.01, 0.03, 0.035],
                3.0,
                14,
            ),
        );
        // The front buckle, inboard of the seat.
        mesh.add(
            Look::Switch,
            blob(
                DVec3::new(side * 0.12, 0.56, 0.1),
                pitched(20.0),
                [0.016, 0.04, 0.02],
                3.0,
                14,
            ),
        );
        let lean = DVec3::new(0.0, -0.407, 0.914);
        let rear = [
            DVec3::new(side * 0.56, 1.0, 1.32),
            DVec3::new(side * 0.56, 1.06, 1.2),
            DVec3::new(side * 0.57, 0.85, 1.105),
            DVec3::new(side * 0.6, 0.63, 1.0),
        ];
        mesh.add(Look::Belt, beam(&rear, &|_| 0.046, 0.003, lean));
        for x in [side * 0.2, side * 0.6] {
            mesh.add(
                Look::Switch,
                blob(
                    DVec3::new(x, 0.55, 0.99),
                    pitched(30.0),
                    [0.016, 0.035, 0.018],
                    3.0,
                    14,
                ),
            );
        }
    }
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
            DVec3::new(0.0, 0.985, 1.48),
            pitched(-3.0),
            [0.6, 0.016, 0.21],
            6.0,
            24,
        ),
    );
    // Door armrests and pulls.
    for side in [-1.0, 1.0] {
        for (z0, z1) in [(-0.55, -0.05), (0.32, 0.86)] {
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
            DVec3::new(0.0, 1.27, -0.29),
            pitched(0.0),
            [0.12, 0.035, 0.018],
            3.0,
            20,
        ),
    );
    mesh.add(
        Look::BlackPlastic,
        beam(
            &[DVec3::new(0.0, 1.295, -0.29), DVec3::new(0.0, 1.33, -0.25)],
            &|_| 0.02,
            0.02,
            DVec3::Z,
        ),
    );
    for x in [-0.34, 0.34] {
        mesh.add(
            Look::Headliner,
            blob(
                DVec3::new(x, 1.345, -0.10),
                pitched(-8.0),
                [0.155, 0.012, 0.09],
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
    let axis = column_axis();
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
            [0.075, 0.06, 0.035],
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
    // Buttons on the left and right spokes.
    for dir in [right, -right] {
        for k in 0..3 {
            let along = 0.1 + 0.025 * k as f64;
            mesh.add(
                Look::Switch,
                blob(
                    WHEEL_AT - axis * 0.004 + dir * along + up * 0.012,
                    [right, up, axis],
                    [0.008, 0.008, 0.004],
                    3.0,
                    10,
                ),
            );
        }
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
