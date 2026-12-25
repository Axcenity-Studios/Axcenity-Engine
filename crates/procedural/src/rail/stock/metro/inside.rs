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
use super::super::seats::rounded;
use super::{
    CAB_WALL, DOOR_HALF, DOOR_TOP, DOORWAYS, FLOOR, LENGTH, WINDOW_BOTTOM, WINDOW_TOP, side_windows,
};
use crate::street_kit::{Part, m, shapes};

const WALLS: Color3 = Color3::new(0.8, 0.8, 0.78);
const CEILINGS: Color3 = Color3::new(0.88, 0.88, 0.86);
const LIGHTS: Color3 = Color3::new(1.0, 0.97, 0.9);
const FLOORS: Color3 = Color3::new(0.36, 0.34, 0.32);
const AISLE: Color3 = Color3::new(0.46, 0.44, 0.41);
const SEATS: Color3 = Color3::new(0.16, 0.24, 0.42);
const SHELLS: Color3 = Color3::new(0.62, 0.63, 0.64);
const POLES: Color3 = Color3::new(0.78, 0.79, 0.8);
const SCREENS: Color3 = Color3::new(0.5, 0.56, 0.58);
const DISPLAYS: Color3 = Color3::new(0.02, 0.02, 0.025);
const BULKHEADS: Color3 = Color3::new(0.66, 0.67, 0.68);
const CARDS: Color3 = Color3::new(0.93, 0.93, 0.9);

/// The inside of the side walls out from the middle, the ceiling's
/// height at the walls and along the middle, metres.
pub(super) const WALL: f64 = 1.44;
pub(super) const CEILING: f64 = 3.0;
const CEILING_MIDDLE: f64 = 3.12;
/// The aisle side of the seat pairs across the car.
const AISLE_EDGE: f64 = 0.47;
/// A grab pole's radius (38 mm across), and how high the rails overhead
/// hang.
const POLE: f64 = 0.019;
const RAIL_AT: f64 = 2.86;
/// Seat rows' pitch and a seat's own sizes.
const PITCH: f64 = 0.76;
const CUSHION: f64 = 0.45;
const BACK: f64 = 0.68;
const RECLINE: f64 = 8.0;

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
fn pole(body: &mut Body, a: DVec3, b: DVec3) {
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
    quad(
        &mut floors,
        [
            DVec3::new(x0, FLOOR, -WALL),
            DVec3::new(x1, FLOOR, -WALL),
            DVec3::new(x1, FLOOR, WALL),
            DVec3::new(x0, FLOOR, WALL),
        ],
        DVec3::Y,
    );
    let mut aisle = Body::default();
    let lift = FLOOR + 0.002;
    quad(
        &mut aisle,
        [
            DVec3::new(x0, lift, -AISLE_EDGE + 0.04),
            DVec3::new(x1, lift, -AISLE_EDGE + 0.04),
            DVec3::new(x1, lift, AISLE_EDGE - 0.04),
            DVec3::new(x0, lift, AISLE_EDGE - 0.04),
        ],
        DVec3::Y,
    );
    for &(a, b) in &doors {
        for s in [-1.0, 1.0] {
            let (za, zb) = (s * (AISLE_EDGE - 0.04), s * WALL);
            quad(
                &mut aisle,
                [
                    DVec3::new(a, lift, za),
                    DVec3::new(b, lift, za),
                    DVec3::new(b, lift, zb),
                    DVec3::new(a, lift, zb),
                ],
                DVec3::Y,
            );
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
        let z = s * (middle + 0.04);
        shapes::add(
            &mut lights,
            shapes::mbox(
                [x0 + 0.3, CEILING_MIDDLE - 0.035, z.min(z + s * 0.14)],
                [x1 - 0.3, CEILING_MIDDLE - 0.005, z.max(z + s * 0.14)],
                0.01,
                false,
            ),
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
    let (mut padded, mut shells, mut poles, mut screens, mut displays) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    // Each bay between doorways: rows across the car, the first half
    // facing toward the bay's start, the rest toward its end.
    for w in doors.windows(2) {
        let (a, b) = (w[0].1 + 0.32, w[1].0 - 0.32);
        rows(&mut padded, &mut shells, &mut poles, (a, b));
    }
    // The end bays: benches along both walls.
    let end_bays = [(x0 + 0.1, doors[0].0 - 0.32), (doors[2].1 + 0.32, x1 - 0.1)];
    for (a, b) in end_bays {
        for s in [-1.0, 1.0] {
            bench(&mut padded, &mut shells, (a, b), s);
        }
    }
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
                            (s * (WALL - 0.02)).min(s * (AISLE_EDGE + 0.1)),
                        ],
                        [
                            x + 0.012,
                            FLOOR + 1.6,
                            (s * (WALL - 0.02)).max(s * (AISLE_EDGE + 0.1)),
                        ],
                        0.006,
                        false,
                    ),
                );
                let z = s * (AISLE_EDGE + 0.05);
                pole(
                    &mut poles,
                    DVec3::new(x, FLOOR, z),
                    DVec3::new(x, RAIL_AT, z),
                );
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
        let mut x = x0 + 0.5;
        while x < x1 - 0.4 {
            pole(
                &mut poles,
                DVec3::new(x, RAIL_AT, z),
                DVec3::new(x, CEILING_MIDDLE, z),
            );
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
    vec![
        looked("CarInteriors", room, Material::SmoothPlastic, WALLS),
        looked(
            "CarBulkheads",
            bulkheads,
            Material::SmoothPlastic,
            BULKHEADS,
        ),
        looked("CarFloors", floors, Material::Rubber, FLOORS),
        looked("CarAisles", aisle, Material::Rubber, AISLE),
        looked("CarCeilings", ceiling, Material::SmoothPlastic, CEILINGS),
        looked("CarCeilingLights", lights, Material::Neon, LIGHTS),
        looked("CarCards", cards, Material::SmoothPlastic, CARDS),
        looked("CarSeats", padded, Material::Fabric, SEATS),
        looked("CarSeatShells", shells, Material::SmoothPlastic, SHELLS),
        looked("CarGrabPoles", poles, Material::Metal, POLES),
        looked("CarScreens", screens, Material::Glass, SCREENS),
        looked("CarDisplays", displays, Material::SmoothPlastic, DISPLAYS),
    ]
}

/// Rows of seat pairs across the car from `a` to `b` along it: the
/// first half facing toward `a`, the rest toward `b`, backs together in
/// the middle.
fn rows(padded: &mut Body, shells: &mut Body, poles: &mut Body, (a, b): (f64, f64)) {
    let count = ((b - a) / PITCH).floor() as usize;
    let count = count - count % 2;
    let middle = (a + b) / 2.0;
    for k in 0..count / 2 {
        for facing in [-1.0, 1.0] {
            // The back's foot: from the middle out, a pitch a row.
            let back = middle + facing * (0.03 + k as f64 * PITCH);
            for s in [-1.0, 1.0] {
                pair(padded, shells, poles, back, -facing, s);
                // A pole up from the aisle corner of the backs that meet
                // in the bay's middle, and of the bay's end rows.
                if k == 0 && facing > 0.0 || k + 1 == count / 2 {
                    let z = s * (AISLE_EDGE + 0.03);
                    let x = back - facing * 0.02;
                    pole(
                        poles,
                        DVec3::new(x, FLOOR + CUSHION + BACK - 0.02, z),
                        DVec3::new(x, CEILING_MIDDLE, z),
                    );
                }
            }
        }
    }
}

/// A pair of seats across the car on side `s`, their back's foot at
/// `back`, facing `facing` (+1 toward the car's front): a padded cushion
/// and a lower back on a grey shell hung from the wall, a grab rail
/// along the back's top and an arm rest at the aisle.
fn pair(padded: &mut Body, shells: &mut Body, poles: &mut Body, back: f64, facing: f64, s: f64) {
    let f = facing;
    let (sin, cos) = RECLINE.to_radians().sin_cos();
    let forward = DVec3::new(f * cos, sin, 0.0);
    let up = DVec3::new(-f * sin, cos, 0.0);
    let (z0, z1) = (s * AISLE_EDGE, s * (WALL - 0.03));
    let width = ((z1 - z0).abs() - 0.02) / 2.0;
    for k in 0..2 {
        let zc = (z0 + z1) / 2.0 + (k as f64 - 0.5) * (width + 0.02);
        rounded(
            padded,
            DVec3::new(back + f * 0.25, FLOOR + CUSHION - 0.05, zc),
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.215, 0.05, width / 2.0],
            0.04,
        );
        let foot = DVec3::new(back, FLOOR + CUSHION, zc);
        rounded(
            padded,
            foot + up * (BACK / 2.0),
            [forward, up, DVec3::Z],
            [0.045, BACK / 2.0, width / 2.0],
            0.04,
        );
    }
    // The shell under the cushions and behind the backs, one for the
    // pair.
    let zc = (z0 + z1) / 2.0;
    let span = (z1 - z0).abs() / 2.0;
    let foot = DVec3::new(back, FLOOR + CUSHION, zc);
    rounded(
        shells,
        foot + up * (BACK / 2.0) - forward * 0.055,
        [forward, up, DVec3::Z],
        [0.012, BACK / 2.0 + 0.01, span],
        0.01,
    );
    rounded(
        shells,
        DVec3::new(back + f * 0.24, FLOOR + CUSHION - 0.13, zc),
        [DVec3::X, DVec3::Y, DVec3::Z],
        [0.22, 0.03, span],
        0.015,
    );
    // The grab rail over the back's top, bent down at each end onto it.
    let top = |z: f64, lift: f64| {
        (DVec3::new(back, FLOOR + CUSHION, z) + up * (BACK + lift) - forward * 0.05) / 0.35
    };
    let (za, zb) = (z0 + s * 0.04, z1 - s * 0.08);
    shapes::add(
        poles,
        shapes::tube(
            &[top(za, -0.02), top(za, 0.05), top(zb, 0.05), top(zb, -0.02)],
            m(0.012),
            8,
        ),
    );
    // The arm rest at the aisle.
    rounded(
        shells,
        DVec3::new(back + f * 0.26, FLOOR + CUSHION + 0.2, z0 + s * 0.025),
        [DVec3::X, DVec3::Y, DVec3::Z],
        [0.17, 0.025, 0.025],
        0.02,
    );
    rounded(
        shells,
        DVec3::new(back + f * 0.08, FLOOR + CUSHION + 0.1, z0 + s * 0.025),
        [DVec3::X, DVec3::Y, DVec3::Z],
        [0.03, 0.1, 0.02],
        0.015,
    );
}

/// A bench along the wall on side `s` from `a` to `b`: seats facing
/// across the car, their backs against the wall.
fn bench(padded: &mut Body, shells: &mut Body, (a, b): (f64, f64), s: f64) {
    let count = ((b - a) / 0.46).floor().max(1.0) as usize;
    let width = (b - a) / count as f64;
    let (sin, cos) = RECLINE.to_radians().sin_cos();
    let forward = DVec3::new(0.0, sin, -s * cos);
    let up = DVec3::new(0.0, cos, s * sin);
    let wall = s * (WALL - 0.06);
    for k in 0..count {
        let xc = a + width * (k as f64 + 0.5);
        rounded(
            padded,
            DVec3::new(xc, FLOOR + CUSHION - 0.05, wall - s * 0.24),
            [DVec3::X, DVec3::Y, DVec3::Z],
            [width / 2.0 - 0.01, 0.05, 0.215],
            0.04,
        );
        let foot = DVec3::new(xc, FLOOR + CUSHION, wall);
        rounded(
            padded,
            foot + up * (BACK / 2.0),
            [DVec3::X, up, forward],
            [width / 2.0 - 0.01, BACK / 2.0, 0.045],
            0.04,
        );
    }
    rounded(
        shells,
        DVec3::new((a + b) / 2.0, FLOOR + CUSHION - 0.13, wall - s * 0.23),
        [DVec3::X, DVec3::Y, DVec3::Z],
        [(b - a) / 2.0, 0.03, 0.23],
        0.015,
    );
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
