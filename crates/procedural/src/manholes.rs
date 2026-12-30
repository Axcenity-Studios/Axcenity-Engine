//! Manhole covers down a street (`docs/architecture/splines.md`, Manhole
//! covers): a cast-iron lid in its frame, flush with the road, in the
//! middle of a lane (between the wheel paths) about every 100 m, taking
//! turns side to side, on paved roads with curbs and `Manholes` on.
//!
//! A lid is solid, 650 mm across, with a low waffle of raised squares
//! (3 mm), a raised rim and two pick holes, in a narrow frame (30 mm of
//! iron) a few millimetres proud of the asphalt, ringed by a dark sealed
//! seam. The raised parts are worn bright by tyres; the recesses hold dark
//! grime. Nothing collides: the road under it does.
//!
//! Laid by `roads.rs` (`make_road`), after the road's own pieces.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use crate::elevation::Held;
use crate::junctions::{Cuts, right};
use crate::paths::{GUTTER, PathSettings, SURFACE_RISE, Surface};
use crate::roads::{MEDIAN_LINE, Piece, height_along, plan_along};

/// Units between two covers along a road (about 100 m), and how far each
/// keeps from a junction (its cuts) and an open end.
pub(crate) const SPACING: f64 = 285.0;
const CLEAR: f64 = 8.0;
/// A unit in millimetres' terms: 1 mm is this many units.
const MM: f64 = 1.0 / 350.0;
/// Radii (units): the lid (650 mm across), the gap round it, the frame's
/// outside (30 mm of iron) and the sealed seam round that (20 mm), and the
/// rim inside the lid's edge (20 mm).
const LID: f64 = 325.0 * MM;
const GAP: f64 = LID + 4.0 * MM;
const FRAME: f64 = GAP + 30.0 * MM;
const SEAM: f64 = FRAME + 20.0 * MM;
const RIM: f64 = LID - 20.0 * MM;
/// How far over the road's surface the seam, the frame's top, the lid and
/// its raised pattern stand.
const SEAM_RISE: f64 = 0.6 * MM;
const FRAME_RISE: f64 = 3.0 * MM;
const LID_RISE: f64 = 1.5 * MM;
const RAISED: f64 = LID_RISE + 3.0 * MM;
/// The waffle's squares: how far apart and how wide (36 and 24 mm), kept
/// inside `PATTERN` of the middle.
const PITCH: f64 = 36.0 * MM;
const SQUARE: f64 = 24.0 * MM;
const PATTERN: f64 = RIM - 6.0 * MM;
/// The pick holes: how far out from the middle, how long and how wide.
const PICK_OUT: f64 = RIM - 30.0 * MM;
const PICK_LONG: f64 = 45.0 * MM;
const PICK_WIDE: f64 = 16.0 * MM;
/// Sides round the rings.
const ROUND: usize = 64;
/// Cast iron with dark grime in its recesses, worn bright where tyres run
/// over it, and the dark tar sealing its seam and holes.
const GRIME: Color3 = Color3::new(0.085, 0.08, 0.075);
const WORN: Color3 = Color3::new(0.3, 0.29, 0.27);
const TAR: Color3 = Color3::new(0.035, 0.035, 0.035);

/// A cover's three looks: dark iron, worn iron, tar.
#[derive(Default)]
struct Bodies {
    grime: Body,
    worn: Body,
    tar: Body,
}

/// Where along `line` (`closed` round to its first point again, seen as
/// laid) `path` has a manhole cover, and how far right of its line (left
/// below 0): every [`SPACING`], spread evenly, skipping any too near a
/// junction, an open end or a stretch off the ground (`held`, one for
/// each of `line`'s points).
pub(crate) fn places(
    path: &PathSettings,
    line: &[DVec3],
    closed: bool,
    cuts: &Cuts,
    held: &[Held],
) -> Vec<(f64, f64)> {
    if !path.manholes || !path.curbs || matches!(path.surface, Surface::None | Surface::Planks) {
        return Vec::new();
    }
    let half = f64::from(path.width) / 2.0;
    let usable = half - f64::from(GUTTER);
    let inner = if path.median { MEDIAN_LINE } else { 0.0 };
    let lane = (usable - inner) / f64::from(path.lanes_each_way.max(1));
    if lane < 2.0 * SEAM {
        return Vec::new();
    }
    // In the middle of the lane nearest the road's.
    let across = inner + lane / 2.0;
    let walked: Vec<f64> = std::iter::once(0.0)
        .chain(line.windows(2).scan(0.0, |total, pair| {
            *total += DVec2::new(pair[1].x - pair[0].x, pair[1].z - pair[0].z).length();
            Some(*total)
        }))
        .collect();
    let length = walked.last().copied().unwrap_or(0.0);
    // None on a road under about half the spacing.
    let count = (length / SPACING).round() as usize;
    let spans = cuts
        .kerb
        .iter()
        .flatten()
        .chain(&cuts.paint)
        .chain(&cuts.sink)
        .chain(&cuts.surface)
        .chain(&cuts.crossings)
        .chain(&cuts.tracks);
    let spans: Vec<(f64, f64)> = spans.copied().collect();
    let on_ground = |along: f64| {
        let i = walked.partition_point(|&w| w < along).min(walked.len() - 1);
        let j = i.saturating_sub(1);
        [i, j]
            .iter()
            .all(|&k| held.get(k).is_none_or(Held::on_ground))
    };
    (0..count)
        .map(|k| (k as f64 + 0.5) * length / count as f64)
        .enumerate()
        .filter(|&(_, along)| closed || (along > CLEAR && along < length - CLEAR))
        .filter(|&(_, along)| {
            spans
                .iter()
                .all(|&(from, to)| along < from - CLEAR || along > to + CLEAR)
        })
        .filter(|&(_, along)| on_ground(along))
        .map(|(k, along)| (along, if k % 2 == 0 { across } else { -across }))
        .collect()
}

/// The manhole covers `path` lays along `line` ([`places`]): their dark
/// iron ("Manholes"), their worn tops ("ManholeTops") and the tar round
/// them and in their pick holes ("ManholeSeams").
pub(crate) fn pieces(
    path: &PathSettings,
    line: &[DVec3],
    closed: bool,
    cuts: &Cuts,
    held: &[Held],
) -> Vec<Piece> {
    let mut bodies = Bodies::default();
    for (along, across) in places(path, line, closed, cuts, held) {
        let Some((point, way)) = plan_along(line, along) else {
            continue;
        };
        let middle = point + right(way) * across;
        let top = height_along(line, along) + f64::from(SURFACE_RISE);
        cover(&mut bodies, middle, way, top);
    }
    let Bodies { grime, worn, tar } = bodies;
    [
        // Grime is dull, so not metal.
        ("Manholes", grime, Material::Concrete, GRIME),
        ("ManholeTops", worn, Material::Metal, WORN),
        ("ManholeSeams", tar, Material::Concrete, TAR),
    ]
    .into_iter()
    .filter(|(_, body, ..)| !body.indices.is_empty())
    .map(|(name, body, material, color)| Piece {
        name,
        body,
        material,
        color,
        variant: String::new(),
        collides: false,
        shadow: false,
        retroreflection: 0.0,
    })
    .collect()
}

/// One cover round `middle` (from above), its pattern lined up with the
/// road's way `way`, on a road whose surface is at `top`.
fn cover(bodies: &mut Bodies, middle: DVec2, way: DVec2, top: f64) {
    let seam_top = top + SEAM_RISE;
    let frame_top = top + FRAME_RISE;
    let lid_top = top + LID_RISE;
    let raised = top + RAISED;
    let buried = top - 0.1;
    let ring = Ring { middle };
    // The tar round the frame, and down in the gap round the lid.
    ring.flat(&mut bodies.tar, (FRAME, SEAM), seam_top);
    ring.flat(&mut bodies.tar, (LID, GAP), lid_top - 1.0 * MM);
    // The frame: its worn top, its outside down into the road and its
    // inside down into the gap.
    ring.flat(&mut bodies.worn, (GAP, FRAME), frame_top);
    ring.wall(&mut bodies.grime, FRAME, (buried, frame_top), true);
    ring.wall(
        &mut bodies.grime,
        GAP,
        (lid_top - 1.0 * MM, frame_top),
        false,
    );
    // The lid: its edge, the dark face between its raised parts, and its
    // worn rim.
    ring.wall(&mut bodies.grime, LID, (lid_top - 1.0 * MM, raised), true);
    ring.flat(&mut bodies.worn, (RIM, LID), raised);
    ring.wall(&mut bodies.grime, RIM, (lid_top, raised), false);
    ring.flat(&mut bodies.grime, (0.0, RIM), lid_top);
    // Its two pick holes, across the road from each other, and the waffle
    // of raised squares, lined up with the road, clear of them.
    let across = right(way);
    let picks = [middle + across * PICK_OUT, middle - across * PICK_OUT];
    for &pick in &picks {
        let corners = [
            pick - way * (PICK_LONG / 2.0) - across * (PICK_WIDE / 2.0),
            pick + way * (PICK_LONG / 2.0) - across * (PICK_WIDE / 2.0),
            pick + way * (PICK_LONG / 2.0) + across * (PICK_WIDE / 2.0),
            pick - way * (PICK_LONG / 2.0) + across * (PICK_WIDE / 2.0),
        ];
        let y = lid_top + 0.3 * MM;
        quad(
            &mut bodies.tar,
            corners.map(|p| DVec3::new(p.x, y, p.y)),
            DVec3::Y,
        );
    }
    let count = (PATTERN / PITCH).ceil() as i32;
    let half = SQUARE / 2.0;
    for i in -count..=count {
        for j in -count..=count {
            let at = middle + way * (f64::from(i) * PITCH) + across * (f64::from(j) * PITCH);
            // Whole squares only, inside the rim and clear of the holes.
            let far = (at - middle).length() + half * std::f64::consts::SQRT_2;
            let near_pick = picks.iter().any(|&pick| {
                let off = at - pick;
                off.dot(way).abs() < PICK_LONG / 2.0 + half + 4.0 * MM
                    && off.dot(across).abs() < PICK_WIDE / 2.0 + half + 4.0 * MM
            });
            if far > PATTERN || near_pick {
                continue;
            }
            square(bodies, at, (way * half, across * half), (lid_top, raised));
        }
    }
}

/// Rings round a cover's middle.
struct Ring {
    middle: DVec2,
}

impl Ring {
    fn at(&self, radius: f64, k: usize) -> DVec2 {
        let angle = std::f64::consts::TAU * k as f64 / ROUND as f64;
        self.middle + DVec2::new(angle.cos(), angle.sin()) * radius
    }

    /// A flat ring from `inner` to `outer` units out (a disc from 0),
    /// facing up at `y`.
    fn flat(&self, body: &mut Body, (inner, outer): (f64, f64), y: f64) {
        let at = |p: DVec2| DVec3::new(p.x, y, p.y);
        for k in 0..ROUND {
            let (a, b) = (k, (k + 1) % ROUND);
            if inner <= 0.0 {
                triangle(
                    body,
                    [
                        at(self.middle),
                        at(self.at(outer, a)),
                        at(self.at(outer, b)),
                    ],
                    DVec3::Y,
                );
            } else {
                quad(
                    body,
                    [
                        at(self.at(inner, a)),
                        at(self.at(outer, a)),
                        at(self.at(outer, b)),
                        at(self.at(inner, b)),
                    ],
                    DVec3::Y,
                );
            }
        }
    }

    /// An upright round wall `radius` out from `low` to `high`, facing out
    /// (or in), shaded smooth.
    fn wall(&self, body: &mut Body, radius: f64, (low, high): (f64, f64), outward: bool) {
        let sign = if outward { 1.0 } else { -1.0 };
        let normal = |k: usize| {
            let d = (self.at(1.0, k) - self.middle) * sign;
            DVec3::new(d.x, 0.0, d.y)
        };
        for k in 0..ROUND {
            let (a, b) = (k, (k + 1) % ROUND);
            let (pa, pb) = (self.at(radius, a), self.at(radius, b));
            let corners = [
                DVec3::new(pa.x, low, pa.y),
                DVec3::new(pb.x, low, pb.y),
                DVec3::new(pb.x, high, pb.y),
                DVec3::new(pa.x, high, pa.y),
            ];
            let normals = [normal(a), normal(b), normal(b), normal(a)];
            smooth_quad(body, corners, normals);
        }
    }
}

/// One raised square of the waffle round `at`, its half sides `sides`,
/// from `heights.0` up to `heights.1`: its worn top, its dark sides.
fn square(
    bodies: &mut Bodies,
    at: DVec2,
    (along, across): (DVec2, DVec2),
    (low, high): (f64, f64),
) {
    let point = |p: DVec2, y: f64| DVec3::new(p.x, y, p.y);
    let corners = [
        at - along - across,
        at + along - across,
        at + along + across,
        at - along + across,
    ];
    quad(&mut bodies.worn, corners.map(|p| point(p, high)), DVec3::Y);
    for k in 0..4 {
        let (p, q) = (corners[k], corners[(k + 1) % 4]);
        let out = (p + q) / 2.0 - at;
        quad(
            &mut bodies.grime,
            [point(q, high), point(q, low), point(p, low), point(p, high)],
            DVec3::new(out.x, 0.0, out.y),
        );
    }
}

/// Adds the flat four-cornered face `p` to `body`, facing `out`.
fn quad(body: &mut Body, p: [DVec3; 4], out: DVec3) {
    triangle(body, [p[0], p[1], p[2]], out);
    triangle(body, [p[0], p[2], p[3]], out);
}

/// Adds the four-cornered face `p` with a normal at each corner, turned to
/// face the way they do.
fn smooth_quad(body: &mut Body, p: [DVec3; 4], normals: [DVec3; 4]) {
    for t in [[0, 1, 2], [0, 2, 3]] {
        let face = (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]);
        let out = normals[t[0]] + normals[t[1]] + normals[t[2]];
        let order = if face.dot(out) < 0.0 {
            [t[0], t[2], t[1]]
        } else {
            t
        };
        let base = body.positions.len() as u32;
        for i in order {
            let (q, n) = (p[i], normals[i].normalize_or_zero());
            body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs
                .push([((q.x + q.z) / 2.0) as f32, (q.y / 2.0) as f32]);
        }
        body.indices.extend([base, base + 1, base + 2]);
    }
}

/// Adds triangle `p`, turned to face `out`; its pattern is laid from
/// above, 2 units a copy.
fn triangle(body: &mut Body, p: [DVec3; 3], out: DVec3) {
    let normal = (p[1] - p[0]).cross(p[2] - p[0]);
    if normal.length_squared() < 1e-18 {
        return;
    }
    let (p, normal) = if normal.dot(out) < 0.0 {
        ([p[0], p[2], p[1]], -normal)
    } else {
        (p, normal)
    };
    let normal = normal.normalize();
    let base = body.positions.len() as u32;
    for q in p {
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push([(q.x / 2.0) as f32, (q.z / 2.0) as f32]);
    }
    body.indices.extend([base, base + 1, base + 2]);
}
