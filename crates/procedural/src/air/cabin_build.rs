//! The airliner's cabin as drawn from its layout ([`super::cabin`]): the
//! floor and its aisle runner, the walls and ceiling inside the skin with
//! a pane at each window and a panel round each overwing exit, the
//! cockpit's and the back wall, the seats, the overhead bins with a light
//! strip along each, and the galleys and lavatories. A first pass at its
//! layout: plain shapes in their places and sizes, detail to come.
//!
//! Every solid thing's box (for the layout's checks) comes from
//! [`solids`], built from the same numbers.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::BODY_Y;
use super::airliner::{fuselage_at, in_units, round_point};
use super::airliner_skin::{
    EXIT_LONG, EXIT_SILL, EXIT_TOP, WINDOW_TALL, WINDOW_WIDE, WINDOW_Y, exit_middles,
    window_middles, wound_to_normals,
};
use super::cabin::{
    AISLE, ARM, ARM_HIGH, BACK_HIGH, BACK_THICK, BACK_UPRIGHT, BACK_WALL, BIN_IN, BIN_LONG,
    BIN_LOW, BIN_TOP, CEILING, Cabin, FLOOR, FRONT_WALL, Kind, LINING, PAN_HIGH, RECLINE_DEGREES,
    Row, SEAT_WIDE, Solid, Unit, WORKTOP, arm_middles, cabin, seat_middles, unit_section, wall_at,
};
use crate::street_kit::{Part, put, shapes};

const LINING_WHITE: Color3 = Color3::new(0.88, 0.87, 0.84);
const CEILING_WHITE: Color3 = Color3::new(0.93, 0.93, 0.91);
const BIN_WHITE: Color3 = Color3::new(0.84, 0.84, 0.82);
const CARPET: Color3 = Color3::new(0.22, 0.26, 0.32);
const RUNNER: Color3 = Color3::new(0.15, 0.18, 0.23);
const FABRIC: Color3 = Color3::new(0.12, 0.22, 0.33);
const SHELL: Color3 = Color3::new(0.7, 0.71, 0.72);
const LEGS: Color3 = Color3::new(0.55, 0.56, 0.58);
const STEEL: Color3 = Color3::new(0.72, 0.73, 0.74);
const CARTS: Color3 = Color3::new(0.42, 0.44, 0.47);
const LAVATORY: Color3 = Color3::new(0.9, 0.9, 0.89);
const UNIT_DOOR: Color3 = Color3::new(0.76, 0.76, 0.74);
const SKY: Color3 = Color3::new(0.62, 0.74, 0.86);
const EXIT_PANEL: Color3 = Color3::new(0.8, 0.8, 0.78);
const EXIT_RED: Color3 = Color3::new(0.72, 0.1, 0.08);
const LIGHT: Color3 = Color3::new(1.0, 0.95, 0.86);
const COCKPIT_DOOR: Color3 = Color3::new(0.5, 0.52, 0.55);

/// A box from `a` to `b` (metres).
fn block(a: DVec3, b: DVec3, bevel: f64) -> Body {
    shapes::block(a, b, bevel, false)
}

/// A seat's backrest's upper part, from where it starts leaning to its
/// top, leaning back by `lean` radians: its middle across, its back's Z
/// where it starts, its width.
fn leaning(x: f64, back: f64, wide: f64, lean: f64) -> (Body, Solid) {
    let (low, tall) = (FLOOR + PAN_HIGH + BACK_UPRIGHT, BACK_HIGH - BACK_UPRIGHT);
    let up = DVec3::new(0.0, lean.cos(), lean.sin());
    let along = DVec3::X.cross(up);
    let base = DVec3::new(x, low, back - BACK_THICK / 2.0);
    let center = base + up * (tall / 2.0);
    let body = shapes::bevel_box(
        center,
        [DVec3::X, up, along],
        [wide / 2.0, tall / 2.0, BACK_THICK / 2.0],
        0.02,
        false,
    );
    let corners: Vec<DVec3> = (0..8)
        .map(|k| {
            center
                + DVec3::X * if k & 1 == 0 { -wide / 2.0 } else { wide / 2.0 }
                + up * if k & 2 == 0 { -tall / 2.0 } else { tall / 2.0 }
                + along
                    * if k & 4 == 0 {
                        -BACK_THICK / 2.0
                    } else {
                        BACK_THICK / 2.0
                    }
        })
        .collect();
    let low_corner = corners.iter().copied().fold(DVec3::INFINITY, DVec3::min);
    let high_corner = corners
        .iter()
        .copied()
        .fold(DVec3::NEG_INFINITY, DVec3::max);
    (body, (low_corner, high_corner))
}

/// What one row's seats are: each piece's body, its part, and its box.
fn row_pieces(row: &Row) -> Vec<(&'static str, Body, Solid)> {
    let mut pieces = Vec::new();
    let mut leans = Vec::new();
    let mut boxed = |name: &'static str, a: DVec3, b: DVec3, bevel: f64| {
        pieces.push((name, block(a, b, bevel), (a.min(b), a.max(b))));
    };
    let lean = if row.upright {
        0.0
    } else {
        RECLINE_DEGREES.to_radians()
    };
    let cushion = SEAT_WIDE - ARM - 0.01;
    for side in [-1.0, 1.0] {
        for x in seat_middles() {
            let x = side * x;
            // The cushion, and the backrest's upright foot.
            boxed(
                "AirlinerSeats",
                DVec3::new(x - cushion / 2.0, FLOOR + PAN_HIGH - 0.1, row.front()),
                DVec3::new(x + cushion / 2.0, FLOOR + PAN_HIGH, row.hip()),
                0.025,
            );
            boxed(
                "AirlinerSeats",
                DVec3::new(x - cushion / 2.0, FLOOR + PAN_HIGH - 0.1, row.hip()),
                DVec3::new(x + cushion / 2.0, FLOOR + PAN_HIGH + BACK_UPRIGHT, row.back),
                0.015,
            );
        }
        for x in seat_middles() {
            let (body, solid) = leaning(side * x, row.back, cushion, lean);
            leans.push(("AirlinerSeats", body, solid));
        }
        // The armrests, and a frame leg front and back under the two
        // between the seats (none under where a foot goes).
        for (i, x) in arm_middles().into_iter().enumerate() {
            let x = side * x;
            boxed(
                "AirlinerSeatShells",
                DVec3::new(x - ARM / 2.0, FLOOR + ARM_HIGH - 0.05, row.front() + 0.06),
                DVec3::new(x + ARM / 2.0, FLOOR + ARM_HIGH, row.back),
                0.015,
            );
            boxed(
                "AirlinerSeatShells",
                DVec3::new(
                    x - ARM / 2.0 + 0.01,
                    FLOOR + PAN_HIGH - 0.1,
                    row.hip() - 0.08,
                ),
                DVec3::new(x + ARM / 2.0 - 0.01, FLOOR + ARM_HIGH - 0.05, row.hip()),
                0.0,
            );
            if i == 1 || i == 2 {
                for z in [row.front() + 0.06, row.back - 0.08] {
                    boxed(
                        "AirlinerSeatLegs",
                        DVec3::new(x - 0.02, FLOOR, z),
                        DVec3::new(x + 0.02, FLOOR + PAN_HIGH - 0.1, z + 0.04),
                        0.0,
                    );
                }
            }
        }
        // The frame's beam across under the cushions, front and back.
        let (inner, outer) = (arm_middles()[0], arm_middles()[3]);
        for z in [row.front() + 0.06, row.back - 0.08] {
            boxed(
                "AirlinerSeatLegs",
                DVec3::new(side * inner, FLOOR + PAN_HIGH - 0.16, z),
                DVec3::new(side * outer, FLOOR + PAN_HIGH - 0.1, z + 0.04),
                0.0,
            );
        }
    }
    pieces.extend(leans);
    pieces
}

/// A bin's section across, on `side` (X, Y).
fn bin_section(side: f64, z0: f64, z1: f64) -> Vec<(f64, f64)> {
    let wall = |y: f64| {
        (0..=8)
            .map(|k| wall_at(z0 + (z1 - z0) * k as f64 / 8.0, y))
            .fold(f64::INFINITY, f64::min)
            - 0.01
    };
    let (low, top) = (FLOOR + BIN_LOW, FLOOR + BIN_TOP);
    let outer_low = low - 0.08;
    [
        (BIN_IN, low),
        (wall(outer_low), outer_low),
        (wall(top), top),
        (BIN_IN - 0.03, top),
    ]
    .map(|(x, y)| (side * x, y))
    .to_vec()
}

/// Each bin: its side and where it runs along the body.
fn bins(cabin: &Cabin) -> Vec<(f64, f64, f64)> {
    let (from, to) = cabin.bins;
    let count = ((to - from) / BIN_LONG).ceil().max(1.0) as usize;
    let long = (to - from) / count as f64;
    let mut bins = Vec::new();
    for side in [-1.0, 1.0] {
        for k in 0..count {
            let z0 = from + k as f64 * long + 0.005;
            bins.push((side, z0, z0 + long - 0.01));
        }
    }
    bins
}

/// A solid of `section` (X, Y corners round, convex) from `z0` to `z1`,
/// its faces flat.
fn prism(section: &[(f64, f64)], z0: f64, z1: f64) -> Body {
    let mut body = Body::default();
    let middle = section
        .iter()
        .fold((0.0, 0.0), |m, p| (m.0 + p.0, m.1 + p.1));
    let middle = (
        middle.0 / section.len() as f64,
        middle.1 / section.len() as f64,
    );
    let push = |body: &mut Body, p: DVec3, n: DVec3| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([(p.x + p.y) as f32, p.z as f32]);
        body.positions.len() as u32 - 1
    };
    let n = section.len();
    for i in 0..n {
        let (a, b) = (section[i], section[(i + 1) % n]);
        let edge = DVec3::new(b.0 - a.0, b.1 - a.1, 0.0);
        let mut out = DVec3::new(edge.y, -edge.x, 0.0).normalize_or_zero();
        let mid = DVec3::new(
            (a.0 + b.0) / 2.0 - middle.0,
            (a.1 + b.1) / 2.0 - middle.1,
            0.0,
        );
        if out.dot(mid) < 0.0 {
            out = -out;
        }
        if out == DVec3::ZERO {
            continue;
        }
        let k = [
            push(&mut body, DVec3::new(a.0, a.1, z0), out),
            push(&mut body, DVec3::new(b.0, b.1, z0), out),
            push(&mut body, DVec3::new(b.0, b.1, z1), out),
            push(&mut body, DVec3::new(a.0, a.1, z1), out),
        ];
        body.indices.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
    for (z, out) in [(z0, -DVec3::Z), (z1, DVec3::Z)] {
        let c = push(&mut body, DVec3::new(middle.0, middle.1, z), out);
        let ring: Vec<u32> = section
            .iter()
            .map(|p| push(&mut body, DVec3::new(p.0, p.1, z), out))
            .collect();
        for i in 0..n {
            body.indices.extend([c, ring[i], ring[(i + 1) % n]]);
        }
    }
    wound_to_normals(body)
}

/// `body` (a sheet inside the body) facing in, towards the section's
/// middle, each triangle wound to match.
fn facing_in(mut body: Body) -> Body {
    for (p, n) in body.positions.iter().zip(body.normals.iter_mut()) {
        let (top, bottom, _) = fuselage_at(f64::from(p[2]));
        let out = DVec3::new(f64::from(p[0]), f64::from(p[1]) - (top + bottom) / 2.0, 0.0);
        if DVec3::from(n.map(f64::from)).dot(out) > 0.0 {
            *n = n.map(|c| -c);
        }
    }
    wound_to_normals(body)
}

/// The inside of the skin at `z`, `angle` round, brought in by `LINING`
/// and `more`.
fn lining_at(z: f64, angle: f64, more: f64) -> DVec3 {
    let (top, bottom, wide) = fuselage_at(z);
    let (x, y) = round_point(
        angle,
        wide - LINING - more,
        (top - bottom) / 2.0 - LINING - more,
    );
    DVec3::new(x, (top + bottom) / 2.0 + y, z)
}

/// The angle round at `z` where the lining is `y` high (on the right).
fn lining_angle(z: f64, y: f64) -> f64 {
    let (top, bottom, _) = fuselage_at(z);
    let tall = (top - bottom) / 2.0 - LINING;
    let s = ((y - (top + bottom) / 2.0) / tall).clamp(-1.0, 1.0);
    s.signum() * s.abs().powf(1.0 / super::airliner::ROUND_POWER).asin()
}

/// A sheet on the lining on `side`, `z0` to `z1` along and `y0` to `y1`
/// high, its corners rounded, `more` further in.
fn on_lining(side: f64, z0: f64, z1: f64, y0: f64, y1: f64, more: f64) -> Body {
    let (middle, half) = ((z0 + z1) / 2.0, (z1 - z0) / 2.0);
    facing_in(shapes::surface(8, 8, |u, v| {
        let (b, a) = (2.0 * u - 1.0, 2.0 * v - 1.0);
        let reach = (1.0 - b.abs().powi(4)).max(0.0).powf(0.25);
        let z = middle + half * a * reach;
        let y = (y0 + y1) / 2.0 + b * (y1 - y0) / 2.0;
        let angle = lining_angle(z, y);
        let angle = if side > 0.0 {
            angle
        } else {
            std::f64::consts::PI - angle
        };
        lining_at(z, angle, more)
    }))
}

/// A flat wall across the cabin at `z`, filling the lining's section
/// above the floor, facing along `facing` (±Z).
fn bulkhead(z: f64, facing: f64) -> Body {
    let floor = lining_angle(z, FLOOR);
    let pi = std::f64::consts::PI;
    let ring: Vec<DVec3> = (0..=32)
        .map(|k| {
            let angle = floor + (pi - 2.0 * floor) * k as f64 / 32.0;
            lining_at(z, angle, -0.02)
        })
        .collect();
    let mut body = Body::default();
    let n = DVec3::Z * facing;
    let centre = ring.iter().copied().sum::<DVec3>() / ring.len() as f64;
    for p in std::iter::once(centre).chain(ring.iter().copied()) {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([p.x as f32, p.y as f32]);
    }
    for k in 1..ring.len() as u32 {
        body.indices.extend([0, k, k + 1]);
    }
    wound_to_normals(body)
}

/// Every solid thing in the cabin as a box (metres), for the layout's
/// checks: the seats, the bins and the galleys and lavatories.
#[cfg(test)]
pub(super) fn solids(cabin: &Cabin) -> Vec<(&'static str, Solid)> {
    let mut solids: Vec<(&'static str, Solid)> = cabin
        .rows
        .iter()
        .flat_map(row_pieces)
        .map(|(name, _, solid)| (name, solid))
        .collect();
    for (side, z0, z1) in bins(cabin) {
        solids.push((
            "AirlinerBins",
            section_box(&bin_section(side, z0, z1), z0, z1),
        ));
    }
    for unit in &cabin.units {
        solids.push((
            "AirlinerUnits",
            section_box(&unit_section(unit), unit.z0, unit.z1),
        ));
        solids.extend(unit_fronts(unit));
    }
    solids
}

#[cfg(test)]
fn section_box(section: &[(f64, f64)], z0: f64, z1: f64) -> Solid {
    let (mut low, mut high) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for &(x, y) in section {
        low = low.min(DVec3::new(x, y, z0));
        high = high.max(DVec3::new(x, y, z1));
    }
    (low, high)
}

/// The door on a unit's front or side: its face's middle, the way it
/// faces, and how wide.
pub(super) fn unit_door(unit: &Unit) -> (DVec3, DVec3, f64) {
    let faces = DVec3::new(unit.faces[0], 0.0, unit.faces[1]);
    let middle_x = if unit.faces[0] != 0.0 {
        if unit.faces[0] > 0.0 {
            unit.x1
        } else {
            unit.x0
        }
    } else {
        // Its middle across where the wall is nearest, at its top.
        let wall = super::cabin::wall_within(unit.z0, unit.z1, FLOOR + 1.9) - 0.03;
        (unit.x0.max(-wall) + unit.x1.min(wall)) / 2.0
    };
    let middle_z = if unit.faces[1] != 0.0 {
        if unit.faces[1] > 0.0 {
            unit.z1
        } else {
            unit.z0
        }
    } else {
        (unit.z0 + unit.z1) / 2.0
    };
    let wide = if unit.faces[0] != 0.0 {
        (unit.z1 - unit.z0 - 0.2).min(0.62)
    } else {
        // Within its face where the wall is nearest, at its top.
        let wall = super::cabin::wall_within(unit.z0, unit.z1, FLOOR + 1.9) - 0.03;
        (unit.x1.min(wall) - unit.x0.max(-wall) - 0.04).min(0.62)
    };
    (DVec3::new(middle_x, FLOOR, middle_z), faces, wide)
}

/// What's on a unit's front: a lavatory's door, or a galley's carts
/// and its worktop's edge over them, each its part and box (metres),
/// standing out from the unit's face, within its width.
pub(super) fn unit_fronts(unit: &Unit) -> Vec<(&'static str, Solid)> {
    let (middle, faces, door_wide) = unit_door(unit);
    let across = DVec3::Y.cross(faces);
    let boxed = |from: f64, to: f64, low: f64, high: f64, out: f64| {
        let a = middle + across * from + DVec3::Y * low;
        let b = middle + across * to + DVec3::Y * high + faces * out;
        (a.min(b), a.max(b))
    };
    match unit.kind {
        Kind::Lavatory => vec![(
            "AirlinerUnitDoors",
            boxed(-door_wide / 2.0, door_wide / 2.0, 0.0, 1.9, 0.015),
        )],
        Kind::Galley => {
            // Its carts across its face, kept 10 cm in from both its
            // sides (where it meets the way to the cockpit, or the wall
            // at the worktop's height), at most 2.4 m.
            let wall = super::cabin::wall_within(unit.z0, unit.z1, FLOOR + WORKTOP + 0.03);
            let (lo, hi) = (unit.x0.max(-wall) + 0.1, unit.x1.min(wall) - 0.1);
            let (middle_x, half) = ((lo + hi) / 2.0, ((hi - lo) / 2.0).min(1.2));
            // Along `across` (±X) from the door's middle to the carts'.
            let shift = (middle_x - middle.x) * across.x;
            vec![
                (
                    "AirlinerGalleyCarts",
                    boxed(shift - half, shift + half, 0.04, WORKTOP - 0.04, 0.015),
                ),
                (
                    "AirlinerGalleyTops",
                    boxed(shift - half, shift + half, WORKTOP, WORKTOP + 0.03, 0.04),
                ),
            ]
        }
    }
}

/// What of the cabin is solid, as convex pieces' corners (metres): each
/// row's seats either side (from the aisle seat's armrest out, so a
/// person passes down the aisle above the armrests as people do) and
/// their backrests, the bins, and the galleys and lavatories with their
/// fronts.
pub(super) fn cabin_pieces() -> Vec<Vec<DVec3>> {
    let cabin = cabin();
    let corners = |(low, high): Solid| {
        (0..8)
            .map(|k| {
                DVec3::new(
                    if k & 1 == 0 { low.x } else { high.x },
                    if k & 2 == 0 { low.y } else { high.y },
                    if k & 4 == 0 { low.z } else { high.z },
                )
            })
            .collect::<Vec<_>>()
    };
    let mut pieces = Vec::new();
    let (inner, outer) = (AISLE + ARM, arm_middles()[3] + ARM / 2.0);
    for row in &cabin.rows {
        let lean = if row.upright {
            0.0
        } else {
            RECLINE_DEGREES.to_radians()
        };
        let top = FLOOR + PAN_HIGH + BACK_HIGH;
        let tilt = (BACK_HIGH - BACK_UPRIGHT) * lean.tan();
        for side in [-1.0, 1.0] {
            let (a, b) = (side * inner, side * outer);
            pieces.push(corners((
                DVec3::new(a.min(b), FLOOR, row.front()),
                DVec3::new(a.max(b), FLOOR + ARM_HIGH, row.hip()),
            )));
            pieces.push(corners((
                DVec3::new(a.min(b), FLOOR, row.hip()),
                DVec3::new(a.max(b), top, row.back + tilt),
            )));
        }
    }
    for (side, z0, z1) in bins(&cabin) {
        pieces.push(
            [z0, z1]
                .into_iter()
                .flat_map(|z| {
                    bin_section(side, z0, z1)
                        .into_iter()
                        .map(move |(x, y)| DVec3::new(x, y, z))
                })
                .collect(),
        );
    }
    for unit in &cabin.units {
        pieces.push(
            [unit.z0, unit.z1]
                .into_iter()
                .flat_map(|z| {
                    unit_section(unit)
                        .into_iter()
                        .map(move |(x, y)| DVec3::new(x, y, z))
                })
                .collect(),
        );
        for (_, solid) in unit_fronts(unit) {
            pieces.push(corners(solid));
        }
    }
    pieces
}

/// The cabin's parts, in units, added to `parts`.
/// With `door_open`, its wall leaves the open front door's opening on
/// the left.
pub(super) fn cabin_parts(parts: &mut Vec<Part>, door_open: bool) {
    let cabin = cabin();
    let mut add = |name: &'static str, body: Body, material: Material, color: Color3| {
        put(parts, Part::new(name, in_units(body), material, color));
    };
    // The floor and the runner down the aisle.
    let floor_rows = ((BACK_WALL - FRONT_WALL) / 0.3).ceil() as usize;
    add(
        "AirlinerCabinFloor",
        shapes::surface(floor_rows, 2, |u, v| {
            let z = FRONT_WALL + (BACK_WALL - FRONT_WALL) * u;
            let wall = wall_at(z, FLOOR + 0.005) + 0.01;
            DVec3::new(2.0 * wall * v - wall, FLOOR, z)
        }),
        Material::Fabric,
        CARPET,
    );
    let runner_to = cabin.units.last().map_or(BACK_WALL, |u| u.z0);
    add(
        "AirlinerCabinFloor",
        block(
            DVec3::new(-0.3, FLOOR, FRONT_WALL),
            DVec3::new(0.3, FLOOR + 0.004, runner_to),
            0.0,
        ),
        Material::Fabric,
        RUNNER,
    );
    // The walls and ceiling inside the skin, from the floor on the left
    // round over the top to the floor on the right.
    let pi = std::f64::consts::PI;
    let rows: Vec<f64> = (0..=floor_rows)
        .map(|k| FRONT_WALL + (BACK_WALL - FRONT_WALL) * k as f64 / floor_rows as f64)
        .collect();
    let (z0, z1) = if door_open {
        super::airliner_door::opening()
    } else {
        (BACK_WALL, BACK_WALL)
    };
    let mut walls = Body::default();
    for (from, to, round_door) in [
        (FRONT_WALL, z0, false),
        (z0, z1, true),
        (z1, BACK_WALL, false),
    ] {
        if to - from < 1e-6 {
            continue;
        }
        let along = super::airliner_door::rows_within(&rows, from, to);
        shapes::add(
            &mut walls,
            super::airliner_door::sheet_on_rows(&along, 48, |z, v| {
                let floor = lining_angle(z, FLOOR - 0.02);
                // On the left from the floor, or over the opening from
                // its top, round over the top to the floor on the right.
                let left = if round_door {
                    pi - lining_angle(z, super::airliner_door::TOP)
                } else {
                    pi - floor
                };
                lining_at(z, left - (left - floor) * v, 0.0)
            }),
        );
    }
    add(
        "AirlinerCabinWalls",
        facing_in(walls),
        Material::SmoothPlastic,
        LINING_WHITE,
    );
    add(
        "AirlinerCabinWalls",
        bulkhead(FRONT_WALL, 1.0),
        Material::SmoothPlastic,
        LINING_WHITE,
    );
    add(
        "AirlinerCabinWalls",
        bulkhead(BACK_WALL, -1.0),
        Material::SmoothPlastic,
        LINING_WHITE,
    );
    add(
        "AirlinerCockpitDoor",
        block(
            DVec3::new(-0.38, FLOOR, FRONT_WALL),
            DVec3::new(0.38, FLOOR + 1.95, FRONT_WALL + 0.03),
            0.01,
        ),
        Material::SmoothPlastic,
        COCKPIT_DOOR,
    );
    // A pane at each window not behind a galley or lavatory, and a panel
    // round each overwing exit's.
    let behind_unit = |z: f64| {
        cabin
            .units
            .iter()
            .any(|u| z > u.z0 - WINDOW_WIDE && z < u.z1 + WINDOW_WIDE)
    };
    let y = BODY_Y + WINDOW_Y;
    for side in [-1.0, 1.0] {
        for middle in window_middles() {
            if behind_unit(middle) {
                continue;
            }
            add(
                "AirlinerCabinWindows",
                on_lining(
                    side,
                    middle - WINDOW_WIDE / 2.0,
                    middle + WINDOW_WIDE / 2.0,
                    y - WINDOW_TALL / 2.0,
                    y + WINDOW_TALL / 2.0,
                    0.008,
                ),
                Material::SmoothPlastic,
                SKY,
            );
        }
        for middle in exit_middles() {
            add(
                "AirlinerCabinExits",
                on_lining(
                    side,
                    middle - EXIT_LONG / 2.0,
                    middle + EXIT_LONG / 2.0,
                    BODY_Y + EXIT_SILL,
                    BODY_Y + EXIT_TOP,
                    0.004,
                ),
                Material::SmoothPlastic,
                EXIT_PANEL,
            );
            // Its red pull bar at the top.
            let top = BODY_Y + EXIT_TOP - 0.1;
            let x = side * (wall_at(middle, top) - 0.03);
            add(
                "AirlinerCabinExitHandles",
                block(
                    DVec3::new(x - 0.02, top - 0.03, middle - 0.12),
                    DVec3::new(x + 0.02, top, middle + 0.12),
                    0.005,
                ),
                Material::SmoothPlastic,
                EXIT_RED,
            );
        }
    }
    // The seats.
    for row in &cabin.rows {
        for (name, body, _) in row_pieces(row) {
            let (material, color) = match name {
                "AirlinerSeats" => (Material::Fabric, FABRIC),
                "AirlinerSeatLegs" => (Material::Metal, LEGS),
                _ => (Material::SmoothPlastic, SHELL),
            };
            add(name, body, material, color);
        }
    }
    // The bins, a light strip along each's top, and the ceiling over the
    // aisle between them.
    for (side, z0, z1) in bins(&cabin) {
        add(
            "AirlinerBins",
            prism(&bin_section(side, z0, z1), z0, z1),
            Material::SmoothPlastic,
            BIN_WHITE,
        );
    }
    let (from, to) = cabin.bins;
    for side in [-1.0, 1.0] {
        let x = side * (BIN_IN - 0.05);
        add(
            "AirlinerCabinLights",
            block(
                DVec3::new(x - 0.03, FLOOR + BIN_TOP, from),
                DVec3::new(x + 0.03, FLOOR + BIN_TOP + 0.015, to),
                0.0,
            ),
            Material::Neon,
            LIGHT,
        );
    }
    let edge = BIN_IN - 0.03;
    add(
        "AirlinerCabinCeiling",
        shapes::surface(((to - from) / 0.5).ceil() as usize, 12, |u, v| {
            let x = edge - 2.0 * edge * v;
            let rise = 1.0 - (x / edge).powi(2);
            DVec3::new(
                x,
                FLOOR + BIN_TOP + 0.005 + (CEILING - BIN_TOP) * rise,
                from + (to - from) * u,
            )
        }),
        Material::SmoothPlastic,
        CEILING_WHITE,
    );
    // The galleys and lavatories, with a lavatory's door, and a galley's
    // carts under its worktop.
    for unit in &cabin.units {
        let section = unit_section(unit);
        let (material, color) = match unit.kind {
            Kind::Galley => (Material::Metal, STEEL),
            Kind::Lavatory => (Material::SmoothPlastic, LAVATORY),
        };
        add(
            "AirlinerCabinUnits",
            prism(&section, unit.z0, unit.z1),
            material,
            color,
        );
        for (name, (low, high)) in unit_fronts(unit) {
            let (material, color) = match name {
                "AirlinerUnitDoors" => (Material::SmoothPlastic, UNIT_DOOR),
                "AirlinerGalleyCarts" => (Material::SmoothPlastic, CARTS),
                _ => (Material::Metal, STEEL),
            };
            add(name, block(low, high, 0.005), material, color);
        }
    }
}
