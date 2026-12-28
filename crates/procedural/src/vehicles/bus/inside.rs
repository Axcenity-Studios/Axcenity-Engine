//! The city bus's inside, laid out from published sizes (seat sizes and
//! the knee test shared with the metro in [`crate::fittings`]): forward
//! doubles cantilevered from the walls with the floor open under them,
//! two wheelchair spaces behind the front wheels with fold-up seats along
//! the wall (the left one down, the right one folded), a five-seat bench
//! across the back, boxes over the wheels, the driver's seat, desk and
//! screen, a farebox, and a ceiling with light coves. Every bar is a
//! fitting: poles from the floor or a seat's back to the ceiling or the
//! overhead rails, handles on the aisle seats' backs.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

#[cfg(test)]
use super::back_z;
use super::{ARCH, FRONT_AXLE, FRONT_DOOR, REAR_AXLE, REAR_DOOR, front_z, half_width, well_inside};
use crate::fittings::{self, BACK_TOP, PITCH, PLACE, POLE, SeatRow, Steel, TUBE};
use crate::street_kit::shapes;
use crate::vehicles::{Look, Mesh};

/// The floor and the ceiling inside, metres up.
pub(super) const FLOOR: f64 = 0.35;
pub(super) const CEILING: f64 = 2.62;
/// The lining's depth inside the skin.
const LINING: f64 = 0.05;
/// The overhead rails, each side: how far out and how high.
const RAIL: (f64, f64) = (0.62, 2.2);
/// The ceiling's light strips, each side: how far out.
const LIGHT_X: f64 = 0.78;
/// Where the cove from the window tops up to the ceiling's edge starts and
/// meets it.
const COVE: ((f64, f64), (f64, f64)) = ((1.215, 2.45), (0.98, CEILING));
/// The top of the housings over the wheels, just over their wells' roofs.
const HOUSING_TOP: f64 = 1.18;
/// The wheelchair spaces along each side behind the front wheel.
const WHEELCHAIR: (f64, f64) = (-3.06, -1.62);
/// The forward rows' backs, front to back, each side, and the rear
/// bench's back.
const LEFT_ROWS: [f64; 5] = [-0.75, 0.06, 0.87, 1.68, 2.49];
const RIGHT_ROWS: [f64; 3] = [-0.8, 0.01, 0.82];
const REAR_ROWS: [f64; 1] = [4.95];
const BENCH: f64 = 4.95 + PITCH;

/// The inside wall's distance from the middle at height `y`.
pub(super) fn wall(y: f64) -> f64 {
    half_width(y) - LINING
}

/// A box the inside fills (low, high), for the checks.
pub(super) type Solid = (DVec3, DVec3);

/// The inside made: what's drawn, the bars, the boxes bars and knees must
/// clear, and each sitter's hip and knee.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Inside {
    pub mesh: Mesh,
    pub steel: Steel,
    pub solids: Vec<Solid>,
    /// Each place's knee, with the index of its own seat's first and
    /// past-last solid.
    pub knees: Vec<(DVec3, (usize, usize))>,
    pub hips: Vec<DVec3>,
}

/// A body drawn in units back to metres, as the vehicle's meshes are.
fn metres(mut body: Body) -> Body {
    for p in &mut body.positions {
        *p = p.map(|c| c * 0.35);
    }
    body
}

/// A box from `low` to `high` (metres), drawn in `look` and kept solid.
fn block(mesh: &mut Mesh, solids: &mut Vec<Solid>, look: Look, low: DVec3, high: DVec3) {
    mesh.add(
        look,
        metres(shapes::block(low / 0.35, high / 0.35, 0.02 / 0.35, false)),
    );
    solids.push((low, high));
}

/// A flat quad through four corners (metres), facing the way
/// (b - a) × (d - a) points.
fn quad(a: DVec3, b: DVec3, c: DVec3, d: DVec3) -> Body {
    let mut body = Body::default();
    let n = (b - a).cross(d - a).normalize_or_zero();
    for p in [a, b, c, d] {
        super::shell::push(&mut body, p, n, super::shell::uv(p, n));
    }
    body.indices.extend([0, 1, 2, 0, 2, 3]);
    body
}

pub(super) fn inside() -> Inside {
    let mut mesh = Mesh::default();
    let mut steel = Steel::default();
    let mut solids: Vec<Solid> = Vec::new();
    let mut knees = Vec::new();
    let mut hips = Vec::new();
    let mut add_seats = |mesh: &mut Mesh, solids: &mut Vec<Solid>, row: SeatRow| {
        let made = fittings::seats(&row);
        mesh.add(Look::Upholstery, metres(made.cushions));
        mesh.add(Look::InteriorPlastic, metres(made.shells));
        let first = solids.len();
        solids.extend(&made.solids);
        let own = (first, solids.len());
        knees.extend(made.knees.iter().map(|k| (*k, own)));
        hips.extend(&made.hips);
        made.tops
    };
    let seat_wall = wall(0.8) - 0.02;
    for side in [-1.0, 1.0] {
        let rows: &[f64] = if side < 0.0 { &LEFT_ROWS } else { &RIGHT_ROWS };
        // Forward doubles against the wall, the aisle between.
        for (k, &z) in rows.iter().chain(&REAR_ROWS).enumerate() {
            let row = SeatRow {
                back: DVec3::new(side * (seat_wall - PLACE), FLOOR, z),
                facing: -DVec3::Z,
                places: 2,
                width: PLACE,
                folded: false,
            };
            let tops = add_seats(&mut mesh, &mut solids, row);
            // The aisle end of the back: on every other row a pole up to
            // the rail, on the rest a handle.
            let aisle = if side < 0.0 { tops[1] } else { tops[0] };
            if k % 2 == 0 {
                let rail = DVec3::new(side * RAIL.0, RAIL.1, aisle.z);
                steel.bent(
                    &[aisle, DVec3::new(aisle.x, RAIL.1 - 0.25, aisle.z), rail],
                    POLE,
                    0.12,
                );
                steel.socket(aisle, -DVec3::Y, POLE);
                steel.tee(rail, DVec3::Z, POLE);
            } else {
                let (a, b) = (aisle, aisle + DVec3::X * side * 0.16);
                steel.handle(&[a, a + DVec3::Y * 0.1, b + DVec3::Y * 0.1, b], 0.035);
                steel.socket(a, -DVec3::Y, TUBE);
                steel.socket(b, -DVec3::Y, TUBE);
            }
        }
        // The wheelchair space: fold-up seats along the wall facing the
        // aisle (down on the left, folded on the right), a blue mat, and
        // behind it a screen with a pole at its aisle end and a grab bar
        // along its top to the wall.
        let (from, to) = WHEELCHAIR;
        add_seats(
            &mut mesh,
            &mut solids,
            SeatRow {
                back: DVec3::new(
                    side * (wall(FLOOR + BACK_TOP) - 0.17),
                    FLOOR,
                    (from + to) / 2.0,
                ),
                facing: DVec3::X * -side,
                places: 3,
                width: PLACE,
                folded: side > 0.0,
            },
        );
        let (mat_in, mat_out) = (wall(0.4) - 0.76, wall(0.4));
        let (x0, x1) = (side * mat_in, side * mat_out);
        mesh.add(
            Look::WheelchairMat,
            quad(
                DVec3::new(x0.min(x1), FLOOR + 0.004, to - 0.04),
                DVec3::new(x0.max(x1), FLOOR + 0.004, to - 0.04),
                DVec3::new(x0.max(x1), FLOOR + 0.004, to - 1.26),
                DVec3::new(x0.min(x1), FLOOR + 0.004, to - 1.26),
            ),
        );
        let screen_z = to + 0.04;
        let screen_x = 0.42;
        block(
            &mut mesh,
            &mut solids,
            Look::InteriorPlastic,
            DVec3::new(
                (side * screen_x).min(side * wall(1.0)),
                FLOOR + 0.3,
                screen_z - 0.01,
            ),
            DVec3::new(
                (side * screen_x).max(side * wall(1.0)),
                1.28,
                screen_z + 0.01,
            ),
        );
        let pole_x = side * (screen_x - 0.03);
        floor_to_ceiling(&mut steel, DVec3::new(pole_x, FLOOR, screen_z));
        let bar_y = 1.32;
        let bar_end = DVec3::new(side * wall(bar_y), bar_y, screen_z);
        steel.bar(&[DVec3::new(pole_x, bar_y, screen_z), bar_end], TUBE);
        steel.tee(DVec3::new(pole_x, bar_y, screen_z), DVec3::Y, TUBE);
        steel.flange(bar_end, DVec3::X * -side, TUBE);
        // A pole at the front of the space too.
        floor_to_ceiling(&mut steel, DVec3::new(side * 0.45, FLOOR, from - 0.05));
        // The housings over the wheels: an inner wall, a top and two
        // ends round the well (open to it, so the tyre shows in its arch).
        for axle in [FRONT_AXLE, REAR_AXLE] {
            housing(&mut mesh, &mut solids, side, axle);
        }
        // The overhead rail: along the ceiling but over the wheelchair
        // space, its ends bent up into the ceiling, hung from it between.
        for (from, to) in [(-4.3, WHEELCHAIR.0 + 0.1), (WHEELCHAIR.1 - 0.05, 5.45)] {
            let x = side * RAIL.0;
            let (top, low) = (CEILING, RAIL.1);
            steel.bent(
                &[
                    DVec3::new(x, top, from),
                    DVec3::new(x, low, from + 0.25),
                    DVec3::new(x, low, to - 0.25),
                    DVec3::new(x, top, to),
                ],
                POLE,
                0.15,
            );
            steel.flange(DVec3::new(x, top, from), -DVec3::Y, POLE);
            steel.flange(DVec3::new(x, top, to), -DVec3::Y, POLE);
            let hangers = ((to - from) / 1.8).floor() as usize;
            for k in 1..hangers {
                let z = from + (to - from) * k as f64 / hangers as f64;
                steel.bar(&[DVec3::new(x, top, z), DVec3::new(x, low, z)], TUBE);
                steel.flange(DVec3::new(x, top, z), -DVec3::Y, TUBE);
                steel.tee(DVec3::new(x, low, z), DVec3::Z, TUBE);
            }
        }
        // The ceiling's light strip and the cove up to it.
        let (lz0, lz1) = (-4.6, 5.5);
        let lx = side * LIGHT_X;
        block(
            &mut mesh,
            &mut solids,
            Look::RunningLamp,
            DVec3::new(lx - 0.05, CEILING - 0.025, lz0),
            DVec3::new(lx + 0.05, CEILING, lz1),
        );
        let ((cx0, cy0), (cx1, cy1)) = COVE;
        let cove = quad(
            DVec3::new(side * cx0, cy0, -5.6),
            DVec3::new(side * cx0, cy0, 5.7),
            DVec3::new(side * cx1, cy1, 5.7),
            DVec3::new(side * cx1, cy1, -5.6),
        );
        // Facing in and down, whichever side.
        let mut cove = cove;
        if cove.normals[0][0] * -side as f32 - cove.normals[0][1] < 0.0 {
            super::super::wheel::flip(&mut cove);
        }
        mesh.add(Look::InteriorPlastic, cove);
    }
    // The bench across the back.
    add_seats(
        &mut mesh,
        &mut solids,
        SeatRow {
            back: DVec3::new(0.0, FLOOR, BENCH),
            facing: -DVec3::Z,
            places: 5,
            width: PLACE,
            folded: false,
        },
    );
    // The ceiling between the coves.
    let x = COVE.1.0;
    mesh.add(
        Look::Headliner,
        quad(
            DVec3::new(-x, CEILING, -5.95),
            DVec3::new(-x, CEILING, 5.98),
            DVec3::new(x, CEILING, 5.98),
            DVec3::new(x, CEILING, -5.95),
        ),
    );
    // Poles at the doors: at the front doorway's back edge, and either side of the
    // rear doorway.
    floor_to_ceiling(&mut steel, DVec3::new(0.7, FLOOR, FRONT_DOOR.1 - 0.02));
    // and screens there: behind the seats before it, in front of the
    // wheel box after it, each with its pole at the aisle end.
    for z in [REAR_DOOR.0 - 0.01, REAR_DOOR.1 + 0.1] {
        floor_to_ceiling(&mut steel, DVec3::new(0.9, FLOOR, z));
        block(
            &mut mesh,
            &mut solids,
            Look::Glass,
            DVec3::new(0.93, FLOOR + 0.1, z - 0.008),
            DVec3::new(wall(1.0), 1.4, z + 0.008),
        );
    }
    // The driver's corner: the seat on its pedestal, the desk ahead, a
    // screen behind with a pole at its end, and the farebox by the door.
    let driver = DVec3::new(-0.72, 1.12, -4.95);
    block(
        &mut mesh,
        &mut solids,
        Look::BlackPlastic,
        DVec3::new(driver.x - 0.13, FLOOR, driver.z - 0.1),
        DVec3::new(driver.x + 0.13, driver.y - 0.16, driver.z + 0.12),
    );
    block(
        &mut mesh,
        &mut solids,
        Look::Upholstery,
        DVec3::new(driver.x - 0.25, driver.y - 0.16, driver.z - 0.3),
        DVec3::new(driver.x + 0.25, driver.y - 0.06, driver.z + 0.18),
    );
    block(
        &mut mesh,
        &mut solids,
        Look::Upholstery,
        DVec3::new(driver.x - 0.25, driver.y - 0.06, driver.z + 0.18),
        DVec3::new(driver.x + 0.25, driver.y + 0.62, driver.z + 0.27),
    );
    block(
        &mut mesh,
        &mut solids,
        Look::DashSoft,
        DVec3::new(-1.2, FLOOR, front_z(1.0) + LINING),
        DVec3::new(-0.2, 1.3, -5.62),
    );
    let screen_z = -4.5;
    block(
        &mut mesh,
        &mut solids,
        Look::InteriorPlastic,
        DVec3::new(-wall(1.0), FLOOR, screen_z - 0.01),
        DVec3::new(-0.42, 1.05, screen_z + 0.01),
    );
    block(
        &mut mesh,
        &mut solids,
        Look::Glass,
        DVec3::new(-wall(1.5), 1.05, screen_z - 0.006),
        DVec3::new(-0.42, 1.9, screen_z + 0.006),
    );
    floor_to_ceiling(&mut steel, DVec3::new(-0.39, FLOOR, screen_z));
    block(
        &mut mesh,
        &mut solids,
        Look::BlackPlastic,
        DVec3::new(-0.15, FLOOR, -5.45),
        DVec3::new(0.15, 1.22, -5.2),
    );
    let (bars, handles) = steel.draw();
    let mut drawn = metres(bars);
    shapes::add(&mut drawn, metres(handles));
    shapes::add(&mut drawn, metres(steel.fittings.clone()));
    mesh.add(Look::WheelSteel, drawn);
    Inside {
        mesh,
        steel,
        solids,
        knees,
        hips,
    }
}

/// The housing over the `side` wheel on `axle`, seen from the inside: its
/// inner wall, top and ends, each facing out of it, kept as one solid.
fn housing(mesh: &mut Mesh, solids: &mut Vec<Solid>, side: f64, axle: f64) {
    let (x0, x1) = (side * (well_inside(axle) - 0.02), side * wall(HOUSING_TOP));
    let (y0, y1) = (FLOOR - 0.02, HOUSING_TOP);
    let (z0, z1) = (axle - ARCH - 0.03, axle + ARCH + 0.03);
    let p = DVec3::new;
    let faces = [
        (
            [p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0)],
            DVec3::X * -side,
        ),
        (
            [p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0)],
            DVec3::Y,
        ),
        (
            [p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0)],
            -DVec3::Z,
        ),
        (
            [p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)],
            DVec3::Z,
        ),
    ];
    for ([a, b, c, d], out) in faces {
        let mut face = quad(a, b, c, d);
        if DVec3::new(
            face.normals[0][0].into(),
            face.normals[0][1].into(),
            face.normals[0][2].into(),
        )
        .dot(out)
            < 0.0
        {
            super::super::wheel::flip(&mut face);
        }
        mesh.add(Look::InteriorPlastic, face);
    }
    let (low, high) = (p(x0.min(x1), y0, z0), p(x0.max(x1), y1, z1));
    solids.push((low, high));
}

/// A pole from a flange on the floor at `foot` to a flange on the ceiling.
fn floor_to_ceiling(steel: &mut Steel, foot: DVec3) {
    let top = DVec3::new(foot.x, CEILING, foot.z);
    steel.bar(&[foot, top], POLE);
    steel.flange(foot, DVec3::Y, POLE);
    steel.flange(top, -DVec3::Y, POLE);
}

/// Whether a bar of radius `r` at `p` is inside the bus's room.
#[cfg(test)]
pub(super) fn in_room(p: DVec3, r: f64) -> bool {
    let tol = 1e-6;
    p.y - r >= FLOOR - tol
        && p.y + r <= CEILING + tol
        && p.x.abs() + r <= wall(p.y) + tol
        && p.z - r >= front_z(p.y) + LINING - tol
        && p.z + r <= back_z(p.y) - LINING + tol
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fittings::{KNEE_CLEAR, boxed, check};

    #[test]
    fn no_bar_runs_through_a_seat_a_light_or_the_shell_and_every_end_is_fixed() {
        let inside = inside();
        let solids: Vec<Box<dyn Fn(DVec3) -> f64>> = inside
            .solids
            .iter()
            .map(|&(low, high)| Box::new(boxed(low, high)) as Box<dyn Fn(DVec3) -> f64>)
            .collect();
        let refs: Vec<&dyn Fn(DVec3) -> f64> = solids.iter().map(|b| b.as_ref()).collect();
        let problems = check(&inside.steel, &refs, &in_room);
        let mut seen: Vec<String> = Vec::new();
        for p in &problems {
            let key = format!("{p:?}");
            let kind = |k: &str| {
                k.split(" at:").next().unwrap_or("").to_owned()
                    + k.split("solid:").nth(1).unwrap_or("")
            };
            if !seen.iter().any(|s| kind(s) == kind(&key)) {
                seen.push(key);
            }
        }
        assert!(
            problems.is_empty(),
            "{} problems: {seen:#?}",
            problems.len()
        );
    }

    #[test]
    fn every_seat_screen_and_box_is_inside_the_walls() {
        for &(low, high) in &inside().solids {
            for k in 0..8 {
                let pick = |bit: usize, l: f64, h: f64| if k & bit == 0 { l } else { h };
                let p = DVec3::new(
                    pick(1, low.x, high.x),
                    pick(2, low.y, high.y),
                    pick(4, low.z, high.z),
                );
                assert!(
                    in_room(p, -0.03),
                    "a corner out of the room at {p:?} ({low:?}..{high:?})"
                );
            }
        }
    }

    #[test]
    fn every_sitters_knee_clears_what_is_in_front_and_their_feet_have_floor() {
        let inside = inside();
        assert!(inside.knees.len() >= 28, "{} places", inside.knees.len());
        for &(knee, (own_from, own_to)) in &inside.knees {
            let others: Vec<Solid> = inside
                .solids
                .iter()
                .enumerate()
                .filter(|(k, _)| *k < own_from || *k >= own_to)
                .map(|(_, s)| *s)
                .collect();
            assert!(
                fittings::knee_clear(knee, &others),
                "a knee at {knee:?} is less than {KNEE_CLEAR} m from something ahead"
            );
            // The foot below and a little ahead of the knee, on the floor.
            let foot = DVec3::new(knee.x, FLOOR + 0.06, knee.z);
            assert!(
                others
                    .iter()
                    .all(|&(low, high)| boxed(low, high)(foot) >= 0.04),
                "no floor for the feet at {foot:?}"
            );
            assert!(in_room(knee, 0.06), "a knee out of the room at {knee:?}");
        }
        // Each sitter's hip over its cushion, in the room.
        assert_eq!(inside.hips.len(), inside.knees.len());
        assert!(
            inside
                .hips
                .iter()
                .all(|h| in_room(*h, 0.1) && h.y > FLOOR + 0.45)
        );
    }
}
