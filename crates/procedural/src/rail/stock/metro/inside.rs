//! A metro car's saloon, laid out for crowds: open floor at each
//! doorway with poles to hold, seats in pairs across the car between the
//! doorways (half facing forward, half backward, their backs meeting in
//! the bay's middle), benches along the walls in the end bays, a glass
//! screen beside each doorway, grab rails the car's length overhead,
//! light strips down the ceiling, and a display over every doorway and
//! at each end telling riders the line and the next stop.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::super::interior::quad;
use super::super::looks;
use super::seating::Seating;
use super::{
    CAB_WALL, DOOR_HALF, DOOR_TOP, DOORWAYS, FLOOR, LENGTH, WINDOW_BOTTOM, WINDOW_TOP, side_windows,
};
use crate::street_kit::{Part, m, shapes};
use axcenity_assets::ModelMaterial;

const WALLS: Color3 = Color3::new(0.8, 0.8, 0.78);
const CEILINGS: Color3 = Color3::new(0.88, 0.88, 0.86);
const LIGHTS: Color3 = Color3::new(1.0, 0.97, 0.9);
const SHELLS: Color3 = Color3::new(0.84, 0.84, 0.82);
const FRAMES: Color3 = Color3::new(0.3, 0.31, 0.32);
const POLES: Color3 = Color3::new(0.78, 0.79, 0.8);
const SCREENS: Color3 = Color3::new(0.5, 0.56, 0.58);
const DISPLAYS: Color3 = Color3::new(0.02, 0.02, 0.025);
const BULKHEADS: Color3 = Color3::new(0.66, 0.67, 0.68);
const CARDS: Color3 = Color3::new(0.93, 0.93, 0.9);

/// The inside of the side walls out from the middle, the ceiling's
/// height at the walls and along the middle, metres.
pub(super) const WALL: f64 = 1.44;
pub(super) const CEILING: f64 = 3.0;
pub(super) const CEILING_MIDDLE: f64 = 3.12;
/// The aisle side of the seat pairs across the car.
pub(super) const AISLE_EDGE: f64 = 0.47;
/// A grab pole's radius (38 mm across), and how high the rails overhead
/// hang.
const POLE: f64 = 0.019;
const RAIL_AT: f64 = 2.86;

/// A side wall's piece from `x` along and `y` up, both sides, facing in.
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

/// A pole from `a` to `b`, metres.
pub(super) fn pole(body: &mut Body, a: DVec3, b: DVec3) {
    shapes::add(body, shapes::tube(&[a / 0.35, b / 0.35], m(POLE), 10));
}

/// The saloon's parts, from the coupled end to the cab's back wall (or
/// the other end when it has no cab).
pub(super) fn fit(cab: bool) -> Vec<Part> {
    let half = LENGTH / 2.0;
    let (x0, x1) = (-half + 0.15, if cab { CAB_WALL } else { half - 0.15 });
    let mut room = Body::default();
    // The side walls round the windows and doorways.
    let (low, high) = (WINDOW_BOTTOM - 0.03, WINDOW_TOP + 0.03);
    let doors: Vec<(f64, f64)> = DOORWAYS
        .iter()
        .map(|c| (c - DOOR_HALF, c + DOOR_HALF))
        .collect();
    let mut from = x0;
    for &(a, b) in &doors {
        wall(&mut room, (from, a), (FLOOR, low));
        wall(&mut room, (from, a), (high, CEILING));
        wall(&mut room, (a, b), (DOOR_TOP, CEILING));
        from = b;
    }
    wall(&mut room, (from, x1), (FLOOR, low));
    wall(&mut room, (from, x1), (high, CEILING));
    let mut gaps: Vec<(f64, f64)> = side_windows(cab)
        .into_iter()
        .filter(|w| w.1 < x1)
        .chain(doors.iter().copied())
        .collect();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut from = x0;
    for (a, b) in gaps {
        if a > from {
            wall(&mut room, (from, a), (low, high));
        }
        from = from.max(b);
    }
    if x1 > from {
        wall(&mut room, (from, x1), (low, high));
    }
    // Each end's wall, and the window in the coupled end's door.
    for (x, facing) in [(x0, 1.0), (x1, -1.0)] {
        quad(
            &mut room,
            [
                DVec3::new(x, FLOOR, -WALL),
                DVec3::new(x, FLOOR, WALL),
                DVec3::new(x, CEILING_MIDDLE, WALL),
                DVec3::new(x, CEILING_MIDDLE, -WALL),
            ],
            DVec3::X * facing,
        );
    }
    let mut bulkheads = Body::default();
    for (x, facing) in [(x0, 1.0), (x1, -1.0)] {
        // An end door (to the next car, or the cab), a little proud.
        let x = x + facing * 0.012;
        shapes::add(
            &mut bulkheads,
            shapes::mbox(
                [x - 0.01, FLOOR, -0.42],
                [x + 0.01, DOOR_TOP - 0.05, 0.42],
                0.005,
                false,
            ),
        );
    }
    // The floor, a lighter strip down the aisle and across each doorway.
    let mut floors = Body::default();
    shapes::add(
        &mut floors,
        shapes::mbox([x0, FLOOR - 0.04, -WALL], [x1, FLOOR, WALL], 0.0, false),
    );
    let mut aisle = Body::default();
    let lift = FLOOR + 0.002;
    let strip = |body: &mut Body, x: (f64, f64), z: (f64, f64)| {
        shapes::add(
            body,
            shapes::mbox(
                [x.0, FLOOR, z.0.min(z.1)],
                [x.1, lift, z.0.max(z.1)],
                0.0,
                false,
            ),
        );
    };
    strip(
        &mut aisle,
        (x0, x1),
        (-AISLE_EDGE + 0.04, AISLE_EDGE - 0.04),
    );
    for &(a, b) in &doors {
        for s in [-1.0, 1.0] {
            strip(&mut aisle, (a, b), (s * (AISLE_EDGE - 0.04), s * WALL));
        }
    }
    // The ceiling: flat down the middle, sloping down to the walls, the
    // light strips along the slopes' tops and the advertising cards
    // along their feet.
    let mut ceiling = Body::default();
    let (mut lights, mut cards) = (Body::default(), Body::default());
    let middle = 0.7;
    quad(
        &mut ceiling,
        [
            DVec3::new(x0, CEILING_MIDDLE, -middle),
            DVec3::new(x1, CEILING_MIDDLE, -middle),
            DVec3::new(x1, CEILING_MIDDLE, middle),
            DVec3::new(x0, CEILING_MIDDLE, middle),
        ],
        -DVec3::Y,
    );
    for s in [-1.0, 1.0] {
        let normal = DVec3::new(0.0, -(WALL - middle), -s * (CEILING_MIDDLE - CEILING)).normalize();
        quad(
            &mut ceiling,
            [
                DVec3::new(x0, CEILING_MIDDLE, s * middle),
                DVec3::new(x1, CEILING_MIDDLE, s * middle),
                DVec3::new(x1, CEILING, s * WALL),
                DVec3::new(x0, CEILING, s * WALL),
            ],
            normal,
        );
        // The diffuser down most of the slope, just under it, lit.
        let along = |t: f64| {
            DVec3::new(
                0.0,
                CEILING_MIDDLE + (CEILING - CEILING_MIDDLE) * t,
                s * (middle + (WALL - middle) * t),
            ) + normal * 0.012
        };
        let (p, q) = (along(0.06), along(0.62));
        quad(
            &mut lights,
            [
                p + DVec3::X * (x0 + 0.25),
                p + DVec3::X * (x1 - 0.25),
                q + DVec3::X * (x1 - 0.25),
                q + DVec3::X * (x0 + 0.25),
            ],
            normal,
        );
        // The cards: a strip leaning out over the windows.
        let (ya, yb) = (high + 0.01, CEILING - 0.02);
        let (za, zb) = (s * (WALL - 0.01), s * (WALL - 0.14));
        let lean = DVec3::new(0.0, za - zb, yb - ya).normalize() * -s;
        let mut from = x0 + 0.2;
        for &(a, b) in doors.iter().chain([(x1 - 0.2, x1)].iter()) {
            if a > from {
                quad(
                    &mut cards,
                    [
                        DVec3::new(from, ya, za),
                        DVec3::new(a - 0.1, ya, za),
                        DVec3::new(a - 0.1, yb, zb),
                        DVec3::new(from, yb, zb),
                    ],
                    lean,
                );
            }
            from = b + 0.1;
        }
    }
    // The seats, screens, poles and rails.
    let (mut poles, mut screens, mut displays) =
        (Body::default(), Body::default(), Body::default());
    let mut seating = Seating::default();
    // Each bay between doorways: rows across the car, the first half
    // facing toward the bay's start, the rest toward its end.
    for w in doors.windows(2) {
        seating.rows((w[0].1 + 0.32, w[1].0 - 0.32));
    }
    // The end bays: benches along both walls.
    let end_bays = [(x0 + 0.1, doors[0].0 - 0.32), (doors[2].1 + 0.32, x1 - 0.1)];
    for (a, b) in end_bays {
        for s in [-1.0, 1.0] {
            seating.bench((a, b), s);
        }
    }
    let mut stands = Vec::new();
    for &(a, b) in &doors {
        for s in [-1.0, 1.0] {
            // A glass screen each side of the doorway, from the wall to
            // the aisle, with a pole up its open edge.
            for x in [a - 0.22, b + 0.22] {
                shapes::add(
                    &mut screens,
                    shapes::mbox(
                        [
                            x - 0.012,
                            FLOOR + 0.35,
                            (s * (WALL - 0.02)).min(s * (AISLE_EDGE - 0.05)),
                        ],
                        [
                            x + 0.012,
                            FLOOR + 1.6,
                            (s * (WALL - 0.02)).max(s * (AISLE_EDGE - 0.05)),
                        ],
                        0.006,
                        false,
                    ),
                );
                // Up through the rail overhead, which it holds up, to the
                // ceiling: one pole.
                let z = s * (AISLE_EDGE - 0.05);
                pole(
                    &mut poles,
                    DVec3::new(x, FLOOR, z),
                    DVec3::new(x, CEILING_MIDDLE, z),
                );
                stands.push(x);
            }
        }
        // A pole up the doorway's middle that splits into three under
        // the ceiling, so more hands reach it.
        let c = (a + b) / 2.0;
        let fork = FLOOR + 1.75;
        pole(
            &mut poles,
            DVec3::new(c, FLOOR, 0.0),
            DVec3::new(c, fork, 0.0),
        );
        for k in 0..3 {
            let angle = (k as f64 * 120.0 + 90.0).to_radians();
            let top = DVec3::new(c + 0.28 * angle.cos(), CEILING_MIDDLE, 0.28 * angle.sin());
            let bend = DVec3::new(c + 0.22 * angle.cos(), fork + 0.45, 0.22 * angle.sin());
            shapes::add(
                &mut poles,
                shapes::tube(
                    &[DVec3::new(c, fork, 0.0) / 0.35, bend / 0.35, top / 0.35],
                    m(POLE * 0.85),
                    10,
                ),
            );
        }
        // The display over the doorway, leaning out from the wall's top.
        for s in [-1.0, 1.0] {
            shapes::add(
                &mut displays,
                shapes::mbox(
                    [
                        c - 0.48,
                        DOOR_TOP + 0.01,
                        (s * (WALL - 0.02)).min(s * (WALL - 0.06)),
                    ],
                    [
                        c + 0.48,
                        CEILING - 0.005,
                        (s * (WALL - 0.02)).max(s * (WALL - 0.06)),
                    ],
                    0.008,
                    false,
                ),
            );
        }
    }
    // The grab rails overhead, the car's length either side of the
    // aisle, hung from the ceiling every couple of metres.
    for s in [-1.0, 1.0] {
        let z = s * (AISLE_EDGE - 0.05);
        pole(
            &mut poles,
            DVec3::new(x0 + 0.3, RAIL_AT, z),
            DVec3::new(x1 - 0.3, RAIL_AT, z),
        );
        // Hangers between the poles that already hold it up, never
        // just beside one (where the two would read as one pole broken).
        let mut x = x0 + 0.5;
        while x < x1 - 0.4 {
            if stands.iter().all(|&p| (p - x).abs() > 0.5) {
                pole(
                    &mut poles,
                    DVec3::new(x, RAIL_AT, z),
                    DVec3::new(x, CEILING_MIDDLE, z),
                );
            }
            x += 2.2;
        }
    }
    // A display high on each end wall, facing down the car.
    for (x, facing) in [(x0, 1.0), (x1, -1.0)] {
        let x = x + facing * 0.03;
        shapes::add(
            &mut displays,
            shapes::mbox(
                [x - 0.02, DOOR_TOP - 0.02, -0.55],
                [x + 0.02, DOOR_TOP + 0.13, 0.55],
                0.008,
                false,
            ),
        );
    }
    let looked = |name, body, material, color| Part::new(name, body, material, color);
    let textured = |image, tint: f32, roughness| ModelMaterial {
        base_color: [tint, tint, tint, 1.0],
        base_color_texture: Some(image),
        metalness: 0.0,
        roughness,
        ..ModelMaterial::default()
    };
    let mut seats = textured(looks::moquette(), 0.85, 0.95);
    seats.base_color = [0.75, 0.8, 0.95, 1.0];
    vec![
        looked("CarInteriors", room, Material::SmoothPlastic, WALLS),
        looked(
            "CarBulkheads",
            bulkheads,
            Material::SmoothPlastic,
            BULKHEADS,
        ),
        Part::finished(
            "CarFloors",
            floors,
            textured(looks::metro_floor(), 0.82, 0.75),
        ),
        Part::finished("CarAisles", aisle, textured(looks::metro_floor(), 1.0, 0.7)),
        Part::finished("CarCeilings", ceiling, {
            // Lit through by the diffusers either side, as a real one is.
            let mut look = crate::sketch::material_look(Material::SmoothPlastic, CEILINGS);
            look.emissive = [0.12, 0.12, 0.115];
            look
        }),
        looked("CarCeilingLights", lights, Material::Neon, LIGHTS),
        looked("CarCards", cards, Material::SmoothPlastic, CARDS),
        Part::finished("CarSeats", seating.padded, seats),
        looked(
            "CarSeatShells",
            seating.shells,
            Material::SmoothPlastic,
            SHELLS,
        ),
        looked(
            "CarSeatFrames",
            seating.frames,
            Material::SmoothPlastic,
            FRAMES,
        ),
        looked("CarSeatRails", seating.rails, Material::Metal, POLES),
        looked("CarGrabPoles", poles, Material::Metal, POLES),
        looked("CarScreens", screens, Material::Glass, SCREENS),
        looked("CarDisplays", displays, Material::SmoothPlastic, DISPLAYS),
    ]
}

/// Where the lights that light the saloon hang, metres in the car's
/// space: one over each bay between doorways and one over each end bay.
pub(super) fn lights(cab: bool) -> Vec<DVec3> {
    let x1 = if cab { CAB_WALL } else { LENGTH / 2.0 };
    [
        (-LENGTH / 2.0 + DOORWAYS[0]) / 2.0,
        DOORWAYS[0] / 2.0,
        DOORWAYS[2] / 2.0,
        (DOORWAYS[2] + x1) / 2.0,
    ]
    .into_iter()
    .map(|x| DVec3::new(x, CEILING_MIDDLE - 0.1, 0.0))
    .collect()
}
