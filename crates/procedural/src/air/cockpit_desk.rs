//! The cockpit's furniture, checked beside photos of real cockpits of the
//! type: the main instrument panel from wall to wall under its
//! glareshield, wrapping back toward the side windows, its six lit
//! screens, the middle of it leading down into the centre pedestal with
//! the thrust levers; the two pilots' seats with sheepskin covers, their
//! side consoles and side sticks, the rudder pedals, the overhead panel's
//! rows of switches and two folding seats behind. Switches are a small
//! texture on repeated plates, not modelled one by one. Metres, in the
//! airliner's own space; distances back are from the nose's tip, heights
//! over the floor. All of it is one model of its own, drawn only near
//! (see `placed::parked_cockpit`).

use axcenity_assets::ModelMaterial;
use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::{NOSE, in_units};
use super::cabin::{FLOOR, wall_at};
use super::cabin_build::block;
use super::cockpit::{
    CONSOLE_IN, CONSOLE_TOP, GLARESHIELD_TOP, PANEL_FACE, PEDESTAL_HALF, PEDESTAL_TO, SEAT_BACK,
    SEAT_X,
};
use super::cockpit_looks::{
    STRIP_LONG, STRIP_TALL, Screen, glareshield_strip, screens, sheepskin, switch_glow,
    switch_panel,
};
use crate::street_kit::Part;

const PANEL_GREY: Color3 = Color3::new(0.15, 0.16, 0.18);
const BEZEL: Color3 = Color3::new(0.04, 0.04, 0.045);
const SEAT_GREY: Color3 = Color3::new(0.22, 0.23, 0.25);
const LEVER_GREY: Color3 = Color3::new(0.16, 0.17, 0.18);
const HANDLE_GREY: Color3 = Color3::new(0.55, 0.57, 0.6);

/// A spot as (x across, h over the floor, d back from the tip).
type Spot = (f64, f64, f64);

/// The folding seats behind the pilots, folded up: one against the wall
/// to the cabin left of the doorway, one against the right wall (each
/// its corners as (x, h, d)).
const FOLDING_SEATS: [(Spot, Spot); 2] = [
    ((-0.85, 0.45, 3.8), (-0.45, 1.15, 3.88)),
    ((0.75, 0.5, 3.35), (1.05, 1.15, 3.45)),
];

/// What of the cockpit's furniture is solid (metres, each a box's two
/// corners): the panel from the floor up, the pedestal, the seats, the
/// side consoles and the folding seats; the space between the seats and
/// behind them is left to stand in.
pub(super) fn cockpit_solids() -> Vec<(DVec3, DVec3)> {
    let mut solids = Vec::new();
    let w = wall(PANEL_FACE, 0.5) + 0.03;
    solids.push((p(-w, 0.0, 1.15), p(w, GLARESHIELD_TOP, PANEL_FACE + 0.07)));
    solids.push((
        p(-PEDESTAL_HALF, 0.0, PANEL_FACE - 0.05),
        p(PEDESTAL_HALF, 0.63, PEDESTAL_TO),
    ));
    for side in [-1.0, 1.0] {
        let x = side * SEAT_X;
        solids.push((
            p(x - 0.25, 0.0, SEAT_BACK - 0.25),
            p(x + 0.25, 0.45, SEAT_BACK + 0.25),
        ));
        solids.push((
            p(x - 0.25, 0.45, SEAT_BACK + 0.17),
            p(x + 0.25, 1.3, SEAT_BACK + 0.32),
        ));
        let outer = wall(2.15, CONSOLE_TOP).min(wall(3.2, CONSOLE_TOP)) + 0.03;
        solids.push((
            p(side * CONSOLE_IN, 0.0, 2.15),
            p(side * outer, CONSOLE_TOP, 3.2),
        ));
    }
    for ((x0, h0, d0), (x1, h1, d1)) in FOLDING_SEATS {
        solids.push((p(x0, h0, d0), p(x1, h1, d1)));
    }
    solids
}

/// A point `x` across, `h` over the floor and `d` back from the tip.
fn p(x: f64, h: f64, d: f64) -> DVec3 {
    DVec3::new(x, FLOOR + h, NOSE + d)
}

/// The wall's half width `d` back at `h` over the floor, a little in.
fn wall(d: f64, h: f64) -> f64 {
    wall_at(NOSE + d, FLOOR + h) - 0.03
}

/// A flat four-cornered face added to `body`, facing the side `toward`
/// points, its corners' texture places `uv`.
fn face(body: &mut Body, p: [DVec3; 4], toward: DVec3, uv: [[f32; 2]; 4]) {
    let mut n = (p[1] - p[0]).cross(p[3] - p[0]);
    if n.length_squared() < 1e-14 {
        n = (p[2] - p[1]).cross(p[0] - p[1]);
    }
    let mut n = n.normalize_or_zero();
    if n.dot(toward) < 0.0 {
        n = -n;
    }
    let base = body.positions.len() as u32;
    for (q, t) in p.into_iter().zip(uv) {
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push(t);
    }
    // Wound to face along the normal.
    let face_n = (p[1] - p[0]).cross(p[2] - p[0]);
    if face_n.dot(n) >= 0.0 {
        body.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    } else {
        body.indices
            .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
    }
}

/// Texture places by metres, for an untextured face.
fn metres(p: [DVec3; 4]) -> [[f32; 2]; 4] {
    p.map(|q| [(q.x + q.z) as f32, q.y as f32])
}

/// A solid of four-cornered sections `bottom` and `top` (corners in the
/// same order round), closed.
fn prism(body: &mut Body, bottom: [DVec3; 4], top: [DVec3; 4]) {
    let middle = (bottom.iter().chain(&top).copied().sum::<DVec3>()) / 8.0;
    for e in 0..4 {
        let f = (e + 1) % 4;
        let q = [bottom[e], bottom[f], top[f], top[e]];
        let out = (bottom[e] + bottom[f] + top[e] + top[f]) / 4.0 - middle;
        face(body, q, out, metres(q));
    }
    let down = (bottom.iter().copied().sum::<DVec3>() - top.iter().copied().sum::<DVec3>()) / 4.0;
    face(body, bottom, down, metres(bottom));
    face(body, top, -down, metres(top));
}

/// A plate over the rectangle from `o` along `across` and `along`,
/// standing `out` off it, its face showing `cell` (u, v of a corner and
/// its size across and along) of its texture; its sides show the
/// texture's dark seam.
fn plate(body: &mut Body, o: DVec3, across: DVec3, along: DVec3, out: DVec3, cell: [f32; 4]) {
    let base = [o, o + across, o + across + along, o + along];
    let front = base.map(|q| q + out);
    let [u, v, su, sv] = cell;
    face(
        body,
        front,
        out,
        [[u, v + sv], [u + su, v + sv], [u + su, v], [u, v]],
    );
    let seam = [[u + 0.002, v + 0.002]; 4];
    let middle = (base.iter().copied().sum::<DVec3>()) / 4.0;
    for e in 0..4 {
        let f = (e + 1) % 4;
        let side = (base[e] + base[f]) / 2.0 - middle;
        face(body, [base[e], base[f], front[f], front[e]], side, seam);
    }
}

/// One of the switch panel's four modules, by number.
fn module_cell(k: usize) -> [f32; 4] {
    let k = k % 4;
    [0.5 * (k % 2) as f32, 0.5 * (k / 2) as f32, 0.5, 0.5]
}

/// The main panel's sections across, each (x, d of its face) at its
/// ends: the middle flat, each pilot's angled a little toward them, then
/// the ends wrapping back toward the side windows.
fn panel_line() -> Vec<(f64, f64)> {
    let end = |d: f64| wall(d, 0.6).min(wall(d - 0.3, 0.5) + 0.25);
    let wrap = PANEL_FACE + 0.3;
    let w = end(wrap);
    vec![
        (-w, wrap),
        (-1.0, PANEL_FACE + 0.05),
        (-0.3, PANEL_FACE),
        (0.3, PANEL_FACE),
        (1.0, PANEL_FACE + 0.05),
        (w, wrap),
    ]
}

/// Where along the panel's face `x` across is: its point (d) and which
/// way it faces in plan (x, d).
fn on_panel(x: f64) -> (f64, (f64, f64)) {
    let line = panel_line();
    for pair in line.windows(2) {
        let ((x0, d0), (x1, d1)) = (pair[0], pair[1]);
        if (x0..=x1).contains(&x) {
            let t = (x - x0) / (x1 - x0);
            let (ax, ad) = (x1 - x0, d1 - d0);
            let len = (ax * ax + ad * ad).sqrt();
            return (d0 + (d1 - d0) * t, (-ad / len, ax / len));
        }
    }
    (PANEL_FACE, (0.0, 1.0))
}

/// The cockpit's furniture as parts, in units.
pub(super) fn cockpit_inside() -> Vec<Part> {
    let mut panel = Body::default();
    let mut screens_body = Body::default();
    let mut switches = Body::default();
    let mut pedestal = Body::default();
    let mut levers = Body::default();
    let mut handles = Body::default();
    let mut seats = Body::default();
    let mut covers = Body::default();
    let mut bezels = Body::default();
    let mut shield_controls = Body::default();
    let line = panel_line();
    // The panel, section by section: its face and a back 0.3 m behind,
    // the middle reaching down to the pedestal, the rest leaving knee
    // room; the glareshield over it, overhanging its face.
    let top = GLARESHIELD_TOP - 0.1;
    for (k, pair) in line.windows(2).enumerate() {
        let ((x0, d0), (x1, d1)) = (pair[0], pair[1]);
        let middle = k == 2;
        let low = if middle { 0.1 } else { 0.38 };
        let back = |x: f64, d: f64| {
            let d = d - 0.3;
            (x.clamp(-wall(d, low), wall(d, low)), d)
        };
        let ((bx0, bd0), (bx1, bd1)) = (back(x0, d0), back(x1, d1));
        let ring = |h: f64| [p(x0, h, d0), p(x1, h, d1), p(bx1, h, bd1), p(bx0, h, bd0)];
        prism(&mut panel, ring(low), ring(top));
        let over = |x: f64, d: f64| (x, d + 0.07);
        let ((fx0, fd0), (fx1, fd1)) = (over(x0, d0), over(x1, d1));
        let ((gx0, gd0), (gx1, gd1)) = (back(x0, d0 - 0.1), back(x1, d1 - 0.1));
        let shield = |h: f64| {
            [
                p(fx0, h, fd0),
                p(fx1, h, fd1),
                p(gx1, h, gd1),
                p(gx0, h, gd0),
            ]
        };
        prism(&mut panel, shield(top), shield(GLARESHIELD_TOP));
    }
    // The screens: before each pilot the attitude display outboard and
    // the map inboard; in the middle the engine page over the systems
    // page.
    let mut screen_at = |x: f64, h: f64, half: f64, which: Screen| {
        let (d, (nx, nd)) = on_panel(x);
        let normal = DVec3::new(nx, 0.0, nd);
        let along = DVec3::new(nd, 0.0, -nx);
        let c = p(x, h, d);
        // Its bezel, a dark plate standing off the panel, and the
        // screen on it.
        let edge = half + 0.022;
        plate(
            &mut bezels,
            c - along * edge - DVec3::Y * edge,
            along * 2.0 * edge,
            DVec3::Y * 2.0 * edge,
            normal * 0.01,
            [0.0, 0.0, 1.0, 1.0],
        );
        let c = c + normal * 0.012;
        let (across, up) = (along * half, DVec3::Y * half);
        let (u, v) = which.corner();
        face(
            &mut screens_body,
            [
                c - across - up,
                c + across - up,
                c + across + up,
                c - across + up,
            ],
            normal,
            [[u, v + 0.5], [u + 0.5, v + 0.5], [u + 0.5, v], [u, v]],
        );
    };
    for side in [-1.0, 1.0] {
        // Outboard the attitude display, inboard the map.
        screen_at(side * 0.82, 0.59, 0.14, Screen::Attitude);
        screen_at(side * 0.48, 0.59, 0.14, Screen::Map);
    }
    screen_at(0.0, 0.63, 0.125, Screen::Engines);
    screen_at(0.0, 0.345, 0.125, Screen::Systems);
    // The glareshield's face: the autopilot's long panel in the middle
    // and each pilot's display controls either side, switch plates.
    let shield_face = |x: f64| {
        let (d, (nx, nd)) = on_panel(x);
        (d + 0.07, DVec3::new(nx, 0.0, nd))
    };
    // Drawn at a texel a millimetre (see `glareshield_strip`), so its
    // knobs stay round.
    let mut glareshield_plate = |x0: f64, x1: f64, from: f32| {
        let (d0, n) = shield_face(x0);
        let (d1, _) = shield_face(x1);
        let o = p(x0, top + 0.012, d0);
        let across = p(x1, top + 0.012, d1) - o;
        let (wide, tall) = (across.length(), 0.076);
        plate(
            &mut shield_controls,
            o,
            across,
            DVec3::Y * tall,
            n * 0.012,
            [
                from,
                0.0,
                (wide / STRIP_LONG) as f32,
                (tall / STRIP_TALL) as f32,
            ],
        );
    };
    glareshield_plate(-0.44, 0.44, 0.0);
    glareshield_plate(-0.84, -0.56, 0.05);
    glareshield_plate(0.56, 0.84, 0.4);
    // The pedestal: down under the systems page, sloping up from the
    // panel to its desk, level back to its end.
    let profile = [
        (PANEL_FACE - 0.05, 0.0),
        (PANEL_FACE - 0.05, 0.15),
        (2.33, 0.6),
        (PEDESTAL_TO, 0.63),
        (PEDESTAL_TO, 0.0),
    ];
    let side_ring = |x: f64| profile.map(|(d, h)| p(x, h, d));
    let (left, right) = (side_ring(-PEDESTAL_HALF), side_ring(PEDESTAL_HALF));
    for e in 0..profile.len() {
        let f = (e + 1) % profile.len();
        let q = [left[e], left[f], right[f], right[e]];
        let mid = (left[e] + left[f]) / 2.0;
        let centre = p(-PEDESTAL_HALF, 0.3, (PANEL_FACE + PEDESTAL_TO) / 2.0);
        face(&mut pedestal, q, mid - centre, metres(q));
    }
    for (ring, toward) in [(left, -DVec3::X), (right, DVec3::X)] {
        // Its sides, as a fan from the low back corner.
        for e in 1..ring.len() - 1 {
            let q = [ring[0], ring[e], ring[e + 1], ring[e + 1]];
            face(&mut pedestal, q, toward, metres(q));
        }
    }
    let slope_at = |d: f64| {
        if d < 2.33 {
            0.15 + (d - (PANEL_FACE - 0.05)) / (2.33 - (PANEL_FACE - 0.05)) * 0.45
        } else {
            0.6 + (d - 2.33) / (PEDESTAL_TO - 2.33) * 0.03
        }
    };
    // Its desk's switch plates, two across and three back.
    for row in 0..3 {
        for col in 0..2 {
            let d0 = 2.5 + row as f64 * 0.18;
            let x0 = -0.2 + col as f64 * 0.205;
            let h = slope_at(d0);
            plate(
                &mut switches,
                p(x0, h, d0),
                DVec3::X * 0.195,
                DVec3::Z * 0.17,
                DVec3::Y * 0.01,
                module_cell(row * 2 + col),
            );
        }
    }
    // The thrust levers on the slope, each an arm from its slot with a
    // handle across its top; the speed brake's to the left, the flaps'
    // to the right.
    for (x, d, tall, wide) in [
        (-0.055, 2.36, 0.11, 0.1),
        (0.055, 2.36, 0.11, 0.1),
        (-0.17, 2.42, 0.07, 0.04),
        (0.17, 2.42, 0.07, 0.05),
    ] {
        let h = slope_at(d);
        shapes_add(
            &mut levers,
            block(
                p(x - 0.012, h - 0.02, d - 0.012),
                p(x + 0.012, h + tall, d + 0.012),
                0.0,
            ),
        );
        shapes_add(
            &mut handles,
            block(
                p(x - wide / 2.0, h + tall, d - 0.03),
                p(x + wide / 2.0, h + tall + 0.035, d + 0.02),
                0.008,
            ),
        );
    }
    // The overhead panel's housing, from over the windscreen's top up
    // and back over the seats, and its switch plates in rows.
    let (front, rear) = ((2.12, 1.43), (3.15, 1.95));
    let half = 0.5;
    let at = |t: f64, x: f64| {
        p(
            x,
            front.1 + (rear.1 - front.1) * t,
            front.0 + (rear.0 - front.0) * t,
        )
    };
    let along = at(1.0, 0.0) - at(0.0, 0.0);
    let down = {
        let n = DVec3::X.cross(along).normalize();
        if n.y > 0.0 { -n } else { n }
    };
    {
        let ring = |off: f64| {
            [
                at(0.0, -half) + down * off,
                at(0.0, half) + down * off,
                at(1.0, half) + down * off,
                at(1.0, -half) + down * off,
            ]
        };
        prism(&mut panel, ring(0.0), ring(-0.08));
    }
    let (rows, cols) = (6, 5);
    for row in 0..rows {
        for col in 0..cols {
            let (t0, t1) = (row as f64 / rows as f64, (row + 1) as f64 / rows as f64);
            let x0 = -half + 0.02 + col as f64 * (2.0 * half - 0.04) / cols as f64;
            let w = (2.0 * half - 0.04) / cols as f64 - 0.012;
            let o = at(t0 + 0.006, x0);
            let a = at(t1 - 0.006, x0) - o;
            plate(
                &mut switches,
                o,
                DVec3::X * w,
                a,
                down * 0.012,
                module_cell(row * 3 + col * 5 + row * col),
            );
        }
    }
    for side in [-1.0, 1.0] {
        let x = side * SEAT_X;
        // The seat on its base: cushion, back and headrest, the back and
        // cushion under sheepskin covers; an armrest either side.
        shapes_add(
            &mut seats,
            block(
                p(x - 0.18, 0.0, SEAT_BACK - 0.2),
                p(x + 0.18, 0.28, SEAT_BACK + 0.22),
                0.02,
            ),
        );
        shapes_add(
            &mut seats,
            block(
                p(x - 0.25, 0.28, SEAT_BACK - 0.25),
                p(x + 0.25, 0.43, SEAT_BACK + 0.25),
                0.04,
            ),
        );
        shapes_add(
            &mut seats,
            block(
                p(x - 0.25, 0.43, SEAT_BACK + 0.17),
                p(x + 0.25, 1.08, SEAT_BACK + 0.32),
                0.04,
            ),
        );
        shapes_add(
            &mut seats,
            block(
                p(x - 0.15, 1.1, SEAT_BACK + 0.19),
                p(x + 0.15, 1.3, SEAT_BACK + 0.32),
                0.04,
            ),
        );
        let fleece = [0.0, 0.0, 2.0, 2.0];
        plate(
            &mut covers,
            p(x - 0.23, 0.43, SEAT_BACK - 0.23),
            DVec3::X * 0.46,
            DVec3::Z * 0.44,
            DVec3::Y * 0.025,
            fleece,
        );
        plate(
            &mut covers,
            p(x - 0.23, 0.47, SEAT_BACK + 0.17),
            DVec3::X * 0.46,
            DVec3::Y * 0.58,
            DVec3::Z * -0.03,
            fleece,
        );
        plate(
            &mut covers,
            p(x - 0.14, 1.12, SEAT_BACK + 0.19),
            DVec3::X * 0.28,
            DVec3::Y * 0.16,
            DVec3::Z * -0.025,
            fleece,
        );
        for arm in [-1.0, 1.0] {
            shapes_add(
                &mut seats,
                block(
                    p(x + arm * 0.27 - 0.03, 0.62, SEAT_BACK - 0.15),
                    p(x + arm * 0.27 + 0.03, 0.67, SEAT_BACK + 0.17),
                    0.012,
                ),
            );
        }
        // The rudder pedals under the panel.
        for pedal in [-1.0, 1.0] {
            let px = x + pedal * 0.12;
            shapes_add(
                &mut levers,
                block(
                    p(px - 0.06, 0.05, PANEL_FACE - 0.24),
                    p(px + 0.06, 0.28, PANEL_FACE - 0.2),
                    0.01,
                ),
            );
        }
        // The side console outboard, from the panel's side back past the
        // seat, a switch plate on it, and its side stick.
        let (d0, d1) = (2.15, 3.2);
        let outer = wall(d0, CONSOLE_TOP).min(wall(d1, CONSOLE_TOP)) + 0.03;
        shapes_add(
            &mut panel,
            block(
                p(side * CONSOLE_IN, 0.0, d0),
                p(side * outer, CONSOLE_TOP, d1),
                0.02,
            ),
        );
        let (c0, c1) = (side * CONSOLE_IN, side * outer);
        plate(
            &mut switches,
            p(c0.min(c1) + 0.03, CONSOLE_TOP, 2.7),
            DVec3::X * ((c1 - c0).abs() - 0.06),
            DVec3::Z * 0.4,
            DVec3::Y * 0.008,
            module_cell(if side < 0.0 { 1 } else { 2 }),
        );
        let sx = side * (CONSOLE_IN + 0.1);
        shapes_add(
            &mut levers,
            block(
                p(sx - 0.015, CONSOLE_TOP, 2.49),
                p(sx + 0.015, CONSOLE_TOP + 0.12, 2.52),
                0.006,
            ),
        );
        shapes_add(
            &mut handles,
            block(
                p(sx - 0.025, CONSOLE_TOP + 0.1, 2.47),
                p(sx + 0.025, CONSOLE_TOP + 0.19, 2.55),
                0.012,
            ),
        );
    }
    // The folding seats behind, folded up out of the way.
    for (a, b) in FOLDING_SEATS {
        shapes_add(&mut seats, block(p(a.0, a.1, a.2), p(b.0, b.1, b.2), 0.02));
    }
    let plain =
        |name, body: Body, material, color| Part::new(name, in_units(body), material, color);
    let switch_finish = ModelMaterial {
        name: "AirlinerCockpitSwitches".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(switch_panel()),
        emissive: [1.6; 3],
        emissive_texture: Some(switch_glow()),
        metalness: 0.0,
        roughness: 0.6,
        ..ModelMaterial::default()
    };
    let screen_finish = ModelMaterial {
        name: "AirlinerCockpitScreens".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(screens()),
        emissive: [1.1; 3],
        emissive_texture: Some(screens()),
        metalness: 0.0,
        roughness: 0.15,
        ..ModelMaterial::default()
    };
    let shield_finish = ModelMaterial {
        name: "AirlinerCockpitGlareshield".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(glareshield_strip(false)),
        emissive: [1.4; 3],
        emissive_texture: Some(glareshield_strip(true)),
        metalness: 0.0,
        roughness: 0.6,
        ..ModelMaterial::default()
    };
    let fleece_finish = ModelMaterial {
        name: "AirlinerCockpitSeatCovers".to_owned(),
        base_color: [1.0; 4],
        base_color_texture: Some(sheepskin()),
        metalness: 0.0,
        roughness: 1.0,
        ..ModelMaterial::default()
    };
    vec![
        plain(
            "AirlinerCockpitPanel",
            panel,
            Material::SmoothPlastic,
            PANEL_GREY,
        ),
        plain(
            "AirlinerCockpitPedestal",
            pedestal,
            Material::SmoothPlastic,
            PANEL_GREY,
        ),
        plain(
            "AirlinerCockpitLevers",
            levers,
            Material::SmoothPlastic,
            LEVER_GREY,
        ),
        plain(
            "AirlinerCockpitHandles",
            handles,
            Material::SmoothPlastic,
            HANDLE_GREY,
        ),
        plain("AirlinerCockpitSeats", seats, Material::Fabric, SEAT_GREY),
        Part::finished("AirlinerCockpitSwitches", in_units(switches), switch_finish),
        Part::finished(
            "AirlinerCockpitScreens",
            in_units(screens_body),
            screen_finish,
        ),
        Part::finished("AirlinerCockpitSeatCovers", in_units(covers), fleece_finish),
        Part::finished(
            "AirlinerCockpitGlareshield",
            in_units(shield_controls),
            shield_finish,
        ),
        plain(
            "AirlinerCockpitBezels",
            bezels,
            Material::SmoothPlastic,
            BEZEL,
        ),
    ]
}

/// `part` added to `body`.
fn shapes_add(body: &mut Body, part: Body) {
    crate::street_kit::shapes::add(body, part);
}
