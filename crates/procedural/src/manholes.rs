//! Manhole covers down a street (`docs/architecture/splines.md`, Manhole
//! covers): a cast-iron lid in its frame, flush with the road, in the
//! middle of a lane (between the wheel paths) about every 100 m, taking
//! turns side to side, on paved roads with curbs and `Manholes` on.
//!
//! A lid is 650 mm across with a raised diamond grid and rim, in a frame
//! 850 mm across that stands a few millimetres proud of the asphalt, as
//! an old lid in a worn road does. Nothing collides: the road under it
//! does.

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
/// Units across the lid's and the frame's outsides (650 and 850 mm), and
/// the grid's rim inside the lid.
const LID: f64 = 0.93;
const FRAME: f64 = 1.21;
const RIM: f64 = 0.84;
/// How far the frame's top, the lid's and its grid's stand over the
/// road's surface.
const FRAME_RISE: f64 = 0.012;
const LID_RISE: f64 = 0.006;
const GRID_RISE: f64 = 0.024;
/// The grid's bars: how far apart and how wide.
const BAR_PITCH: f64 = 0.24;
const BAR_WIDTH: f64 = 0.07;
/// Sides round the frame and lid.
const ROUND: usize = 32;
/// Weathered cast iron.
const IRON: Color3 = Color3::new(0.17, 0.16, 0.15);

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
    if lane < 2.0 * FRAME {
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
        .chain(&cuts.crossings);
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

/// The manhole covers `path` lays along `line` ([`places`]), as one piece.
pub(crate) fn pieces(
    path: &PathSettings,
    line: &[DVec3],
    closed: bool,
    cuts: &Cuts,
    held: &[Held],
) -> Vec<Piece> {
    let mut body = Body::default();
    for (along, across) in places(path, line, closed, cuts, held) {
        let Some((point, way)) = plan_along(line, along) else {
            continue;
        };
        let middle = point + right(way) * across;
        let top = height_along(line, along) + f64::from(SURFACE_RISE);
        cover(&mut body, middle, way, top);
    }
    if body.indices.is_empty() {
        return Vec::new();
    }
    vec![Piece {
        name: "Manholes",
        body,
        material: Material::Metal,
        color: IRON,
        variant: String::new(),
        collides: false,
        shadow: false,
    }]
}

/// One cover round `middle` (from above), its grid turned to the road's
/// way `way`, on a road whose surface is at `top`.
fn cover(body: &mut Body, middle: DVec2, way: DVec2, top: f64) {
    let at = |p: DVec2, y: f64| DVec3::new(p.x, y, p.y);
    let round = |radius: f64, k: usize| {
        let angle = std::f64::consts::TAU * k as f64 / ROUND as f64;
        middle + DVec2::new(angle.cos(), angle.sin()) * radius
    };
    let (frame_top, lid_top, grid_top) = (top + FRAME_RISE, top + LID_RISE, top + GRID_RISE);
    let rim_out = RIM + 0.06;
    for k in 0..ROUND {
        let (a, b) = (k, (k + 1) % ROUND);
        // Away from the middle, between the two.
        let half_way = (round(1.0, a) + round(1.0, b)) / 2.0 - middle;
        let outward = DVec3::new(half_way.x, 0.0, half_way.y);
        let ring = |body: &mut Body, inner: f64, outer: f64, y: f64| {
            quad(
                body,
                [
                    at(round(inner, a), y),
                    at(round(outer, a), y),
                    at(round(outer, b), y),
                    at(round(inner, b), y),
                ],
                DVec3::Y,
            );
        };
        let wall = |body: &mut Body, radius: f64, (low, high): (f64, f64), out: DVec3| {
            quad(
                body,
                [
                    at(round(radius, a), high),
                    at(round(radius, a), low),
                    at(round(radius, b), low),
                    at(round(radius, b), high),
                ],
                out,
            );
        };
        // The frame's top, its outside down into the road and its inside
        // down to the lid.
        ring(body, LID, FRAME, frame_top);
        wall(body, FRAME, (top - 0.1, frame_top), outward);
        wall(body, LID, (lid_top, frame_top), -outward);
        // The lid, and its raised rim round the grid.
        triangle(
            body,
            [
                at(middle, lid_top),
                at(round(LID, a), lid_top),
                at(round(LID, b), lid_top),
            ],
            DVec3::Y,
        );
        ring(body, RIM, rim_out, grid_top);
        wall(body, rim_out, (lid_top, grid_top), outward);
        wall(body, RIM, (lid_top, grid_top), -outward);
    }
    // The grid: two sets of bars at 45 degrees to the road, inside the rim,
    // the second a little lower so their tops never lie in one plane
    // where they cross.
    let diagonal = DVec2::from_angle(std::f64::consts::FRAC_PI_4).rotate(way);
    for (along, grid_top) in [(diagonal, grid_top), (right(diagonal), grid_top - 0.005)] {
        let across = right(along);
        let count = (RIM / BAR_PITCH).floor() as i32;
        for k in -count..=count {
            let offset = f64::from(k) * BAR_PITCH;
            // Its corners inside the rim.
            let edge = offset.abs() + BAR_WIDTH / 2.0;
            let reach = (RIM * RIM - edge * edge).max(0.0).sqrt();
            if reach < BAR_WIDTH {
                continue;
            }
            let base = middle + across * offset;
            bar(
                body,
                (base - along * reach, base + along * reach),
                across * (BAR_WIDTH / 2.0),
                (lid_top, grid_top),
            );
        }
    }
}

/// A raised bar from `ends.0` to `ends.1` (from above), `side` to each of
/// its sides, from `heights.0` up to `heights.1`: its top and sides.
fn bar(body: &mut Body, (a, b): (DVec2, DVec2), side: DVec2, (low, high): (f64, f64)) {
    let at = |p: DVec2, y: f64| DVec3::new(p.x, y, p.y);
    let corners = [a - side, b - side, b + side, a + side];
    let middle = (a + b) / 2.0;
    quad(body, corners.map(|p| at(p, high)), DVec3::Y);
    for k in 0..4 {
        let (p, q) = (corners[k], corners[(k + 1) % 4]);
        let out = (p + q) / 2.0 - middle;
        quad(
            body,
            [at(q, high), at(q, low), at(p, low), at(p, high)],
            DVec3::new(out.x, 0.0, out.y),
        );
    }
}

/// Adds the flat four-cornered face `p` to `body`, facing `out`.
fn quad(body: &mut Body, p: [DVec3; 4], out: DVec3) {
    triangle(body, [p[0], p[1], p[2]], out);
    triangle(body, [p[0], p[2], p[3]], out);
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
