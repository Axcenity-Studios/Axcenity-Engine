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
use super::seating::{POLE_LINE, Seating, Solid};
use super::steel::{POLE, Steel, TUBE};
use super::{
    CAB_WALL, DOOR_HALF, DOOR_TOP, DOORWAYS, FLOOR, HALF_WIDTH, LENGTH, WAIST, WINDOW_BOTTOM,
    WINDOW_TOP, side_at, side_windows,
};
use crate::street_kit::{Part, shapes};
use axcenity_assets::{AlphaMode, Channel, ChannelTexture, ModelMaterial};

const WALLS: Color3 = Color3::new(0.45, 0.455, 0.46);
const CEILINGS: Color3 = Color3::new(0.74, 0.74, 0.73);
const LIGHTS: Color3 = Color3::new(1.0, 0.97, 0.9);
const FRAMES: Color3 = Color3::new(0.3, 0.31, 0.32);
const POLES: Color3 = Color3::new(0.78, 0.79, 0.8);
const DISPLAYS: Color3 = Color3::new(0.02, 0.02, 0.025);
const BULKHEADS: Color3 = Color3::new(0.66, 0.67, 0.68);
const CARDS: Color3 = Color3::new(0.93, 0.93, 0.9);
const WINDOW_RUBBER: Color3 = Color3::new(0.03, 0.03, 0.035);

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

/// The saloon as laid out: what it's drawn with, and what the layout's
/// checks need (the padded pieces, the light strips' corners, the steel).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Saloon {
    pub parts: Vec<Part>,
    pub solids: Vec<Solid>,
    /// Each seat pair's middle.
    pub pairs: Vec<DVec3>,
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
        quad(
            &mut ceiling,
            [
                DVec3::new(x0, CEILING_MIDDLE, s * flat),
                DVec3::new(x1, CEILING_MIDDLE, s * flat),
                DVec3::new(x1, CEILING, s * wall_top),
                DVec3::new(x0, CEILING, s * wall_top),
            ],
            normal,
        );
        // The diffuser down most of the slope, just under it, lit.
        let along = |t: f64| {
            DVec3::new(
                0.0,
                CEILING_MIDDLE + (CEILING - CEILING_MIDDLE) * t,
                s * (flat + (wall_top - flat) * t),
            ) + normal * 0.012
        };
        let (p, q) = (along(0.08), along(0.7));
        let corners = [
            p + DVec3::X * (x0 + 0.25),
            p + DVec3::X * (x1 - 0.25),
            q + DVec3::X * (x1 - 0.25),
            q + DVec3::X * (x0 + 0.25),
        ];
        quad(&mut light_body, corners, normal);
        light_quads.push(corners);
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
    // Each bay between doorways: rows across the car, the first half
    // facing toward the bay's start, the rest toward its end.
    for w in doors.windows(2) {
        seating.rows((w[0].1 + 0.32, w[1].0 - 0.32));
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
    let steel = &mut seating.steel;
    for &(a, b) in &doors {
        for s in [-1.0, 1.0] {
            for x in [a - SCREEN_OFF, b + SCREEN_OFF] {
                screen(&mut screens, steel, x, s);
            }
        }
        let c = (a + b) / 2.0;
        // The display over the doorway, leaning out from the wall's top.
        for s in [-1.0, 1.0] {
            let z = s * (wall_at(CEILING) - 0.02);
            shapes::add(
                &mut displays,
                shapes::mbox(
                    [c - 0.48, DOOR_TOP + 0.01, z.min(z - s * 0.04)],
                    [c + 0.48, CEILING - 0.005, z.max(z - s * 0.04)],
                    0.008,
                    false,
                ),
            );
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
            textured(looks::metro_floor(), 1.0, 0.45),
        ),
        Part::finished(
            "CarAisles",
            aisle,
            textured(looks::metro_floor(), 1.0, 0.45),
        ),
        Part::finished("CarCeilings", ceiling, {
            // Lit through by the diffusers either side, as a real one is.
            let mut look = crate::sketch::material_look(Material::SmoothPlastic, CEILINGS);
            look.emissive = [0.12, 0.12, 0.115];
            look
        }),
        looked("CarCeilingLights", light_body, Material::Neon, LIGHTS),
        looked("CarCards", cards, Material::SmoothPlastic, CARDS),
        looked(
            "CarWindowSurrounds",
            window_rubber,
            Material::Rubber,
            WINDOW_RUBBER,
        ),
        Part::finished("CarSeats", seating.padded, seats),
        looked(
            "CarSeatFrames",
            seating.frames,
            Material::SmoothPlastic,
            FRAMES,
        ),
        Part::finished("CarGrabPoles", bars, super::stainless(POLES)),
        Part::finished("CarPoleFittings", fittings, super::stainless(POLES)),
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
    ];
    Saloon {
        parts,
        solids: seating.solids,
        pairs: seating.pairs,
        lights: light_quads,
        steel: seating.steel,
        handles,
        doors,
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
    // The pole, bent in at its top to the rail.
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
                for x in [a - SCREEN_OFF, b + SCREEN_OFF] {
                    for s in [-1.0, 1.0] {
                        assert!(on_floor(x, s * POLE_LINE), "no screen pole at {x} {s}");
                    }
                }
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
                    assert!(poles >= 4, "{poles} poles in the bay at {x0}");
                    assert_eq!(poles, pairs, "a pole for each pair at {x0}");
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
