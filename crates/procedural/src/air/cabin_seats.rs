//! The cabin's seats drawn in detail: the three seats either side of the
//! aisle as one model, which every row shares (one model for the rows
//! that lean back, one for those that stand upright), so the 162 seats
//! are drawn as copies of one mesh, and far away as its simpler copies
//! (`Model::from_primitives_with_copies`).
//!
//! Each seat has a soft cushion and backrest, a headrest with a cover
//! over it, a plastic shell behind with a tray table and its latch, a
//! pocket low on its back, and a lap belt lying across its cushion. The
//! three seats share four armrests, and stand on two legs under the
//! armrests between them (none under where a foot goes) with beams
//! across under the cushions. A row of three is the same either side of
//! its middle seat, so the same model serves both sides of the aisle.
//!
//! Metres. A model's own space has its middle seat's middle at X 0 and
//! its backrests' backs (at the cushion) at Z 0; heights are the
//! airliner's own.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner::in_units;
use super::airliner_skin::wound_to_normals;
use super::cabin::{
    ARM, ARM_HIGH, BACK_THICK, BACK_UPRIGHT, FLOOR, PAN_DEEP, PAN_HIGH, RECLINE_DEGREES, SEAT_WIDE,
    Solid, arm_middles, cabin, seat_middles,
};
use crate::street_kit::{Fixture, Part, put};

const FABRIC: Color3 = Color3::new(0.2, 0.33, 0.52);
const COVER: Color3 = Color3::new(0.8, 0.81, 0.82);
const SHELL: Color3 = Color3::new(0.3, 0.31, 0.33);
const TRAY: Color3 = Color3::new(0.3, 0.31, 0.33);
const POCKET: Color3 = Color3::new(0.15, 0.25, 0.4);
const ARMS: Color3 = Color3::new(0.22, 0.23, 0.25);
const DARK: Color3 = Color3::new(0.17, 0.18, 0.2);
const LEGS: Color3 = Color3::new(0.55, 0.56, 0.58);

/// A soft block: a box of `half` sizes along `axes` (unit, square) about
/// `center`, its edges round across its second and third axes by
/// `round`, and its two ends along its first axis eased in, as a cushion
/// is. Smooth normals, so it reads soft in the light.
pub(super) fn soft(center: DVec3, axes: [DVec3; 3], half: [f64; 3], round: f64) -> Body {
    soft_with(center, axes, half, round, 2)
}

/// [`soft`] with `corner` steps round each rounded edge (0 for a small
/// piece: a box eased at its ends).
pub(super) fn soft_with(
    center: DVec3,
    axes: [DVec3; 3],
    half: [f64; 3],
    round: f64,
    corner: usize,
) -> Body {
    let r = round.min(half[1]).min(half[2]) * 0.98;
    // The rounded section across (second, third axes) at `inset` in from
    // its sides: corners and the way each faces.
    let section = |inset: f64| -> Vec<(f64, f64, f64, f64)> {
        let (h1, h2) = (half[1] - inset, half[2] - inset);
        let r = (r - inset).max(0.002);
        let mut ring = Vec::new();
        for (cx, cy, start) in [
            (h1 - r, h2 - r, 0.0),
            (-(h1 - r), h2 - r, 0.5),
            (-(h1 - r), -(h2 - r), 1.0),
            (h1 - r, -(h2 - r), 1.5),
        ] {
            for k in 0..=corner {
                let a = (start + 0.5 * k as f64 / corner.max(1) as f64) * std::f64::consts::PI;
                let (s, c) = a.sin_cos();
                ring.push((cx + r * c, cy + r * s, c, s));
            }
        }
        ring
    };
    let ease = r * 0.5;
    // Rings along the first axis: eased in at both ends.
    let rings = [
        (-half[0], ease, -1.0),
        (-half[0] + ease, 0.0, 0.0),
        (half[0] - ease, 0.0, 0.0),
        (half[0], ease, 1.0),
    ];
    let mut body = Body::default();
    let push = |body: &mut Body, p: DVec3, n: DVec3, uv: [f64; 2]| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([uv[0] as f32, uv[1] as f32]);
        body.positions.len() as u32 - 1
    };
    let at = |x: f64, a: f64, b: f64| center + axes[0] * x + axes[1] * a + axes[2] * b;
    let mut starts = Vec::new();
    for &(x, inset, end) in &rings {
        let start = body.positions.len() as u32;
        for (i, &(a, b, na, nb)) in section(inset).iter().enumerate() {
            let n = (axes[1] * na + axes[2] * nb) * (1.0 - end * end * 0.6) + axes[0] * end * 0.8;
            push(
                &mut body,
                at(x, a, b),
                n.normalize(),
                [i as f64 * 0.05, x / 0.35],
            );
        }
        starts.push(start);
    }
    let n = (4 * (corner + 1)) as u32;
    for pair in starts.windows(2) {
        for i in 0..n {
            let j = (i + 1) % n;
            let (a, b, c, d) = (pair[0] + i, pair[0] + j, pair[1] + j, pair[1] + i);
            body.indices.extend([a, b, c, a, c, d]);
        }
    }
    for (&start, end) in [starts[0], starts[3]].iter().zip([-1.0, 1.0]) {
        let c = push(
            &mut body,
            at(end * half[0], 0.0, 0.0),
            axes[0] * end,
            [0.0, 0.0],
        );
        for i in 0..n {
            let j = (i + 1) % n;
            // Each cap corner faces out along the end, as flat caps do.
            body.indices.extend([c, start + i, start + j]);
        }
    }
    // The caps share their rings' corners (eased normals); flat enough
    // at a cushion's end.
    wound_to_normals(body)
}

/// The backrest's leaning frame for a lean of `lean` radians: up the
/// backrest, and through it towards its back (+Z when upright).
fn lean_axes(lean: f64) -> (DVec3, DVec3) {
    let up = DVec3::new(0.0, lean.cos(), lean.sin());
    (up, DVec3::X.cross(up))
}

/// A cross-section of a lofted piece: its middle, its two axes across
/// (unit, square to each other), its half sizes along them and the radius
/// its corners are rounded by.
struct Ring {
    at: DVec3,
    axes: (DVec3, DVec3),
    half: (f64, f64),
    round: f64,
}

/// A smooth solid through `rings` in order, each a rounded rectangle of
/// `corner` steps a corner, capped at both ends; its normals smooth,
/// from the faces round each corner.
fn loft(rings: &[Ring], corner: usize) -> Body {
    loft_pieces(rings, corner, |_, _| 0, 1).remove(0)
}

/// The points round a ring: `corner` + 1 for each corner, from its +X
/// +Y quarter round through -X to +X -Y (so the first quarter's points
/// and the last's meet on its +X side).
fn section(ring: &Ring, corner: usize) -> Vec<DVec3> {
    let (h1, h2) = ring.half;
    let r = ring.round.min(h1).min(h2) * 0.98;
    let mut points = Vec::new();
    for (c1, c2, start) in [
        (h1 - r, h2 - r, 0.0),
        (-(h1 - r), h2 - r, 0.5),
        (-(h1 - r), -(h2 - r), 1.0),
        (h1 - r, -(h2 - r), 1.5),
    ] {
        for k in 0..=corner {
            let a = (start + 0.5 * k as f64 / corner.max(1) as f64) * std::f64::consts::PI;
            let (sn, cs) = a.sin_cos();
            points.push(ring.at + ring.axes.0 * (c1 + r * cs) + ring.axes.1 * (c2 + r * sn));
        }
    }
    points
}

/// [`loft`] cut into `count` pieces of one smooth surface: the face
/// between rings `i` and `i + 1` and a ring's points `k` and `k + 1`
/// goes to piece `piece_of(i, k)`, its normals those of the whole, so
/// the pieces meet without a crease. The caps go with the faces next to
/// them on the ring's first point.
fn loft_pieces(
    rings: &[Ring],
    corner: usize,
    piece_of: impl Fn(usize, usize) -> usize,
    count: usize,
) -> Vec<Body> {
    let per = 4 * (corner + 1);
    let points: Vec<Vec<DVec3>> = rings.iter().map(|ring| section(ring, corner)).collect();
    let mut normals = vec![vec![DVec3::ZERO; per]; rings.len()];
    let mut faces = Vec::new();
    for i in 0..rings.len() - 1 {
        for k in 0..per {
            let j = (k + 1) % per;
            for t in [
                [(i, k), (i, j), (i + 1, j)],
                [(i, k), (i + 1, j), (i + 1, k)],
            ] {
                let p = t.map(|(r, c)| points[r][c]);
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                // Out from the spine.
                let mid = (rings[t[0].0].at + rings[t[2].0].at) / 2.0;
                let n = if n.dot((p[0] + p[1] + p[2]) / 3.0 - mid) < 0.0 {
                    -n
                } else {
                    n
                };
                for (r, c) in t {
                    normals[r][c] += n;
                }
                faces.push((piece_of(i, k), t));
            }
        }
    }
    let push = |body: &mut Body, p: DVec3, n: DVec3| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs
            .push([(p.x + p.z) as f32 / 0.35, p.y as f32 / 0.35]);
        body.positions.len() as u32 - 1
    };
    let mut bodies: Vec<Body> = (0..count).map(|_| Body::default()).collect();
    let mut index = vec![vec![vec![None::<u32>; per]; rings.len()]; count];
    for (piece, t) in faces {
        let body = &mut bodies[piece];
        let at = t.map(|(r, c)| {
            *index[piece][r][c]
                .get_or_insert_with(|| push(body, points[r][c], normals[r][c].normalize_or_zero()))
        });
        body.indices.extend(at);
    }
    // The caps, facing out along the spine.
    let last = rings.len() - 1;
    for (r, toward, i) in [(0, 1, 0), (last, last - 1, last - 1)] {
        let body = &mut bodies[piece_of(i, 0)];
        let out = (rings[r].at - rings[toward].at).normalize_or_zero();
        let c = push(body, rings[r].at, out);
        let ring: Vec<u32> = points[r].iter().map(|&p| push(body, p, out)).collect();
        for k in 0..per {
            body.indices.extend([c, ring[k], ring[(k + 1) % per]]);
        }
    }
    bodies.into_iter().map(wound_to_normals).collect()
}

/// The boxes round a lofted piece, one for each stretch between two of
/// its rings, so a leaning or bending piece's boxes follow it.
fn stretches(rings: &[Ring], corner: usize) -> Vec<Solid> {
    let points: Vec<Vec<[f32; 3]>> = rings
        .iter()
        .map(|ring| {
            section(ring, corner)
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect()
        })
        .collect();
    points
        .windows(2)
        .map(|pair| bounds_of(&[pair[0].clone(), pair[1].clone()].concat()))
        .collect()
}

/// The box round a piece's corners.
fn bounds(body: &Body) -> Solid {
    bounds_of(&body.positions)
}

/// The box round some points.
fn bounds_of(points: &[[f32; 3]]) -> Solid {
    points
        .iter()
        .fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(low, high), p| {
            let p = DVec3::from(p.map(f64::from));
            (low.min(p), high.max(p))
        })
}

/// The backrest's shape up it, from its foot by the cushion's back
/// (below where it starts leaning, negative) to its rounded top: how far
/// up (metres, along the backrest), half its width, half its thickness,
/// and how far forward of its back it stands (its headrest bends
/// forward).
const BACKREST: [(f64, f64, f64, f64); 12] = [
    (-0.35, 0.2, 0.055, 0.0),
    (-0.15, 0.2, 0.055, 0.0),
    (0.0, 0.198, 0.05, 0.0),
    (0.14, 0.19, 0.044, 0.0),
    (0.25, 0.183, 0.04, 0.004),
    (0.31, 0.176, 0.041, 0.014),
    (0.35, 0.178, 0.052, 0.028),
    (0.4, 0.18, 0.054, 0.03),
    (0.43, 0.172, 0.05, 0.028),
    (0.445, 0.15, 0.04, 0.024),
    (0.453, 0.11, 0.026, 0.02),
    (0.457, 0.05, 0.01, 0.018),
];

/// How far up the backrest its headrest's cover starts (metres).
const COVER_FROM: f64 = 0.31;

/// Where the backrest of the seat at `x` is at `h` along it: the middle
/// of its back face, and its up and through-it (+ to its back) axes.
fn back_at(x: f64, lean: f64, h: f64) -> (DVec3, DVec3, DVec3) {
    let base = DVec3::new(x, FLOOR + PAN_HIGH + BACK_UPRIGHT, 0.0);
    if h <= 0.0 {
        (base + DVec3::Y * h, DVec3::Y, DVec3::Z)
    } else {
        let (up, through) = lean_axes(lean);
        (base + up * h, up, through)
    }
}

/// One row of three seats, leaning back by `lean` radians, its aisle on
/// `aisle` (-1 or +1, along X) from its middle seat, in the model's
/// space: each piece's part, body (metres) and box.
pub(super) fn three_seats(lean: f64, aisle: f64) -> Vec<(&'static str, Body, Vec<Solid>)> {
    let middle = seat_middles()[1];
    let hip = -BACK_THICK;
    let front = hip - PAN_DEEP;
    let top = FLOOR + PAN_HIGH;
    let cushion = SEAT_WIDE - ARM - 0.01;
    let mut pieces: Vec<(&'static str, Body, Vec<Solid>)> = Vec::new();
    // The backrests, with a box for each stretch up them (they lean).
    let mut backs = Vec::new();
    let mut add = |name: &'static str, body: Body| {
        let solid = bounds(&body);
        pieces.push((name, body, vec![solid]));
    };
    let boxed = |a: DVec3, b: DVec3, round: f64, corner: usize| {
        let (low, high) = (a.min(b), a.max(b));
        let half = (high - low) / 2.0;
        soft_with(
            (low + high) / 2.0,
            [DVec3::X, DVec3::Y, DVec3::Z],
            [half.x, half.y, half.z],
            round,
            corner,
        )
    };
    for x in seat_middles().map(|x| x - middle) {
        // The cushion: rounded all round, its front edge most, a little
        // fuller in the middle, its sides eased in.
        let (depth, high) = ((hip + 0.01 - front) / 2.0, 0.055);
        let rings: Vec<Ring> = [
            (-1.0, 0.75, 0.6),
            (-0.94, 0.95, 0.9),
            (-0.8, 1.0, 1.0),
            (0.0, 1.0, 1.08),
            (0.8, 1.0, 1.0),
            (0.94, 0.95, 0.9),
            (1.0, 0.75, 0.6),
        ]
        .into_iter()
        .map(|(u, shrink, fuller): (f64, f64, f64)| Ring {
            at: DVec3::new(
                x + u * cushion / 2.0,
                top - high + high * (fuller - 1.0),
                front + depth,
            ),
            axes: (DVec3::Z, DVec3::Y),
            half: (depth * shrink.max(0.9), high * fuller * shrink),
            round: 0.05 * shrink,
        })
        .collect();
        add("AirlinerSeats", loft(&rings, 2));
        // The backrest: narrowing up, bending forward at the headrest,
        // its top round; fabric all over.
        let rings: Vec<Ring> = BACKREST
            .iter()
            .map(|&(h, wide, thick, forward)| {
                let (at, _, through) = back_at(x, lean, h);
                Ring {
                    at: at - through * (thick + forward),
                    axes: (DVec3::X, through),
                    half: (wide, thick),
                    round: thick * 0.9,
                }
            })
            .collect();
        // From the headrest's foot up, the faces round its front (each
        // ring's points from its -X side round the front to its +X side)
        // are its cloth cover: one surface with the fabric, so they meet
        // in a clean line.
        let cover_from = BACKREST
            .iter()
            .position(|row| row.0 >= COVER_FROM)
            .unwrap_or(0);
        let front = 2 * 4..4 * 4 - 1;
        let mut pieces = loft_pieces(
            &rings,
            3,
            |i, k| usize::from(i >= cover_from && front.contains(&k)),
            2,
        );
        let cover = pieces.pop().unwrap_or_default();
        let fabric = pieces.pop().unwrap_or_default();
        backs.push(("AirlinerSeats", fabric, stretches(&rings, 3)));
        let solid = bounds(&cover);
        backs.push(("AirlinerSeatCovers", cover, vec![solid]));
        // On its back: the pocket low down (flat, clear of the knees
        // behind) with its elastic top, and the tray table above it with
        // its latch.
        let flat = |h0: f64, h1: f64, wide: f64, d0: f64, d1: f64, round: f64, corner: usize| {
            let (at, up, through) = back_at(x, lean, (h0 + h1) / 2.0);
            soft_with(
                at + through * ((d0 + d1) / 2.0),
                [DVec3::X, up, through],
                [wide / 2.0, (h1 - h0) / 2.0, (d1 - d0) / 2.0],
                round,
                corner,
            )
        };
        add(
            "AirlinerSeatPockets",
            flat(-0.22, -0.05, 0.32, -0.002, 0.009, 0.004, 0),
        );
        add(
            "AirlinerSeatStraps",
            flat(-0.07, -0.04, 0.33, -0.002, 0.012, 0.004, 0),
        );
        add(
            "AirlinerSeatTrays",
            flat(0.02, 0.22, 0.34, -0.002, 0.012, 0.008, 1),
        );
        add(
            "AirlinerSeatLatches",
            flat(0.226, 0.244, 0.05, -0.002, 0.02, 0.004, 0),
        );
        // The lap belt across the cushion: a strap from each side to the
        // buckle in the middle.
        let belt_z = hip - 0.17;
        for (from, to) in [
            (x - cushion / 2.0 + 0.03, x - 0.045),
            (x + 0.045, x + cushion / 2.0 - 0.03),
        ] {
            add(
                "AirlinerSeatStraps",
                boxed(
                    DVec3::new(from, top + 0.003, belt_z - 0.024),
                    DVec3::new(to, top + 0.01, belt_z + 0.024),
                    0.002,
                    0,
                ),
            );
        }
        add(
            "AirlinerSeatLegs",
            boxed(
                DVec3::new(x - 0.045, top + 0.004, belt_z - 0.028),
                DVec3::new(x + 0.045, top + 0.017, belt_z + 0.028),
                0.005,
                0,
            ),
        );
    }
    // The armrests: dark pads 5 cm wide with rounded edges, each on a
    // post; under the one by the aisle a solid side panel up to the pad;
    // a frame leg front and back under the two between the seats, and the
    // beams across.
    let arms = arm_middles().map(|x| x - middle);
    for (i, &x) in arms.iter().enumerate() {
        let (z0, z1) = (front + 0.07, -0.03);
        let (wide, thick) = (0.025, 0.014);
        let y = FLOOR + ARM_HIGH - thick;
        let rings: Vec<Ring> = [(0.0, 0.6), (0.012, 0.93), (0.03, 1.0), (1.0, 1.0)]
            .into_iter()
            .map(|(t, shrink)| Ring {
                at: DVec3::new(x, y, z0 + (z1 - z0) * t),
                axes: (DVec3::X, DVec3::Y),
                half: (wide * shrink, thick * shrink),
                round: 0.01 * shrink,
            })
            .collect();
        add("AirlinerArmrests", loft(&rings, 2));
        let by_aisle = (i == 0 && aisle < 0.0) || (i == 3 && aisle > 0.0);
        if by_aisle {
            add(
                "AirlinerSeatShells",
                boxed(
                    DVec3::new(x - wide + 0.003, FLOOR + 0.14, z0 + 0.03),
                    DVec3::new(x + wide - 0.003, y, hip - 0.06),
                    0.01,
                    1,
                ),
            );
        } else {
            add(
                "AirlinerArmrests",
                boxed(
                    DVec3::new(x - 0.012, top - 0.1, hip - 0.07),
                    DVec3::new(x + 0.012, y - thick + 0.002, hip - 0.01),
                    0.008,
                    1,
                ),
            );
        }
        if i == 1 || i == 2 {
            for z in [front + 0.06, -0.08] {
                add(
                    "AirlinerSeatLegs",
                    boxed(
                        DVec3::new(x - 0.02, FLOOR, z),
                        DVec3::new(x + 0.02, top - 0.1, z + 0.04),
                        0.008,
                        1,
                    ),
                );
            }
        }
    }
    for z in [front + 0.06, -0.08] {
        add(
            "AirlinerSeatLegs",
            boxed(
                DVec3::new(arms[0], top - 0.16, z),
                DVec3::new(arms[3], top - 0.1, z + 0.04),
                0.015,
                1,
            ),
        );
    }
    pieces.extend(backs);
    pieces
}

/// A model of three seats leaning back `lean` radians: its parts in
/// units.
fn seats_fixture(lean: f64, aisle: f64) -> Fixture {
    let mut parts = Vec::new();
    for (name, body, _) in three_seats(lean, aisle) {
        let (material, color) = match name {
            "AirlinerSeats" => (Material::Fabric, FABRIC),
            "AirlinerSeatCovers" => (Material::Fabric, COVER),
            "AirlinerSeatStraps" => (Material::Fabric, DARK),
            "AirlinerSeatPockets" => (Material::Fabric, POCKET),
            "AirlinerSeatLatches" => (Material::SmoothPlastic, DARK),
            "AirlinerSeatTrays" => (Material::SmoothPlastic, TRAY),
            "AirlinerSeatLegs" => (Material::Metal, LEGS),
            "AirlinerArmrests" => (Material::SmoothPlastic, ARMS),
            _ => (Material::SmoothPlastic, SHELL),
        };
        put(&mut parts, Part::new(name, in_units(body), material, color));
    }
    Fixture {
        parts,
        ..Fixture::default()
    }
}

/// How far a row's backrests lean back, radians.
pub(super) fn lean_of(upright: bool) -> f64 {
    if upright {
        0.0
    } else {
        RECLINE_DEGREES.to_radians()
    }
}

/// The seats' models and, for each, where each copy's own space starts
/// in the airliner's (metres): the leaning rows' and the upright rows',
/// on the left of the aisle and on the right (whose side panels are on
/// the aisle's side).
pub fn seat_models() -> Vec<(Fixture, Vec<DVec3>)> {
    let cabin = cabin();
    let middle = seat_middles()[1];
    let mut models = Vec::new();
    for upright in [false, true] {
        for side in [-1.0, 1.0] {
            let at: Vec<DVec3> = cabin
                .rows
                .iter()
                .filter(|row| row.upright == upright)
                .map(|row| DVec3::new(side * middle, 0.0, row.back))
                .collect();
            if !at.is_empty() {
                // The aisle is towards the middle: -X from the right's.
                models.push((seats_fixture(lean_of(upright), -side), at));
            }
        }
    }
    models
}

/// Every seat piece's box in the airliner's space (metres), for the
/// layout's checks.
#[cfg(test)]
pub(super) fn seat_solids() -> Vec<(&'static str, Solid)> {
    let cabin = cabin();
    let middle = seat_middles()[1];
    let mut solids = Vec::new();
    for row in &cabin.rows {
        for side in [-1.0, 1.0] {
            let pieces = three_seats(lean_of(row.upright), -side);
            let shift = DVec3::new(side * middle, 0.0, row.back);
            for (name, _, boxes) in &pieces {
                for (low, high) in boxes {
                    solids.push((*name, (*low + shift, *high + shift)));
                }
            }
        }
    }
    solids
}
