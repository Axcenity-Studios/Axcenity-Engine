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
    AISLE, ARM, ARM_HIGH, BACK_HIGH, BACK_UPRIGHT, BACK_WALL, BIN_BACK, BIN_IN, BIN_LONG, BIN_LOW,
    BIN_ROUND, BIN_TOP, CEILING, Cabin, FLOOR, FRONT_WALL, Kind, LINING, PAN_HIGH, RECLINE_DEGREES,
    Solid, Unit, WORKTOP, arm_middles, bin_under, cabin, unit_section, wall_at,
};
use crate::street_kit::{Part, put, shapes};

const LINING_WHITE: Color3 = Color3::new(0.88, 0.87, 0.84);
const CEILING_WHITE: Color3 = Color3::new(0.93, 0.93, 0.91);
const BIN_WHITE: Color3 = Color3::new(0.84, 0.84, 0.82);
/// The holes through the wall at the lit windows, half along and up:
/// round each window's glass, inside its frame's outer edge.
const LINING_HOLE: (f64, f64) = (WINDOW_WIDE / 2.0 + 0.02, WINDOW_TALL / 2.0 + 0.02);
const CLEAR: Color3 = Color3::new(0.85, 0.9, 0.95);
const CARPET: Color3 = Color3::new(0.36, 0.4, 0.47);
const RUNNER: Color3 = Color3::new(0.27, 0.31, 0.38);
const STEEL: Color3 = Color3::new(0.72, 0.73, 0.74);
const CARTS: Color3 = Color3::new(0.42, 0.44, 0.47);
const LAVATORY: Color3 = Color3::new(0.9, 0.9, 0.89);
const UNIT_DOOR: Color3 = Color3::new(0.76, 0.76, 0.74);
const EXIT_PANEL: Color3 = Color3::new(0.8, 0.8, 0.78);
const EXIT_RED: Color3 = Color3::new(0.72, 0.1, 0.08);
const REVEAL: Color3 = Color3::new(0.8, 0.8, 0.78);
const SHADE: Color3 = Color3::new(0.9, 0.89, 0.86);
const EXIT_RIM: Color3 = Color3::new(0.66, 0.66, 0.65);
const SIGN_WHITE: Color3 = Color3::new(0.95, 0.95, 0.94);
const DARK: Color3 = Color3::new(0.2, 0.21, 0.23);
const PANEL: Color3 = Color3::new(0.76, 0.76, 0.75);
const LENS: Color3 = Color3::new(0.9, 0.9, 0.86);
const LIGHT: Color3 = Color3::new(1.0, 0.95, 0.86);
const COCKPIT_DOOR: Color3 = Color3::new(0.5, 0.52, 0.55);

/// A box from `a` to `b` (metres).
fn block(a: DVec3, b: DVec3, bevel: f64) -> Body {
    shapes::block(a, b, bevel, false)
}

/// A bin's section across, on `side` (X, Y), round from its underside
/// at the wall: the underside curving up to the lip over the aisle seat,
/// the lip rounded, the door curving up and back to its top, the top
/// back to the wall, and down the wall.
fn bin_section(side: f64, z0: f64, z1: f64) -> Vec<(f64, f64)> {
    let wall = |y: f64| {
        (0..=8)
            .map(|k| wall_at(z0 + (z1 - z0) * k as f64 / 8.0, y))
            .fold(f64::INFINITY, f64::min)
            - 0.01
    };
    let (low, top, r) = (FLOOR + BIN_LOW, FLOOR + BIN_TOP, BIN_ROUND);
    // Where the underside meets the wall.
    let mut meets = wall(low);
    for _ in 0..4 {
        meets = wall(bin_under(meets));
    }
    let mut points = Vec::new();
    let lip = BIN_IN + r;
    for k in (1..=6).rev() {
        let x = lip + (meets - lip) * k as f64 / 6.0;
        points.push((x, bin_under(x)));
    }
    // The lip, round from its bottom to its front.
    for k in 0..=3 {
        let a = std::f64::consts::PI * (1.5 - 0.5 * k as f64 / 3.0);
        points.push((lip + r * a.cos(), low + r + r * a.sin()));
    }
    // The door, up and back.
    for k in 1..=6 {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / 6.0;
        points.push((
            BIN_IN + BIN_BACK * (1.0 - a.cos()),
            low + r + (top - low - r) * a.sin(),
        ));
    }
    // Along the top to the wall, and down it.
    let under_wall = bin_under(meets);
    for k in 0..=3 {
        let y = top + (under_wall - top) * k as f64 / 4.0;
        points.push((wall(y), y));
    }
    points.into_iter().map(|(x, y)| (side * x, y)).collect()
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
    let mut solids = super::cabin_seats::seat_solids();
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

/// A rounded rectangle `half` (along Z, up) about its middle, corners
/// round by `r`: its points round (Z, Y offsets), `corner` steps a
/// corner.
fn rounded(half: (f64, f64), r: f64, corner: usize) -> Vec<(f64, f64)> {
    let r = r.min(half.0).min(half.1);
    let mut ring = Vec::new();
    for (cz, cy, start) in [
        (half.0 - r, half.1 - r, 0.0),
        (-(half.0 - r), half.1 - r, 0.5),
        (-(half.0 - r), -(half.1 - r), 1.0),
        (half.0 - r, -(half.1 - r), 1.5),
    ] {
        for k in 0..=corner {
            let a = (start + 0.5 * k as f64 / corner as f64) * std::f64::consts::PI;
            ring.push((cz + r * a.cos(), cy + r * a.sin()));
        }
    }
    ring
}

/// The point on the lining on `side` at `z` along, `y` high, `more` in.
fn on_wall(side: f64, z: f64, y: f64, more: f64) -> DVec3 {
    let angle = lining_angle(z, y);
    let angle = if side > 0.0 {
        angle
    } else {
        std::f64::consts::PI - angle
    };
    lining_at(z, angle, more)
}

/// A band on the lining on `side` round (`z`, `y`), from the rounded
/// outline `outer` (half sizes, corner radius) `more_outer` in to
/// `inner` `more_inner` in: a frame's face.
fn band(
    side: f64,
    (z, y): (f64, f64),
    outer: ((f64, f64), f64, f64),
    inner: ((f64, f64), f64, f64),
) -> Body {
    let rings = [
        (rounded(outer.0, outer.1, 4), outer.2),
        (rounded(inner.0, inner.1, 4), inner.2),
    ];
    let points: Vec<Vec<DVec3>> = rings
        .iter()
        .map(|(ring, more)| {
            ring.iter()
                .map(|p| on_wall(side, z + p.0, y + p.1, *more))
                .collect()
        })
        .collect();
    let n = points[0].len();
    let mut body = Body::default();
    for ring in &points {
        for k in 0..n {
            let along = ring[(k + 1) % n] - ring[(k + n - 1) % n];
            let across = points[1][k] - points[0][k];
            let normal = along.cross(across).normalize_or_zero();
            let p = ring[k];
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            body.uvs.push([p.z as f32, p.y as f32]);
        }
    }
    let n = n as u32;
    for k in 0..n {
        let j = (k + 1) % n;
        body.indices.extend([k, j, n + j, k, n + j, n + k]);
    }
    facing_in(body)
}

/// A sheet on the lining on `side` filling the rounded outline (half
/// sizes, radius) about (`z`, `y`), `more` in, from `low` (a share of
/// its height from the bottom) to its top.
fn filled(
    side: f64,
    (z, y): (f64, f64),
    (half, r): ((f64, f64), f64),
    more: f64,
    low: f64,
) -> Body {
    let r = r.min(half.0).min(half.1);
    facing_in(shapes::surface(4, 6, |u, v| {
        let dy = -half.1 + 2.0 * half.1 * (low + (1.0 - low) * v);
        // How wide the outline is at this height, its corners round.
        let into = (half.1 - dy.abs() - r).min(0.0);
        let across = half.0 - r + (r * r - into * into).max(0.0).sqrt();
        on_wall(side, z - across + 2.0 * across * u, y + dy, more)
    }))
}

/// A flat piece on the lining's face on `side` at (`z`, `y`), `more` in:
/// its middle and its axes (along Z, up the wall, in from it).
fn wall_frame(side: f64, z: f64, y: f64, more: f64) -> (DVec3, [DVec3; 3]) {
    let at = on_wall(side, z, y, more);
    let inward = (at - on_wall(side, z, y, more - 0.05)).normalize();
    let up = (on_wall(side, z, y + 0.01, more) - on_wall(side, z, y - 0.01, more)).normalize();
    (at, [DVec3::Z, up, inward])
}

/// A letter's stroke, from one point to another (2D).
type Stroke = ((f64, f64), (f64, f64));

/// The letters of EXIT as strokes, `tall` high, from (0, 0) along
/// `right` and up `up` (2D in units of `tall`).
fn exit_letters() -> Vec<Stroke> {
    let mut strokes = Vec::new();
    let mut at = 0.0;
    let letters: [(&[Stroke], f64); 4] = [
        (
            &[
                ((0.0, 0.0), (0.0, 1.0)),
                ((0.0, 1.0), (0.62, 1.0)),
                ((0.0, 0.5), (0.52, 0.5)),
                ((0.0, 0.0), (0.62, 0.0)),
            ],
            0.62,
        ),
        (&[((0.0, 0.0), (0.7, 1.0)), ((0.0, 1.0), (0.7, 0.0))], 0.7),
        (&[((0.0, 0.0), (0.0, 1.0))], 0.0),
        (
            &[((0.0, 1.0), (0.72, 1.0)), ((0.36, 1.0), (0.36, 0.0))],
            0.72,
        ),
    ];
    for (lines, wide) in letters {
        for &((u0, v0), (u1, v1)) in lines {
            strokes.push(((u0 + at, v0), (u1 + at, v1)));
        }
        at += wide + 0.32;
    }
    strokes
}

/// Each window's frame (a moulded surround standing proud of the wall,
/// its lip round a deep reveal), its pane set back in it, and its shade
/// (some drawn part way down); and each overwing exit's panel with its
/// rim, the cover over its handle with the red handle showing under it,
/// and an EXIT sign under the bin over it, facing the aisle.
fn windows_and_exits() -> Vec<(&'static str, Body, Material, Color3)> {
    let mut made = Vec::new();
    let lit = super::window_holes::lit_windows();
    let y = BODY_Y + WINDOW_Y;
    let pane = ((WINDOW_WIDE / 2.0 + 0.01, WINDOW_TALL / 2.0 + 0.01), 0.09);
    let grow = |by: f64| ((pane.0.0 + by, pane.0.1 + by), pane.1 + by);
    for (side_k, side) in [-1.0, 1.0].into_iter().enumerate() {
        for (k, middle) in window_middles().into_iter().enumerate() {
            if !lit.contains(&middle) {
                continue;
            }
            let at = (middle, y);
            let (outer, lip) = (grow(0.09), grow(0.035));
            made.push((
                "AirlinerWindowFrames",
                band(side, at, (outer.0, outer.1, 0.006), (lip.0, lip.1, 0.045)),
                Material::SmoothPlastic,
                LINING_WHITE,
            ));
            made.push((
                "AirlinerWindowFrames",
                band(side, at, (lip.0, lip.1, 0.045), (pane.0, pane.1, 0.012)),
                Material::SmoothPlastic,
                REVEAL,
            ));
            // Clear: daylight comes in through it and the hole behind.
            made.push((
                "AirlinerCabinWindows",
                filled(side, at, pane, 0.012, 0.0),
                Material::Glass,
                CLEAR,
            ));
            // Most shades up; some part way down, a few shut.
            let down = match (k * 7 + side_k * 3) % 11 {
                3 => 0.4,
                7 => 0.65,
                9 => 1.0,
                _ => 0.0,
            };
            if down > 0.0 {
                made.push((
                    "AirlinerWindowShades",
                    filled(side, at, pane, 0.018, 1.0 - down),
                    Material::SmoothPlastic,
                    SHADE,
                ));
            }
        }
        for middle in exit_middles() {
            let half = (EXIT_LONG / 2.0, (EXIT_TOP - EXIT_SILL) / 2.0);
            let at = (middle, BODY_Y + (EXIT_SILL + EXIT_TOP) / 2.0);
            made.push((
                "AirlinerCabinExits",
                filled(side, at, (half, 0.1), 0.004, 0.0),
                Material::SmoothPlastic,
                EXIT_PANEL,
            ));
            made.push((
                "AirlinerCabinExits",
                band(
                    side,
                    at,
                    ((half.0 + 0.03, half.1 + 0.03), 0.13, 0.002),
                    (half, 0.1, 0.016),
                ),
                Material::SmoothPlastic,
                EXIT_RIM,
            ));
            // The handle's cover near the top, and the red handle under
            // its lower edge.
            let top = BODY_Y + EXIT_TOP - 0.13;
            let (c, axes) = wall_frame(side, middle, top, 0.03);
            made.push((
                "AirlinerCabinExits",
                super::cabin_seats::soft(c, axes, [0.14, 0.04, 0.014], 0.01),
                Material::SmoothPlastic,
                EXIT_RIM,
            ));
            let (c, axes) = wall_frame(side, middle, top - 0.05, 0.026);
            made.push((
                "AirlinerCabinExitHandles",
                super::cabin_seats::soft(c, axes, [0.11, 0.014, 0.012], 0.008),
                Material::SmoothPlastic,
                EXIT_RED,
            ));
            // The sign: a white box under the bin over the exit, near the
            // wall, its face to the aisle, the letters lit red on it.
            let x = (wall_at(middle, bin_under(1.4)) - 0.16).min(1.45);
            let y = bin_under(x) - 0.004 - 0.055;
            let face = DVec3::new(side * (x - 0.02), y, middle);
            let inward = DVec3::new(-side, 0.0, 0.0);
            made.push((
                "AirlinerExitSigns",
                super::cabin_seats::soft(
                    DVec3::new(side * x, y, middle),
                    [DVec3::Z, DVec3::Y, DVec3::X],
                    [0.17, 0.055, 0.02],
                    0.01,
                ),
                Material::SmoothPlastic,
                SIGN_WHITE,
            ));
            // Read from the aisle: left to right is +Z on the right, -Z
            // on the left.
            let right = DVec3::new(0.0, 0.0, side);
            let tall = 0.06;
            let start = face - right * 0.115 - DVec3::Y * (tall / 2.0) + inward * 0.002;
            let mut letters = Body::default();
            for ((u0, v0), (u1, v1)) in exit_letters() {
                let p = |u: f64, v: f64| start + right * (u * tall) + DVec3::Y * (v * tall);
                let (a, b) = (p(u0, v0), p(u1, v1));
                let along = (b - a).normalize_or_zero();
                shapes::add(
                    &mut letters,
                    shapes::bar(
                        a - along * 0.005,
                        b + along * 0.005,
                        0.01,
                        0.004,
                        inward,
                        0.0,
                    ),
                );
            }
            made.push(("AirlinerExitSignLetters", letters, Material::Neon, EXIT_RED));
        }
    }
    made
}

/// What's on the bins: a latch in the middle of each door's lip, and
/// under them over each row the passenger service panel, a strip along
/// the underside with three reading lights, three air vents and a sign
/// over each row's three seats (metres).
fn bin_fittings(cabin: &Cabin) -> Vec<(&'static str, Body, Material, Color3)> {
    let mut fittings = Vec::new();
    let low = FLOOR + BIN_LOW;
    for (side, z0, z1) in bins(cabin) {
        let middle = (z0 + z1) / 2.0;
        let x = |x: f64| side * x;
        let (a, b) = (x(BIN_IN - 0.012), x(BIN_IN + 0.02));
        fittings.push((
            "AirlinerBinLatches",
            super::cabin_seats::soft_with(
                DVec3::new((a + b) / 2.0, low + BIN_ROUND + 0.005, middle),
                [DVec3::Z, DVec3::Y, DVec3::X],
                [0.08, 0.02, (b - a).abs() / 2.0],
                0.008,
                1,
            ),
            Material::SmoothPlastic,
            DARK,
        ));
    }
    // The strip, following the underside's curve.
    let (strip_in, strip_out) = (BIN_IN + BIN_ROUND + 0.02, BIN_IN + BIN_ROUND + 0.5);
    let (from, to) = cabin.bins;
    for side in [-1.0, 1.0] {
        fittings.push((
            "AirlinerServicePanels",
            shapes::surface(((to - from) / 0.5).ceil() as usize, 6, |u, v| {
                let x = strip_in + (strip_out - strip_in) * v;
                DVec3::new(side * x, bin_under(x) - 0.004, from + (to - from) * u)
            }),
            Material::SmoothPlastic,
            PANEL,
        ));
    }
    let under = |x: f64, z: f64, side: f64, half: [f64; 3]| {
        let y = bin_under(x) - 0.004 - half[1];
        super::cabin_seats::soft_with(
            DVec3::new(side * x, y, z),
            [DVec3::X, DVec3::Y, DVec3::Z],
            half,
            half[0].min(half[2]) * 0.9,
            0,
        )
    };
    for row in &cabin.rows {
        let z = row.hip() - 0.35;
        for side in [-1.0, 1.0] {
            for k in 0..3 {
                let at = strip_in + 0.07 + 0.07 * k as f64;
                fittings.push((
                    "AirlinerReadingLights",
                    under(at, z, side, [0.022, 0.006, 0.022]),
                    Material::SmoothPlastic,
                    LENS,
                ));
                let at = strip_in + 0.3 + 0.055 * k as f64;
                fittings.push((
                    "AirlinerAirVents",
                    under(at, z, side, [0.016, 0.012, 0.016]),
                    Material::SmoothPlastic,
                    DARK,
                ));
            }
            fittings.push((
                "AirlinerAirVents",
                under(strip_in + 0.2, z - 0.2, side, [0.07, 0.004, 0.03]),
                Material::SmoothPlastic,
                DARK,
            ));
        }
    }
    fittings
}

/// The cabin's lights (metres, in the airliner's space): along each
/// side, inside each bin's top, shining up and in to wash the ceiling
/// (they cast no shadows, so the bin doesn't stop them, and from there
/// they meet the ceiling squarely enough to light it), every 1.6 m; a
/// soft light down over the seats from the ceiling's middle, and under
/// the bins by the wall one shining down it and over the windows, every
/// 2.4 m; and a light down over each door's space. SpotLights: where
/// each is, the way it shines, its cone (degrees), its reach (metres)
/// and its brightness.
pub(super) fn cabin_lights() -> Vec<(DVec3, DVec3, f64, f64, f64)> {
    let cabin = cabin();
    let (from, to) = cabin.bins;
    let along = |pitch: f64| {
        let count = ((to - from) / pitch).round().max(1.0) as usize;
        (0..count).map(move |k| from + (to - from) * (k as f64 + 0.5) / count as f64)
    };
    let mut lights = Vec::new();
    for z in along(1.6) {
        for side in [-1.0, 1.0] {
            lights.push((
                DVec3::new(side * (BIN_IN + 0.1), FLOOR + BIN_TOP - 0.4, z),
                DVec3::new(-side * 1.2, 1.0, 0.0).normalize(),
                160.0,
                2.6,
                0.2,
            ));
        }
    }
    for z in along(2.4) {
        // And, over the aisle, a soft light down over the seats, standing
        // in for the light the ceiling throws back.
        lights.push((
            DVec3::new(0.0, FLOOR + CEILING - 0.1, z),
            DVec3::NEG_Y,
            150.0,
            3.8,
            1.5,
        ));
    }
    // Over each door's space, where there are no bins, a light down.
    for (z0, z1) in cabin.doors {
        lights.push((
            DVec3::new(0.0, FLOOR + CEILING - 0.05, (z0 + z1) / 2.0),
            DVec3::NEG_Y,
            150.0,
            3.2,
            1.4,
        ));
    }
    for z in along(2.4) {
        for side in [-1.0, 1.0] {
            let x = wall_at(z, bin_under(1.4)) - 0.3;
            lights.push((
                DVec3::new(side * x, bin_under(x) - 0.03, z),
                DVec3::new(side * 0.5, -1.0, 0.0).normalize(),
                150.0,
                2.2,
                0.7,
            ));
        }
    }
    lights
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
    // Square holes at the lit windows, under their frames, so daylight
    // comes in: rows along their ends, and two columns each side moved
    // onto their tops and bottoms (eased back to even half a metre beyond).
    use super::window_holes::{banded, holed_sheet, holes, inside, rows_round};
    let holes = holes(BODY_Y + WINDOW_Y, LINING_HOLE);
    let rows = rows_round(&rows, &holes);
    let edge = |z: f64, y: f64, side: f64| {
        let a = lining_angle(z, y);
        if side > 0.0 { a } else { pi - a }
    };
    let (first, last) = holes
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), h| {
            (a.min(h.z0), b.max(h.z1))
        });
    let columns = |z: f64| -> Vec<f64> {
        let floor = lining_angle(z, FLOOR - 0.02);
        let even: Vec<f64> = (0..=48)
            .map(|k| floor + (pi - 2.0 * floor) * k as f64 / 48.0)
            .collect();
        let (y0, y1) = holes.first().map_or((0.0, 0.0), |h| (h.y0, h.y1));
        let z_at = z.clamp(first, last);
        let bands = [
            (edge(z_at, y0, 1.0), edge(z_at, y1, 1.0)),
            (edge(z_at, y1, -1.0), edge(z_at, y0, -1.0)),
        ];
        let moved = banded(even.clone(), &bands);
        let w = (1.0 - 2.0 * (first - z).max(z - last).max(0.0)).clamp(0.0, 1.0);
        even.iter()
            .zip(&moved)
            .map(|(a, b)| a + (b - a) * w)
            .collect()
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
        if !round_door {
            shapes::add(
                &mut walls,
                holed_sheet(
                    &along,
                    columns,
                    |z, a| lining_at(z, a, 0.0),
                    |z, a| holes.iter().any(|h| inside(h, z, a, edge)),
                ),
            );
            continue;
        }
        shapes::add(
            &mut walls,
            super::airliner_door::sheet_on_rows(&along, 48, |z, v| {
                // Over the opening from its top round over the top to
                // the floor on the right. Every stretch steps round the
                // same angles, so their corners meet where they join;
                // over the opening, the angles below its top are held at
                // its top.
                let floor = lining_angle(z, FLOOR - 0.02);
                let left = pi - floor;
                let angle = left - (left - floor) * v;
                lining_at(
                    z,
                    angle.min(pi - lining_angle(z, super::airliner_door::TOP)),
                    0.0,
                )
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
    // Each window's frame, pane and shade, and each overwing exit's
    // panel, handle and sign.
    for (name, body, material, color) in windows_and_exits() {
        add(name, body, material, color);
    }
    // The seats are models of their own (`cabin_seats.rs`), shared by
    // every row.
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
        // The light along each bin's top, behind its door's top edge,
        // washing the ceiling.
        let x = side * (BIN_IN + BIN_BACK + 0.04);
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
    for (name, body, material, color) in bin_fittings(&cabin) {
        add(name, body, material, color);
    }
    let edge = BIN_IN + BIN_BACK;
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
