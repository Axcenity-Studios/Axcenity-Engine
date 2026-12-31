//! What dresses a saloon's side walls, as a regional train's are: a
//! moulded surround round each window with rounded corners, filling the
//! gap back to the glass; the joints between the wall's panels at each
//! pillar; a dark kick strip along the floor; a thin light under each
//! luggage rack's front; and small signs, no smoking on each end wall and
//! a priority seat sign by the seats nearest each doorway. The signs are
//! plain pictograms of our own, no operator's.

use axcenity_assets::ModelMaterial;
use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::interior::{FLOOR_AT, WALL, quad};
use super::looks;
use super::trim::{DOOR_AT, DOOR_HALF, side_windows};
use super::{WINDOW_BOTTOM, WINDOW_TOP};
use crate::street_kit::{Part, shapes};

const SURROUNDS: Color3 = Color3::new(0.84, 0.84, 0.82);
const JOINTS: Color3 = Color3::new(0.4, 0.4, 0.4);
const KICK: Color3 = Color3::new(0.26, 0.27, 0.28);
const RACK_LIGHT: Color3 = Color3::new(1.0, 0.96, 0.88);

/// How far a surround stands in from the wall, metres, and how far its
/// reveal reaches out to the glass.
const SURROUND_IN: f64 = 0.025;
const REVEAL_OUT: f64 = 1.31;
/// A surround's width round its window, and its corners' radii (inside
/// and out).
const SURROUND_WIDTH: f64 = 0.07;
const CORNER: f64 = 0.1;

/// The middle of each pillar of wall between two of `windows` (along the
/// car, in order): not where a doorway is between them, whose leaves
/// slide across it, so nothing on the wall stands in the open doorway
/// (Paul, 2026-12-30: a sign stayed in the air as the doors opened).
fn pillars(windows: &[(f64, f64)]) -> Vec<f64> {
    windows
        .windows(2)
        .filter(|w| {
            [-DOOR_AT, DOOR_AT]
                .iter()
                .all(|&c| c + DOOR_HALF <= w[0].1 || c - DOOR_HALF >= w[1].0)
        })
        .map(|w| (w[0].1 + w[1].0) / 2.0)
        .collect()
}

/// A sign's size, metres.
const SIGN: f64 = 0.12;

/// The wall dressing of a saloon from `x0` to `x1` along the car.
pub(super) fn dress(x0: f64, x1: f64) -> Vec<Part> {
    let mut surrounds = Body::default();
    let windows: Vec<(f64, f64)> = side_windows()
        .into_iter()
        .filter(|&(a, b)| a >= x0 && b <= x1)
        .collect();
    for &(a, b) in &windows {
        for s in [-1.0, 1.0] {
            surround(&mut surrounds, (a, b), s);
        }
    }
    // A joint at each pillar's middle and at each doorway's sides, below
    // the windows (the racks hide the wall over them); a kick strip along
    // the floor.
    let (mut joints, mut kick) = (Body::default(), Body::default());
    let low = WINDOW_BOTTOM - SURROUND_WIDTH - 0.04;
    let mut at: Vec<f64> = pillars(&windows);
    at.extend(
        [-DOOR_AT, DOOR_AT]
            .iter()
            .flat_map(|&c| [c - DOOR_HALF - 0.04, c + DOOR_HALF + 0.04]),
    );
    for x in at.into_iter().filter(|&x| x > x0 && x < x1) {
        for s in [-1.0, 1.0] {
            let z = s * (WALL - 0.002);
            shapes::add(
                &mut joints,
                shapes::mbox(
                    [x - 0.003, FLOOR_AT + 0.12, z.min(z - s * 0.002)],
                    [x + 0.003, low, z.max(z - s * 0.002)],
                    0.0,
                    false,
                ),
            );
        }
    }
    let doors = [-DOOR_AT, DOOR_AT].map(|c| (c - DOOR_HALF, c + DOOR_HALF));
    let mut from = x0;
    for (a, b) in doors.into_iter().chain([(x1, x1)]) {
        if a > from {
            for s in [-1.0f64, 1.0] {
                let (za, zb) = (s * (WALL - 0.008), s * WALL);
                shapes::add(
                    &mut kick,
                    shapes::mbox(
                        [from, FLOOR_AT, za.min(zb)],
                        [a, FLOOR_AT + 0.12, za.max(zb)],
                        0.0,
                        false,
                    ),
                );
            }
        }
        from = b;
    }
    // The light under each rack's front, the racks' length.
    let mut rack_lights = Body::default();
    let (r0, r1) = super::interior::rack_run();
    for s in [-1.0f64, 1.0] {
        let (za, zb) = (s * 0.935, s * 0.965);
        shapes::add(
            &mut rack_lights,
            shapes::mbox(
                [r0 + 0.05, 2.885, za.min(zb)],
                [r1 - 0.05, 2.895, za.max(zb)],
                0.0,
                false,
            ),
        );
    }
    // No smoking on each end wall, over its door's side; a priority
    // seat sign on the first pillar in from each doorway.
    let mut signs = Body::default();
    for (x, inward) in [(x0, 1.0), (x1, -1.0)] {
        sign(
            &mut signs,
            DVec3::new(x + inward * 0.022, FLOOR_AT + 1.6, 0.62),
            DVec3::X * inward,
            Sign::NoSmoking,
        );
    }
    let near_doors = pillars(&windows)
        .into_iter()
        .filter(|x| (x.abs() - DOOR_AT).abs() < 3.0);
    for x in near_doors {
        for s in [-1.0, 1.0] {
            sign(
                &mut signs,
                DVec3::new(
                    x,
                    (WINDOW_BOTTOM + WINDOW_TOP) / 2.0,
                    s * (WALL - SURROUND_IN - 0.003),
                ),
                DVec3::Z * -s,
                Sign::Priority,
            );
        }
    }
    let glossy = {
        let mut look = crate::sketch::material_look(Material::SmoothPlastic, SURROUNDS);
        look.roughness = 0.3;
        look
    };
    let sign_look = ModelMaterial {
        base_color: [1.0; 4],
        base_color_texture: Some(looks::signs()),
        metalness: 0.0,
        roughness: 0.4,
        ..ModelMaterial::default()
    };
    vec![
        Part::finished("CarWindowSurrounds", surrounds, glossy),
        Part::new("CarPanelJoints", joints, Material::Plastic, JOINTS),
        Part::new("CarKickStrips", kick, Material::Plastic, KICK),
        Part::new("CarRackLights", rack_lights, Material::Neon, RACK_LIGHT),
        Part::finished("CarSigns", signs, sign_look),
    ]
}

/// A rounded rectangle's outline (along, up), counter-clockwise from its
/// bottom right corner: `x` and `y` its extent, `r` its corners' radius,
/// six steps round each.
fn outline(x: (f64, f64), y: (f64, f64), r: f64) -> Vec<(f64, f64)> {
    let centres = [
        (x.1 - r, y.0 + r, -90.0),
        (x.1 - r, y.1 - r, 0.0),
        (x.0 + r, y.1 - r, 90.0),
        (x.0 + r, y.0 + r, 180.0),
    ];
    let mut points = Vec::new();
    for (cx, cy, from) in centres {
        for k in 0..=6 {
            let a = (from + 90.0 * k as f64 / 6.0f64).to_radians();
            points.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    points
}

/// A window's surround on the wall at side `s`: its face, standing in
/// from the wall, between a rounded outline inside the glass's edge and
/// one round the wall's opening; the reveal from its inner edge out to
/// the glass; and its outer edge back to the wall.
fn surround(body: &mut Body, (a, b): (f64, f64), s: f64) {
    let (y0, y1) = (WINDOW_BOTTOM, WINDOW_TOP);
    let inner = outline((a, b), (y0, y1), CORNER);
    let w = SURROUND_WIDTH;
    let outer = outline((a - w, b + w), (y0 - w, y1 + w), CORNER + w);
    let middle = DVec3::new((a + b) / 2.0, (y0 + y1) / 2.0, 0.0);
    let face = s * (WALL - SURROUND_IN);
    let p = |(x, y): (f64, f64), z: f64| DVec3::new(x, y, z);
    let n = inner.len();
    for k in 0..n {
        let j = (k + 1) % n;
        // The face, toward the aisle.
        quad(
            body,
            [
                p(inner[k], face),
                p(inner[j], face),
                p(outer[j], face),
                p(outer[k], face),
            ],
            DVec3::Z * -s,
        );
        // The reveal, facing in toward the window's middle.
        let toward = |q: (f64, f64)| (middle - p(q, 0.0)).normalize();
        quad(
            body,
            [
                p(inner[k], face),
                p(inner[j], face),
                p(inner[j], s * REVEAL_OUT),
                p(inner[k], s * REVEAL_OUT),
            ],
            (toward(inner[k]) + toward(inner[j])).normalize(),
        );
        // The outer edge, facing away from it.
        quad(
            body,
            [
                p(outer[k], face),
                p(outer[j], face),
                p(outer[j], s * WALL),
                p(outer[k], s * WALL),
            ],
            -(toward(outer[k]) + toward(outer[j])).normalize(),
        );
    }
}

/// Which of the signs' pictures.
#[derive(Clone, Copy)]
enum Sign {
    NoSmoking,
    Priority,
}

/// A sign at `center` (metres) facing `normal` (along X or Z), upright.
fn sign(body: &mut Body, center: DVec3, normal: DVec3, which: Sign) {
    // Across the sign, left to right as seen from in front of it.
    let right = DVec3::Y.cross(normal).normalize() * -1.0;
    let half = SIGN / 2.0;
    let (u0, u1) = match which {
        Sign::NoSmoking => (0.0, 0.5),
        Sign::Priority => (0.5, 1.0),
    };
    let corners = [
        (center - right * half - DVec3::Y * half, [u0, 1.0]),
        (center + right * half - DVec3::Y * half, [u1, 1.0]),
        (center + right * half + DVec3::Y * half, [u1, 0.0]),
        (center - right * half + DVec3::Y * half, [u0, 0.0]),
    ];
    let start = body.positions.len() as u32;
    for (q, uv) in corners {
        let q = q / 0.35;
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([uv[0] as f32, uv[1] as f32]);
    }
    let c = |k: usize| corners[k].0;
    if (c(1) - c(0)).cross(c(2) - c(0)).dot(normal) > 0.0 {
        body.indices
            .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    } else {
        body.indices
            .extend([start, start + 2, start + 1, start, start + 3, start + 2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_surround_frames_its_window_and_reaches_back_to_the_glass() {
        let mut body = Body::default();
        surround(&mut body, (-0.9, 0.9), 1.0);
        let metres: Vec<DVec3> = body
            .positions
            .iter()
            .map(|p| DVec3::from(p.map(f64::from)) * 0.35)
            .collect();
        // It reaches from the aisle side of the wall out to the glass.
        let (near, far) = metres
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.z), b.max(p.z)));
        assert!((near - (WALL - SURROUND_IN)).abs() < 1e-6, "{near}");
        assert!((far - REVEAL_OUT).abs() < 1e-6, "{far}");
        // Nothing of it crosses the window's clear middle.
        assert!(
            metres
                .iter()
                .all(|p| p.x.abs() > 0.75 || p.y < WINDOW_BOTTOM + 0.02 || p.y > WINDOW_TOP - 0.02)
        );
        // Every face shows toward the aisle or the window's middle.
        for (p, n) in metres.iter().zip(&body.normals) {
            let n = DVec3::from(n.map(f64::from));
            let toward = DVec3::new(-p.x, (WINDOW_BOTTOM + WINDOW_TOP) / 2.0 - p.y, 0.0);
            assert!(
                n.z < -0.5 || n.dot(toward) > 0.0 || p.z <= WALL + 1e-6,
                "{p} {n}"
            );
        }
    }
}
