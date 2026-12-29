//! The city bus's inside, laid out from published sizes (seat sizes and
//! the knee test shared with the metro in [`crate::fittings`]): forward
//! doubles cantilevered from the walls with the floor open under them,
//! two wheelchair spaces behind the front wheels with fold-up seats along
//! the wall (the left one down, the right one folded), two steps behind
//! the rear door up to a raised floor over the rear axle, a pair facing
//! in over each rear wheel, a five-seat bench across the back, housings
//! over the wheels, the driver's seat, desk and screen, a farebox, and a
//! ceiling with sloping side panels and light strips that steps up over
//! the raised floor. Every bar is a fitting: poles from the floor or a
//! seat's back to the ceiling or the overhead rails, handles on the aisle
//! seats' backs, and straps hang from the rails.

mod cockpit;

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{
    ARCH, FRONT_AXLE, FRONT_DOOR, REAR_AXLE, REAR_DOOR, back_z, front_z, half_width, well_inside,
};
use crate::fittings::{self, BACK_TOP, PITCH, PLACE, POLE, SEAT_HEIGHT, SeatRow, Steel, TUBE};
use crate::street_kit::shapes;
use crate::vehicles::{Look, Mesh};

/// The floor inside, metres up: low from the front to the steps behind
/// the rear door, then two steps up (their risers this far back) to the
/// raised floor over the rear axle and the engine.
pub(super) const FLOOR: f64 = 0.35;
const STEPS: [f64; 2] = [2.45, 2.73];
const RISE: f64 = 0.19;
const RAISED: f64 = FLOOR + 2.0 * RISE;
/// The ceiling's middle over the low floor and over the raised floor,
/// and where it slopes up from one to the other.
pub(super) const CEILING: f64 = 2.33;
const CEILING_REAR: f64 = 2.62;
const CEILING_STEP: (f64, f64) = (2.35, 2.70);
/// The ceiling's side panels: how far out from the middle they start,
/// and how far they slope down to the window tops.
const PANEL: (f64, f64) = (0.86, 0.16);
/// The lining's depth inside the skin.
const LINING: f64 = 0.05;
/// The overhead rails, each side: how far out, and how far under the
/// ceiling (over the low floor; over the raised floor they are higher).
const RAIL: (f64, f64) = (0.62, 0.13);
/// The ceiling's light strips, each side: how far out.
const LIGHT_X: f64 = 0.78;
/// The top of the housings over the wheels, just over their wells' roofs.
const HOUSING_TOP: f64 = 1.18;
/// The wheelchair spaces along each side behind the front wheel.
const WHEELCHAIR: (f64, f64) = (-3.06, -1.62);
/// The forward rows' backs, front to back, each side, and the rear
/// bench's back.
const LEFT_ROWS: [f64; 4] = [-0.75, 0.06, 0.87, 1.68];
const RIGHT_ROWS: [f64; 3] = [-0.8, 0.01, 0.82];
const REAR_ROWS: [f64; 1] = [4.95];
const BENCH: f64 = 4.95 + PITCH;
/// How far a strap hangs below its rail.
const STRAP_LONG: f64 = 0.4;
/// Where straps hang from the overhead rails, along the bus.
const STRAPS: [f64; 15] = [
    -4.05, -3.65, -3.3, -1.4, -1.05, -0.35, 0.45, 1.15, 1.45, 1.75, 2.05, 3.0, 3.6, 4.3, 5.0,
];

/// The floor's height at `z` along the bus.
pub(super) fn floor_at(z: f64) -> f64 {
    if z < STEPS[0] {
        FLOOR
    } else if z < STEPS[1] {
        FLOOR + RISE
    } else {
        RAISED
    }
}

/// The ceiling's middle at `z`.
fn ceiling_middle(z: f64) -> f64 {
    let t = ((z - CEILING_STEP.0) / (CEILING_STEP.1 - CEILING_STEP.0)).clamp(0.0, 1.0);
    CEILING + (CEILING_REAR - CEILING) * t
}

/// Where a side panel meets the wall (out, height) at `z`.
fn panel_foot(z: f64) -> (f64, f64) {
    let y = ceiling_middle(z) - PANEL.1;
    (wall(y) + 0.005, y)
}

/// The ceiling's height over (`x`, `z`): flat in the middle, the side
/// panels sloping down to the walls.
pub(super) fn ceiling_at(x: f64, z: f64) -> f64 {
    let (out, _) = panel_foot(z);
    let t = ((x.abs() - PANEL.0) / (out - PANEL.0)).clamp(0.0, 1.0);
    ceiling_middle(z) - PANEL.1 * t * t
}

/// A point on the `side` panel `t` of the way out from the ceiling's
/// edge to the wall, at `z`.
fn on_panel(side: f64, t: f64, z: f64) -> DVec3 {
    let (out, _) = panel_foot(z);
    DVec3::new(
        side * (PANEL.0 + (out - PANEL.0) * t),
        ceiling_middle(z) - PANEL.1 * t * t,
        z,
    )
}

/// How finely the side panels' curve is drawn.
const PANEL_FACETS: usize = 6;

/// The overhead rails' height at `z`.
fn rail_y(z: f64) -> f64 {
    ceiling_at(RAIL.0, z) - RAIL.1 - if z > STEPS[0] { 0.03 } else { 0.0 }
}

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
        mesh.add(Look::SeatInsert, metres(made.cushions));
        mesh.add(Look::SeatShell, metres(made.shells));
        let first = solids.len();
        solids.extend(&made.solids);
        let own = (first, solids.len());
        knees.extend(made.knees.iter().map(|k| (*k, own)));
        hips.extend(&made.hips);
        made.tops
    };
    let seat_wall = wall(0.8) - 0.02;
    for side in [-1.0, 1.0] {
        let mut poles_up: Vec<f64> = Vec::new();
        let rows: &[f64] = if side < 0.0 { &LEFT_ROWS } else { &RIGHT_ROWS };
        // Forward doubles against the wall, the aisle between.
        for (k, &z) in rows.iter().chain(&REAR_ROWS).enumerate() {
            let row = SeatRow {
                back: DVec3::new(side * (seat_wall - PLACE), floor_at(z), z),
                facing: -DVec3::Z,
                places: 2,
                width: PLACE,
                folded: false,
            };
            let tops = add_seats(&mut mesh, &mut solids, row);
            bracket(&mut mesh, side, row.back, seat_wall);
            // The aisle end of the back: on every other row a pole up to
            // the rail, on the rest a handle.
            let aisle = if side < 0.0 { tops[1] } else { tops[0] };
            if k % 2 == 0 {
                let rail = DVec3::new(side * RAIL.0, rail_y(aisle.z), aisle.z);
                steel.bent(
                    &[aisle, DVec3::new(aisle.x, rail.y - 0.25, aisle.z), rail],
                    POLE,
                    0.12,
                );
                steel.socket(aisle, -DVec3::Y, POLE);
                steel.tee(rail, DVec3::Z, POLE);
                poles_up.push(aisle.z);
            } else {
                let row = fittings::Seats {
                    tops: tops.clone(),
                    ..Default::default()
                };
                fittings::pair_handle(&row, if side < 0.0 { 0 } else { 1 }, &mut steel);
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
            Look::Lining,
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
            housing(&mut mesh, &mut solids, &mut steel, side, axle);
        }
        // Over each rear wheel, a pair facing in, sitting on the
        // housing, feet on the raised floor.
        let on_housing = HOUSING_TOP - (SEAT_HEIGHT - 0.085);
        add_seats(
            &mut mesh,
            &mut solids,
            SeatRow {
                back: DVec3::new(
                    side * (wall(on_housing + BACK_TOP) - 0.17),
                    on_housing,
                    REAR_AXLE,
                ),
                facing: DVec3::X * -side,
                places: 2,
                width: PLACE,
                folded: false,
            },
        );
        // The overhead rail: along the ceiling but over the wheelchair
        // space and the steps, its ends bent up into the ceiling, hung
        // from it between.
        let x = side * RAIL.0;
        for (from, to) in [
            (-4.3, WHEELCHAIR.0 + 0.1),
            (WHEELCHAIR.1 - 0.05, STEPS[0] - 0.15),
            (STEPS[1] + 0.07, 5.45),
        ] {
            let low = rail_y(to);
            let (top0, top1) = (ceiling_at(x, from), ceiling_at(x, to));
            steel.bent(
                &[
                    DVec3::new(x, top0, from),
                    DVec3::new(x, low, from + 0.25),
                    DVec3::new(x, low, to - 0.25),
                    DVec3::new(x, top1, to),
                ],
                POLE,
                0.15,
            );
            steel.flange(DVec3::new(x, top0, from), -DVec3::Y, POLE);
            steel.flange(DVec3::new(x, top1, to), -DVec3::Y, POLE);
            let hangers = ((to - from) / 1.8).floor() as usize;
            let mut taken: Vec<f64> = Vec::new();
            for k in 1..hangers {
                let z = from + (to - from) * k as f64 / hangers as f64;
                let top = ceiling_at(x, z);
                steel.bar(&[DVec3::new(x, top, z), DVec3::new(x, low, z)], TUBE);
                steel.flange(DVec3::new(x, top, z), -DVec3::Y, TUBE);
                steel.tee(DVec3::new(x, low, z), DVec3::Z, TUBE);
                taken.push(z);
            }
            // Straps: most by the doors and the wheelchair spaces, a few
            // between, clear of the rail's hangers and poles.
            for &z in &STRAPS {
                let clear = taken.iter().chain(&poles_up).all(|t| (t - z).abs() > 0.1);
                if z > from + 0.3 && z < to - 0.3 && clear {
                    strap(&mut mesh, DVec3::new(x, low, z));
                }
            }
        }
    }
    // The bench across the back.
    add_seats(
        &mut mesh,
        &mut solids,
        SeatRow {
            back: DVec3::new(0.0, floor_at(BENCH), BENCH),
            facing: -DVec3::Z,
            places: 5,
            width: PLACE,
            folded: false,
        },
    );
    // The bench stands on a plinth over the engine.
    mesh.add(
        Look::Lining,
        metres(shapes::bevel_box(
            DVec3::new(0.0, RAISED + 0.16, BENCH - 0.09) / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [1.08 / 0.35, 0.16 / 0.35, 0.27 / 0.35],
            0.03 / 0.35,
            false,
        )),
    );
    ceiling(&mut mesh, &mut solids);
    steps(&mut mesh);
    // Poles at the doors: at the front doorway's back edge, and either side of the
    // rear doorway.
    floor_to_ceiling(&mut steel, DVec3::new(0.7, FLOOR, FRONT_DOOR.1 - 0.02));
    // and screens there: behind the seats before it, in front of the
    // wheel box after it, each with its pole at the aisle end.
    // A pole each side at the top of the steps, and one by the bottom on
    // the left.
    for side in [-1.0, 1.0] {
        floor_to_ceiling(&mut steel, DVec3::new(side * 0.5, RAISED, STEPS[1] + 0.05));
    }
    floor_to_ceiling(&mut steel, DVec3::new(-0.5, FLOOR, STEPS[0] - 0.07));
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
        Look::SeatInsert,
        DVec3::new(driver.x - 0.25, driver.y - 0.16, driver.z - 0.3),
        DVec3::new(driver.x + 0.25, driver.y - 0.06, driver.z + 0.18),
    );
    block(
        &mut mesh,
        &mut solids,
        Look::SeatInsert,
        DVec3::new(driver.x - 0.25, driver.y - 0.06, driver.z + 0.18),
        DVec3::new(driver.x + 0.25, driver.y + 0.62, driver.z + 0.27),
    );
    cockpit::cockpit(&mut mesh, &mut solids);
    let screen_z = -4.5;
    block(
        &mut mesh,
        &mut solids,
        Look::Lining,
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
    let (bars, handles) = steel.draw();
    let mut drawn = metres(bars);
    shapes::add(&mut drawn, metres(handles));
    shapes::add(&mut drawn, metres(steel.fittings.clone()));
    mesh.add(Look::BrushedSteel, drawn);
    Inside {
        mesh,
        steel,
        solids,
        knees,
        hips,
    }
}

/// The bracket holding a row of seats off the `side` wall under its
/// pan, the floor left clear: a plate on the wall, an arm out under the
/// pan and a strut up to it.
fn bracket(mesh: &mut Mesh, side: f64, back: DVec3, seat_wall: f64) {
    let p = DVec3::new;
    let floor = back.y;
    let z = back.z - (fittings::SEAT_DEPTH / 2.0 + 0.02);
    let arm = (floor + SEAT_HEIGHT - 0.155, floor + SEAT_HEIGHT - 0.115);
    let (wall_x, aisle_x) = (wall(arm.0) - 0.002, seat_wall - 2.0 * PLACE + 0.08);
    let box_at = |mesh: &mut Mesh, a: DVec3, b: DVec3| {
        mesh.add(
            Look::BlackPlastic,
            metres(shapes::block(
                a.min(b) / 0.35,
                a.max(b) / 0.35,
                0.004 / 0.35,
                false,
            )),
        );
    };
    box_at(
        mesh,
        p(side * wall_x, arm.0, z - 0.02),
        p(side * aisle_x, arm.1, z + 0.02),
    );
    box_at(
        mesh,
        p(side * (wall(floor + 0.1) - 0.012), floor + 0.06, z - 0.05),
        p(side * wall(floor + 0.1), arm.1, z + 0.05),
    );
    let strut = [
        p(side * (wall(floor + 0.1) - 0.02), floor + 0.1, z),
        p(side * (wall_x - 0.4), arm.0, z),
    ];
    let strut: Vec<DVec3> = strut.iter().map(|q| *q / 0.35).collect();
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::tube(&strut, 0.014 / 0.35, 8)),
    );
}

/// A quad drawn facing `out`, whichever way its corners run.
fn facing(a: DVec3, b: DVec3, c: DVec3, d: DVec3, out: DVec3) -> Body {
    let mut face = quad(a, b, c, d);
    let n = face.normals[0];
    if DVec3::new(n[0].into(), n[1].into(), n[2].into()).dot(out) < 0.0 {
        super::super::wheel::flip(&mut face);
    }
    face
}

/// The ceiling: its flat middle, the side panels curving down to the
/// window tops, both stepping up over the raised floor, each with a dark
/// back (seen from outside through the glass), steel strips over the
/// joints between its sections; the light strips; along each side panel
/// an air grille by the ceiling and framed notices.
fn ceiling(mesh: &mut Mesh, solids: &mut Vec<Solid>) {
    let p = DVec3::new;
    let front = front_z(CEILING) + LINING;
    let back = back_z(CEILING_REAR) - LINING;
    let add = |mesh: &mut Mesh, a: DVec3, b: DVec3, c: DVec3, d: DVec3| {
        mesh.add(Look::Lining, facing(a, b, c, d, -DVec3::Y));
        let up = DVec3::Y * 0.01;
        mesh.add(
            Look::BlackPlastic,
            facing(a + up, b + up, c + up, d + up, DVec3::Y),
        );
    };
    let ts: Vec<f64> = (0..=PANEL_FACETS)
        .map(|k| k as f64 / PANEL_FACETS as f64)
        .collect();
    for (z0, z1) in [
        (front, CEILING_STEP.0),
        (CEILING_STEP.0, CEILING_STEP.1),
        (CEILING_STEP.1, back),
    ] {
        let (y0, y1) = (ceiling_middle(z0), ceiling_middle(z1));
        add(
            mesh,
            p(-PANEL.0, y0, z0),
            p(PANEL.0, y0, z0),
            p(PANEL.0, y1, z1),
            p(-PANEL.0, y1, z1),
        );
        // The side panels stop short of the rounded corners.
        let (s0, s1) = (
            z0.max(super::FRONT_CORNER_END),
            z1.min(super::BACK_CORNER_START),
        );
        for side in [-1.0, 1.0] {
            for t in ts.windows(2) {
                add(
                    mesh,
                    on_panel(side, t[0], s0),
                    on_panel(side, t[1], s0),
                    on_panel(side, t[1], s1),
                    on_panel(side, t[0], s1),
                );
            }
        }
    }
    // The corners ahead of and behind the side panels, round the walls'
    // quarter rounds in plan.
    for (end, sign) in [
        (super::FRONT_CORNER_END, 1.0),
        (super::BACK_CORNER_START, -1.0),
    ] {
        let (_, f) = panel_foot(end);
        let m = ceiling_middle(end);
        let face = if sign > 0.0 { front_z(f) } else { back_z(f) };
        let r = (end - face).abs();
        let centre = half_width(f) - r;
        let arc = |a: f64| {
            (
                centre + (r - LINING) * a.sin(),
                end - sign * (r - LINING) * a.cos(),
            )
        };
        let n = 6;
        for side in [-1.0, 1.0] {
            let at = |a: f64, t: f64| {
                let (x, z) = arc(a);
                p(side * (PANEL.0 + (x - PANEL.0) * t), m - PANEL.1 * t * t, z)
            };
            for k in 0..n {
                let (a0, a1) = (
                    k as f64 / n as f64 * std::f64::consts::FRAC_PI_2,
                    (k + 1) as f64 / n as f64 * std::f64::consts::FRAC_PI_2,
                );
                for t in ts.windows(2) {
                    add(mesh, at(a0, t[0]), at(a0, t[1]), at(a1, t[1]), at(a1, t[0]));
                }
            }
        }
    }
    // Steel strips over the joints between the ceiling's sections, across
    // the middle and round the side panels, and a dark line where each
    // side panel meets the middle.
    let down = -DVec3::Y * 0.003;
    for &z in &CEILING_JOINTS {
        let y = ceiling_middle(z);
        let w = 0.006;
        mesh.add(
            Look::BrushedSteel,
            facing(
                p(-PANEL.0, y, z - w) + down,
                p(PANEL.0, y, z - w) + down,
                p(PANEL.0, y, z + w) + down,
                p(-PANEL.0, y, z + w) + down,
                -DVec3::Y,
            ),
        );
        for side in [-1.0, 1.0] {
            for t in ts.windows(2) {
                let out = p(-side, -1.0, 0.0).normalize() * 0.003;
                mesh.add(
                    Look::BrushedSteel,
                    facing(
                        on_panel(side, t[0], z - w) + out,
                        on_panel(side, t[1], z - w) + out,
                        on_panel(side, t[1], z + w) + out,
                        on_panel(side, t[0], z + w) + out,
                        p(-side, -1.0, 0.0),
                    ),
                );
            }
        }
    }
    for side in [-1.0, 1.0] {
        for (z0, z1) in [
            (front, CEILING_STEP.0),
            (CEILING_STEP.0, CEILING_STEP.1),
            (CEILING_STEP.1, back),
        ] {
            let x = side * PANEL.0;
            let (y0, y1) = (ceiling_middle(z0) - 0.002, ceiling_middle(z1) - 0.002);
            mesh.add(
                Look::Seam,
                facing(
                    p(x - 0.004, y0, z0),
                    p(x + 0.004, y0, z0),
                    p(x + 0.004, y1, z1),
                    p(x - 0.004, y1, z1),
                    -DVec3::Y,
                ),
            );
        }
    }
    for side in [-1.0, 1.0] {
        // The light strips, over the low floor and the raised.
        let lx = side * LIGHT_X;
        for (z0, z1, y) in [
            (-4.6, CEILING_STEP.0 - 0.05, CEILING),
            (CEILING_STEP.1 + 0.05, 5.5, CEILING_REAR),
        ] {
            block(
                mesh,
                solids,
                Look::RunningLamp,
                p(lx - 0.05, y - 0.02, z0),
                p(lx + 0.05, y, z1),
            );
            // The air grille along the side panel's top: a dark band with
            // light slats across it.
            let out = p(-side, -1.0, 0.0).normalize();
            let (g0, g1) = (0.05, 0.17);
            mesh.add(
                Look::BlackPlastic,
                facing(
                    on_panel(side, g0, z0) + out * 0.003,
                    on_panel(side, g1, z0) + out * 0.003,
                    on_panel(side, g1, z1) + out * 0.003,
                    on_panel(side, g0, z1) + out * 0.003,
                    out,
                ),
            );
            let slats = ((z1 - z0) / 0.03) as usize;
            for k in 0..slats {
                let z = z0 + 0.015 + k as f64 * 0.03;
                mesh.add(
                    Look::Lining,
                    facing(
                        on_panel(side, g0, z - 0.006) + out * 0.005,
                        on_panel(side, g1, z - 0.006) + out * 0.005,
                        on_panel(side, g1, z + 0.006) + out * 0.005,
                        on_panel(side, g0, z + 0.006) + out * 0.005,
                        out,
                    ),
                );
            }
        }
        // Framed notices along the side panel, one to a window bay.
        for (k, &(z, title)) in NOTICES.iter().enumerate() {
            notice(
                mesh,
                side,
                z,
                title,
                (k + (side > 0.0) as usize).is_multiple_of(2),
            );
        }
    }
}

/// The ceiling's section joints, along the bus.
const CEILING_JOINTS: [f64; 5] = [-4.2, -2.6, -1.0, 0.6, 4.1];

/// The notices along each side panel: the middle of each, and its
/// (made-up) heading.
const NOTICES: [(f64, &str); 5] = [
    (-2.275, "PRIORITY SEATING"),
    (-0.825, "PLEASE OFFER SEATS"),
    (1.14, "HOLD ON"),
    (3.105, "RIDE SAFE"),
    (4.515, "KEEP AISLE CLEAR"),
];

/// A framed notice on the `side` panel at `z`: a grey frame, a white
/// card with a blue (or yellow) heading band, `title` on it, and lines of
/// small print under.
fn notice(mesh: &mut Mesh, side: f64, z: f64, title: &str, blue: bool) {
    let (t0, t1, half) = (0.3, 0.92, 0.34);
    let top = |z: f64| on_panel(side, t0, z);
    let bottom = |z: f64| on_panel(side, t1, z);
    let out = {
        let n = (bottom(z) - top(z)).cross(DVec3::Z).normalize();
        if n.y > 0.0 { -n } else { n }
    };
    let down = (bottom(z) - top(z)).normalize();
    let right = DVec3::Z * side;
    // The card's plane, the chord under the panel's curve, stood off it.
    let corner = |u: f64, v: f64, lift: f64| top(z) + right * u + down * v + out * (0.004 + lift);
    let tall = top(z).distance(bottom(z));
    let rect = |mesh: &mut Mesh, look: Look, u0: f64, u1: f64, v0: f64, v1: f64, lift: f64| {
        mesh.add(
            look,
            facing(
                corner(u0, v0, lift),
                corner(u1, v0, lift),
                corner(u1, v1, lift),
                corner(u0, v1, lift),
                out,
            ),
        );
    };
    rect(mesh, Look::SeatShell, -half, half, 0.0, tall, 0.0);
    let m = 0.018;
    rect(mesh, Look::Plate, -half + m, half - m, m, tall - m, 0.002);
    let band = 0.065;
    let heading = if blue {
        Look::WheelchairMat
    } else {
        Look::StepEdge
    };
    rect(mesh, heading, -half + m, half - m, m, m + band, 0.003);
    let ink = if blue {
        Look::Plate
    } else {
        Look::BlackPlastic
    };
    let width = 2.0 * (half - m) - 0.04;
    let pitch = (width / (title.len() * 6) as f64).min(0.0065);
    cockpit::lettering(
        mesh,
        ink,
        corner(0.0, m + band / 2.0, 0.004),
        (right, down, out),
        pitch,
        pitch * 0.9,
        title,
    );
    let lines = [0.78, 0.9, 0.62, 0.84, 0.5];
    for (k, share) in lines.iter().enumerate() {
        let v = m + band + 0.02 + k as f64 * 0.022;
        if v + 0.008 > tall - m - 0.01 {
            break;
        }
        let u0 = -half + m + 0.02;
        let u1 = u0 + (width) * share;
        rect(mesh, Look::Seam, u0, u1, v, v + 0.007, 0.003);
    }
}

/// The two steps up to the raised floor, across the bus, each nose
/// edged yellow, and the raised floor round the rear wheels' housings.
fn steps(mesh: &mut Mesh) {
    let p = DVec3::new;
    let width = |y: f64| wall(y) - 0.005;
    let tread = FLOOR + RISE;
    let housing_x = well_inside(REAR_AXLE) - 0.02;
    let housing_end = REAR_AXLE + ARCH + 0.03;
    let back = back_z(RAISED) - LINING;
    let w = width(tread);
    let floors = [
        (-w, w, STEPS[0], STEPS[1], tread),
        (-housing_x, housing_x, STEPS[1], housing_end, RAISED),
        (-w, w, housing_end, super::BACK_CORNER_START, RAISED),
        (-0.95, 0.95, super::BACK_CORNER_START, back, RAISED),
    ];
    for (x0, x1, z0, z1, y) in floors {
        mesh.add(
            Look::Carpet,
            facing(
                p(x0, y, z0),
                p(x1, y, z0),
                p(x1, y, z1),
                p(x0, y, z1),
                DVec3::Y,
            ),
        );
    }
    for (k, &z) in STEPS.iter().enumerate() {
        let (y0, y1) = (FLOOR + RISE * k as f64, FLOOR + RISE * (k + 1) as f64);
        let w = width(y1);
        mesh.add(
            Look::Carpet,
            facing(
                p(-w, y0, z),
                p(w, y0, z),
                p(w, y1, z),
                p(-w, y1, z),
                -DVec3::Z,
            ),
        );
        // The yellow nose: over the edge and a little down the riser.
        mesh.add(
            Look::StepEdge,
            metres(shapes::block(
                p(-w, y1 - 0.03, z - 0.004) / 0.35,
                p(w, y1 + 0.004, z + 0.05) / 0.35,
                0.003 / 0.35,
                false,
            )),
        );
    }
}

/// A strap hanging from the rail at `at`: a long grey loop, narrow
/// where a clamp holds it on the rail and wide at the hand.
fn strap(mesh: &mut Mesh, at: DVec3) {
    let p = DVec3::new;
    let (long, wide) = (STRAP_LONG, 0.05);
    let top = at.y + POLE * 0.6;
    let ring: Vec<DVec3> = (0..=28)
        .map(|k| {
            let t = k as f64 / 28.0 * std::f64::consts::TAU;
            let fall = (1.0 - t.cos()) / 2.0;
            let width = wide * t.sin() * (0.45 + 0.55 * fall);
            p(at.x, top - long * fall, at.z + width) / 0.35
        })
        .collect();
    mesh.add(Look::Strap, metres(shapes::tube(&ring, 0.009 / 0.35, 8)));
    mesh.add(
        Look::BlackPlastic,
        metres(shapes::bevel_box(
            at / 0.35,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [(POLE + 0.006) / 0.35, (POLE + 0.006) / 0.35, 0.014 / 0.35],
            0.004 / 0.35,
            false,
        )),
    );
}

/// The housing over the `side` wheel on `axle`, seen from the inside:
/// a box with rounded edges, open on its outer side (so the tyre shows
/// in its arch), a seam along its inner wall, kept as one solid; over a
/// front wheel a rail along its top.
fn housing(mesh: &mut Mesh, solids: &mut Vec<Solid>, steel: &mut Steel, side: f64, axle: f64) {
    let (x0, x1) = (well_inside(axle) - 0.02, wall(HOUSING_TOP));
    let (y0, y1) = (floor_at(axle) - 0.02, HOUSING_TOP);
    let (z0, z1) = (axle - ARCH - 0.03, axle + ARCH + 0.03);
    let p = DVec3::new;
    // Drawn on past the wall and under the floor, where its rounded
    // edges are cut away with its outer side and its bottom.
    let bevel = 0.05;
    let (low, high) = (p(x0, y0 - bevel, z0), p(x1 + bevel + 0.002, y1, z1));
    let half = (high - low) / 2.0;
    let mut body = metres(shapes::bevel_box(
        (low + high) / 2.0 / 0.35,
        [DVec3::X, DVec3::Y, DVec3::Z],
        (half / 0.35).to_array(),
        bevel / 0.35,
        false,
    ));
    // Open on the outer side and the bottom.
    let kept: Vec<u32> = body
        .indices
        .chunks_exact(3)
        .filter(|t| {
            let at = |i: u32, k: usize| f64::from(body.positions[i as usize][k]);
            !(t.iter().all(|&i| at(i, 0) >= x1 - 1e-4) || t.iter().all(|&i| at(i, 1) <= y0 + 1e-4))
        })
        .flatten()
        .copied()
        .collect();
    body.indices = kept;
    if side < 0.0 {
        body = super::super::mirror(&body);
    }
    mesh.add(Look::Lining, body);
    // The seam along the inner wall.
    let y = (y0 + y1) / 2.0 + 0.08;
    let x = side * (x0 - 0.002);
    mesh.add(
        Look::Seam,
        facing(
            p(x, y - 0.003, z0 + 0.06),
            p(x, y - 0.003, z1 - 0.06),
            p(x, y + 0.003, z1 - 0.06),
            p(x, y + 0.003, z0 + 0.06),
            DVec3::X * -side,
        ),
    );
    if axle == FRONT_AXLE {
        let (x, top) = (side * (x0 + 0.07), y1 + 0.09);
        let (za, zb) = (z0 + 0.15, z1 - 0.15);
        steel.bent(
            &[p(x, y1, za), p(x, top, za), p(x, top, zb), p(x, y1, zb)],
            TUBE,
            0.03,
        );
        steel.socket(p(x, y1, za), -DVec3::Y, TUBE);
        steel.socket(p(x, y1, zb), -DVec3::Y, TUBE);
    }
    solids.push((
        p((side * x0).min(side * x1), y0, z0),
        p((side * x0).max(side * x1), y1, z1),
    ));
}

/// A pole from a flange on the floor at `foot` to a flange on the ceiling.
fn floor_to_ceiling(steel: &mut Steel, foot: DVec3) {
    let top = DVec3::new(foot.x, ceiling_at(foot.x, foot.z), foot.z);
    steel.bar(&[foot, top], POLE);
    steel.flange(foot, DVec3::Y, POLE);
    steel.flange(top, -DVec3::Y, POLE);
}

/// How high the doorways' stops reach, and how far in the walls'
/// collision comes.
const DOOR_TOP: f64 = 2.2;
const WALL_IN: f64 = 1.23;

/// The bus as it collides, so people can walk in it: the floor with its
/// steps and raised part, the walls with the two doorways open (their
/// stops are [`doorways`]), the ceiling, the roof, the front and back,
/// the dash, the farebox, the driver's screen and the wheels' housings.
/// Each a box (low, high), metres.
pub(super) fn walkable() -> Vec<Solid> {
    use super::{BACK, BOTTOM, FRONT, ROOF};
    let p = DVec3::new;
    let w = 1.29;
    let mut boxes = vec![
        (p(-w, BOTTOM, FRONT), p(w, FLOOR, STEPS[0])),
        (p(-w, BOTTOM, STEPS[0]), p(w, FLOOR + RISE, STEPS[1])),
        (p(-w, BOTTOM, STEPS[1]), p(w, RAISED, BACK)),
        (p(-w, FLOOR, FRONT), p(-WALL_IN, ROOF, BACK)),
        (p(-w, CEILING, FRONT), p(w, CEILING + 0.05, CEILING_STEP.0)),
        (
            p(-w, CEILING_REAR, CEILING_STEP.0),
            p(w, CEILING_REAR + 0.05, BACK),
        ),
        (p(-w, ROOF - 0.06, FRONT), p(w, ROOF, BACK)),
        (p(-w, FLOOR, FRONT), p(w, ROOF, cockpit::PANEL_BACK)),
        (
            p(-w, FLOOR, back_z(CEILING_REAR) - LINING),
            p(w, ROOF, BACK),
        ),
        // The dash, the farebox and the driver's screen.
        (p(-w, FLOOR, cockpit::PANEL_BACK), p(-0.25, 1.3, -5.55)),
        (p(-0.15, FLOOR, -5.47), p(0.15, 1.15, -5.2)),
        (p(-w, FLOOR, -4.51), p(-0.42, 1.9, -4.49)),
    ];
    // The kerb side: wall between and beside the doorways, and over them.
    let mut from = FRONT;
    for (a, b) in [FRONT_DOOR, REAR_DOOR] {
        boxes.push((p(WALL_IN, FLOOR, from), p(w, ROOF, a)));
        boxes.push((p(WALL_IN, DOOR_TOP, a), p(w, ROOF, b)));
        from = b;
    }
    boxes.push((p(WALL_IN, FLOOR, from), p(w, ROOF, BACK)));
    for axle in [FRONT_AXLE, REAR_AXLE] {
        let (x, z) = (well_inside(axle) - 0.02, ARCH + 0.03);
        for side in [-1.0, 1.0] {
            let (a, b) = (side * x, side * w);
            boxes.push((
                p(a.min(b), floor_at(axle), axle - z),
                p(a.max(b), HOUSING_TOP, axle + z),
            ));
        }
    }
    boxes
}

/// The doorways' stops: each the gap in the kerb side's wall collision
/// at a door, named for it (`FrontDoorway`, `RearDoorway`), low and high.
pub(super) fn doorways() -> [(&'static str, Solid); 2] {
    let p = DVec3::new;
    let door = |(a, b): (f64, f64)| (p(WALL_IN, FLOOR, a), p(1.29, DOOR_TOP, b));
    [
        ("FrontDoorway", door(FRONT_DOOR)),
        ("RearDoorway", door(REAR_DOOR)),
    ]
}

/// The passengers' seats: each sitter's hips, the way they face, and
/// where they stand up to (the aisle beside a forward row, else straight
/// ahead of the seat), metres; degrees about Y, 0 facing -Z.
pub(super) fn passenger_seats(inside: &Inside) -> Vec<(DVec3, f64, DVec3)> {
    inside
        .hips
        .iter()
        .zip(&inside.knees)
        .map(|(&hip, &(knee, _))| {
            let ahead = (knee - hip).with_y(0.0).normalize();
            let facing = (-ahead.x).atan2(-ahead.z).to_degrees();
            let floor = floor_at(hip.z);
            let stand = if ahead.z < -0.7 && hip.x.abs() > 0.25 {
                DVec3::new(0.0, floor, hip.z - 0.3)
            } else {
                DVec3::new(hip.x + ahead.x * 0.75, floor, hip.z + ahead.z * 0.75)
            };
            (hip, facing, stand)
        })
        .collect()
}

/// Whether a bar of radius `r` at `p` is inside the bus's room.
#[cfg(test)]
pub(super) fn in_room(p: DVec3, r: f64) -> bool {
    let tol = 1e-6;
    p.y - r >= floor_at(p.z) - tol
        && p.y + r <= ceiling_at(p.x, p.z) + tol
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
    fn people_can_walk_in_by_the_doorways_and_stand_up_from_every_seat() {
        let boxes = walkable();
        let inside_any = |q: DVec3| boxes.iter().any(|&(l, h)| boxed(l, h)(q) < 0.0);
        // Through each doorway at waist height nothing is in the way but
        // its own stop.
        for (name, (low, high)) in doorways() {
            for t in [0.2, 0.5, 0.8] {
                let z = low.z + (high.z - low.z) * t;
                for x in [1.4, 1.26, 1.0] {
                    let q = DVec3::new(x, FLOOR + 0.9, z);
                    assert!(!inside_any(q), "{name} blocked at {q:?}");
                }
                assert!(boxed(low, high)(DVec3::new(1.26, FLOOR + 0.9, z)) < 0.0);
            }
        }
        // Every sitter stands up onto the floor, with room over it.
        let inside = inside();
        let seats = passenger_seats(&inside);
        assert_eq!(seats.len(), inside.hips.len());
        for (hip, _, stand) in seats {
            let under = stand - DVec3::Y * 0.02;
            assert!(inside_any(under), "no floor under {stand:?} (from {hip:?})");
            for up in [0.1, 0.9, 1.7] {
                let q = stand + DVec3::Y * up;
                assert!(!inside_any(q), "in the way at {q:?} (from {hip:?})");
            }
        }
    }

    #[test]
    fn there_is_standing_room_along_the_aisle_and_under_the_lights() {
        // 1.95 m over the low floor, 1.85 m over the steps and the
        // raised floor (where people mostly sit).
        for k in 0..=400 {
            let z = -4.6 + 10.1 * k as f64 / 400.0;
            let need = if z < STEPS[0] { 1.95 } else { 1.85 };
            for x in [-0.45, 0.0, 0.45, LIGHT_X - 0.05, LIGHT_X + 0.05] {
                let lamp = if x.abs() > 0.5 { 0.02 } else { 0.0 };
                let room = ceiling_at(x, z) - lamp - floor_at(z);
                assert!(room >= need - 1e-9, "{room:.3} m at x {x}, z {z:.2}");
            }
        }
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
            let foot = DVec3::new(knee.x, floor_at(knee.z) + 0.06, knee.z);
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
