//! Holes through the skin and the cabin's wall at the cabin windows, so
//! daylight comes in through their glass: the sheets are laid on rows
//! and columns that run along each hole's edges, and the cells inside are
//! left out. On the skin, a rim fills from each square hole out to the
//! window's rounded outline, under the glass. Metres, in the airliner's
//! own space.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::airliner_skin::{WINDOW_TALL, WINDOW_WIDE, window_middles};
use super::cabin::cabin;

/// A square hole through a sheet on `side` (-1 left, +1 right): from `z0`
/// to `z1` along and `y0` to `y1` high.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hole {
    pub side: f64,
    pub z0: f64,
    pub z1: f64,
    pub y0: f64,
    pub y1: f64,
}

/// The cabin windows' middles (Z) that daylight comes in through: every
/// one not behind a galley or a toilet.
pub(super) fn lit_windows() -> Vec<f64> {
    let cabin = cabin();
    window_middles()
        .into_iter()
        .filter(|&z| {
            !cabin
                .units
                .iter()
                .any(|u| z > u.z0 - WINDOW_WIDE && z < u.z1 + WINDOW_WIDE)
        })
        .collect()
}

/// Holes `half` (along, up) about each lit window's middle `y` high, on
/// both sides.
pub(super) fn holes(y: f64, half: (f64, f64)) -> Vec<Hole> {
    let mut holes = Vec::new();
    for side in [-1.0, 1.0] {
        for z in lit_windows() {
            holes.push(Hole {
                side,
                z0: z - half.0,
                z1: z + half.0,
                y0: y - half.1,
                y1: y + half.1,
            });
        }
    }
    holes
}

/// The skin's holes: the windows' outlines' boxes.
pub(super) fn skin_holes() -> Vec<Hole> {
    holes(
        super::airliner::BODY_Y + super::airliner_skin::WINDOW_Y,
        (WINDOW_WIDE / 2.0, WINDOW_TALL / 2.0),
    )
}

/// `rows` (Z, rising) with none inside a hole and each hole's ends
/// added. (The cockpit's band keeps the rows inside it: see
/// [`with_rows_at`].)
pub(super) fn rows_round(rows: &[f64], holes: &[Hole]) -> Vec<f64> {
    let mut out: Vec<f64> = rows
        .iter()
        .copied()
        .filter(|&z| !holes.iter().any(|h| z > h.z0 - 0.02 && z < h.z1 + 0.02))
        .collect();
    for h in holes {
        out.extend([h.z0, h.z1]);
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    out
}

/// `columns` (angles round, rising) with, for each band (its low and
/// high angle), the column nearest each end moved onto it and those
/// between spread evenly inside it: the same count, so rows of them join.
pub(super) fn banded(mut columns: Vec<f64>, bands: &[(f64, f64)]) -> Vec<f64> {
    let nearest = |columns: &[f64], a: f64| {
        (0..columns.len())
            .min_by(|&i, &j| (columns[i] - a).abs().total_cmp(&(columns[j] - a).abs()))
            .unwrap_or(0)
    };
    for &(lo, hi) in bands {
        let i = nearest(&columns, lo);
        let j = nearest(&columns, hi).max(i + 1).min(columns.len() - 1);
        for (k, column) in columns[i..=j].iter_mut().enumerate() {
            *column = lo + (hi - lo) * k as f64 / (j - i) as f64;
        }
    }
    columns
}

/// A sheet over `rows` (Z) by `columns(z)` (angles round, the same count
/// on every row), each corner at `at(z, angle)`, leaving out every cell
/// whose middle is `open`. It faces as `shapes::surface` does, along the
/// rows × round the columns.
pub(super) fn holed_sheet(
    rows: &[f64],
    columns: impl Fn(f64) -> Vec<f64>,
    at: impl Fn(f64, f64) -> DVec3,
    open: impl Fn(f64, f64) -> bool,
) -> Body {
    let grid: Vec<Vec<f64>> = rows.iter().map(|&z| columns(z)).collect();
    let per = grid.first().map_or(0, Vec::len);
    let mut body = Body::default();
    for (r, (&z, angles)) in rows.iter().zip(&grid).enumerate() {
        for (c, &a) in angles.iter().enumerate() {
            let p = at(z, a);
            let (da, dz) = (1e-4, 1e-4);
            // As shapes::surface: along the rows × round the columns.
            let n = (at(z + dz, a) - at(z - dz, a))
                .cross(at(z, a + da) - at(z, a - da))
                .normalize_or_zero();
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs.push([
                r as f32 / rows.len().max(2) as f32,
                c as f32 / per.max(2) as f32,
            ]);
        }
    }
    for r in 0..rows.len().saturating_sub(1) {
        for c in 0..per.saturating_sub(1) {
            let z = (rows[r] + rows[r + 1]) / 2.0;
            let a = (grid[r][c] + grid[r][c + 1] + grid[r + 1][c] + grid[r + 1][c + 1]) / 4.0;
            if open(z, a) {
                continue;
            }
            let i = |r: usize, c: usize| (r * per + c) as u32;
            body.indices.extend([
                i(r, c),
                i(r + 1, c),
                i(r + 1, c + 1),
                i(r, c),
                i(r + 1, c + 1),
                i(r, c + 1),
            ]);
        }
    }
    body
}

/// Whether the point `angle` round at `z` lies in `hole`, its edges
/// `edges(z, y, side)` round.
pub(super) fn inside(
    hole: &Hole,
    z: f64,
    angle: f64,
    edges: impl Fn(f64, f64, f64) -> f64,
) -> bool {
    if z <= hole.z0 || z >= hole.z1 {
        return false;
    }
    let (a, b) = (edges(z, hole.y0, hole.side), edges(z, hole.y1, hole.side));
    angle > a.min(b) && angle < a.max(b)
}

/// The rim round `hole` in a sheet laid by [`holed_sheet`]: from the
/// hole's square edge, on the sheet's own straight cell edges
/// (`columns(z)`, `at(z, angle)`, `edge(z, y)` the angle `y` high on the
/// hole's side), out to the superellipse of power 4 inside it, on the
/// surface itself; facing as [`holed_sheet`] does.
pub(super) fn rim(
    hole: &Hole,
    columns: impl Fn(f64) -> Vec<f64>,
    at: impl Fn(f64, f64) -> DVec3,
    edge: impl Fn(f64, f64) -> f64,
) -> Body {
    let (zm, ym) = ((hole.z0 + hole.z1) / 2.0, (hole.y0 + hole.y1) / 2.0);
    let (hz, hy) = ((hole.z1 - hole.z0) / 2.0, (hole.y1 - hole.y0) / 2.0);
    // A point on the square's edge, on the sheet's straight cell edges.
    let square = |z: f64, y: f64| -> DVec3 {
        if (z - hole.z0).abs() < 1e-9 || (z - hole.z1).abs() < 1e-9 {
            // Up a row: between the two columns either side.
            let a = edge(z, y);
            let cols = columns(z);
            let k = (0..cols.len() - 1)
                .find(|&k| {
                    a >= cols[k].min(cols[k + 1]) - 1e-9 && a <= cols[k].max(cols[k + 1]) + 1e-9
                })
                .unwrap_or(0);
            let t = ((a - cols[k]) / (cols[k + 1] - cols[k])).clamp(0.0, 1.0);
            at(z, cols[k]).lerp(at(z, cols[k + 1]), t)
        } else {
            // Along a column from one end of the hole to the other.
            let t = (z - hole.z0) / (hole.z1 - hole.z0);
            at(hole.z0, edge(hole.z0, y)).lerp(at(hole.z1, edge(hole.z1, y)), t)
        }
    };
    let steps = 32;
    let mut body = Body::default();
    let mut push = |p: DVec3, n: DVec3| {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([0.0, 0.0]);
    };
    for k in 0..steps {
        let phi = std::f64::consts::TAU * k as f64 / steps as f64;
        let (s, c) = phi.sin_cos();
        let most = c.abs().max(s.abs());
        let (z, y) = (zm + hz * (c / most), ym + hy * (s / most));
        // Snap the square's points onto its edges exactly.
        let z = if (c / most).abs() > 1.0 - 1e-9 {
            if c > 0.0 { hole.z1 } else { hole.z0 }
        } else {
            z
        };
        let y = if (s / most).abs() > 1.0 - 1e-9 {
            if s > 0.0 { hole.y1 } else { hole.y0 }
        } else {
            y
        };
        let (oz, oy) = (
            zm + hz * c.signum() * c.abs().sqrt(),
            ym + hy * s.signum() * s.abs().sqrt(),
        );
        let (da, dz) = (1e-4, 1e-4);
        let a = edge(oz, oy);
        let n = (at(oz + dz, a) - at(oz - dz, a))
            .cross(at(oz, a + da) - at(oz, a - da))
            .normalize_or_zero();
        push(square(z, y), n);
        push(at(oz, a), n);
    }
    for k in 0..steps as u32 {
        let j = (k + 1) % steps as u32;
        body.indices
            .extend([2 * k, 2 * j, 2 * j + 1, 2 * k, 2 * j + 1, 2 * k + 1]);
    }
    super::airliner_skin::wound_to_normals(body)
}

/// `rows` (Z, rising) with `more` added among them.
pub(super) fn with_rows_at(rows: &[f64], more: &[f64]) -> Vec<f64> {
    let mut out = rows.to_vec();
    out.extend_from_slice(more);
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    out
}

/// A stretch along the body (Z from, to) whose columns are moved onto
/// bands round, `bands(z)` the bands at `z` within it: the right side's
/// first (between the +X side and the top), then the left's (between the
/// top and the -X side).
pub(super) type Zone<'a> = (f64, f64, &'a dyn Fn(f64) -> Vec<(f64, f64)>);

/// The columns `even(z)` gives at `z` (angles round, rising), moved onto
/// each zone's bands in it and eased back to even over half a metre
/// beyond its ends. The same columns land on a band's ends all along a
/// zone (picked at its middle), and those either side are spread evenly
/// between it and the fixed +X side, top and -X side, so a band can move
/// round as the body narrows without a column jumping from row to row.
pub(super) fn eased(even: impl Fn(f64) -> Vec<f64>, z: f64, zones: &[Zone]) -> Vec<f64> {
    let pi = std::f64::consts::PI;
    let mut columns = even(z);
    for &(first, last, bands) in zones {
        let w = (1.0 - 2.0 * (first - z).max(z - last).max(0.0)).clamp(0.0, 1.0);
        if w <= 0.0 {
            continue;
        }
        let middle = (first + last) / 2.0;
        let at_middle = even(middle);
        let nearest = |a: f64| {
            (0..at_middle.len())
                .min_by(|&i, &j| {
                    (at_middle[i] - a)
                        .abs()
                        .total_cmp(&(at_middle[j] - a).abs())
                })
                .unwrap_or(0)
        };
        let (top, far) = (nearest(pi / 2.0), nearest(pi));
        let ends = [(0, top), (top, far)];
        let mut moved = columns.clone();
        for (&(lo, hi), (&(start, end), &(lo_m, hi_m))) in bands(z.clamp(first, last))
            .iter()
            .zip(ends.iter().zip(&bands(middle)))
        {
            let i = nearest(lo_m).clamp(start + 1, end - 1);
            let j = nearest(hi_m).clamp(i + 1, end);
            let spread = |from: usize, to: usize, a: f64, b: f64, moved: &mut Vec<f64>| {
                let steps = (to - from).max(1) as f64;
                for (n, slot) in moved[from..=to].iter_mut().enumerate() {
                    *slot = a + (b - a) * n as f64 / steps;
                }
            };
            let (a0, a1) = (columns[start], columns[end]);
            spread(start, i, a0, lo, &mut moved);
            spread(i, j, lo, hi, &mut moved);
            spread(j, end, hi, a1, &mut moved);
        }
        columns = columns
            .iter()
            .zip(&moved)
            .map(|(a, b)| a + (b - a) * w)
            .collect();
    }
    columns
}

/// The cockpit's band on `side` as a hole through a sheet (see
/// `airliner_skin::COCKPIT_BAND`).
pub(super) fn cockpit_hole(side: f64) -> Hole {
    let (d0, d1) = super::airliner_skin::cockpit_span();
    let (h0, h1) = super::airliner_skin::COCKPIT_BAND;
    let (nose, body_y) = (super::airliner::NOSE, super::airliner::BODY_Y);
    Hole {
        side,
        z0: nose + d0,
        z1: nose + d1,
        y0: body_y + h0,
        y1: body_y + h1,
    }
}

/// What of the cockpit's band on `side` isn't window, filled back in on
/// a sheet laid by `at(z, angle)`, `edge(z, y, side)` its angle round at
/// `y` high: a fine grid over the band, the cells in a window left out.
/// Faces as [`holed_sheet`] does.
pub(super) fn cockpit_fill(
    side: f64,
    at: impl Fn(f64, f64) -> DVec3,
    edge: impl Fn(f64, f64, f64) -> f64,
) -> Body {
    let hole = cockpit_hole(side);
    let (nose, body_y) = (super::airliner::NOSE, super::airliner::BODY_Y);
    let step = 0.012;
    let along = ((hole.z1 - hole.z0) / step).ceil() as usize;
    let up = ((hole.y1 - hole.y0) / step).ceil() as usize;
    let rows: Vec<f64> = (0..=along)
        .map(|k| hole.z0 + (hole.z1 - hole.z0) * k as f64 / along as f64)
        .collect();
    let columns = |z: f64| {
        let mut angles: Vec<f64> = (0..=up)
            .map(|k| {
                edge(
                    z,
                    hole.y0 + (hole.y1 - hole.y0) * k as f64 / up as f64,
                    side,
                )
            })
            .collect();
        angles.sort_by(f64::total_cmp);
        angles
    };
    holed_sheet(&rows, columns, &at, |z, a| {
        super::airliner_skin::in_cockpit_window(z - nose, at(z, a).y - body_y)
    })
}
