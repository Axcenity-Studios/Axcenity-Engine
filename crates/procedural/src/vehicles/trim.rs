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

pub mod mirrors;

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
    // The door mirrors' housings (their glass is aimed per side, below).
    side.extend(mirrors::housing());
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
    // The headlamps' two projectors each, deep in the housing, each in a
    // bright reflector bowl as wide as the lamp is tall.
    for a in [0.5, 0.64] {
        let (p, n) = sedan::surface(Zone::Front(a), 9.5);
        side.extend(projector(p - n * 0.045, n, 0.75, 0.034));
    }
    // A pale satin strip just behind the lens along its top, tipped up to
    // the sky, so the lamp is bright right up to the bonnet's shut line
    // (the deep housing's top is in its own shade there). Satin, and
    // stopping short of the lamp's corner: a mirror there caught the sun
    // as a glare spot at the wing's end.
    let top: Vec<(DVec3, DVec3)> = (0..=16)
        .map(|k| {
            let a = 0.4 + 0.46 * k as f64 / 16.0;
            sedan::surface(Zone::Front(a), sedan::HEADLAMP_TOP - 0.3)
        })
        .collect();
    let points: Vec<DVec3> = top.iter().map(|(p, n)| *p - *n * 0.018).collect();
    let tilt = (top[8].1 + DVec3::Y * 0.9).normalize();
    side.add(Look::LampHousing, beam(&points, &|_| 0.03, 0.003, tilt));
    // The running lamp: a thin light guide along the headlamp's foot,
    // stopping short of the corner: where the lamp narrows to its tip on
    // the wing the lens is too thin to hold it, and its glow lit the
    // paint round the tip.
    let row = sedan::HEADLAMP_FOOT + 0.25;
    let guide: Vec<DVec3> = (0..=16)
        .map(|k| {
            let a = 0.38 + 0.52 * k as f64 / 16.0;
            let (p, n) = sedan::surface(Zone::Front(a), row);
            p - n * 0.03
        })
        .collect();
    side.add(Look::RunningLamp, beam(&guide, &|_| 0.009, 0.012, DVec3::Z));
    // Each tail lamp's light strip, just behind its clear lens: one
    // curve from the lid's end across the back, round the corner and up
    // along the side toward the lamp's tip.
    let strip: Vec<DVec3> = (0..=20)
        .map(|k| {
            let a = 0.3 + 0.7 * k as f64 / 20.0;
            (Zone::Rear(a), 8.5)
        })
        .chain((1..=10).map(|k| {
            let t = k as f64 / 10.0;
            let z = sedan::SIDE_END + (sedan::TAIL_LAMP_TIP + 0.03 - sedan::SIDE_END) * t;
            (Zone::Side(z), 8.5 + 0.2 * t * t)
        }))
        .map(|(zone, row)| {
            let (p, n) = sedan::surface(zone, row);
            p - n * 0.016
        })
        .collect();
    side.add(Look::TailGlow, beam(&strip, &|_| 0.009, 0.006, DVec3::Y));
    // Round reflector cups in each tail lamp's red, part way in, so the
    // lamp has layers behind its lens.
    for a in [0.5, 0.66, 0.82] {
        let (p, n) = sedan::surface(Zone::Rear(a), 8.75);
        let along = DVec3::Y.cross(n).normalize_or_zero();
        let up = n.cross(along).normalize_or_zero();
        side.add(
            Look::LampChrome,
            blob(p - n * 0.04, [n, up, along], [0.01, 0.022, 0.03], 2.2, 24),
        );
        side.add(
            Look::TailGlow,
            blob(p - n * 0.03, [n, up, along], [0.004, 0.009, 0.013], 2.2, 16),
        );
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
    for row in [4.35, 4.65] {
        bars(row, 0.026, 0.48, Look::BlackPlastic, 0.008, 0.03, &mut side);
    }
    // The grille: slats and upright bars well back in its opening, a
    // lattice, and round its edge a slim rounded bright surround with
    // round corners, laid on the nose so it follows its curve; its top
    // runs on into the headlamps' foot.
    let edge = sedan::GRILLE_HALF - 0.002;
    let slats = 6;
    for k in 0..slats {
        let row = sedan::GRILLE_FOOT
            + (sedan::GRILLE_TOP - sedan::GRILLE_FOOT) * (k as f64 + 0.5) / slats as f64;
        bars(
            row,
            0.058,
            edge,
            Look::BlackPlastic,
            0.0045,
            0.03,
            &mut side,
        );
    }
    for k in 1..8 {
        let a = edge * k as f64 / 8.0;
        let points: Vec<DVec3> = (0..=8)
            .map(|j| {
                let row = sedan::GRILLE_FOOT
                    + 0.05
                    + (sedan::GRILLE_TOP - sedan::GRILLE_FOOT - 0.1) * j as f64 / 8.0;
                let (p, n) = sedan::surface(Zone::Front(a), row);
                p - n * 0.062
            })
            .collect();
        side.add(
            Look::BlackPlastic,
            beam(&points, &|_| 0.004, 0.026, DVec3::X),
        );
    }
    let outline = round_outline(
        (0.0, sedan::GRILLE_HALF + 0.001),
        (sedan::GRILLE_FOOT, sedan::GRILLE_TOP - 0.04),
        (0.02, 0.3),
        true,
    );
    side.add(
        Look::Chrome,
        ridge(&on_nose(&outline, 0.0005), &dome(0.009, 0.004)),
    );
    // The fog lamps, each in a pocket at an end of the intake: a black
    // bezel with round corners whose inner face slopes down into the
    // pocket, and a round lamp in its middle.
    let outline = round_outline(FOG_POCKET.0, FOG_POCKET.1, (0.06, 0.3), false);
    let bezel = [
        DVec2::new(-0.017, 0.0008),
        DVec2::new(-0.008, 0.004),
        DVec2::new(0.0, 0.002),
        DVec2::new(0.014, -0.014),
        DVec2::new(0.026, -0.032),
    ];
    side.add(Look::BlackPlastic, ridge(&on_nose(&outline, 0.0), &bezel));
    let (p, n) = sedan::surface(
        Zone::Front((FOG_POCKET.0.0 + FOG_POCKET.0.1) / 2.0),
        (FOG_POCKET.1.0 + FOG_POCKET.1.1) / 2.0,
    );
    side.extend(projector(p - n * 0.04, n, 1.0, 0.03));
    let mut mesh = side.mirrored_too();
    mesh.extend(mirrors::glass());
    // Number plates in their holders, each holder's back following the
    // body: the front one on the bumper bar under the grille, the back
    // one centred in its recess in the boot lid. Their numbers are made
    // up, plain black on white.
    let front = |a: f64, v: f64| sedan::surface(Zone::Front(a), v);
    let rear = |a: f64, v: f64| sedan::surface(Zone::Rear(a), v);
    mesh.extend(plate(&front, 6.0, 0.0, PLATE_FRONT_SIZE, PLATE_FRONT));
    mesh.extend(plate(&rear, 7.48, 0.022, PLATE_REAR_SIZE, PLATE_REAR));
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

/// The fog lamps' pockets round the nose: the corner's fraction and the
/// rows, on the grid's cell edges (`cage_body`'s `FOG_LAMPS`: from the
/// lower opening's end to the bumper's crease, rows 4 to 5.375).
const FOG_POCKET: ((f64, f64), (f64, f64)) = ((0.5, 0.82), (4.0, 5.375));
/// The plates' made-up numbers.
const PLATE_FRONT: &str = "KVR 4126";
const PLATE_REAR: &str = "KVR 4126";

/// A lamp's projector at `base`, facing `out`, `scale` times the
/// headlamp's: a silvered bowl, a black ring and a clear lens, in a
/// shallow bright reflector `dish` across.
pub(super) fn projector(base: DVec3, out: DVec3, scale: f64, dish: f64) -> Mesh {
    let mut mesh = Mesh::default();
    let mut part = |look: Look, outline: &[DVec2]| {
        let outline: Vec<DVec2> = outline.iter().map(|p| *p * scale).collect();
        let mut body = revolve(&outline, 28, |_, _, _| 0.0);
        orient_x_to(&mut body, base, out);
        mesh.add(look, body);
    };
    part(
        Look::LampChrome,
        &[
            DVec2::new(0.0, 0.0),
            DVec2::new(0.0, 0.0252),
            DVec2::new(0.0126, 0.0266),
            DVec2::new(0.021, 0.0238),
        ],
    );
    part(
        Look::GlossBlack,
        &[
            DVec2::new(0.021, 0.0238),
            DVec2::new(0.0238, 0.021),
            DVec2::new(0.0252, 0.0168),
            DVec2::new(0.021, 0.0154),
        ],
    );
    part(
        Look::Glass,
        &[
            DVec2::new(0.021, 0.0161),
            DVec2::new(0.0294, 0.0112),
            DVec2::new(0.0329, 0.0),
        ],
    );
    // The dish opens toward the lens; its inside faces out.
    let dish = [DVec2::new(0.025, dish / scale), DVec2::new(-0.005, 0.027)];
    part(Look::LampChrome, &dish);
    mesh
}

/// A loop round a box on the nose with round corners, as (corner's
/// fraction, row) points: `a` and `v` its two ranges, `round` its
/// corners' radii in each. Starts at the top's middle and runs round
/// the +X side first; `half` stops at the bottom's middle (for a loop
/// across the middle, mirrored onto the left).
fn round_outline(a: (f64, f64), v: (f64, f64), round: (f64, f64), half: bool) -> Vec<(f64, f64)> {
    let (ra, rv) = round;
    let mid = (a.0 + a.1) / 2.0;
    let mut out = Vec::new();
    let line = |out: &mut Vec<(f64, f64)>, from: (f64, f64), to: (f64, f64)| {
        let steps =
            (((to.0 - from.0) / 0.01).abs() + ((to.1 - from.1) / 0.1).abs()).ceil() as usize;
        for k in 0..steps.max(1) {
            let t = k as f64 / steps.max(1) as f64;
            out.push((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        }
    };
    let arc = |out: &mut Vec<(f64, f64)>, centre: (f64, f64), from: f64| {
        for k in 0..8 {
            let t = from - std::f64::consts::FRAC_PI_2 * k as f64 / 8.0;
            out.push((centre.0 + ra * t.cos(), centre.1 + rv * t.sin()));
        }
    };
    let quarter = std::f64::consts::FRAC_PI_2;
    line(
        &mut out,
        (if half { a.0 } else { mid }, v.1),
        (a.1 - ra, v.1),
    );
    arc(&mut out, (a.1 - ra, v.1 - rv), quarter);
    line(&mut out, (a.1, v.1 - rv), (a.1, v.0 + rv));
    arc(&mut out, (a.1 - ra, v.0 + rv), 0.0);
    if half {
        line(&mut out, (a.1 - ra, v.0), (a.0, v.0));
        out.push((a.0, v.0));
        return out;
    }
    line(&mut out, (a.1 - ra, v.0), (a.0 + ra, v.0));
    arc(&mut out, (a.0 + ra, v.0 + rv), -quarter);
    line(&mut out, (a.0, v.0 + rv), (a.0, v.1 - rv));
    arc(&mut out, (a.0 + ra, v.1 - rv), 2.0 * quarter);
    line(&mut out, (a.0 + ra, v.1), (mid, v.1));
    out.push((mid, v.1));
    out
}

/// `outline`'s points on the nose's surface, `lift` out from it, each
/// with the way out there.
fn on_nose(outline: &[(f64, f64)], lift: f64) -> Vec<(DVec3, DVec3)> {
    outline
        .iter()
        .map(|&(a, v)| {
            let (p, n) = sedan::surface(Zone::Front(a), v);
            (p + n * lift, n)
        })
        .collect()
}

/// A rounded cross-section `width` across and `height` high.
fn dome(width: f64, height: f64) -> Vec<DVec2> {
    (0..=8)
        .map(|k| {
            let t = std::f64::consts::PI * (1.0 - k as f64 / 8.0);
            DVec2::new(t.cos() * width / 2.0, t.sin() * height)
        })
        .collect()
}

/// A ridge laid along `path` (points on the body with the way out
/// there), its cross-section `section` given as (across, out) offsets
/// from one edge to the other, across counting toward the inside of
/// the path's bend (the middle of the loop it goes round).
fn ridge(path: &[(DVec3, DVec3)], section: &[DVec2]) -> Body {
    let mut body = Body::default();
    let n = path.len();
    if n < 2 || section.len() < 2 {
        return body;
    }
    let centre = path.iter().map(|(p, _)| *p).sum::<DVec3>() / n as f64;
    let frames: Vec<(DVec3, DVec3, DVec3)> = (0..n)
        .map(|k| {
            let (p, out) = path[k];
            let t = (path[(k + 1).min(n - 1)].0 - path[k.saturating_sub(1)].0).normalize_or_zero();
            let out = (out - t * out.dot(t)).normalize_or_zero();
            (p, out.cross(t).normalize_or_zero(), out)
        })
        .collect();
    let inward: f64 = frames
        .iter()
        .map(|(p, side, _)| side.dot(centre - *p))
        .sum();
    let flip = if inward < 0.0 { -1.0 } else { 1.0 };
    // Each section point's normal, across the section.
    let m = section.len();
    let normals: Vec<DVec2> = (0..m)
        .map(|s| {
            let d = section[(s + 1).min(m - 1)] - section[s.saturating_sub(1)];
            DVec2::new(-d.y, d.x).normalize_or_zero()
        })
        .collect();
    for (k, &(p, side, out)) in frames.iter().enumerate() {
        let side = side * flip;
        for (s, q) in section.iter().enumerate() {
            let normal = (side * normals[s].x + out * normals[s].y).normalize_or_zero();
            push(
                &mut body,
                p + side * q.x + out * q.y,
                normal,
                [s as f64, k as f64],
            );
        }
    }
    let at = |k: usize, s: usize| (k * m + s) as u32;
    for k in 0..n - 1 {
        for s in 0..m - 1 {
            let (a, b, c, d) = (at(k, s), at(k, s + 1), at(k + 1, s + 1), at(k + 1, s));
            body.indices.extend(facing(&body, [a, b, c, d]));
        }
    }
    body
}

/// A quad's two triangles, wound to face its first corner's normal.
fn facing(body: &Body, [a, b, c, d]: [u32; 4]) -> [u32; 6] {
    let p = |i: u32| DVec3::from_array(body.positions[i as usize].map(f64::from));
    let normal = DVec3::from_array(body.normals[a as usize].map(f64::from));
    let face = (p(b) - p(a)).cross(p(c) - p(a)) + (p(c) - p(a)).cross(p(d) - p(a));
    if face.dot(normal) >= 0.0 {
        [a, b, c, a, c, d]
    } else {
        [a, c, b, a, d, c]
    }
}

/// The point on the body at `x` (either side), `y`, near round-the-end
/// fraction `a` and row `v`, found by Newton's method, with the way out
/// there.
fn body_at(
    surface: &dyn Fn(f64, f64) -> (DVec3, DVec3),
    x: f64,
    y: f64,
    mut a: f64,
    mut v: f64,
) -> (DVec3, DVec3) {
    for _ in 0..16 {
        let (p, _) = surface(a, v);
        let (pa, _) = surface(a + 1e-3, v);
        let (pv, _) = surface(a, v + 1e-2);
        let (ja, jv) = ((pa - p) / 1e-3, (pv - p) / 1e-2);
        let (ex, ey) = (x.abs() - p.x, y - p.y);
        let det = ja.x * jv.y - jv.x * ja.y;
        if det.abs() < 1e-12 {
            break;
        }
        a = (a + (ex * jv.y - ey * jv.x) / det).clamp(0.0, 0.95);
        v += (ey * ja.x - ex * ja.y) / det;
    }
    let (p, n) = surface(a, v);
    let mirror = if x < 0.0 {
        DVec3::new(-1.0, 1.0, 1.0)
    } else {
        DVec3::ONE
    };
    (p * mirror, n * mirror)
}

/// The plate holders' half widths and heights: the front one long and low
/// on the bumper bar (small enough that the bumper's curve doesn't leave
/// its flat face standing well off the body at the ends), the back one a
/// plate 30.5 by 15.2 cm, the common size where cars of this kind are
/// sold, in a thin frame.
pub(super) const PLATE_FRONT_SIZE: DVec2 = DVec2::new(0.224, 0.05);
pub(super) const PLATE_REAR_SIZE: DVec2 = DVec2::new(0.15, 0.074);

/// A number plate with `number` on it in a black holder `size` (half
/// width, half height), square to the car on its middle line at `row`
/// round the end `zone` gives, the holder's back following the body
/// `sink` in from its surface.
pub(super) fn plate(
    surface: &dyn Fn(f64, f64) -> (DVec3, DVec3),
    row: f64,
    sink: f64,
    size: DVec2,
    number: &str,
) -> Mesh {
    let half_h = size.y;
    let mut mesh = Mesh::default();
    let (on, n) = surface(0.0, row);
    let n = (n * DVec3::new(0.0, 1.0, 1.0)).normalize();
    let on = on * DVec3::new(0.0, 1.0, 1.0) - n * sink;
    let right = DVec3::Y.cross(n).normalize();
    let up = n.cross(right);
    // The holder: its back on the body, its front flat.
    let (half_w, front) = (size.x, 0.012);
    let mut holder = Body::default();
    let columns = 24;
    let corner = |k: usize, top: bool| {
        let x = (k as f64 / columns as f64 * 2.0 - 1.0) * half_w;
        let at = on + right * x + up * if top { half_h } else { -half_h };
        let (b, bn) = body_at(surface, at.x, at.y, x.abs() * 0.85, row);
        let back = b - bn * (sink + 0.003);
        let face = back + n * (on + n * front - back).dot(n);
        (back, face)
    };
    let edges: Vec<[(DVec3, DVec3); 2]> = (0..=columns)
        .map(|k| [corner(k, true), corner(k, false)])
        .collect();
    let mut quad = |corners: [DVec3; 4], normal: DVec3| {
        let base = holder.positions.len() as u32;
        for c in corners {
            push(&mut holder, c, normal, [0.0, 0.0]);
        }
        let idx = facing(&holder, [base, base + 1, base + 2, base + 3]);
        holder.indices.extend(idx);
    };
    for k in 0..columns {
        let ([(bt0, ft0), (bb0, fb0)], [(bt1, ft1), (bb1, fb1)]) = (edges[k], edges[k + 1]);
        quad([ft0, ft1, fb1, fb0], n);
        quad([bt0, bt1, ft1, ft0], up);
        quad([bb0, fb0, fb1, bb1], -up);
    }
    for (k, side) in [(0, -right), (columns, right)] {
        let [(bt, ft), (bb, fb)] = edges[k];
        quad([bt, ft, fb, bb], side);
    }
    mesh.add(Look::BlackPlastic, holder);
    mesh.add(
        Look::Plate,
        panel(
            on + n * (front + 0.0008),
            right,
            up,
            DVec2::new(half_w - 0.006, half_h - 0.006),
        ),
    );
    // The number in a plain smooth face of our own: each character's
    // strokes, a unit wide and 1.6 high, laid flat on the plate.
    let chars: Vec<char> = number.chars().collect();
    // As large as the plate's width leaves room for.
    let unit = (0.036f64).min((half_w - 0.03) * 2.0 / (1.3 * (chars.len() as f64 - 1.0) + 1.0));
    let pitch = unit * if unit < 0.036 { 1.3 } else { 1.38 };
    let start = -pitch * (chars.len() as f64 - 1.0) / 2.0 - unit / 2.0;
    let mut letters = Body::default();
    for (i, c) in chars.iter().enumerate() {
        for stroke in strokes(*c) {
            let points: Vec<DVec3> = stroke
                .iter()
                .map(|q| {
                    on + n * (front + 0.0016)
                        + right * (start + i as f64 * pitch + q.x * unit)
                        + up * ((q.y - 0.8) * unit)
                })
                .collect();
            crate::street_kit::shapes::add(&mut letters, beam(&points, &|_| 0.0068, 0.0006, n));
        }
    }
    mesh.add(Look::BlackPlastic, letters);
    mesh
}

/// A character's strokes in our plate face, each a line of points, a unit
/// wide and 1.6 high from its foot; none for a space or one it hasn't.
fn strokes(c: char) -> Vec<Vec<DVec2>> {
    let line = |points: &[(f64, f64)]| points.iter().map(|&(x, y)| DVec2::new(x, y)).collect();
    // An elliptical arc from `from` to `to` degrees (anticlockwise if
    // `to` is greater).
    let arc = |centre: (f64, f64), radius: (f64, f64), from: f64, to: f64| -> Vec<DVec2> {
        let steps = (((to - from).abs() / 12.0).ceil() as usize).max(2);
        (0..=steps)
            .map(|k| {
                let t = (from + (to - from) * k as f64 / steps as f64).to_radians();
                DVec2::new(centre.0 + radius.0 * t.cos(), centre.1 + radius.1 * t.sin())
            })
            .collect()
    };
    let joined = |mut a: Vec<DVec2>, b: Vec<DVec2>| {
        a.extend(b);
        a
    };
    match c {
        '0' => vec![arc((0.5, 0.8), (0.48, 0.78), 0.0, 360.0)],
        '1' => vec![line(&[(0.2, 1.25), (0.56, 1.6), (0.56, 0.0)])],
        '2' => vec![joined(
            arc((0.5, 1.15), (0.44, 0.43), 165.0, -35.0),
            line(&[(0.02, 0.0), (1.0, 0.0)]),
        )],
        '3' => vec![
            arc((0.5, 1.22), (0.4, 0.37), 155.0, -90.0),
            arc((0.5, 0.43), (0.46, 0.42), 90.0, -155.0),
        ],
        '4' => vec![line(&[(0.74, 0.0), (0.74, 1.6), (0.0, 0.46), (1.0, 0.46)])],
        '5' => vec![joined(
            line(&[(0.9, 1.6), (0.12, 1.6), (0.07, 0.9)]),
            arc((0.48, 0.5), (0.47, 0.5), 125.0, -150.0),
        )],
        '6' => vec![
            arc((0.5, 0.48), (0.46, 0.47), 0.0, 360.0),
            line(&[(0.78, 1.6), (0.08, 0.62)]),
        ],
        '7' => vec![line(&[(0.0, 1.6), (1.0, 1.6), (0.34, 0.0)])],
        '8' => vec![
            arc((0.5, 1.22), (0.38, 0.37), 0.0, 360.0),
            arc((0.5, 0.44), (0.46, 0.43), 0.0, 360.0),
        ],
        '9' => vec![
            arc((0.5, 1.12), (0.46, 0.47), 0.0, 360.0),
            line(&[(0.92, 1.0), (0.22, 0.0)]),
        ],
        'K' => vec![
            line(&[(0.04, 0.0), (0.04, 1.6)]),
            line(&[(0.95, 1.6), (0.04, 0.58)]),
            line(&[(0.36, 0.94), (1.0, 0.0)]),
        ],
        'V' => vec![line(&[(0.0, 1.6), (0.5, 0.0), (1.0, 1.6)])],
        'R' => vec![
            joined(
                line(&[(0.04, 0.0), (0.04, 1.6), (0.55, 1.6)]),
                joined(
                    arc((0.55, 1.2), (0.4, 0.4), 90.0, -90.0),
                    line(&[(0.04, 0.8)]),
                ),
            ),
            line(&[(0.5, 0.8), (0.97, 0.0)]),
        ],
        _ => Vec::new(),
    }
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
    let (p, n) = sedan::surface(Zone::Front(0.55), 8.7);
    low_beams(p - n * 0.05)
}

/// A low beam's hot spot: a narrow cone, degrees edge to edge, whose
/// middle meets the road this far ahead (metres), whatever the lamp's
/// height, so from a lamp about 0.7 m up its lower edge meets the road
/// about 7 m out (a round cone peaks there, nearest: the brightest road
/// runs from there to about 20 m). A SpotLight is equally strong across
/// its round cone, so a wide one from that low lights the road under the
/// bumper hardest (light falls off with the square of the distance) and
/// the road ahead stays dim; a real low beam aims its brightest just
/// under the horizon.
pub const LOW_BEAM_ANGLE: f64 = 9.0;
pub const LOW_BEAM_REACH: f64 = 27.0;
/// Its brightness and reach (units): far brighter than a lamp overhead,
/// since what it lights is 15 to 25 m off and struck at a slant.
pub const LOW_BEAM_BRIGHTNESS: f64 = 12.0;
pub const LOW_BEAM_RANGE: f64 = 170.0;
/// The spill round it: a wide, faint cone tipped further down for the
/// road just ahead and the verges (brighter, it outshone the hot spot at
/// the bumper).
pub const SPILL_ANGLE: f64 = 60.0;
pub const SPILL_FALL: f64 = 0.12;
pub const SPILL_BRIGHTNESS: f64 = 0.35;
pub const SPILL_RANGE: f64 = 60.0;

/// A car's low beams, from a projector at `at` (metres, either side) and
/// its mirror across the middle: each a hot spot and its spill.
pub fn low_beams(at: DVec3) -> Vec<KitLight> {
    let beam = |side: f64, angle: f64, fall: f64, brightness: f64, range: f64| KitLight {
        at: DVec3::new(at.x.abs() * side, at.y, at.z),
        toward: DVec3::new(0.0, -fall, -1.0).normalize(),
        angle,
        range,
        lumens: 1500.0,
        brightness,
        color: Color3::new(1.0, 0.97, 0.92),
        point: false,
    };
    [-1.0, 1.0]
        .into_iter()
        .flat_map(|side| {
            [
                beam(
                    side,
                    LOW_BEAM_ANGLE,
                    at.y / LOW_BEAM_REACH,
                    LOW_BEAM_BRIGHTNESS,
                    LOW_BEAM_RANGE,
                ),
                beam(side, SPILL_ANGLE, SPILL_FALL, SPILL_BRIGHTNESS, SPILL_RANGE),
            ]
        })
        .collect()
}
