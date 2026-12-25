//! A car's saloon, where riders spend their time and what's seen through
//! its side windows, cheap enough for a whole train. Its walls, coved
//! ceiling and end walls face in (seen from inside, never from out), its
//! walls open where the windows are so the far side's windows show
//! through. Light strips run the ceiling (lit always, as a train's saloon
//! is, and lighting it through [`lights`]); a flecked vinyl floor with a
//! ribbed one in each vestibule and a yellow edge at each doorway; pairs
//! of seats in a patterned moquette in bays facing each other down both
//! sides of the aisle, each back in a pale shell with a grab handle on
//! its aisle corner; luggage racks over them; a row of vent slots down
//! the ceiling's middle; and yellow grab poles each side of
//! every doorway and at the end of each glass screen between a vestibule
//! and the seats.

use axcenity_assets::ModelMaterial;
use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::looks;
use super::trim::{DOOR_AT, DOOR_HALF, DOOR_TOP, side_windows};
use super::{BODY_LENGTH, WINDOW_BOTTOM, WINDOW_TOP};
use crate::street_kit::{Part, m, shapes};

const WALLS: Color3 = Color3::new(0.78, 0.77, 0.74);
const CEILINGS: Color3 = Color3::new(0.86, 0.86, 0.84);
const LIGHTS: Color3 = Color3::new(1.0, 0.96, 0.88);
const VESTIBULE: Color3 = Color3::new(0.2, 0.2, 0.21);
const EDGE: Color3 = Color3::new(0.95, 0.78, 0.1);
const POLES: Color3 = Color3::new(0.95, 0.74, 0.08);
const RACKS: Color3 = Color3::new(0.8, 0.81, 0.82);
const FRAMES: Color3 = Color3::new(0.3, 0.31, 0.33);
const SHELLS: Color3 = Color3::new(0.82, 0.82, 0.8);
const VENTS: Color3 = Color3::new(0.42, 0.43, 0.45);
const GLASS: Color3 = Color3::new(0.3, 0.36, 0.38);
const DARK_GLASS: Color3 = Color3::new(0.05, 0.07, 0.08);
const END_DOORS: Color3 = Color3::new(0.62, 0.63, 0.64);
/// The saloon's floor, the top of its walls (its ceiling's edge) and the
/// ceiling's flat middle, metres up; its walls, out from its middle.
pub(super) const FLOOR_AT: f64 = 1.15;
pub(super) const CEILING: f64 = 3.0;
pub(super) const CEILING_MIDDLE: f64 = 3.38;
const WALL: f64 = 1.24;
/// The ceiling's section from the wall's top to its flat middle (out,
/// up): a cove rounding over 0.52 m in and 0.38 m up.
const COVE: [(f64, f64); 4] = [
    (WALL, CEILING),
    (1.12, 3.15),
    (0.95, 3.28),
    (0.72, CEILING_MIDDLE),
];
/// Out from the middle to the aisle end of a glass screen.
const SCREEN_IN: f64 = 0.62;
/// A grab pole's radius, metres (35 mm across).
const POLE: f64 = 0.0175;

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

/// A flat three-cornered face (metres) facing `normal`.
fn tri(body: &mut Body, c: [DVec3; 3], normal: DVec3) {
    let start = body.positions.len() as u32;
    for p in c {
        let p = p / 0.35;
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([0.0, 0.0]);
    }
    if (c[1] - c[0]).cross(c[2] - c[0]).dot(normal) > 0.0 {
        body.indices.extend([start, start + 1, start + 2]);
    } else {
        body.indices.extend([start, start + 2, start + 1]);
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
    // Its ceiling: a cove up from each wall's top to a flat middle.
    let mut ceiling = Body::default();
    for s in [-1.0, 1.0] {
        for pair in COVE.windows(2) {
            let ((za, ya), (zb, yb)) = (pair[0], pair[1]);
            // Facing down and in, toward the aisle.
            let normal = DVec3::new(0.0, -(za - zb), -(yb - ya) * s).normalize();
            quad(
                &mut ceiling,
                [
                    DVec3::new(x0, ya, s * za),
                    DVec3::new(x1, ya, s * za),
                    DVec3::new(x1, yb, s * zb),
                    DVec3::new(x0, yb, s * zb),
                ],
                normal,
            );
        }
    }
    let middle = COVE[COVE.len() - 1].0;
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
    // Its end walls, up to the ceiling's section.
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
        let arch: Vec<(f64, f64)> = COVE
            .iter()
            .map(|&(z, y)| (-z, y))
            .chain(COVE.iter().rev().map(|&(z, y)| (z, y)))
            .collect();
        for pair in arch.windows(2) {
            tri(
                &mut room,
                [
                    DVec3::new(x, CEILING, 0.0),
                    DVec3::new(x, pair[0].1, pair[0].0),
                    DVec3::new(x, pair[1].1, pair[1].0),
                ],
                DVec3::X * inward,
            );
        }
    }
    // Light strips down both sides of the flat, in panels.
    let mut lights = Body::default();
    let panel = 1.6;
    let mut x = x0 + 0.5;
    while x + panel <= x1 - 0.5 + 1e-9 {
        for s in [-1.0, 1.0] {
            let (za, zb): (f64, f64) = (s * 0.4, s * 0.66);
            shapes::add(
                &mut lights,
                shapes::mbox(
                    [x, CEILING_MIDDLE - 0.02, za.min(zb)],
                    [x + panel, CEILING_MIDDLE, za.max(zb)],
                    0.0,
                    false,
                ),
            );
        }
        x += panel + 0.15;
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
    // Each vestibule floored in ribbed rubber, a yellow edge where the
    // doorway meets it; a glass screen between it and the seats, a grab
    // pole at the screen's aisle end and each side of the doorway.
    let (mut vestibules, mut edges, mut screens, mut poles) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let pole = |body: &mut Body, x: f64, z: f64, top: f64| {
        shapes::add(
            body,
            shapes::tube(
                &[
                    DVec3::new(m(x), m(FLOOR_AT), m(z)),
                    DVec3::new(m(x), m(top), m(z)),
                ],
                m(POLE),
                10,
            ),
        );
    };
    for c in [-DOOR_AT, DOOR_AT] {
        shapes::add(
            &mut vestibules,
            shapes::mbox(
                [c - DOOR_HALF - 0.15, FLOOR_AT, -WALL],
                [c + DOOR_HALF + 0.15, FLOOR_AT + 0.004, WALL],
                0.0,
                false,
            ),
        );
        for s in [-1.0, 1.0] {
            let (za, zb) = (s * (WALL - 0.1), s * 1.34);
            shapes::add(
                &mut edges,
                shapes::mbox(
                    [c - DOOR_HALF, FLOOR_AT + 0.004, za.min(zb)],
                    [c + DOOR_HALF, FLOOR_AT + 0.007, za.max(zb)],
                    0.0,
                    false,
                ),
            );
            for x in [c - DOOR_HALF - 0.06, c + DOOR_HALF + 0.06] {
                pole(&mut poles, x, s * (WALL - 0.06), CEILING - 0.02);
            }
            let x = screen_at(c);
            let (za, zb) = (s * SCREEN_IN, s * WALL);
            shapes::add(
                &mut screens,
                shapes::mbox(
                    [x - 0.01, FLOOR_AT + 0.12, za.min(zb)],
                    [x + 0.01, 2.45, za.max(zb)],
                    0.0,
                    false,
                ),
            );
            pole(&mut poles, x, s * (SCREEN_IN - POLE), CEILING_MIDDLE);
        }
    }
    // Seats in bays between the doors: each a pair, its frame, its
    // cushion and its back, every other row turned to face the one
    // before; a pale plastic shell over the back of each seat, a grab
    // handle on the aisle corner of each back.
    let (mut seats, mut frames, mut shells) = (Body::default(), Body::default(), Body::default());
    let (s0, s1) = seat_bays();
    let rows = ((s1 - s0) / 0.9).floor() as usize;
    for k in 0..rows {
        let x = s0 + 0.45 + k as f64 * (s1 - s0 - 0.9) / (rows - 1).max(1) as f64;
        let facing = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
        let back = x - facing * 0.24;
        for (z0, z1) in [(0.28, 1.2), (-1.2, -0.28)] {
            shapes::add(
                &mut frames,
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
            let width = (z1 - z0) / 2.0;
            for seat in 0..2 {
                let za = z0 + seat as f64 * width;
                let (xa, xb) = (back - facing * 0.055, back - facing * 0.085);
                shapes::add(
                    &mut shells,
                    shapes::mbox(
                        [xa.min(xb), FLOOR_AT + 0.5, za + 0.02],
                        [xa.max(xb), FLOOR_AT + 1.19, za + width - 0.02],
                        0.012,
                        false,
                    ),
                );
            }
            // The handle, over the back's aisle end.
            let (aisle, s) = if z0 > 0.0 { (z0, 1.0) } else { (z1, -1.0) };
            let top = FLOOR_AT + 1.2;
            shapes::add(
                &mut poles,
                shapes::tube(
                    &[
                        DVec3::new(m(back), m(top - 0.01), m(aisle + s * 0.04)),
                        DVec3::new(m(back), m(top + 0.045), m(aisle + s * 0.055)),
                        DVec3::new(m(back), m(top + 0.045), m(aisle + s * 0.15)),
                        DVec3::new(m(back), m(top - 0.01), m(aisle + s * 0.165)),
                    ],
                    m(0.01),
                    8,
                ),
            );
        }
    }
    // Luggage racks the length of the seats, over the windows: a shelf
    // out from the wall's top with a lip along its front, closed under
    // by a panel sloping back to the wall.
    let mut racks = Body::default();
    let (r0, r1) = (s0 - 0.1, s1 + 0.1);
    for s in [-1.0, 1.0] {
        let z = |v: f64| s * v;
        let (za, zb) = (z(0.9), z(WALL));
        shapes::add(
            &mut racks,
            shapes::mbox([r0, 2.93, za.min(zb)], [r1, 2.95, za.max(zb)], 0.0, false),
        );
        let (la, lb) = (z(0.9), z(0.93));
        shapes::add(
            &mut racks,
            shapes::mbox([r0, 2.9, la.min(lb)], [r1, 3.0, la.max(lb)], 0.005, false),
        );
        // The panel under it, facing down and in.
        let normal = DVec3::new(0.0, -(WALL - 0.9), -0.09 * s).normalize();
        quad(
            &mut racks,
            [
                DVec3::new(r0, 2.9, z(0.905)),
                DVec3::new(r1, 2.9, z(0.905)),
                DVec3::new(r1, 2.81, z(WALL - 0.002)),
                DVec3::new(r0, 2.81, z(WALL - 0.002)),
            ],
            normal,
        );
        // Each end closed.
        for x in [r0, r1] {
            quad(
                &mut racks,
                [
                    DVec3::new(x, 2.9, z(0.905)),
                    DVec3::new(x, 2.95, z(0.905)),
                    DVec3::new(x, 2.95, z(WALL)),
                    DVec3::new(x, 2.81, z(WALL)),
                ],
                DVec3::X * if x == r0 { -1.0 } else { 1.0 },
            );
        }
    }
    // The air duct down the ceiling's middle: rows of dark vent slots.
    let mut vents = Body::default();
    let mut x = x0 + 0.6;
    while x + 1.1 <= x1 - 0.6 {
        for s in [-1.0, 1.0] {
            let (za, zb): (f64, f64) = (s * 0.22, s * 0.255);
            shapes::add(
                &mut vents,
                shapes::mbox(
                    [x, CEILING_MIDDLE - 0.006, za.min(zb)],
                    [x + 1.1, CEILING_MIDDLE, za.max(zb)],
                    0.0,
                    false,
                ),
            );
        }
        x += 1.4;
    }
    // A door in each end wall (to the next car, or the cab), and at the
    // gangway end, past the doorway, a luggage stack each side.
    let (mut end_doors, mut door_glass) = (Body::default(), Body::default());
    for (x, inward) in [(x0, 1.0), (x1, -1.0)] {
        let (a, b) = (x + inward * 0.005, x + inward * 0.02);
        let (a, b) = (a.min(b), a.max(b));
        let top = FLOOR_AT + 2.0;
        for (p, q) in [
            ([a, FLOOR_AT, -0.42], [b, top, -0.36]),
            ([a, FLOOR_AT, 0.36], [b, top, 0.42]),
            ([a, top - 0.06, -0.42], [b, top, 0.42]),
            ([a, FLOOR_AT, -0.36], [b, FLOOR_AT + 1.05, 0.36]),
            ([a, FLOOR_AT + 1.75, -0.36], [b, top - 0.06, 0.36]),
            ([a, FLOOR_AT + 1.05, -0.36], [b, FLOOR_AT + 1.75, -0.22]),
            ([a, FLOOR_AT + 1.05, 0.22], [b, FLOOR_AT + 1.75, 0.36]),
        ] {
            shapes::add(&mut end_doors, shapes::mbox(p, q, 0.0, false));
        }
        shapes::add(
            &mut door_glass,
            shapes::mbox(
                [a, FLOOR_AT + 1.05, -0.22],
                [b - 0.004, FLOOR_AT + 1.75, 0.22],
                0.0,
                false,
            ),
        );
    }
    let mut stacks = Body::default();
    let (l0, l1) = (x0 + 0.1, x0 + 1.1);
    if l1 < -DOOR_AT - DOOR_HALF - 0.2 {
        for s in [-1.0, 1.0] {
            let z = |v: f64| s * v;
            let (za, zb) = (z(0.72), z(WALL - 0.01));
            for h in [0.08, 0.68, 1.28] {
                shapes::add(
                    &mut stacks,
                    shapes::mbox(
                        [l0, FLOOR_AT + h - 0.03, za.min(zb)],
                        [l1, FLOOR_AT + h, za.max(zb)],
                        0.005,
                        false,
                    ),
                );
            }
            for x in [l0 + 0.02, l1 - 0.02] {
                shapes::add(
                    &mut poles,
                    shapes::tube(
                        &[
                            DVec3::new(m(x), m(FLOOR_AT), m(z(0.74))),
                            DVec3::new(m(x), m(FLOOR_AT + 1.5), m(z(0.74))),
                        ],
                        m(POLE),
                        10,
                    ),
                );
            }
        }
    }
    let finish = |image, roughness| ModelMaterial {
        base_color: [1.0; 4],
        base_color_texture: Some(image),
        metalness: 0.0,
        roughness,
        ..ModelMaterial::default()
    };
    vec![
        Part::new("CarInteriors", room, Material::Plastic, WALLS),
        Part::new("CarCeilings", ceiling, Material::Plastic, CEILINGS),
        Part::new("CarCeilingLights", lights, Material::Neon, LIGHTS),
        Part::finished("CarFloors", floor, finish(looks::floor(), 0.7)),
        Part::new(
            "CarVestibuleFloors",
            vestibules,
            Material::Rubber,
            VESTIBULE,
        ),
        Part::new("CarDoorEdges", edges, Material::Plastic, EDGE),
        Part::new("CarScreens", screens, Material::Glass, GLASS),
        Part::new("CarEndDoors", end_doors, Material::SmoothPlastic, END_DOORS),
        Part::new(
            "CarEndDoorGlass",
            door_glass,
            Material::SmoothPlastic,
            DARK_GLASS,
        ),
        Part::new("CarGrabPoles", poles, Material::SmoothPlastic, POLES),
        Part::finished("CarSeats", seats, finish(looks::moquette(), 0.95)),
        Part::new("CarSeatFrames", frames, Material::Plastic, FRAMES),
        Part::new("CarSeatShells", shells, Material::SmoothPlastic, SHELLS),
        Part::new("CarCeilingVents", vents, Material::Plastic, VENTS),
        Part::new("CarLuggageRacks", racks, Material::SmoothPlastic, RACKS),
        Part::new("CarLuggageStacks", stacks, Material::SmoothPlastic, RACKS),
    ]
}

/// From and to along the car, metres: where the seats stand between its
/// doorways.
fn seat_bays() -> (f64, f64) {
    (-DOOR_AT + DOOR_HALF + 0.35, DOOR_AT - DOOR_HALF - 0.35)
}

/// Where along the car the glass screen stands between the vestibule of
/// the doorway at `c` and the seats.
pub(super) fn screen_at(c: f64) -> f64 {
    c - c.signum() * (DOOR_HALF + 0.2)
}

/// Each glass screen's place along the car, metres, and how far it
/// reaches out from the middle to the wall: where it collides.
pub(super) fn screens() -> Vec<(f64, f64, f64)> {
    [-DOOR_AT, DOOR_AT]
        .into_iter()
        .map(|c| (screen_at(c), SCREEN_IN, WALL))
        .collect()
}

/// Where the lights that light a saloon hang, metres in the car's space:
/// three under its ceiling's middle, a third of the way apart.
pub fn lights() -> Vec<DVec3> {
    let third = BODY_LENGTH / 3.0;
    [-third, 0.0, third]
        .map(|x| DVec3::new(x, CEILING_MIDDLE - 0.15, 0.0))
        .to_vec()
}
