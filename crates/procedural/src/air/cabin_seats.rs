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
    ARM, ARM_HIGH, BACK_HIGH, BACK_THICK, BACK_UPRIGHT, FLOOR, PAN_DEEP, PAN_HIGH, RECLINE_DEGREES,
    SEAT_WIDE, Solid, arm_middles, cabin, seat_middles,
};
use crate::street_kit::{Fixture, Part, put};

const FABRIC: Color3 = Color3::new(0.12, 0.22, 0.33);
const COVER: Color3 = Color3::new(0.74, 0.75, 0.76);
const SHELL: Color3 = Color3::new(0.7, 0.71, 0.72);
const TRAY: Color3 = Color3::new(0.6, 0.61, 0.62);
const POCKET: Color3 = Color3::new(0.09, 0.15, 0.22);
const DARK: Color3 = Color3::new(0.17, 0.18, 0.2);
const LEGS: Color3 = Color3::new(0.55, 0.56, 0.58);

/// The headrest: how much of the backrest's top it is, and how far it
/// stands forward of the backrest's front.
const HEAD: f64 = 0.19;
const HEAD_OUT: f64 = 0.03;
/// The plastic shell behind the cushions.
const SHELL_THICK: f64 = 0.02;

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

/// How many steps round each rounded edge a seat's piece takes: the
/// cushions and armrests, which catch the eye, two; the smaller pieces
/// one, and the smallest (straps, latches, a buckle) none.
fn corners_for(name: &str, round: f64) -> usize {
    match name {
        "AirlinerSeats" => 2,
        _ if round >= 0.02 => 2,
        _ if round >= 0.008 => 1,
        _ => 0,
    }
}

/// The backrest's leaning frame for a lean of `lean` radians: up the
/// backrest, and through it towards its back (+Z when upright).
fn lean_axes(lean: f64) -> (DVec3, DVec3) {
    let up = DVec3::new(0.0, lean.cos(), lean.sin());
    (up, DVec3::X.cross(up))
}

/// Where the backrest starts leaning, at its middle through, for the
/// seat at `x` (its backrests' backs at Z 0).
fn lean_base(x: f64) -> DVec3 {
    DVec3::new(x, FLOOR + PAN_HIGH + BACK_UPRIGHT, -BACK_THICK / 2.0)
}

/// A piece in a backrest's leaning frame: `x` across its middle, `wide`
/// across, from `h0` to `h1` up it, from `d0` to `d1` through it (from
/// its middle; + towards its back).
fn in_back(
    x: f64,
    lean: f64,
    wide: f64,
    (h0, h1): (f64, f64),
    (d0, d1): (f64, f64),
) -> (DVec3, [DVec3; 3], [f64; 3]) {
    let (up, through) = lean_axes(lean);
    let center = lean_base(x) + up * ((h0 + h1) / 2.0) + through * ((d0 + d1) / 2.0);
    (
        center,
        [DVec3::X, up, through],
        [wide / 2.0, (h1 - h0) / 2.0, (d1 - d0) / 2.0],
    )
}

/// The box (in the model's space) round a piece in a backrest's frame.
fn box_of(center: DVec3, axes: [DVec3; 3], half: [f64; 3]) -> Solid {
    let (mut low, mut high) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for k in 0..8 {
        let p = center
            + axes[0] * if k & 1 == 0 { -half[0] } else { half[0] }
            + axes[1] * if k & 2 == 0 { -half[1] } else { half[1] }
            + axes[2] * if k & 4 == 0 { -half[2] } else { half[2] };
        low = low.min(p);
        high = high.max(p);
    }
    (low, high)
}

/// One row of three seats on the right of the aisle, leaning back by
/// `lean` radians, in the model's space: each piece's part, body (metres)
/// and box.
pub(super) fn three_seats(lean: f64) -> Vec<(&'static str, Body, Solid)> {
    let middle = seat_middles()[1];
    let hip = -BACK_THICK;
    let front = hip - PAN_DEEP;
    let mut pieces = Vec::new();
    let mut leans = Vec::new();
    let mut soft_box = |name: &'static str, a: DVec3, b: DVec3, round: f64| {
        let (low, high) = (a.min(b), a.max(b));
        let half = (high - low) / 2.0;
        pieces.push((
            name,
            soft_with(
                (low + high) / 2.0,
                [DVec3::X, DVec3::Y, DVec3::Z],
                [half.x, half.y, half.z],
                round,
                corners_for(name, round),
            ),
            (low, high),
        ));
    };
    let cushion = SEAT_WIDE - ARM - 0.01;
    let top = FLOOR + PAN_HIGH;
    let tall = BACK_HIGH - BACK_UPRIGHT;
    for x in seat_middles().map(|x| x - middle) {
        // The cushion, softly round, and the backrest's upright foot.
        soft_box(
            "AirlinerSeats",
            DVec3::new(x - cushion / 2.0, top - 0.11, front),
            DVec3::new(x + cushion / 2.0, top, hip + 0.01),
            0.05,
        );
        soft_box(
            "AirlinerSeats",
            DVec3::new(x - cushion / 2.0, top - 0.1, hip),
            DVec3::new(x + cushion / 2.0, top + BACK_UPRIGHT + 0.03, -SHELL_THICK),
            0.03,
        );
        soft_box(
            "AirlinerSeatShells",
            DVec3::new(x - cushion / 2.0 + 0.005, top - 0.08, -SHELL_THICK - 0.005),
            DVec3::new(x + cushion / 2.0 - 0.005, top + BACK_UPRIGHT, 0.0),
            0.008,
        );
        // Its pocket, low on the back (flat to it, clear of the knees
        // behind), with its elastic top.
        soft_box(
            "AirlinerSeatPockets",
            DVec3::new(x - cushion / 2.0 + 0.05, top + 0.02, 0.0),
            DVec3::new(x + cushion / 2.0 - 0.05, top + 0.19, 0.01),
            0.004,
        );
        soft_box(
            "AirlinerSeatStraps",
            DVec3::new(x - cushion / 2.0 + 0.048, top + 0.17, 0.0),
            DVec3::new(x + cushion / 2.0 - 0.048, top + 0.2, 0.013),
            0.004,
        );
        // The lap belt across the cushion: a strap from each side to the
        // buckle in the middle.
        let belt_z = hip - 0.17;
        for (from, to) in [
            (x - cushion / 2.0 + 0.03, x - 0.045),
            (x + 0.045, x + cushion / 2.0 - 0.03),
        ] {
            soft_box(
                "AirlinerSeatStraps",
                DVec3::new(from, top - 0.003, belt_z - 0.024),
                DVec3::new(to, top + 0.004, belt_z + 0.024),
                0.002,
            );
        }
        soft_box(
            "AirlinerSeatLegs",
            DVec3::new(x - 0.045, top - 0.002, belt_z - 0.028),
            DVec3::new(x + 0.045, top + 0.011, belt_z + 0.028),
            0.005,
        );
        // The backrest above its foot, leaning: its cushion, the shell
        // behind it, the tray table on the shell with its latch, and the
        // headrest with its cover.
        let mut leaning =
            |name: &'static str, wide: f64, h: (f64, f64), d: (f64, f64), round: f64| {
                let (center, axes, half) = in_back(x, lean, wide, h, d);
                leans.push((
                    name,
                    soft_with(center, axes, half, round, corners_for(name, round)),
                    box_of(center, axes, half),
                ));
            };
        let (back_front, back_back) = (-BACK_THICK / 2.0, BACK_THICK / 2.0);
        leaning(
            "AirlinerSeats",
            cushion,
            (0.0, tall - HEAD),
            (back_front, back_back - SHELL_THICK),
            0.03,
        );
        leaning(
            "AirlinerSeatShells",
            cushion - 0.01,
            (-0.02, tall - 0.02),
            (back_back - SHELL_THICK - 0.005, back_back),
            0.01,
        );
        leaning(
            "AirlinerSeatTrays",
            0.4,
            (0.02, 0.22),
            (back_back, back_back + 0.012),
            0.006,
        );
        leaning(
            "AirlinerSeatLatches",
            0.05,
            (0.226, 0.244),
            (back_back, back_back + 0.02),
            0.004,
        );
        leaning(
            "AirlinerSeats",
            cushion + 0.02,
            (tall - HEAD - 0.01, tall),
            (back_front - HEAD_OUT, back_back - SHELL_THICK),
            0.045,
        );
        leaning(
            "AirlinerSeatCovers",
            cushion - 0.06,
            (tall - HEAD + 0.03, tall - 0.012),
            (back_front - HEAD_OUT - 0.008, back_front - HEAD_OUT + 0.004),
            0.004,
        );
    }
    // The four armrests, the posts under them, a frame leg front and back
    // under the two between the seats, and the beams across.
    let arms = arm_middles().map(|x| x - middle);
    for (i, &x) in arms.iter().enumerate() {
        soft_box(
            "AirlinerSeatShells",
            DVec3::new(x - ARM / 2.0, FLOOR + ARM_HIGH - 0.05, front + 0.06),
            DVec3::new(x + ARM / 2.0, FLOOR + ARM_HIGH, 0.0),
            0.022,
        );
        soft_box(
            "AirlinerSeatShells",
            DVec3::new(x - ARM / 2.0 + 0.01, top - 0.1, hip - 0.08),
            DVec3::new(x + ARM / 2.0 - 0.01, FLOOR + ARM_HIGH - 0.04, hip),
            0.008,
        );
        if i == 0 || i == 3 {
            // A row's ends: a shroud under the armrest, down its front
            // half nearly to the floor.
            soft_box(
                "AirlinerSeatShells",
                DVec3::new(x - 0.012, FLOOR + 0.14, front + 0.08),
                DVec3::new(x + 0.012, FLOOR + ARM_HIGH - 0.04, hip - 0.12),
                0.01,
            );
        } else {
            for z in [front + 0.06, -0.08] {
                soft_box(
                    "AirlinerSeatLegs",
                    DVec3::new(x - 0.02, FLOOR, z),
                    DVec3::new(x + 0.02, top - 0.1, z + 0.04),
                    0.008,
                );
            }
        }
    }
    for z in [front + 0.06, -0.08] {
        soft_box(
            "AirlinerSeatLegs",
            DVec3::new(arms[0], top - 0.16, z),
            DVec3::new(arms[3], top - 0.1, z + 0.04),
            0.015,
        );
    }
    pieces.extend(leans);
    pieces
}

/// A model of three seats leaning back `lean` radians: its parts in
/// units.
fn seats_fixture(lean: f64) -> Fixture {
    let mut parts = Vec::new();
    for (name, body, _) in three_seats(lean) {
        let (material, color) = match name {
            "AirlinerSeats" => (Material::Fabric, FABRIC),
            "AirlinerSeatCovers" => (Material::Fabric, COVER),
            "AirlinerSeatStraps" => (Material::Fabric, DARK),
            "AirlinerSeatPockets" => (Material::Fabric, POCKET),
            "AirlinerSeatLatches" => (Material::SmoothPlastic, DARK),
            "AirlinerSeatTrays" => (Material::SmoothPlastic, TRAY),
            "AirlinerSeatLegs" => (Material::Metal, LEGS),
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
/// in the airliner's (metres): the leaning rows' and the upright rows'
/// (either side of the aisle).
pub fn seat_models() -> Vec<(Fixture, Vec<DVec3>)> {
    let cabin = cabin();
    let middle = seat_middles()[1];
    [false, true]
        .into_iter()
        .map(|upright| {
            let at: Vec<DVec3> = cabin
                .rows
                .iter()
                .filter(|row| row.upright == upright)
                .flat_map(|row| [-1.0, 1.0].map(|side| DVec3::new(side * middle, 0.0, row.back)))
                .collect();
            (seats_fixture(lean_of(upright)), at)
        })
        .filter(|(_, at)| !at.is_empty())
        .collect()
}

/// Every seat piece's box in the airliner's space (metres), for the
/// layout's checks.
#[cfg(test)]
pub(super) fn seat_solids() -> Vec<(&'static str, Solid)> {
    let cabin = cabin();
    let middle = seat_middles()[1];
    let mut solids = Vec::new();
    for row in &cabin.rows {
        let pieces = three_seats(lean_of(row.upright));
        for side in [-1.0, 1.0] {
            let shift = DVec3::new(side * middle, 0.0, row.back);
            for (name, _, (low, high)) in &pieces {
                solids.push((*name, (*low + shift, *high + shift)));
            }
        }
    }
    solids
}
