//! The sedan's outside fittings: door mirrors, door handles, wipers,
//! number plates, the grille's bars, the headlamps' projectors, the
//! exhaust tips and the roof aerial, each placed on the body's surface
//! where it belongs; and the headlamps' beams.

use axcenity_core::Color3;
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::sedan::{self, Zone};
use super::shell::push;
use super::wheel::{beam, revolve};
use super::{Look, Mesh};
use crate::street_kit::KitLight;

/// A rounded box (a superellipsoid): its middle, its three unit axes,
/// half its size along each, and how square it is (2 is an ellipsoid,
/// higher squarer), `segments` round.
pub fn blob(center: DVec3, axes: [DVec3; 3], half: [f64; 3], square: f64, segments: usize) -> Body {
    let mut body = Body::default();
    let e = 2.0 / square;
    let sp = |v: f64| v.signum() * v.abs().powf(e);
    let (rows, cols) = (segments / 2, segments);
    let at = |u: f64, v: f64| {
        // u round (0..TAU), v from the bottom pole to the top (-pi/2..pi/2).
        let (cu, su) = (u.cos(), u.sin());
        let (cv, sv) = (v.cos(), v.sin());
        let local = DVec3::new(
            sp(cv) * sp(cu) * half[0],
            sp(sv) * half[1],
            sp(cv) * sp(su) * half[2],
        );
        center + axes[0] * local.x + axes[1] * local.y + axes[2] * local.z
    };
    let grid = |r: usize, c: usize| {
        let u = c as f64 / cols as f64 * std::f64::consts::TAU;
        let v = -std::f64::consts::FRAC_PI_2 + r as f64 / rows as f64 * std::f64::consts::PI;
        (u, v)
    };
    for r in 0..=rows {
        for c in 0..=cols {
            let (u, v) = grid(r, c);
            let p = at(u, v);
            let du = at(u + 1e-3, v) - at(u - 1e-3, v);
            let dv = at(u, (v + 1e-3).min(std::f64::consts::FRAC_PI_2))
                - at(u, (v - 1e-3).max(-std::f64::consts::FRAC_PI_2));
            let mut n = dv.cross(du).normalize_or_zero();
            if n == DVec3::ZERO {
                n = (p - center).normalize_or_zero();
            }
            push(&mut body, p, n, [u, v]);
        }
    }
    let w = cols as u32 + 1;
    for r in 0..rows as u32 {
        for c in 0..cols as u32 {
            let (a, b, cc, d) = (
                r * w + c,
                r * w + c + 1,
                (r + 1) * w + c + 1,
                (r + 1) * w + c,
            );
            body.indices.extend([a, cc, b, a, d, cc]);
        }
    }
    body
}

/// Right-handed axes with Y up and Z along `forward` (flattened).
fn level_axes(forward: DVec3) -> [DVec3; 3] {
    let z = DVec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
    let x = DVec3::Y.cross(z).normalize_or_zero();
    [x, DVec3::Y, z]
}

/// A flat rectangle, `half` across `right` and `up`, facing `out`.
fn panel(center: DVec3, right: DVec3, up: DVec3, half: DVec2) -> Body {
    let mut body = Body::default();
    let out = right.cross(up).normalize_or_zero();
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = center + right * (sx * half.x) + up * (sy * half.y);
        push(&mut body, p, out, [(sx + 1.0) / 2.0, (sy + 1.0) / 2.0]);
    }
    body.indices.extend([0, 1, 2, 0, 2, 3]);
    body
}

/// The right-hand fittings (mirrored onto the left after), and the ones
/// in the middle.
pub fn sedan_trim() -> Mesh {
    let mut side = Mesh::default();
    // The door mirror on its sail, below the A-pillar's foot.
    let (sail, out) = sedan::surface(Zone::Side(-0.91), 10.4);
    let arm_from = sail + out * 0.005 + DVec3::Y * 0.02;
    let housing = arm_from + DVec3::new(0.11, 0.07, 0.03);
    side.add(
        Look::BlackPlastic,
        beam(
            &[arm_from, housing - DVec3::X * 0.06],
            &|_| 0.05,
            0.03,
            DVec3::Y,
        ),
    );
    side.add(
        Look::Paint,
        blob(
            housing,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.105, 0.062, 0.055],
            2.8,
            28,
        ),
    );
    // Its glass, facing back.
    side.add(
        Look::Chrome,
        blob(
            housing + DVec3::Z * 0.05,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.092, 0.05, 0.008],
            3.2,
            20,
        ),
    );
    // Door handles under the shoulder line: a grip standing off the door
    // between its two ends, over a dark cup pressed in for the fingers.
    for z in [-0.30, 0.62] {
        let (p, n) = sedan::surface(Zone::Side(z), 6.95);
        let along = n.cross(DVec3::Y).normalize();
        let up = along.cross(n).normalize();
        side.add(
            Look::Seam,
            blob(p - n * 0.003, [n, up, along], [0.005, 0.026, 0.07], 2.6, 24),
        );
        let grip: Vec<DVec3> = (0..=12)
            .map(|k| {
                let t = k as f64 / 12.0 * 2.0 - 1.0;
                let off = 0.018 * (1.0 - t.powi(6)) + 0.001;
                p + along * (t * 0.085) + n * off + up * 0.006
            })
            .collect();
        side.add(Look::Chrome, beam(&grip, &|_| 0.016, 0.011, n));
    }
    // The headlamps' two projectors each, deep in the dark housing: a
    // silvered bowl with a clear glass lens in a black ring.
    for (a, v) in [(0.47, 9.0), (0.6, 9.05)] {
        let (p, n) = sedan::surface(Zone::Front(a), v);
        let base = p - n * 0.05;
        let bowl = [
            DVec2::new(0.0, 0.0),
            DVec2::new(0.0, 0.0252),
            DVec2::new(0.0126, 0.0266),
            DVec2::new(0.021, 0.0238),
        ];
        let mut body = revolve(&bowl, 28, |_, _, _| 0.0);
        orient_x_to(&mut body, base, n);
        side.add(Look::LampChrome, body);
        let ring = [
            DVec2::new(0.021, 0.0238),
            DVec2::new(0.0238, 0.021),
            DVec2::new(0.0252, 0.0168),
            DVec2::new(0.021, 0.0154),
        ];
        let mut body = revolve(&ring, 28, |_, _, _| 0.0);
        orient_x_to(&mut body, base, n);
        side.add(Look::GlossBlack, body);
        let lens = [
            DVec2::new(0.021, 0.0161),
            DVec2::new(0.0294, 0.0112),
            DVec2::new(0.0329, 0.0),
        ];
        let mut body = revolve(&lens, 28, |_, _, _| 0.0);
        orient_x_to(&mut body, base, n);
        side.add(Look::Glass, body);
    }
    // The running lamp: a thin light guide along the headlamp's foot,
    // round the corner with it and on into the wing.
    let row = sedan::HEADLAMP_FOOT + 0.25;
    let mut guide: Vec<DVec3> = (0..=16)
        .map(|k| {
            let a = 0.36 + 0.63 * k as f64 / 16.0;
            let (p, n) = sedan::surface(Zone::Front(a), row);
            p - n * 0.03
        })
        .collect();
    for k in 1..=7 {
        let z = -1.80 + 0.024 * k as f64;
        let (p, n) = sedan::surface(Zone::Side(z), row);
        guide.push(p - n * 0.03);
    }
    side.add(Look::RunningLamp, beam(&guide, &|_| 0.009, 0.012, DVec3::Z));
    // The tail lamps' light bars, behind their lenses.
    for row in [8.3, 8.6] {
        let bar: Vec<DVec3> = (0..=16)
            .map(|k| {
                let a = 0.29 + 0.69 * k as f64 / 16.0;
                let (p, n) = sedan::surface(Zone::Rear(a), row);
                p - n * 0.022
            })
            .collect();
        side.add(Look::TailGlow, beam(&bar, &|_| 0.008, 0.01, DVec3::Z));
    }
    // Red reflectors low in the rear bumper's corners.
    let reflector: Vec<DVec3> = (0..=8)
        .map(|k| {
            let a = 0.7 + 0.22 * k as f64 / 8.0;
            let (p, n) = sedan::surface(Zone::Rear(a), 4.6);
            p + n * 0.002
        })
        .collect();
    side.add(
        Look::TailLens,
        beam(&reflector, &|_| 0.022, 0.006, DVec3::Z),
    );
    // The exhaust tip, under the rear bumper.
    let (tip, n) = sedan::surface(Zone::Rear(0.62), 3.35);
    let pipe = [
        DVec2::new(-0.16, 0.0),
        DVec2::new(-0.16, 0.038),
        DVec2::new(0.0, 0.04),
        DVec2::new(0.0, 0.034),
        DVec2::new(-0.03, 0.032),
        DVec2::new(-0.03, 0.0),
    ];
    let mut body = revolve(&pipe, 24, |_, _, _| 0.0);
    orient_x_to(&mut body, tip - n * 0.02, n);
    side.add(Look::Chrome, body);
    // Bars across the lower intake and a chrome strip over the grille.
    let bars =
        |row: f64, depth: f64, until: f64, look: Look, width: f64, thick: f64, mesh: &mut Mesh| {
            let points: Vec<DVec3> = (0..=16)
                .map(|k| {
                    let a = until * k as f64 / 16.0;
                    let (p, n) = sedan::surface(Zone::Front(a), row);
                    p - n * depth
                })
                .collect();
            mesh.add(look, beam(&points, &|_| width, thick, DVec3::Z));
        };
    for row in [4.15, 4.35] {
        bars(row, 0.026, 0.55, Look::BlackPlastic, 0.008, 0.03, &mut side);
    }
    // The grille's slats, set back in its opening, with a bright strip
    // along its top.
    // Each slat runs on into the opening's side wall.
    let edge = sedan::GRILLE_HALF + 0.006;
    let slats = 7;
    for k in 0..slats {
        let row = sedan::GRILLE_FOOT
            + (sedan::GRILLE_TOP - sedan::GRILLE_FOOT) * (k as f64 + 0.5) / slats as f64;
        bars(
            row,
            0.034,
            edge,
            Look::BlackPlastic,
            0.0045,
            0.03,
            &mut side,
        );
    }
    // A thin bright surround round the opening, set on its edge.
    for row in [sedan::GRILLE_FOOT + 0.04, sedan::GRILLE_TOP - 0.05] {
        bars(
            row,
            0.001,
            sedan::GRILLE_HALF - 0.004,
            Look::Chrome,
            0.004,
            0.006,
            &mut side,
        );
    }
    let end: Vec<DVec3> = (0..=8)
        .map(|k| {
            let row = sedan::GRILLE_FOOT
                + 0.04
                + (sedan::GRILLE_TOP - sedan::GRILLE_FOOT - 0.09) * k as f64 / 8.0;
            let (p, n) = sedan::surface(Zone::Front(sedan::GRILLE_HALF - 0.004), row);
            p - n * 0.001
        })
        .collect();
    side.add(Look::Chrome, beam(&end, &|_| 0.004, 0.006, DVec3::X));
    let mut mesh = side.mirrored_too();
    // Number plates in their holders: the front one on the bumper bar
    // under the grille, the back one in its recess in the boot lid.
    let (front, front_out) = sedan::surface(Zone::Front(0.0), 5.0);
    let (back, back_out) = sedan::surface(Zone::Rear(0.0), 7.44);
    for (on, n) in [(front, front_out), (back - back_out * 0.022, back_out)] {
        // Square to the car, on its middle line.
        let (on, n) = (
            on * DVec3::new(0.0, 1.0, 1.0),
            (n * DVec3::new(0.0, 1.0, 1.0)).normalize(),
        );
        let right = DVec3::Y.cross(n).normalize();
        let up = n.cross(right);
        // The holder: a black tray from the body out to the plate.
        mesh.add(
            Look::BlackPlastic,
            blob(
                on + n * 0.004,
                [right, up, n],
                [0.272, 0.062, 0.010],
                6.0,
                24,
            ),
        );
        mesh.add(
            Look::Plate,
            panel(on + n * 0.0145, right, up, DVec2::new(0.26, 0.055)),
        );
    }
    // Wipers lying on the foot of the windshield: each point just over the
    // glass, found up the station's rows from the roof rail to the middle.
    let on_glass = |x: f64, z: f64| {
        (0..=120)
            .map(|k| sedan::surface(Zone::Side(z), 13.0 + 3.0 * k as f64 / 120.0).0)
            .min_by(|p, q| (p.x - x.abs()).abs().total_cmp(&(q.x - x.abs()).abs()))
            .map_or(1.0, |p| p.y)
    };
    for (from, to) in [(-0.58, 0.02), (0.04, 0.6)] {
        let points: Vec<DVec3> = (0..=6)
            .map(|k| {
                let x = from + (to - from) * k as f64 / 6.0;
                let z = -1.05 + 0.04 * (k as f64 / 6.0);
                DVec3::new(x, on_glass(x, z) + 0.014, z)
            })
            .collect();
        mesh.add(
            Look::BlackPlastic,
            beam(
                &points,
                &|_| 0.018,
                0.012,
                DVec3::new(0.0, 1.0, -0.6).normalize(),
            ),
        );
    }
    // A small fin aerial at the back of the roof.
    let (roof, _) = sedan::surface(Zone::Side(0.42), 16.0);
    mesh.add(
        Look::GlossBlack,
        blob(
            DVec3::new(0.0, roof.y - 0.015, 0.42),
            level_axes(DVec3::Z),
            [0.022, 0.03, 0.07],
            2.4,
            16,
        ),
    );
    mesh
}

/// `body`, built along +X from the origin, carried to `at` and turned so
/// its +X points along `toward`.
pub(super) fn orient_x_to(body: &mut Body, at: DVec3, toward: DVec3) {
    let x = toward.normalize_or_zero();
    let helper = if x.y.abs() > 0.9 { DVec3::Z } else { DVec3::Y };
    let y = helper.cross(x).cross(x).normalize_or_zero() * -1.0;
    let z = x.cross(y);
    for p in &mut body.positions {
        let v = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let w = at + x * v.x + y * v.y + z * v.z;
        *p = [w.x as f32, w.y as f32, w.z as f32];
    }
    for n in &mut body.normals {
        let v = DVec3::new(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]));
        let w = x * v.x + y * v.y + z * v.z;
        *n = [w.x as f32, w.y as f32, w.z as f32];
    }
}

/// The sedan's two headlamp beams, metres, from the projectors.
pub fn sedan_headlights() -> Vec<KitLight> {
    [-1.0, 1.0]
        .into_iter()
        .map(|side| {
            let (p, n) = sedan::surface(Zone::Front(0.55), 8.7);
            let p = p - n * 0.05;
            KitLight {
                at: DVec3::new(p.x * side, p.y, p.z),
                toward: DVec3::new(0.0, -0.05, -1.0).normalize(),
                angle: 70.0,
                range: 60.0,
                lumens: 1500.0,
                brightness: 2.0,
                color: Color3::new(1.0, 0.97, 0.92),
                point: false,
            }
        })
        .collect()
}
