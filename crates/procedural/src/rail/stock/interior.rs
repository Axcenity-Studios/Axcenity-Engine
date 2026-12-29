//! What's seen through a car's side windows: a simple saloon, cheap
//! enough for a whole train. Its walls, ceiling and end walls face in
//! (seen from inside, never from out), its walls open where the windows
//! are so the far side's windows show through; a floor, and pairs of
//! seats in bays facing each other down both sides of the aisle.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::trim::{DOOR_AT, DOOR_HALF, DOOR_TOP, side_windows};
use super::{BODY_LENGTH, WINDOW_BOTTOM, WINDOW_TOP};
use crate::street_kit::{Part, shapes};

const WALLS: Color3 = Color3::new(0.78, 0.77, 0.74);
const FLOOR: Color3 = Color3::new(0.22, 0.23, 0.26);
const SEATS: Color3 = Color3::new(0.16, 0.22, 0.42);
/// The saloon's floor, ceiling and walls, metres.
pub(super) const FLOOR_AT: f64 = 1.15;
pub(super) const CEILING: f64 = 3.0;
const WALL: f64 = 1.24;

/// A flat four-cornered face (metres) facing `normal`.
fn quad(body: &mut Body, c: [DVec3; 4], normal: DVec3) {
    let start = body.positions.len() as u32;
    for p in c {
        let p = p / 0.35;
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([0.0, 0.0]);
    }
    if (c[1] - c[0]).cross(c[2] - c[0]).dot(normal) > 0.0 {
        body.indices
            .extend([start, start + 1, start + 2, start, start + 2, start + 3]);
    } else {
        body.indices
            .extend([start, start + 2, start + 1, start, start + 3, start + 2]);
    }
}

/// A piece of a side wall from `x` along and `y` up, facing in.
fn wall(body: &mut Body, x: (f64, f64), y: (f64, f64)) {
    for s in [-1.0, 1.0] {
        let z = s * WALL;
        quad(
            body,
            [
                DVec3::new(x.0, y.0, z),
                DVec3::new(x.1, y.0, z),
                DVec3::new(x.1, y.1, z),
                DVec3::new(x.0, y.1, z),
            ],
            DVec3::new(0.0, 0.0, -s),
        );
    }
}

/// The saloon of a car whose cab (if `cab`) is at +X.
pub fn fit(cab: bool) -> Vec<Part> {
    let half = BODY_LENGTH / 2.0;
    let (x0, x1) = (-half + 0.3, half - if cab { 1.5 } else { 0.3 });
    let mut room = Body::default();
    // Its side walls: whole below and above the windows, and between
    // them only where there's no window.
    let (low, high) = (WINDOW_BOTTOM - 0.04, WINDOW_TOP + 0.04);
    // Below the windows and above them, open at the doorways.
    let doors = [-DOOR_AT, DOOR_AT].map(|c| (c - DOOR_HALF, c + DOOR_HALF));
    let mut from = x0;
    for (a, b) in doors {
        wall(&mut room, (from, a), (FLOOR_AT, low));
        wall(&mut room, (from, a), (high, CEILING));
        wall(&mut room, (a, b), (DOOR_TOP, CEILING));
        from = b;
    }
    wall(&mut room, (from, x1), (FLOOR_AT, low));
    wall(&mut room, (from, x1), (high, CEILING));
    let mut from = x0;
    let mut gaps: Vec<(f64, f64)> = side_windows().into_iter().chain(doors).collect();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (a, b) in gaps {
        let (a, b) = (a.max(x0), b.min(x1));
        if a > from {
            wall(&mut room, (from, a), (low, high));
        }
        from = from.max(b);
    }
    if from < x1 {
        wall(&mut room, (from, x1), (low, high));
    }
    // Its ceiling, and its end walls.
    quad(
        &mut room,
        [
            DVec3::new(x0, CEILING, -WALL),
            DVec3::new(x1, CEILING, -WALL),
            DVec3::new(x1, CEILING, WALL),
            DVec3::new(x0, CEILING, WALL),
        ],
        -DVec3::Y,
    );
    for (x, inward) in [(x0, 1.0), (x1, -1.0)] {
        quad(
            &mut room,
            [
                DVec3::new(x, FLOOR_AT, -WALL),
                DVec3::new(x, FLOOR_AT, WALL),
                DVec3::new(x, CEILING, WALL),
                DVec3::new(x, CEILING, -WALL),
            ],
            DVec3::X * inward,
        );
    }
    let mut floor = Body::default();
    shapes::add(
        &mut floor,
        shapes::mbox(
            [x0, FLOOR_AT - 0.05, -WALL],
            [x1, FLOOR_AT, WALL],
            0.0,
            false,
        ),
    );
    // Seats in bays between the doors: each a pair, its cushion and its
    // back, every other row turned to face the one before.
    let mut seats = Body::default();
    let (s0, s1) = (-DOOR_AT + DOOR_HALF + 0.35, DOOR_AT - DOOR_HALF - 0.35);
    let rows = ((s1 - s0) / 0.9).floor() as usize;
    for k in 0..rows {
        let x = s0 + 0.45 + k as f64 * (s1 - s0 - 0.9) / (rows - 1).max(1) as f64;
        let facing = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        let back = x - facing * 0.24;
        for (z0, z1) in [(0.28, 1.2), (-1.2, -0.28)] {
            shapes::add(
                &mut seats,
                shapes::mbox(
                    [x - 0.24, FLOOR_AT, z0 + 0.06],
                    [x + 0.2, FLOOR_AT + 0.3, z1 - 0.06],
                    0.03,
                    false,
                ),
            );
            shapes::add(
                &mut seats,
                shapes::mbox(
                    [x - 0.24, FLOOR_AT + 0.3, z0],
                    [x + 0.24, FLOOR_AT + 0.45, z1],
                    0.04,
                    false,
                ),
            );
            shapes::add(
                &mut seats,
                shapes::mbox(
                    [back - 0.06, FLOOR_AT + 0.45, z0],
                    [back + 0.06, FLOOR_AT + 1.2, z1],
                    0.04,
                    false,
                ),
            );
        }
    }
    vec![
        Part::new("CarInteriors", room, Material::Plastic, WALLS),
        Part::new("CarFloors", floor, Material::Plastic, FLOOR),
        Part::new("CarSeats", seats, Material::Fabric, SEATS),
    ]
}
