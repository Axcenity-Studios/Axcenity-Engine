//! The airliner's cockpit, ahead of the cabin's front wall: its layout in
//! plain shapes, in their places and sizes (detail to come), checked
//! beside photos of real cockpits of the type. Two pilots' seats side by
//! side behind the main instrument panel under its glareshield, a centre
//! pedestal between them, a side console outboard of each with its side
//! stick, the overhead panel over them, two folding seats behind, and
//! the door in the wall to the cabin. Metres, in the airliner's own
//! space; distances back are from the nose's tip.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::{NOSE, in_units};
use super::cabin::{COCKPIT_WAY, FLOOR, FRONT_WALL, wall_at};
use super::cabin_build::{block, facing_in, lining_angle, lining_at};
use crate::street_kit::{Part, put, shapes};

/// The forward wall the cockpit's floor and lining start from, behind the
/// nose's radar (metres back from the tip).
pub(super) const FORWARD_WALL: f64 = 1.1;
/// The pilots' seats' middles either side, and how far back from the
/// tip their cushions' middles are.
pub(super) const SEAT_X: f64 = 0.53;
pub(super) const SEAT_BACK: f64 = 2.8;
/// The main instrument panel's face, back from the tip, and the top of
/// the glareshield over it (over the floor).
pub(super) const PANEL_FACE: f64 = 1.95;
pub(super) const GLARESHIELD_TOP: f64 = 0.9;
/// The centre pedestal's half width and its back end.
pub(super) const PEDESTAL_HALF: f64 = 0.22;
pub(super) const PEDESTAL_TO: f64 = 3.05;
/// The side consoles' inner edges and their top (over the floor).
pub(super) const CONSOLE_IN: f64 = 0.84;
pub(super) const CONSOLE_TOP: f64 = 0.66;
/// The cockpit door's top over the floor.
pub(super) const DOOR_TOP: f64 = 1.95;

const PANEL_GREY: Color3 = Color3::new(0.3, 0.33, 0.37);
const LINING_GREY: Color3 = Color3::new(0.62, 0.65, 0.68);
const FLOOR_GREY: Color3 = Color3::new(0.28, 0.29, 0.31);
const SEAT_GREY: Color3 = Color3::new(0.22, 0.23, 0.25);
const SCREEN: Color3 = Color3::new(0.05, 0.07, 0.1);
const DOOR_GREY: Color3 = Color3::new(0.5, 0.52, 0.55);

/// Z of a distance back from the nose's tip.
fn back(d: f64) -> f64 {
    NOSE + d
}

/// The wall across the airliner at `z` filling the lining's section above
/// the floor, facing along `facing` (±Z), with the doorway `opening` (X
/// from, to, its top over the floor) left open.
pub(super) fn wall_with_doorway(z: f64, facing: f64, opening: Option<(f64, f64, f64)>) -> Body {
    let top = lining_at(z, std::f64::consts::FRAC_PI_2, -0.02).y;
    let rows = 24;
    let mut body = Body::default();
    let mut strip = |y0: f64, y1: f64, x0: f64, x1: f64| {
        let ends = |y: f64| (wall_at(z, y) + 0.02).max(0.0);
        let (w0, w1) = (ends(y0), ends(y1));
        let at = |w: f64, x: f64| x.clamp(-w, w);
        let p = [
            DVec3::new(at(w0, x0), y0, z),
            DVec3::new(at(w0, x1), y0, z),
            DVec3::new(at(w1, x1), y1, z),
            DVec3::new(at(w1, x0), y1, z),
        ];
        let base = body.positions.len() as u32;
        let n = DVec3::Z * facing;
        for q in p {
            body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs.push([q.x as f32, q.y as f32]);
        }
        body.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    // Rows up the wall, the doorway's top among them.
    let mut ys: Vec<f64> = (0..=rows)
        .map(|k| FLOOR + (top - FLOOR) * k as f64 / rows as f64)
        .collect();
    if let Some((_, _, door_top)) = opening {
        ys.push(FLOOR + door_top);
        ys.sort_by(f64::total_cmp);
    }
    let far = 5.0;
    for pair in ys.windows(2) {
        let (y0, y1) = (pair[0], pair[1]);
        match opening {
            Some((x0, x1, door_top)) if y1 <= FLOOR + door_top + 1e-9 => {
                strip(y0, y1, -far, x0);
                strip(y0, y1, x1, far);
            }
            _ => strip(y0, y1, -far, far),
        }
    }
    super::airliner_skin::wound_to_normals(body)
}

/// The cockpit's parts, in units, added to `parts`. With `door_open`
/// (when the stairs stand at the front door) its door stands open into
/// it, swung back against the right; otherwise it's shut.
pub(super) fn cockpit_parts(parts: &mut Vec<Part>, door_open: bool) {
    let mut add = |name: &'static str, body: Body, material: Material, color: Color3| {
        put(parts, Part::new(name, in_units(body), material, color));
    };
    let floor_at = |d: f64| wall_at(back(d), FLOOR + 0.005) + 0.01;
    // The floor, from the forward wall back to the cabin's.
    let rows = 24;
    add(
        "AirlinerCockpitFloor",
        shapes::surface(rows, 2, |u, v| {
            let d = FORWARD_WALL + (FRONT_WALL - NOSE - FORWARD_WALL) * u;
            let w = floor_at(d);
            DVec3::new(2.0 * w * v - w, FLOOR, back(d))
        }),
        Material::Fabric,
        FLOOR_GREY,
    );
    // Its lining inside the skin, round from the floor on the left over
    // the top to the floor on the right; the forward wall, and the wall to
    // the cabin, both faces, with the doorway through it.
    // The lining has the cockpit's windows' band open through it (see
    // window_holes), filled back in round the windows.
    use super::window_holes::{Zone, cockpit_fill, cockpit_hole, eased, holed_sheet, inside};
    let pi = std::f64::consts::PI;
    let holes = [cockpit_hole(-1.0), cockpit_hole(1.0)];
    let edge = |z: f64, y: f64, side: f64| {
        let a = lining_angle(z, y);
        if side > 0.0 { a } else { pi - a }
    };
    let (y0, y1) = (holes[0].y0, holes[0].y1);
    let bands = |z: f64| {
        vec![
            (edge(z, y0, 1.0), edge(z, y1, 1.0)),
            (edge(z, y1, -1.0), edge(z, y0, -1.0)),
        ]
    };
    let zones: [Zone; 1] = [(holes[0].z0, holes[0].z1, &bands)];
    let even = |z: f64| -> Vec<f64> {
        let floor = lining_angle(z, FLOOR - 0.02);
        (0..=48)
            .map(|k| floor + (pi - 2.0 * floor) * k as f64 / 48.0)
            .collect()
    };
    let columns = |z: f64| eased(even, z, &zones);
    let length = FRONT_WALL - NOSE - FORWARD_WALL;
    let mut along: Vec<f64> = (0..=28)
        .map(|k| back(FORWARD_WALL + length * k as f64 / 28.0))
        .collect();
    along.extend([holes[0].z0, holes[0].z1]);
    along.sort_by(f64::total_cmp);
    along.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let at = |z: f64, a: f64| lining_at(z, a, 0.0);
    let mut lining = holed_sheet(&along, columns, at, |z, a| {
        holes.iter().any(|h| inside(h, z, a, edge))
    });
    for side in [-1.0, 1.0] {
        shapes::add(&mut lining, cockpit_fill(side, at, edge));
    }
    add(
        "AirlinerCockpitWalls",
        facing_in(lining),
        Material::SmoothPlastic,
        LINING_GREY,
    );
    add(
        "AirlinerCockpitWalls",
        wall_with_doorway(back(FORWARD_WALL), -1.0, None),
        Material::SmoothPlastic,
        LINING_GREY,
    );
    let doorway = door_open.then_some((-COCKPIT_WAY, COCKPIT_WAY, DOOR_TOP));
    add(
        "AirlinerCockpitWalls",
        wall_with_doorway(FRONT_WALL - 0.005, -1.0, doorway),
        Material::SmoothPlastic,
        LINING_GREY,
    );
    add(
        "AirlinerCabinWalls",
        wall_with_doorway(FRONT_WALL, 1.0, doorway),
        Material::SmoothPlastic,
        Color3::new(0.88, 0.87, 0.84),
    );
    // The door: shut in its doorway, or open, swung in against the right
    // on its hinge there.
    let door = if door_open {
        block(
            DVec3::new(COCKPIT_WAY - 0.045, FLOOR, FRONT_WALL - 2.0 * COCKPIT_WAY),
            DVec3::new(COCKPIT_WAY, FLOOR + DOOR_TOP, FRONT_WALL - 0.01),
            0.01,
        )
    } else {
        block(
            DVec3::new(-COCKPIT_WAY, FLOOR, FRONT_WALL - 0.045),
            DVec3::new(COCKPIT_WAY, FLOOR + DOOR_TOP, FRONT_WALL + 0.03),
            0.01,
        )
    };
    add(
        "AirlinerCockpitDoor",
        door,
        Material::SmoothPlastic,
        DOOR_GREY,
    );
    for (name, body, color) in layout() {
        let material = if name == "AirlinerCockpitScreens" {
            Material::Neon
        } else {
            Material::SmoothPlastic
        };
        add(name, body, material, color);
    }
}

/// The cockpit's furniture, each a plain shape in its place and size.
fn layout() -> Vec<(&'static str, Body, Color3)> {
    let y = |h: f64| FLOOR + h;
    let p = |x: f64, h: f64, d: f64| DVec3::new(x, y(h), back(d));
    let mut made = Vec::new();
    // The glareshield across under the windscreen, and the main panel
    // under it, its face sloping back a little, a knee well under it.
    made.push((
        "AirlinerCockpitPanel",
        block(
            p(-1.0, GLARESHIELD_TOP - 0.12, PANEL_FACE - 0.35),
            p(1.0, GLARESHIELD_TOP, PANEL_FACE + 0.05),
            0.03,
        ),
        PANEL_GREY,
    ));
    made.push((
        "AirlinerCockpitPanel",
        block(
            p(-0.95, 0.36, PANEL_FACE - 0.3),
            p(0.95, GLARESHIELD_TOP - 0.12, PANEL_FACE),
            0.02,
        ),
        PANEL_GREY,
    ));
    // Six screens: two before each pilot, two in the middle, one over the
    // other.
    for (x, h) in [
        (-0.74, 0.62),
        (-0.47, 0.62),
        (0.0, 0.67),
        (0.0, 0.47),
        (0.47, 0.62),
        (0.74, 0.62),
    ] {
        made.push((
            "AirlinerCockpitScreens",
            block(
                p(x - 0.1, h - 0.1, PANEL_FACE),
                p(x + 0.1, h + 0.1, PANEL_FACE + 0.006),
                0.0,
            ),
            SCREEN,
        ));
    }
    // The centre pedestal between the seats: low where it meets the
    // panel, under the lower middle screen, then up to its desk.
    made.push((
        "AirlinerCockpitPedestal",
        block(
            p(-PEDESTAL_HALF, 0.0, PANEL_FACE),
            p(PEDESTAL_HALF, 0.36, 2.25),
            0.02,
        ),
        PANEL_GREY,
    ));
    made.push((
        "AirlinerCockpitPedestal",
        block(
            p(-PEDESTAL_HALF, 0.0, 2.25),
            p(PEDESTAL_HALF, 0.64, PEDESTAL_TO),
            0.02,
        ),
        PANEL_GREY,
    ));
    for side in [-1.0, 1.0] {
        let x = side * SEAT_X;
        // The seat: its cushion, back and headrest, and an armrest
        // either side.
        made.push((
            "AirlinerCockpitSeats",
            block(
                p(x - 0.25, 0.0, SEAT_BACK - 0.25),
                p(x + 0.25, 0.45, SEAT_BACK + 0.25),
                0.04,
            ),
            SEAT_GREY,
        ));
        made.push((
            "AirlinerCockpitSeats",
            block(
                p(x - 0.25, 0.45, SEAT_BACK + 0.15),
                p(x + 0.25, 1.1, SEAT_BACK + 0.3),
                0.04,
            ),
            SEAT_GREY,
        ));
        made.push((
            "AirlinerCockpitSeats",
            block(
                p(x - 0.15, 1.1, SEAT_BACK + 0.17),
                p(x + 0.15, 1.3, SEAT_BACK + 0.3),
                0.04,
            ),
            SEAT_GREY,
        ));
        for arm in [-1.0, 1.0] {
            made.push((
                "AirlinerCockpitSeats",
                block(
                    p(x + arm * 0.27 - 0.025, 0.62, SEAT_BACK - 0.15),
                    p(x + arm * 0.27 + 0.025, 0.67, SEAT_BACK + 0.15),
                    0.01,
                ),
                SEAT_GREY,
            ));
        }
        // The rudder pedals under the panel.
        made.push((
            "AirlinerCockpitPedals",
            block(
                p(x - 0.18, 0.05, PANEL_FACE - 0.25),
                p(x + 0.18, 0.3, PANEL_FACE - 0.18),
                0.01,
            ),
            SEAT_GREY,
        ));
        // The side console outboard, from the panel's side back past the
        // seat, and its side stick.
        let wall = |d: f64| wall_at(back(d), y(CONSOLE_TOP));
        let (d0, d1) = (2.15, 3.2);
        made.push((
            "AirlinerCockpitConsoles",
            block(
                p(side * CONSOLE_IN, 0.0, d0),
                p(side * wall(d0).min(wall(d1)), CONSOLE_TOP, d1),
                0.02,
            ),
            PANEL_GREY,
        ));
        made.push((
            "AirlinerCockpitSticks",
            block(
                p(side * (CONSOLE_IN + 0.1) - 0.02, CONSOLE_TOP, 2.5),
                p(side * (CONSOLE_IN + 0.1) + 0.02, CONSOLE_TOP + 0.17, 2.54),
                0.01,
            ),
            SEAT_GREY,
        ));
    }
    // The overhead panel, from over the windscreen's top up and back over
    // the seats.
    let (front, rear) = ((2.1, 1.43), (3.15, 1.95));
    let overhead = shapes::surface(4, 2, |u, v| {
        let d = front.0 + (rear.0 - front.0) * u;
        let h = front.1 + (rear.1 - front.1) * u;
        p(-0.5 + v, h, d)
    });
    made.push(("AirlinerCockpitOverhead", facing_down(overhead), PANEL_GREY));
    // The folding seats behind: one behind the middle, one against the
    // right wall.
    made.push((
        "AirlinerCockpitSeats",
        block(p(-0.42, 0.45, 3.4), p(-0.02, 0.52, 3.75), 0.02),
        SEAT_GREY,
    ));
    made.push((
        "AirlinerCockpitSeats",
        block(p(-0.42, 0.52, 3.75), p(-0.02, 1.15, 3.83), 0.02),
        SEAT_GREY,
    ));
    made.push((
        "AirlinerCockpitSeats",
        block(p(0.75, 0.5, 3.35), p(1.05, 1.15, 3.45), 0.02),
        SEAT_GREY,
    ));
    made
}

/// `body` (a sheet) facing down, its triangles wound to match.
fn facing_down(mut body: Body) -> Body {
    for n in &mut body.normals {
        if n[1] > 0.0 {
            *n = n.map(|c| -c);
        }
    }
    super::airliner_skin::wound_to_normals(body)
}
