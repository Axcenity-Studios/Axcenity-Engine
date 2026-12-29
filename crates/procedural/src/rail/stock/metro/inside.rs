//! A metro car's saloon, laid out for crowds: open floor at each
//! doorway with poles to hold, seats in pairs across the car between the
//! doorways (half facing forward, half backward, their backs meeting in
//! the bay's middle), benches along the walls in the end bays, a glass
//! screen beside each doorway, grab rails the car's length overhead,
//! light strips down the ceiling, and a display over every doorway and
//! at each end telling riders the line and the next stop.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::super::interior::quad;
use super::super::looks;
#[cfg(test)]
use super::seating::{KNEE, PITCH};
use super::seating::{POLE_LINE, Seating, Solid};
use super::steel::{POLE, Steel, TUBE};
use super::{
    CAB_WALL, DOOR_HALF, DOOR_TOP, DOORWAYS, FLOOR, HALF_WIDTH, LENGTH, WAIST, WINDOW_BOTTOM,
    WINDOW_TOP, side_at, side_windows,
};
use crate::street_kit::{Part, shapes};
use axcenity_assets::{AlphaMode, Channel, ChannelTexture, ModelMaterial};

const WALLS: Color3 = Color3::new(0.84, 0.84, 0.82);
const CEILINGS: Color3 = Color3::new(0.88, 0.885, 0.885);
const LIGHTS: Color3 = Color3::new(0.9, 0.91, 0.93);
/// How rough the floor's vinyl is: at 0.3 the aisle shone with a white
/// streak of the light strips down its middle.
const FLOOR_ROUGH: f32 = 0.8;
const FRAMES: Color3 = Color3::new(0.3, 0.31, 0.32);
const POLES: Color3 = Color3::new(0.78, 0.79, 0.8);
const DISPLAYS: Color3 = Color3::new(0.02, 0.02, 0.025);
const BULKHEADS: Color3 = Color3::new(0.66, 0.67, 0.68);
const CARDS: Color3 = Color3::new(0.93, 0.93, 0.9);

/// The inside of the side walls out from the middle below the waist,
/// the ceiling's height at the walls and along the middle, metres.
pub(super) const WALL: f64 = 1.44;
pub(super) const CEILING: f64 = 3.0;
pub(super) const CEILING_MIDDLE: f64 = 3.12;
/// How far out the ceiling's flat middle reaches.
const CEILING_FLAT: f64 = 0.7;
/// The aisle side of the seat pairs across the car.
pub(super) const AISLE_EDGE: f64 = 0.47;
/// The grab rails overhead, where every pole meets them: 1.94 m over the
/// floor, at a standing rider's reach.
pub(super) const RAIL_AT: f64 = FLOOR + 1.94;
/// How far out from the car's middle the rails run: a little in from
/// the poles, which bend in at their tops to meet them.
pub(super) const RAIL_LINE: f64 = POLE_LINE - 0.13;
/// How far from a doorway's edge the glass screens beside it stand, and
/// how high their glass is over the floor: from the cushions' height to
/// a little over the seat backs, as measured on the photograph.
const SCREEN_OFF: f64 = 0.47;
const SCREEN_LOW: f64 = 0.4;
const SCREEN_HIGH: f64 = 1.56;
/// The sideways priority seats by each doorway into a middle bay: two
/// places along the wall, as on the newest cars.
const PRIORITY: f64 = 1.0;
/// A wheelchair's space: 1.22 m along the wall and 0.76 m out from it,
/// clear floor (the 30 by 48 inches the accessibility rules ask), a
/// little in from the doorway's edge.
const CHAIR_LONG: f64 = 1.22;
const CHAIR_DEEP: f64 = 0.76;
const CHAIR_OFF: f64 = 0.08;
/// The rail on the wall along a wheelchair space: its height and how far
/// it stands off the wall.
const CHAIR_RAIL: f64 = 0.85;
const CHAIR_RAIL_OFF: f64 = 0.07;
/// The poles up each doorway's edges by the wall: how far in from the
/// edge and from the wall at the ceiling.
const DOOR_POLE_IN: f64 = 0.06;
const DOOR_POLE_OFF: f64 = 0.07;
/// The clear way a wheelchair needs from the doorway to its space.
#[cfg_attr(not(test), allow(dead_code))]
const CHAIR_WAY: f64 = 0.81;
/// The panel beside each doorway, where the leaves slide in: as long as
/// the pocket, from the doorway's edge to the first window.
const PANEL: f64 = super::POCKET;
/// What's on it: a dark metal kick plate at its foot, a display high
/// up, and (by the wheelchair spaces) the emergency notice in its frame
/// and the access sign. Heights over the floor and places out from the
/// doorway's edge, metres.
const KICK: f64 = 0.28;
const DISPLAY_Y: (f64, f64) = (1.5, 1.78);
const DISPLAY_X: (f64, f64) = (0.1, 0.42);
const NOTICE_Y: (f64, f64) = (0.95, 1.5);
const NOTICE_X: (f64, f64) = (0.14, 0.52);
const SIGN_Y: (f64, f64) = (0.55, 0.71);
const SIGN_X: (f64, f64) = (0.25, 0.41);
/// The saloon's lamps along each ceiling strip: each about this long,
/// with this gap between.
const LAMP: f64 = 1.8;
const LAMP_GAP: f64 = 0.05;
/// Where the side walls round over into the ceiling's slopes: from this
/// height on the wall to [`SHOULDER_IN`] of the way down the slope from
/// the flat middle.
const SHOULDER: f64 = DOOR_TOP;
const SHOULDER_IN: f64 = 0.75;
/// The light strips across the slope, as fractions from the flat middle
/// toward the wall: narrow, at the ceiling's edge by the shoulder.
const STRIP: (f64, f64) = (0.44, 0.69);
/// How far the kick ledge along the foot of the walls stands out.
const LEDGE: f64 = 0.07;
/// The end doors' window: half across, and from and to over the rail
/// top.
const END_WINDOW: f64 = 0.25;
const END_WINDOW_Y: (f64, f64) = (1.78, 2.62);
const KICKS: Color3 = Color3::new(0.3, 0.31, 0.32);
const GANGWAY: Color3 = Color3::new(0.05, 0.05, 0.055);
const JOINTS: Color3 = Color3::new(0.2, 0.2, 0.21);

/// The inside of the side wall at height `y`: upright to the waist, then
/// leaning in with the body.
pub(super) fn wall_at(y: f64) -> f64 {
    side_at(y) - (HALF_WIDTH - WALL)
}

/// The ceiling's height `z` across the car.
#[cfg(test)]
pub(super) fn ceiling_at(z: f64) -> f64 {
    let z = z.abs();
    if z <= CEILING_FLAT {
        CEILING_MIDDLE
    } else {
        let t = (z - CEILING_FLAT) / (wall_at(CEILING) - CEILING_FLAT);
        CEILING_MIDDLE + (CEILING - CEILING_MIDDLE) * t.min(1.0)
    }
}

/// A side wall's piece from `x` along and `y` up, both sides, facing in,
/// following the wall's lean.
fn wall(body: &mut Body, x: (f64, f64), y: (f64, f64)) {
    let mut cuts = vec![y.0];
    if y.0 < WAIST && y.1 > WAIST {
        cuts.push(WAIST);
    }
    cuts.push(y.1);
    for w in cuts.windows(2) {
        let (ya, yb) = (w[0], w[1]);
        for s in [-1.0, 1.0] {
            let (za, zb) = (s * wall_at(ya), s * wall_at(yb));
            let normal = DVec3::new(0.0, (zb - za) * s, -(yb - ya) * s).normalize();
            quad(
                body,
                [
                    DVec3::new(x.0, ya, za),
                    DVec3::new(x.1, ya, za),
                    DVec3::new(x.1, yb, zb),
                    DVec3::new(x.0, yb, zb),
                ],
                normal,
            );
        }
    }
}

/// A flat piece on side `s`'s wall, `off` in from it, from `x` along and
/// `y` over the floor (metres), facing in and following the wall's lean;
/// its uvs across it whole (u along the car, flipped with `flip`, v down).
fn on_wall(body: &mut Body, x: (f64, f64), y: (f64, f64), s: f64, off: f64, flip: bool) {
    let mut cuts = vec![FLOOR + y.0];
    if FLOOR + y.0 < WAIST && FLOOR + y.1 > WAIST {
        cuts.push(WAIST);
    }
    cuts.push(FLOOR + y.1);
    let (u0, u1) = if flip { (1.0, 0.0) } else { (0.0, 1.0) };
    let v = |h: f64| ((FLOOR + y.1 - h) / (y.1 - y.0)) as f32;
    for w in cuts.windows(2) {
        let (ya, yb) = (w[0], w[1]);
        let (za, zb) = (s * (wall_at(ya) - off), s * (wall_at(yb) - off));
        let normal = DVec3::new(0.0, (zb - za) * s, -(yb - ya) * s).normalize();
        quad(
            body,
            [
                DVec3::new(x.0, ya, za),
                DVec3::new(x.1, ya, za),
                DVec3::new(x.1, yb, zb),
                DVec3::new(x.0, yb, zb),
            ],
            normal,
        );
        let n = body.uvs.len();
        body.uvs[n - 4..].copy_from_slice(&[[u0, v(ya)], [u1, v(ya)], [u1, v(yb)], [u0, v(yb)]]);
    }
}

/// The saloon as laid out: what it's drawn with, and what the layout's
/// checks need (the padded pieces, the light strips' corners, the steel).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Saloon {
    pub parts: Vec<Part>,
    pub solids: Vec<Solid>,
    /// Each seat pair's middle.
    pub pairs: Vec<DVec3>,
    /// Each place's crease middle and which way it faces.
    pub places: Vec<(DVec3, DVec3)>,
    /// The glass screens as boxes, and the wheelchair spaces' floor
    /// (from, to along the car; side).
    pub screens: Vec<Solid>,
    pub chairs: Vec<((f64, f64), f64)>,
    pub lights: Vec<[DVec3; 4]>,
    pub steel: Steel,
    pub handles: Body,
    /// The doorways and the bays between them, (from, to) along the car.
    pub doors: Vec<(f64, f64)>,
}

/// The saloon's parts, from the coupled end to the cab's back wall (or
/// the other end when it has no cab).
pub(super) fn fit(cab: bool) -> Vec<Part> {
    let mut saloon = layout(cab);
    saloon.parts.push(Part::finished(
        "CarSeatHandles",
        std::mem::take(&mut saloon.handles),
        super::stainless(POLES),
    ));
    saloon.parts
}

/// The saloon laid out (see [`fit`]).
pub(super) fn layout(cab: bool) -> Saloon {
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
        wall(&mut room, (from, a), (high, SHOULDER));
        from = b;
    }
    wall(&mut room, (from, x1), (FLOOR, low));
    wall(&mut room, (from, x1), (high, SHOULDER));
    // Each doorway's sides and head, closing the wall's hollow back to the
    // leaves' track (the leaves run on outside it), and its threshold.
    for &(a, b) in &doors {
        for s in [-1.0, 1.0] {
            for (x, facing) in [(a, 1.0), (b, -1.0)] {
                for (ya, yb) in [(FLOOR, WAIST), (WAIST, DOOR_TOP)] {
                    quad(
                        &mut room,
                        [
                            DVec3::new(x, ya, s * wall_at(ya)),
                            DVec3::new(x, ya, s * (side_at(ya) - 0.034)),
                            DVec3::new(x, yb, s * (side_at(yb) - 0.034)),
                            DVec3::new(x, yb, s * wall_at(yb)),
                        ],
                        DVec3::X * facing,
                    );
                }
            }
            quad(
                &mut room,
                [
                    DVec3::new(a, DOOR_TOP, s * wall_at(DOOR_TOP)),
                    DVec3::new(b, DOOR_TOP, s * wall_at(DOOR_TOP)),
                    DVec3::new(b, DOOR_TOP, s * (side_at(DOOR_TOP) - 0.034)),
                    DVec3::new(a, DOOR_TOP, s * (side_at(DOOR_TOP) - 0.034)),
                ],
                -DVec3::Y,
            );
        }
    }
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
    // Each window's corners rounded on the wall, in a thick black rubber
    // turned back to the glass.
    let mut window_rubber = Body::default();
    for (a, b) in side_windows(cab).into_iter().filter(|w| w.1 < x1) {
        for s in [-1.0, 1.0] {
            super::windows::surround(
                &mut room,
                &mut window_rubber,
                s,
                ((a, b), (low, high)),
                &|y| wall_at(y) - 0.002,
                &|y| side_at(y) - 0.03,
                -1.0,
                (super::WINDOW_ROUND + 0.03, 0.05),
            );
        }
    }
    // Each end's wall, following the section inside.
    for (x, facing) in [(x0, 1.0), (x1, -1.0)] {
        let rows = [FLOOR, WAIST, CEILING];
        for w in rows.windows(2) {
            let (ya, yb) = (w[0], w[1]);
            quad(
                &mut room,
                [
                    DVec3::new(x, ya, -wall_at(ya)),
                    DVec3::new(x, ya, wall_at(ya)),
                    DVec3::new(x, yb, wall_at(yb)),
                    DVec3::new(x, yb, -wall_at(yb)),
                ],
                DVec3::X * facing,
            );
        }
        quad(
            &mut room,
            [
                DVec3::new(x, CEILING, -wall_at(CEILING)),
                DVec3::new(x, CEILING, wall_at(CEILING)),
                DVec3::new(x, CEILING_MIDDLE, CEILING_FLAT),
                DVec3::new(x, CEILING_MIDDLE, -CEILING_FLAT),
            ],
            DVec3::X * facing,
        );
    }
    let mut bulkheads = Body::default();
    let (mut end_glass, mut end_frames, mut gangways) =
        (Body::default(), Body::default(), Body::default());
    for (x, facing) in [(x0, 1.0), (x1, -1.0)] {
        // An end door (to the next car, or the cab), a little proud, round
        // a window in a dark frame; the dim gangway beyond it.
        let x = x + facing * 0.012;
        let (w, (wy0, wy1)) = (END_WINDOW, END_WINDOW_Y);
        for (a, b) in [
            ([-0.42, FLOOR], [0.42, wy0]),
            ([-0.42, wy1], [0.42, DOOR_TOP - 0.05]),
            ([-0.42, wy0], [-w, wy1]),
            ([w, wy0], [0.42, wy1]),
        ] {
            shapes::add(
                &mut bulkheads,
                shapes::mbox(
                    [x - 0.01, b[1].min(a[1]), a[0]],
                    [x + 0.01, b[1].max(a[1]), b[0]],
                    0.004,
                    false,
                ),
            );
        }
        let f = 0.03;
        for (a, b) in [
            ([-w - f, wy0 - f], [w + f, wy0]),
            ([-w - f, wy1], [w + f, wy1 + f]),
            ([-w - f, wy0], [-w, wy1]),
            ([w, wy0], [w + f, wy1]),
        ] {
            shapes::add(
                &mut end_frames,
                shapes::mbox(
                    [x - 0.016, a[1], a[0]],
                    [x + 0.016, b[1], b[0]],
                    0.006,
                    false,
                ),
            );
        }
        let pane = |x: f64| {
            [
                DVec3::new(x, wy0, -w),
                DVec3::new(x, wy0, w),
                DVec3::new(x, wy1, w),
                DVec3::new(x, wy1, -w),
            ]
        };
        quad(&mut end_glass, pane(x), DVec3::X * facing);
        let behind = x - facing * 0.1;
        quad(&mut gangways, pane(behind), DVec3::X * facing);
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
            // Out to the leaves, a threshold.
            strip(
                &mut aisle,
                (a, b),
                (s * (AISLE_EDGE - 0.04), s * (HALF_WIDTH - 0.005)),
            );
        }
    }
    // The ceiling: flat down the middle, sloping down to the walls, the
    // light strips along the slopes' tops and the advertising cards
    // along their feet.
    let mut ceiling = Body::default();
    let (mut light_body, mut cards) = (Body::default(), Body::default());
    let mut light_quads = Vec::new();
    let flat = CEILING_FLAT;
    let wall_top = wall_at(CEILING);
    quad(
        &mut ceiling,
        [
            DVec3::new(x0, CEILING_MIDDLE, -flat),
            DVec3::new(x1, CEILING_MIDDLE, -flat),
            DVec3::new(x1, CEILING_MIDDLE, flat),
            DVec3::new(x0, CEILING_MIDDLE, flat),
        ],
        -DVec3::Y,
    );
    for s in [-1.0, 1.0] {
        let normal =
            DVec3::new(0.0, -(wall_top - flat), -s * (CEILING_MIDDLE - CEILING)).normalize();
        // On the slope, `t` of the way from the flat middle to the wall.
        let slope = |t: f64| {
            DVec2::new(
                flat + (wall_top - flat) * t,
                CEILING_MIDDLE + (CEILING - CEILING_MIDDLE) * t,
            )
        };
        let foot = slope(SHOULDER_IN);
        quad(
            &mut ceiling,
            [
                DVec3::new(x0, CEILING_MIDDLE, s * flat),
                DVec3::new(x1, CEILING_MIDDLE, s * flat),
                DVec3::new(x1, foot.y, s * foot.x),
                DVec3::new(x0, foot.y, s * foot.x),
            ],
            normal,
        );
        // The shoulder: the wall rounding over into the slope, a curve
        // from the wall's top to the slope's foot about their corner,
        // smooth shaded.
        let (top, corner) = (
            DVec2::new(wall_at(SHOULDER), SHOULDER),
            DVec2::new(wall_top, CEILING),
        );
        let curve = |t: f64| {
            let point = top * (1.0 - t) * (1.0 - t) + corner * 2.0 * t * (1.0 - t) + foot * t * t;
            let way = (corner - top) * (1.0 - t) + (foot - corner) * t;
            // Square to the curve, in toward the aisle and down.
            let way = way.normalize();
            (point, DVec3::new(0.0, -way.x.abs(), -s * way.y.abs()))
        };
        const BENDS: usize = 8;
        for k in 0..BENDS {
            let (a, na) = curve(k as f64 / BENDS as f64);
            let (b, nb) = curve((k + 1) as f64 / BENDS as f64);
            quad(
                &mut ceiling,
                [
                    DVec3::new(x0, a.y, s * a.x),
                    DVec3::new(x1, a.y, s * a.x),
                    DVec3::new(x1, b.y, s * b.x),
                    DVec3::new(x0, b.y, s * b.x),
                ],
                (na + nb).normalize(),
            );
            let n = ceiling.normals.len();
            for (k, nv) in [na, na, nb, nb].into_iter().enumerate() {
                ceiling.normals[n - 4 + k] = [nv.x as f32, nv.y as f32, nv.z as f32];
            }
        }
        // The diffusers: narrow strips at the ceiling's edge, just under
        // the slope, lit.
        let along = |t: f64| {
            let p = slope(t);
            DVec3::new(0.0, p.y, s * p.x) + normal * 0.012
        };
        // Long lamps, as on the real cars, a short break between each.
        let (p, q) = (along(STRIP.0), along(STRIP.1));
        let (run0, run1) = (x0 + 0.25, x1 - 0.25);
        let n = ((run1 - run0 + LAMP_GAP) / (LAMP + LAMP_GAP))
            .round()
            .max(1.0);
        let lamp = (run1 - run0 - LAMP_GAP * (n - 1.0)) / n;
        for k in 0..n as usize {
            let xa = run0 + k as f64 * (lamp + LAMP_GAP);
            let corners = [
                p + DVec3::X * xa,
                p + DVec3::X * (xa + lamp),
                q + DVec3::X * (xa + lamp),
                q + DVec3::X * xa,
            ];
            quad(&mut light_body, corners, normal);
            light_quads.push(corners);
        }
        // The cards: a strip leaning out over the windows.
        let (ya, yb) = (high + 0.01, CEILING - 0.02);
        let (za, zb) = (s * (wall_at(ya) - 0.01), s * (wall_at(yb) - 0.12));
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
    let (mut screens, mut displays) = (Body::default(), Body::default());
    let mut seating = Seating::default();
    // Each middle bay, each side: by each doorway either a screen with
    // two sideways priority seats behind it, or (one side of the middle
    // doorway, the other side in the next bay) a wheelchair space and
    // then the priority seats; rows across the car between them.
    let mut screen_at: Vec<(f64, f64)> = Vec::new();
    let mut chairs: Vec<((f64, f64), f64)> = Vec::new();
    let mut ends: Vec<(f64, f64)> = Vec::new();
    for (k, w) in doors.windows(2).enumerate() {
        let (a, b) = (w[0].1, w[1].0);
        // The first bay's space at its end, the next bay's at its start:
        // both by the middle doorway, on opposite sides.
        let (chair_side, chair_by_b) = if k == 0 { (-1.0, true) } else { (1.0, false) };
        for s in [-1.0, 1.0] {
            let mut room = (a, b);
            for by_b in [false, true] {
                let (edge, inward) = if by_b { (b, -1.0) } else { (a, 1.0) };
                let start = if s == chair_side && by_b == chair_by_b {
                    let far = edge + inward * (CHAIR_OFF + CHAIR_LONG);
                    let near = edge + inward * CHAIR_OFF;
                    chairs.push(((near.min(far), near.max(far)), s));
                    far + inward * 0.04
                } else {
                    let x = edge + inward * SCREEN_OFF;
                    screen_at.push((x, s));
                    x + inward * 0.06
                };
                let end = start + inward * PRIORITY;
                seating.bench((start.min(end), start.max(end)), s);
                ends.push((end, s));
                if by_b {
                    room.1 = end;
                } else {
                    room.0 = end;
                }
            }
            seating.rows(room, s);
        }
    }
    // The end bays: benches along both walls.
    let clear = SCREEN_OFF + 0.06;
    let end_bays = [
        (x0 + 0.1, doors[0].0 - clear),
        (doors[2].1 + clear, x1 - 0.1),
    ];
    for (a, b) in end_bays {
        for s in [-1.0, 1.0] {
            seating.bench((a, b), s);
        }
    }
    // The end bays' screens.
    for s in [-1.0, 1.0] {
        screen_at.push((doors[0].0 - SCREEN_OFF, s));
        screen_at.push((doors[2].1 + SCREEN_OFF, s));
    }
    let steel = &mut seating.steel;
    let mut screen_boxes = Vec::new();
    for &(x, s) in &screen_at {
        screen(&mut screens, steel, x, s);
        let (zi, zo) = (POLE_LINE + 0.045, wall_at(FLOOR + SCREEN_LOW) - 0.04);
        screen_boxes.push(Solid {
            centre: DVec3::new(
                x,
                FLOOR + (SCREEN_LOW + SCREEN_HIGH) / 2.0,
                s * (zi + zo) / 2.0,
            ),
            axes: [DVec3::X, DVec3::Y, DVec3::Z],
            half: [0.02, (SCREEN_HIGH - SCREEN_LOW) / 2.0, (zo - zi) / 2.0],
        });
    }
    // A pole at the far end of each run of priority seats, from the
    // floor to the rail, as on the real cars.
    for &(x, s) in &ends {
        stanchion(steel, x, s);
    }
    // Poles up each doorway's edges by the wall, floor to ceiling, but
    // where a wheelchair rolls past into its space.
    for &(a, b) in &doors {
        for x in [a - DOOR_POLE_IN, b + DOOR_POLE_IN] {
            for s in [-1.0, 1.0] {
                let by_chair = chairs
                    .iter()
                    .any(|&((p, q), side)| side == s && x > p - 0.3 && x < q + 0.3);
                if by_chair {
                    continue;
                }
                let z = s * (wall_at(CEILING) - DOOR_POLE_OFF);
                let (foot, top) = (DVec3::new(x, FLOOR, z), DVec3::new(x, CEILING, z));
                steel.bar(&[foot, top], POLE);
                steel.flange(foot, DVec3::Y, POLE);
                steel.flange(top, -DVec3::Y, POLE);
            }
        }
    }
    // Each wheelchair space: a blue mat on the floor and a rail along
    // the wall.
    let mut mats = Body::default();
    for &((a, b), s) in &chairs {
        let (z0, z1) = (s * (WALL - 0.01), s * (WALL - 0.01 - CHAIR_DEEP));
        let y = FLOOR + 0.004;
        quad(
            &mut mats,
            [
                DVec3::new(a, y, z1),
                DVec3::new(b, y, z1),
                DVec3::new(b, y, z0),
                DVec3::new(a, y, z0),
            ],
            DVec3::Y,
        );
        let n = mats.uvs.len();
        mats.uvs[n - 4..].copy_from_slice(&[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
        let y = FLOOR + CHAIR_RAIL;
        let (w, z) = (s * wall_at(y), s * (wall_at(y) - CHAIR_RAIL_OFF));
        let (xa, xb) = (a + 0.15, b - 0.15);
        steel.bent(
            &[
                DVec3::new(xa, y, w),
                DVec3::new(xa, y, z),
                DVec3::new(xb, y, z),
                DVec3::new(xb, y, w),
            ],
            TUBE,
            0.05,
        );
        for x in [xa, xb] {
            steel.flange(DVec3::new(x, y, w), DVec3::new(0.0, 0.0, -s), TUBE);
        }
    }
    // The panels beside each doorway, and the joints between the lower
    // wall's panels.
    let (mut kicks, mut joints, mut notices, mut access) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    let mut notice_frames = Body::default();
    for &(a, b) in &doors {
        for (edge, inward) in [(a, -1.0), (b, 1.0)] {
            let span = |(p, q): (f64, f64)| {
                let (x0, x1) = (edge + inward * p, edge + inward * q);
                (x0.min(x1), x0.max(x1))
            };
            for s in [-1.0, 1.0] {
                // Uvs run along the car as seen from inside: flipped on
                // one side.
                let flip = s > 0.0;
                let chair = chairs
                    .iter()
                    .any(|&((p, q), side)| side == s && edge > p - 0.3 && edge < q + 0.3);
                on_wall(&mut displays, span(DISPLAY_X), DISPLAY_Y, s, 0.012, flip);
                let grow = |(p, q): (f64, f64), by: f64| (p - by, q + by);
                on_wall(
                    &mut notice_frames,
                    span(grow(DISPLAY_X, 0.02)),
                    grow(DISPLAY_Y, 0.02),
                    s,
                    0.008,
                    flip,
                );
                if chair {
                    on_wall(&mut notices, span(NOTICE_X), NOTICE_Y, s, 0.012, flip);
                    on_wall(
                        &mut notice_frames,
                        span(grow(NOTICE_X, 0.025)),
                        grow(NOTICE_Y, 0.025),
                        s,
                        0.008,
                        flip,
                    );
                    on_wall(&mut access, span(SIGN_X), SIGN_Y, s, 0.006, flip);
                }
                // The joint at the panel's far edge.
                on_wall(
                    &mut joints,
                    span((PANEL - 0.004, PANEL + 0.004)),
                    (KICK, WINDOW_BOTTOM - FLOOR - 0.03),
                    s,
                    0.002,
                    false,
                );
            }
        }
    }
    // The kick ledge: a boxed run of dark steel along the foot of each
    // wall between the doorways, its top a shelf.
    let mut from = x0;
    for &(a, b) in doors.iter().chain([(x1, x1)].iter()) {
        for s in [-1.0, 1.0] {
            let (zi, zo) = (s * (WALL - LEDGE), s * WALL);
            shapes::add(
                &mut kicks,
                shapes::mbox(
                    [from, FLOOR - 0.01, zi.min(zo)],
                    [a, FLOOR + KICK, zi.max(zo)],
                    0.01,
                    false,
                ),
            );
        }
        from = b;
    }
    // A joint under each pillar between windows.
    let windows: Vec<(f64, f64)> = side_windows(cab).into_iter().filter(|w| w.1 < x1).collect();
    for w in windows.windows(2) {
        let x = (w[0].1 + w[1].0) / 2.0;
        if w[1].0 - w[0].1 < 0.5 {
            for s in [-1.0, 1.0] {
                on_wall(
                    &mut joints,
                    (x - 0.004, x + 0.004),
                    (KICK, WINDOW_BOTTOM - FLOOR - 0.03),
                    s,
                    0.002,
                    false,
                );
            }
        }
    }
    // The grab rails overhead, the car's length either side of the
    // aisle: each end bent up to a flange on the ceiling, and hangers
    // down to it between the poles that already hold it up.
    for s in [-1.0, 1.0] {
        let z = s * RAIL_LINE;
        let (xa, xb) = (x0 + 0.3, x1 - 0.3);
        steel.bar(
            &[
                DVec3::new(xa, CEILING_MIDDLE, z),
                DVec3::new(xa + 0.12, RAIL_AT, z),
                DVec3::new(xb - 0.12, RAIL_AT, z),
                DVec3::new(xb, CEILING_MIDDLE, z),
            ],
            POLE,
        );
        for x in [xa, xb] {
            steel.flange(DVec3::new(x, CEILING_MIDDLE, z), -DVec3::Y, POLE);
        }
        let held: Vec<f64> = steel
            .joints
            .iter()
            .filter(|(p, _)| (p.y - RAIL_AT).abs() < 0.01 && (p.z - z).abs() < 0.01)
            .map(|(p, _)| p.x)
            .collect();
        let mut x = xa + 0.6;
        while x < xb - 0.5 {
            if held.iter().all(|&p| (p - x).abs() > 0.6) {
                let at = DVec3::new(x, RAIL_AT, z);
                steel.bar(&[at, DVec3::new(x, CEILING_MIDDLE, z)], POLE * 0.8);
                steel.tee(at, DVec3::X, POLE);
                steel.flange(DVec3::new(x, CEILING_MIDDLE, z), -DVec3::Y, POLE * 0.8);
            }
            x += 1.1;
        }
    }
    // A display high on each end wall over the door, facing down the
    // car: a dark case, and its face (CarEndSigns) where the line's next
    // stop shows.
    let mut end_signs = Body::default();
    for (x, facing) in [(x0, 1.0), (x1, -1.0)] {
        let x = x + facing * 0.03;
        let (y0, y1) = (DOOR_TOP - 0.02, DOOR_TOP + 0.11);
        shapes::add(
            &mut displays,
            shapes::mbox([x - 0.02, y0, -0.5], [x + 0.02, y1, 0.5], 0.008, false),
        );
        let face = x + facing * 0.021;
        quad(
            &mut end_signs,
            [
                DVec3::new(face, y0 + 0.02, -facing * 0.46),
                DVec3::new(face, y0 + 0.02, facing * 0.46),
                DVec3::new(face, y1 - 0.02, facing * 0.46),
                DVec3::new(face, y1 - 0.02, -facing * 0.46),
            ],
            DVec3::X * facing,
        );
        let n = end_signs.uvs.len();
        end_signs.uvs[n - 4..].copy_from_slice(&[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
    }
    let looked = |name, body, material, color| Part::new(name, body, material, color);
    let textured = |image, tint: f32, roughness| ModelMaterial {
        base_color: [tint, tint, tint, 1.0],
        base_color_texture: Some(image),
        metalness: 0.0,
        roughness,
        ..ModelMaterial::default()
    };
    let seats = ModelMaterial {
        normal_texture: Some(looks::metro_cloth_normal()),
        normal_scale: 1.0,
        roughness_texture: Some(ChannelTexture::new(
            looks::metro_cloth_roughness(),
            Channel::Red,
        )),
        ..textured(looks::metro_cloth(), 1.0, 1.0)
    };
    let (bars, handles) = seating.steel.draw();
    let fittings = std::mem::take(&mut seating.steel.fittings);
    let parts = vec![
        Part::finished("CarInteriors", room, {
            // Bright, with a slight sheen.
            let mut look = crate::sketch::material_look(Material::SmoothPlastic, WALLS);
            look.roughness = 0.38;
            look
        }),
        looked(
            "CarBulkheads",
            bulkheads,
            Material::SmoothPlastic,
            BULKHEADS,
        ),
        Part::finished(
            "CarFloors",
            floors,
            textured(looks::metro_floor(), 1.0, FLOOR_ROUGH),
        ),
        Part::finished(
            "CarAisles",
            aisle,
            textured(looks::metro_floor(), 1.0, FLOOR_ROUGH),
        ),
        Part::finished("CarCeilings", ceiling, {
            // Lit through by the diffusers either side, as a real one is.
            let mut look = crate::sketch::material_look(Material::SmoothPlastic, CEILINGS);
            look.emissive = [0.12, 0.12, 0.115];
            look
        }),
        looked("CarCeilingLights", light_body, Material::Neon, LIGHTS),
        looked("CarCards", cards, Material::SmoothPlastic, CARDS),
        Part::finished("CarWindowSurrounds", window_rubber, super::rubber()),
        Part::finished("CarEndDoorFrames", end_frames, super::stainless(FRAMES)),
        Part::new("CarEndDoorGlass", end_glass, Material::Glass, super::GLASS),
        looked("CarGangways", gangways, Material::SmoothPlastic, GANGWAY),
        Part::finished(
            "CarEndSigns",
            end_signs,
            ModelMaterial {
                base_color: [1.0, 1.0, 1.0, 1.0],
                base_color_texture: Some(looks::metro_end_sign()),
                emissive: [1.0, 1.0, 1.0],
                emissive_texture: Some(looks::metro_end_sign()),
                metalness: 0.0,
                roughness: 0.4,
                ..ModelMaterial::default()
            },
        ),
        Part::finished("CarSeats", seating.padded, seats),
        looked(
            "CarSeatFrames",
            seating.frames,
            Material::SmoothPlastic,
            FRAMES,
        ),
        Part::finished("CarGrabPoles", bars, satin()),
        Part::finished("CarPoleFittings", fittings, satin()),
        Part::finished(
            "CarScreens",
            screens,
            ModelMaterial {
                base_color: [1.0, 1.0, 1.0, 1.0],
                base_color_texture: Some(looks::frosted_screen()),
                alpha_mode: AlphaMode::Blend,
                metalness: 0.0,
                roughness: 0.12,
                ..ModelMaterial::default()
            },
        ),
        looked("CarDisplays", displays, Material::SmoothPlastic, DISPLAYS),
        Part::finished(
            "CarWheelchairSpaces",
            mats,
            ModelMaterial {
                base_color_texture: Some(looks::metro_chair_mat()),
                alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
                metalness: 0.0,
                roughness: 0.85,
                ..ModelMaterial::default()
            },
        ),
        Part::finished("CarKickPlates", kicks, super::stainless(KICKS)),
        looked("CarWallJoints", joints, Material::SmoothPlastic, JOINTS),
        looked(
            "CarNoticeFrames",
            notice_frames,
            Material::SmoothPlastic,
            FRAMES,
        ),
        Part::finished(
            "CarNotices",
            notices,
            textured(looks::metro_notice(), 1.0, 0.6),
        ),
        Part::finished(
            "CarAccessSigns",
            access,
            textured(looks::metro_chair_sign(), 1.0, 0.6),
        ),
    ];
    Saloon {
        parts,
        solids: seating.solids,
        pairs: seating.pairs,
        places: seating.places,
        screens: screen_boxes,
        chairs,
        lights: light_quads,
        steel: seating.steel,
        handles,
        doors,
    }
}

/// The poles' and rails' steel: brushed to a satin, so the lights
/// spread along them instead of flaring white. (The tubes carry no uvs,
/// so a brushed texture wouldn't show on them.)
fn satin() -> ModelMaterial {
    ModelMaterial {
        base_color: [POLES.r, POLES.g, POLES.b, 1.0],
        metalness: 0.75,
        roughness: 0.5,
        ..ModelMaterial::default()
    }
}

/// A glass screen at `x` on side `s` beside a doorway, from near the
/// wall to the aisle: a stainless frame round its glass, clamped at two
/// heights to a pole that stands on a flange on the floor and meets the
/// rail overhead in a tee.
fn screen(glass: &mut Body, steel: &mut Steel, x: f64, s: f64) {
    let (y0, y1) = (FLOOR + SCREEN_LOW, FLOOR + SCREEN_HIGH);
    let zp = s * POLE_LINE;
    let aisle = s * (POLE_LINE + 0.045);
    let outer = |y: f64| s * (wall_at(y) - 0.04);
    let corners = [
        DVec3::new(x, y0, aisle),
        DVec3::new(x, y0, outer(y0)),
        DVec3::new(x, y1, outer(y1)),
        DVec3::new(x, y1, aisle),
    ];
    // The glass, a little inside its frame.
    let inset = |p: DVec3, toward: DVec3| p + (toward - p).normalize() * 0.012;
    let middle = (corners[0] + corners[2]) / 2.0;
    let pane: Vec<DVec3> = corners.iter().map(|&c| inset(c, middle)).collect();
    for side in [-1.0, 1.0] {
        let shift = DVec3::X * side * 0.006;
        quad(
            glass,
            [
                pane[0] + shift,
                pane[1] + shift,
                pane[2] + shift,
                pane[3] + shift,
            ],
            DVec3::X * side,
        );
        // Its print across from the aisle to the wall, top to foot.
        let n = glass.uvs.len();
        glass.uvs[n - 4..].copy_from_slice(&[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
    }
    // The frame, one loop of tube from the lower clamp round and back.
    let (c0, c1) = (y0 + 0.21, y1 - 0.27);
    steel.bent(
        &[
            DVec3::new(x, c0, aisle),
            corners[0],
            corners[1],
            corners[2],
            corners[3],
            DVec3::new(x, c0, aisle),
        ],
        TUBE,
        0.12,
    );
    for y in [c0, c1] {
        let (on_frame, on_pole) = (DVec3::new(x, y, aisle), DVec3::new(x, y, zp));
        steel.bar(&[on_frame, on_pole], TUBE);
        steel.tee(on_frame, DVec3::Y, TUBE);
        steel.tee(on_pole, DVec3::Y, POLE);
    }
    stanchion(steel, x, s);
}

/// A pole at `x` on side `s` on the poles' line, from a flange on the
/// floor up and bent in at its top to the rail.
fn stanchion(steel: &mut Steel, x: f64, s: f64) {
    let zp = s * POLE_LINE;
    let foot = DVec3::new(x, FLOOR, zp);
    let top = DVec3::new(x, RAIL_AT, s * RAIL_LINE);
    steel.flange(foot, DVec3::Y, POLE);
    steel.bent(
        &[
            foot,
            DVec3::new(x, RAIL_AT - 0.22, zp),
            top - DVec3::Y * 0.06,
            top,
        ],
        POLE,
        0.06,
    );
    steel.tee(top, DVec3::X, POLE);
}

/// How far under the ceiling's middle the saloon's lights hang, metres:
/// at 0.1 m the ceiling over each burned white.
const LIGHT_DROP: f64 = 0.5;

/// Where the lights that light the saloon hang, metres in the car's
/// space: two over each bay between doorways and two over each end bay.
pub(super) fn lights(cab: bool) -> Vec<DVec3> {
    let x1 = if cab { CAB_WALL } else { LENGTH / 2.0 };
    // One a bay was too few: the saloon read dim at night, and dark from
    // outside.
    [
        (-LENGTH / 2.0, DOORWAYS[0]),
        (DOORWAYS[0], DOORWAYS[1]),
        (DOORWAYS[1], DOORWAYS[2]),
        (DOORWAYS[2], x1),
    ]
    .into_iter()
    .flat_map(|(a, b)| [a + (b - a) * 0.3, a + (b - a) * 0.7])
    .map(|x| DVec3::new(x, CEILING_MIDDLE - LIGHT_DROP, 0.0))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::super::steel::Joint;
    use super::*;

    /// How far `p` is from the flat four-cornered `quad` (a rectangle).
    fn off_quad(p: DVec3, quad: &[DVec3; 4]) -> f64 {
        let (o, a, b) = (quad[0], quad[1] - quad[0], quad[3] - quad[0]);
        let d = p - o;
        let s = (d.dot(a) / a.length_squared()).clamp(0.0, 1.0);
        let t = (d.dot(b) / b.length_squared()).clamp(0.0, 1.0);
        p.distance(o + a * s + b * t)
    }

    #[test]
    fn no_bar_runs_through_a_seat_a_light_a_wall_or_the_ceiling_and_every_bar_ends_in_a_fitting() {
        for cab in [false, true] {
            let saloon = layout(cab);
            let steel = &saloon.steel;
            let near = |p: DVec3, kinds: &[Joint]| {
                steel
                    .joints
                    .iter()
                    .any(|(j, k)| kinds.contains(k) && j.distance(p) < 0.06)
            };
            let all = [Joint::Flange, Joint::Tee, Joint::Socket];
            let bars: Vec<_> = steel.bars.iter().chain(&steel.handles).collect();
            assert!(bars.len() > 100, "{}", bars.len());
            for bar in &bars {
                let r = bar.radius;
                for w in bar.points.windows(2) {
                    let steps = (w[0].distance(w[1]) / 0.01).ceil().max(1.0) as usize;
                    for k in 0..=steps {
                        let p = w[0].lerp(w[1], k as f64 / steps as f64);
                        let at = format!("{p:.3} (cab {cab})");
                        // Clear of every padded piece, but where it goes
                        // into a seat in a socket.
                        if !near(p, &[Joint::Socket]) {
                            for solid in &saloon.solids {
                                let gap = solid.distance(p);
                                assert!(gap > r - 0.002, "a bar through a seat at {at}: {gap}");
                            }
                        }
                        // Clear of the lights by a hand's thickness.
                        for quad in &saloon.lights {
                            assert!(off_quad(p, quad) > r + 0.02, "a bar by a light at {at}");
                        }
                        // Inside the ceiling, the walls and the floor,
                        // but where a flange screws it to them.
                        if !near(p, &[Joint::Flange]) {
                            assert!(
                                p.y + r <= ceiling_at(p.z) + 1e-6,
                                "into the ceiling at {at}"
                            );
                            assert!(p.z.abs() + r <= wall_at(p.y) + 1e-6, "into a wall at {at}");
                            assert!(p.y - r >= FLOOR - 1e-6, "into the floor at {at}");
                        }
                    }
                }
                // Each end in a fitting, or the bar a loop closed on one.
                let (a, b) = (bar.points[0], *bar.points.last().unwrap());
                for end in [a, b] {
                    assert!(
                        near(end, &all),
                        "a bar ending in the air at {end:.3} (cab {cab})"
                    );
                }
            }
            // At every doorway: a pole up its middle on a flange, and a
            // screen each side, each side of the car, with its own pole.
            for &(a, b) in &saloon.doors {
                let c = (a + b) / 2.0;
                let on_floor = |x: f64, z: f64| {
                    steel.joints.iter().any(|(j, k)| {
                        *k == Joint::Flange
                            && (j.y - FLOOR).abs() < 1e-6
                            && (j.x - x).abs() < 1e-6
                            && (j.z - z).abs() < 1e-6
                    })
                };
                // The doorway itself clear, as on the real cars.
                assert!(!on_floor(c, 0.0), "a pole in the doorway at {c}");
                // Beside it, a screen with its own pole each side of the
                // car, but where a wheelchair space is.
                for x in [a - SCREEN_OFF, b + SCREEN_OFF] {
                    for s in [-1.0, 1.0] {
                        let chair = saloon
                            .chairs
                            .iter()
                            .any(|&((p, q), side)| side == s && x > p - 0.6 && x < q + 0.6);
                        assert!(
                            chair || on_floor(x, s * POLE_LINE),
                            "no screen pole at {x} {s}"
                        );
                    }
                }
                // A pole up each of its edges by the wall.
                let edge_poles = steel
                    .bars
                    .iter()
                    .filter(|bar| {
                        let p = bar.points[0];
                        (p.y - FLOOR).abs() < 1e-6
                            && ((p.x - a).abs() < 0.1 || (p.x - b).abs() < 0.1)
                            && p.z.abs() > 1.0
                    })
                    .count();
                // Each but where a wheelchair space opens off it.
                let chairs_by = saloon
                    .chairs
                    .iter()
                    .filter(|&&((p, q), _)| (p - b).abs() < 0.3 || (q - a).abs() < 0.3)
                    .count();
                assert_eq!(edge_poles, 4 - chairs_by, "poles by the doorway at {c}");
            }
            // Two wheelchair spaces, by the middle doorway, one each side.
            assert_eq!(saloon.chairs.len(), 2);
            let middle = (saloon.doors[1].0 + saloon.doors[1].1) / 2.0;
            assert!(
                saloon.chairs.iter().any(|c| c.1 > 0.0) && saloon.chairs.iter().any(|c| c.1 < 0.0)
            );
            for &((p, q), s) in &saloon.chairs {
                assert!((q - p - CHAIR_LONG).abs() < 1e-9);
                // A clear way, CHAIR_WAY wide, from the doorway along the
                // wall into the space: no pole, seat or screen in it (the
                // space's own rail on the wall stands over the chair's side).
                let door = saloon
                    .doors
                    .iter()
                    .copied()
                    .min_by(|d, e| {
                        let gap = |d: (f64, f64)| (d.0 - q).abs().min((d.1 - p).abs());
                        gap(*d).total_cmp(&gap(*e))
                    })
                    .unwrap();
                let to = if door.0 > p { p } else { q };
                let from = (door.0 + door.1) / 2.0;
                let (xa, xb) = (from.min(to), from.max(to));
                let inside = |pt: DVec3| {
                    let out = wall_at(pt.y) - pt.z * s;
                    pt.x > xa
                        && pt.x < xb
                        && out > 0.1
                        && out < CHAIR_WAY + 0.1
                        && pt.y < FLOOR + 1.2
                };
                for bar in &steel.bars {
                    for w in bar.points.windows(2) {
                        for k in 0..=20 {
                            let pt = w[0].lerp(w[1], k as f64 / 20.0);
                            assert!(!inside(pt), "a bar in the wheelchair's way at {pt:.2}");
                        }
                    }
                }
                for solid in saloon.solids.iter().chain(&saloon.screens) {
                    let c = solid.centre;
                    assert!(!inside(c), "a seat in the wheelchair's way at {c:.2}");
                }
                assert!(
                    ((p + q) / 2.0 - middle).abs() < 2.5,
                    "a wheelchair space at {p}"
                );
            }
            // In every bay between doorways, a pole from each seat pair
            // up to the rail: as many as there are pairs.
            for w in saloon.doors.windows(2) {
                let (x0, x1) = (w[0].1, w[1].0);
                for s in [-1.0, 1.0] {
                    // Inside the doorways' screens, whose poles aren't pairs'.
                    let clear = SCREEN_OFF + 0.1;
                    let inside = |p: DVec3| p.x > x0 + clear && p.x < x1 - clear && p.z * s > 0.0;
                    let poles = steel
                        .bars
                        .iter()
                        .filter(|bar| {
                            let (a, b) = (bar.points[0], *bar.points.last().unwrap());
                            inside(a) && (b.y - RAIL_AT).abs() < 1e-6 && a.y < FLOOR + 0.5
                        })
                        .count();
                    let pairs = saloon.pairs.iter().filter(|p| inside(**p)).count();
                    assert!(pairs >= 2, "{pairs} pairs in the bay at {x0}");
                    assert!(poles >= pairs, "a pole for each pair at {x0}");
                }
            }
        }
    }

    #[test]
    fn a_tall_riders_knees_clear_every_seat_and_screen_in_front() {
        for cab in [false, true] {
            let saloon = layout(cab);
            assert!(saloon.places.len() > 40, "{} places", saloon.places.len());
            for &(crease, forward) in &saloon.places {
                // The knee: a tall rider's thigh's length out from the back,
                // across the knee's width either side.
                let side = forward.cross(DVec3::Y).normalize();
                for across in [-0.1, 0.0, 0.1] {
                    let knee = crease
                        + forward * KNEE.0
                        + side * across
                        + DVec3::Y * (FLOOR + KNEE.1 - crease.y);
                    let at = format!("{crease:.2} facing {forward:.0} (cab {cab})");
                    for solid in saloon.solids.iter().chain(&saloon.screens) {
                        let gap = solid.distance(knee);
                        assert!(gap > 0.05, "knees {gap:.3} from a seat or screen at {at}");
                    }
                    assert!(
                        knee.z.abs() < wall_at(knee.y) - 0.05,
                        "knees in the wall at {at}"
                    );
                }
                // Room for the feet: a pitch out from the back, on the floor
                // in the car and on no wheelchair space.
                let toe = crease + forward * (PITCH - 0.1);
                assert!(toe.z.abs() < WALL, "feet in the wall at {crease:.2}");
                for &((a, b), s) in &saloon.chairs {
                    let on = toe.x > a && toe.x < b && toe.z * s > WALL - CHAIR_DEEP;
                    assert!(!on, "feet on a wheelchair space at {crease:.2}");
                }
            }
        }
    }

    #[test]
    fn the_seat_handles_are_a_part_of_their_own() {
        let parts = fit(false);
        let handles = parts.iter().find(|p| p.name == "CarSeatHandles").unwrap();
        assert!(!handles.body.indices.is_empty());
        // The poles stand on without them.
        let poles = parts.iter().find(|p| p.name == "CarGrabPoles").unwrap();
        assert!(!poles.body.indices.is_empty());
    }
}
