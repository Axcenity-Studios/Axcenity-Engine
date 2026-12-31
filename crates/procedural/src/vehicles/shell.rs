//! A vehicle body's skin: a grid of points (stations from the nose round
//! the right-hand side to the tail, rows from the middle of the underside
//! round the side to the middle of the roof), cut into regions (panels,
//! windows, lamps) by what each cell is. The grid is the body's right
//! half; its first and last station and its first and last row lie on the
//! middle (X = 0), where the left half, its mirror, joins on.
//!
//! Every point's normal is the body's own, smooth across every region, so
//! a door and the fender beside it curve as one surface. Each region gets
//! its own copy of its corners: pulled back from a neighbour by half its
//! gap (so panels stand a few millimetres apart), sunk by its inset (glass
//! sits in its frame, a grille behind the bumper) and with a return
//! (flange) folded in along its edges, so a gap shows dark depth rather
//! than a crack to the sky.

use std::collections::BTreeMap;

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{Look, Mesh};

/// The right half's points, station by station, each station's rows in
/// order.
#[derive(Clone, Debug)]
pub struct Grid {
    pub stations: usize,
    pub rows: usize,
    pub points: Vec<DVec3>,
}

impl Grid {
    pub fn at(&self, i: usize, j: usize) -> DVec3 {
        self.points[i * self.rows + j]
    }
}

/// What one cell of the grid is part of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub look: Look,
    /// Cells of one look and panel are one piece; any other neighbour is
    /// across a gap.
    pub panel: u16,
    /// How far it sits below the body's surface, metres.
    pub inset: f64,
    /// How wide the gap round it is, metres (half from each side).
    pub gap: f64,
    /// How deep its edges fold in, metres, and in what.
    pub flange: f64,
    pub flange_look: Look,
    /// How deep a hollow behind it is walled round, metres (a lamp's
    /// housing behind its lens), in `flange_look`.
    pub cavity: f64,
    /// Whether a sunk region is walled round up to the surface.
    pub walled: bool,
}

/// How far in from the middle of a panel gap the strip its line is drawn
/// on reaches, metres: the line's map ([`super::panel_line`])
/// fits its dark gap, its rolled edge and their soft shadow in this.
pub const LINE_REACH: f64 = 0.012;
/// The line map's U at the middle of the gap; U falls to 0 at
/// [`LINE_REACH`] (and the map is the same the other way, to 1), so a
/// surface with no line, all at U = 0, shows the map's plain edge.
pub const LINE_MIDDLE: f64 = 0.5;

/// The look a panel line is drawn in on a panel of `look`, if it has one.
fn line_look(look: Look) -> Option<Look> {
    match look {
        Look::Paint => Some(Look::PaintLine),
        Look::Livery => Some(Look::LiveryLine),
        _ => None,
    }
}

impl Region {
    /// A painted panel, 3.5 mm from its neighbours with a dark return.
    pub fn panel(panel: u16) -> Region {
        Region {
            look: Look::Paint,
            panel,
            inset: 0.0,
            gap: 0.0035,
            flange: 0.018,
            flange_look: Look::Seam,
            cavity: 0.0,
            walled: false,
        }
    }

    /// A surface that runs on into its neighbours with no gap.
    pub fn plain(look: Look, panel: u16) -> Region {
        Region {
            look,
            panel,
            inset: 0.0,
            gap: 0.0,
            flange: 0.0,
            flange_look: Look::Seam,
            cavity: 0.0,
            walled: false,
        }
    }

    /// Glass sunk `inset` into its opening.
    pub fn glass(look: Look, panel: u16, inset: f64) -> Region {
        Region {
            inset,
            walled: true,
            ..Region::plain(look, panel)
        }
    }

    /// A surface sunk `inset` with nothing round it (a lamp's back).
    pub fn sunk(look: Look, panel: u16, inset: f64) -> Region {
        Region {
            inset,
            ..Region::plain(look, panel)
        }
    }

    /// A part sunk `depth` behind the surface, walled round in `wall`.
    pub fn recessed(look: Look, panel: u16, depth: f64, wall: Look) -> Region {
        Region {
            look,
            panel,
            inset: depth,
            gap: 0.0,
            flange: 0.0,
            flange_look: wall,
            cavity: 0.0,
            walled: true,
        }
    }

    fn key(&self) -> (Look, u16) {
        (self.look, self.panel)
    }
}

/// The grid's smooth normals: each point's, from the cells round it (and
/// their mirrors, for a point on the middle, so it faces straight out of
/// the middle line). Faces out when the grid runs nose to tail with rows
/// from the bottom up the right-hand side.
pub fn normals(grid: &Grid) -> Vec<DVec3> {
    let (s, r) = (grid.stations, grid.rows);
    let mut sum = vec![DVec3::ZERO; s * r];
    for i in 0..s - 1 {
        for j in 0..r - 1 {
            let [a, b, c, d] = corners(grid, i, j);
            // Two triangles' normals, area-weighted.
            let n = (b - a).cross(c - a) + (c - a).cross(d - a);
            for (ii, jj) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)] {
                sum[ii * r + jj] += n;
            }
        }
    }
    let mut out: Vec<Option<DVec3>> = sum
        .iter()
        .zip(&grid.points)
        .map(|(&n, p)| {
            let n = if p.x.abs() < 1e-7 {
                DVec3::new(0.0, n.y, n.z)
            } else {
                n
            };
            n.try_normalize()
        })
        .collect();
    // A point only collapsed cells touch (a wheel well folded flat where
    // there's no wheel) takes the nearest row's normal on its station.
    for i in 0..s {
        for j in 0..r {
            if out[i * r + j].is_some() {
                continue;
            }
            let near = (1..r).find_map(|d| {
                let below = j.checked_sub(d).and_then(|jj| out[i * r + jj]);
                let above = (j + d < r).then(|| out[i * r + j + d]).flatten();
                below.or(above)
            });
            out[i * r + j] = near;
        }
    }
    out.into_iter().map(|n| n.unwrap_or(DVec3::Y)).collect()
}

/// A cell's corners, anticlockwise seen from outside: up its station to
/// the next row, along to the next station, back down it.
fn corners(grid: &Grid, i: usize, j: usize) -> [DVec3; 4] {
    [
        grid.at(i, j),
        grid.at(i, j + 1),
        grid.at(i + 1, j + 1),
        grid.at(i + 1, j),
    ]
}

/// The right half's regions made into meshes: each region's cells with
/// their corners pulled back from its gaps and sunk by its inset, and the
/// returns along its edges. `region(i, j)` says what the cell between
/// stations `i` and `i + 1` and rows `j` and `j + 1` is, `None` for an
/// opening.
pub fn skin(grid: &Grid, region: impl Fn(usize, usize) -> Option<Region>) -> Mesh {
    skin_with(grid, &normals(grid), region)
}

/// [`skin`] with the grid's normals given: a grid that's one patch of a
/// surface, whose points along its edges are shared with the next
/// patch, takes them from the whole surface, or its edges shade apart.
pub fn skin_with(
    grid: &Grid,
    normals: &[DVec3],
    region: impl Fn(usize, usize) -> Option<Region>,
) -> Mesh {
    let (s, r) = (grid.stations, grid.rows);
    let cells: Vec<Option<Region>> = (0..s - 1)
        .flat_map(|i| (0..r - 1).map(move |j| (i, j)))
        .map(|(i, j)| region(i, j))
        .collect();
    let cell = |i: isize, j: isize| -> Option<(Option<Region>, bool)> {
        // Past the first or last row or station is the left half: the
        // mirror of the cell beside it.
        let (mut i, mut j, mut mirrored) = (i, j, false);
        if i < 0 {
            i = 0;
            mirrored = true;
        }
        if i > s as isize - 2 {
            i = s as isize - 2;
            mirrored = true;
        }
        if j < 0 {
            j = 0;
            mirrored = true;
        }
        if j > r as isize - 2 {
            j = r as isize - 2;
            mirrored = true;
        }
        Some((cells[i as usize * (r - 1) + j as usize], mirrored))
    };
    let centroid = |i: isize, j: isize, mirrored: bool| {
        let (ci, cj) = (i.clamp(0, s as isize - 2), j.clamp(0, r as isize - 2));
        let [a, b, c, d] = corners(grid, ci as usize, cj as usize);
        let m = (a + b + c + d) / 4.0;
        if mirrored {
            DVec3::new(-m.x, m.y, m.z)
        } else {
            m
        }
    };
    // A grid point, past an end mirrored back over it.
    let point = |i: isize, j: isize| {
        let fold = |k: isize, n: usize| {
            if k < 0 {
                (-k, true)
            } else if k > n as isize - 1 {
                (2 * (n as isize - 1) - k, true)
            } else {
                (k, false)
            }
        };
        let ((i, mi), (j, mj)) = (fold(i, s), fold(j, r));
        let p = grid.at(i as usize, j as usize);
        if mi || mj {
            DVec3::new(-p.x, p.y, p.z)
        } else {
            p
        }
    };
    // Which way, and how far per unit of gap, a region's corner at grid
    // point (i, j) steps back from the region's edges there: square off a
    // straight edge and mitred at a corner, so the gap is as wide all
    // along. None where the edges can't tell (regions meeting at a point).
    let gap_step = |i: usize, j: usize, key: (Look, u16), p: DVec3, n: DVec3| {
        let (ii, jj) = (i as isize, j as isize);
        // The four edges out of the point, each with the cells either side.
        // Only an edge with the region on one side only is its edge: a
        // straight edge gives two in line, a corner two at an angle.
        let edges = [
            ((ii + 1, jj), (ii, jj - 1), (ii, jj)),
            ((ii - 1, jj), (ii - 1, jj - 1), (ii - 1, jj)),
            ((ii, jj + 1), (ii - 1, jj), (ii, jj)),
            ((ii, jj - 1), (ii - 1, jj - 1), (ii, jj - 1)),
        ];
        let mut outs: Vec<DVec3> = Vec::new();
        for (to, a, b) in edges {
            let (Some((ca, ma)), Some((cb, mb))) = (cell(a.0, a.1), cell(b.0, b.1)) else {
                continue;
            };
            let (ka, kb) = (
                ca.map(|c| c.key()) == Some(key),
                cb.map(|c| c.key()) == Some(key),
            );
            if ka == kb {
                continue;
            }
            let along = point(to.0, to.1) - p;
            let Some(along) = (along - n * along.dot(n)).try_normalize() else {
                continue;
            };
            let inside = if ka {
                centroid(a.0, a.1, ma)
            } else {
                centroid(b.0, b.1, mb)
            } - p;
            let mut m = n.cross(along);
            if m.dot(inside) < 0.0 {
                m = -m;
            }
            outs.push(m);
        }
        let step = match outs.as_slice() {
            [a, b] => {
                let c = a.dot(*b).max(-0.5);
                (*a + *b) / (1.0 + c)
            }
            _ => return None,
        };
        Some(if p.x.abs() < 1e-7 {
            DVec3::new(0.0, step.y, step.z)
        } else {
            step
        })
    };
    // Each region's copy of a grid point.
    let moved = |i: usize, j: usize, key: (Look, u16), region: &Region| -> DVec3 {
        let p = grid.at(i, j);
        let n = normals[i * r + j];
        let mut inward = DVec3::ZERO;
        let mut boundary = false;
        for (di, dj) in [(-1isize, -1isize), (-1, 0), (0, -1), (0, 0)] {
            let (ci, cj) = (i as isize + di, j as isize + dj);
            let Some((other, mirrored)) = cell(ci, cj) else {
                continue;
            };
            if other.map(|o| o.key()) == Some(key) {
                inward += centroid(ci, cj, mirrored) - p;
            } else {
                boundary = true;
            }
        }
        let mut at = p - n * region.inset;
        if boundary && region.gap > 0.0 {
            if let Some(step) = gap_step(i, j, key, p, n) {
                return at + step * (region.gap / 2.0);
            }
            let tangent = inward - n * inward.dot(n);
            let tangent = if p.x.abs() < 1e-7 {
                DVec3::new(0.0, tangent.y, tangent.z)
            } else {
                tangent
            };
            if let Some(t) = tangent.try_normalize() {
                at += t * (region.gap / 2.0);
            }
        }
        at
    };
    let mut bodies: BTreeMap<Look, Body> = BTreeMap::new();
    let mut flanges: BTreeMap<Look, Body> = BTreeMap::new();
    let mut shades: BTreeMap<Look, Body> = BTreeMap::new();
    // One copy of each corner per region, shared by its cells.
    let mut index: BTreeMap<((Look, u16), usize), u32> = BTreeMap::new();
    for i in 0..s - 1 {
        for j in 0..r - 1 {
            let Some(here) = cells[i * (r - 1) + j] else {
                continue;
            };
            let key = here.key();
            let body = bodies.entry(here.look).or_default();
            let mut ids = [0u32; 4];
            let mut at = [DVec3::ZERO; 4];
            for (k, (ii, jj)) in [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
                .into_iter()
                .enumerate()
            {
                let p = moved(ii, jj, key, &here);
                at[k] = p;
                // Per-look bodies hold every panel of that look, so the
                // copy is keyed by its region, its index by its body.
                let id = *index.entry((key, ii * r + jj)).or_insert_with(|| {
                    let n = normals[ii * r + jj];
                    push(body, p, n, uv(p, n))
                });
                ids[k] = id;
            }
            let [a, b, c, d] = ids;
            let [pa, pb, pc, pd] = at;
            if (pb - pa).cross(pc - pa).length_squared() > 1e-16 {
                body.indices.extend([a, b, c]);
            }
            if (pc - pa).cross(pd - pa).length_squared() > 1e-16 {
                body.indices.extend([a, c, d]);
            }
            // A sunk region is walled round up to the surface, the walls
            // facing into its hollow.
            if (here.walled && here.inset > 0.003) || here.cavity > 0.0 {
                let edges = [
                    ((i, j), (i, j + 1), (i as isize - 1, j as isize)),
                    ((i, j + 1), (i + 1, j + 1), (i as isize, j as isize + 1)),
                    ((i + 1, j + 1), (i + 1, j), (i as isize + 1, j as isize)),
                    ((i + 1, j), (i, j), (i as isize, j as isize - 1)),
                ];
                for (from, to, across) in edges {
                    let Some((other, _)) = cell(across.0, across.1) else {
                        continue;
                    };
                    if other.map(|o| o.key()) == Some(key) {
                        continue;
                    }
                    let (p, q) = (
                        moved(from.0, from.1, key, &here),
                        moved(to.0, to.1, key, &here),
                    );
                    if (q - p).length_squared() < 1e-12 {
                        continue;
                    }
                    let (np, nq) = (normals[from.0 * r + from.1], normals[to.0 * r + to.1]);
                    // Up to the surface round a recess, or down into the
                    // hollow behind a lens.
                    let depth = if here.cavity > 0.0 {
                        -here.cavity
                    } else {
                        here.inset
                    };
                    let (pp, qq) = (p + np * depth, q + nq * depth);
                    let wall = flanges.entry(here.flange_look).or_default();
                    let into = -(q - p).cross(np).normalize_or_zero();
                    let base = wall.positions.len() as u32;
                    let order = if depth > 0.0 {
                        [q, p, pp, qq]
                    } else {
                        [p, q, qq, pp]
                    };
                    for v in order {
                        push(wall, v, into, uv(v, into));
                    }
                    wall.indices
                        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                }
            }
            // Its edges against another region fold in.
            if here.flange > 0.0 {
                let edges = [
                    ((i, j), (i, j + 1), (i as isize - 1, j as isize)),
                    ((i, j + 1), (i + 1, j + 1), (i as isize, j as isize + 1)),
                    ((i + 1, j + 1), (i + 1, j), (i as isize + 1, j as isize)),
                    ((i + 1, j), (i, j), (i as isize, j as isize - 1)),
                ];
                for (from, to, across) in edges {
                    let Some((other, _)) = cell(across.0, across.1) else {
                        continue;
                    };
                    if other.map(|o| o.key()) == Some(key) {
                        continue;
                    }
                    let (p, q) = (
                        moved(from.0, from.1, key, &here),
                        moved(to.0, to.1, key, &here),
                    );
                    if (q - p).length_squared() < 1e-12 {
                        continue;
                    }
                    let (np, nq) = (normals[from.0 * r + from.1], normals[to.0 * r + to.1]);
                    let (pp, qq) = (p - np * here.flange, q - nq * here.flange);
                    let flange = flanges.entry(here.flange_look).or_default();
                    // Facing out of the region, toward the gap.
                    let out = (q - p).cross(np).normalize_or_zero();
                    let base = flange.positions.len() as u32;
                    for v in [q, p, pp, qq] {
                        push(flange, v, out, uv(v, out));
                    }
                    flange
                        .indices
                        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                    // A floor under the gap, reaching under the
                    // neighbour, so the gap shows dark all the way down.
                    let reach = out * (here.gap + 0.003);
                    let base = flange.positions.len() as u32;
                    for (v, nv) in [(pp, np), (qq, nq), (qq + reach, nq), (pp + reach, np)] {
                        push(flange, v, nv, uv(v, nv));
                    }
                    flange
                        .indices
                        .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
                    // A strip of the panel's own paint along its edge, from
                    // the middle of the gap to LINE_REACH in, a hair over
                    // the surface: the panel line's map draws the line on
                    // it (dark in the gap, the edge rolling in) and its
                    // smaller copies fade it with distance, where the gap
                    // is thinner than a pixel and would break into dots.
                    if here.flange_look == Look::Seam
                        && let Some(line) = line_look(here.look)
                    {
                        let lift = 0.0012;
                        let strip = shades.entry(line).or_default();
                        let base = strip.positions.len() as u32;
                        let along = (q - p).length();
                        for (v, nv, uv) in [
                            (p + out * (here.gap / 2.0), np, [LINE_MIDDLE, 0.0]),
                            (q + out * (here.gap / 2.0), nq, [LINE_MIDDLE, along]),
                            (q - out * LINE_REACH, nq, [0.0, along]),
                            (p - out * LINE_REACH, np, [0.0, 0.0]),
                        ] {
                            push(strip, v + nv * lift, nv, uv);
                        }
                        strip
                            .indices
                            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                    }
                }
            }
        }
    }
    let mut mesh = Mesh::default();
    for (look, body) in bodies.into_iter().chain(flanges).chain(shades) {
        mesh.add(look, body);
    }
    mesh
}

/// Texture coordinates for a body surface, metres: projected along
/// whichever axis it faces most.
pub fn uv(p: DVec3, n: DVec3) -> [f64; 2] {
    let a = n.abs();
    if a.x >= a.y && a.x >= a.z {
        [p.z, p.y]
    } else if a.y >= a.z {
        [p.x, p.z]
    } else {
        [p.x, p.y]
    }
}

pub(crate) fn push(body: &mut Body, p: DVec3, n: DVec3, uv: [f64; 2]) -> u32 {
    let id = body.positions.len() as u32;
    body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
    body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
    body.uvs.push([uv[0] as f32, uv[1] as f32]);
    id
}

/// The height (or any value) of a smooth curve through `knots` (x
/// rising) at `x`: monotone between knots (Fritsch and Carlson), so it
/// never overshoots a knot, and level past the first and last.
pub fn curve(knots: &[(f64, f64)], x: f64) -> f64 {
    let n = knots.len();
    if n == 0 {
        return 0.0;
    }
    if x <= knots[0].0 {
        return knots[0].1;
    }
    if x >= knots[n - 1].0 {
        return knots[n - 1].1;
    }
    let slope = |k: usize| (knots[k + 1].1 - knots[k].1) / (knots[k + 1].0 - knots[k].0);
    let tangent = |k: usize| -> f64 {
        if k == 0 {
            return slope(0);
        }
        if k == n - 1 {
            return slope(n - 2);
        }
        let (a, b) = (slope(k - 1), slope(k));
        if a * b <= 0.0 {
            0.0
        } else {
            // The weighted harmonic mean keeps it monotone.
            let (ha, hb) = (knots[k].0 - knots[k - 1].0, knots[k + 1].0 - knots[k].0);
            let (w1, w2) = (2.0 * hb + ha, hb + 2.0 * ha);
            (w1 + w2) / (w1 / a + w2 / b)
        }
    };
    let k = knots.windows(2).position(|w| x < w[1].0).unwrap_or(n - 2);
    let (x0, y0) = knots[k];
    let (x1, y1) = knots[k + 1];
    let h = x1 - x0;
    let t = (x - x0) / h;
    let (m0, m1) = (tangent(k) * h, tangent(k + 1) * h);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * m0
        + (-2.0 * t3 + 3.0 * t2) * y1
        + (t3 - t2) * m1
}

/// 0 below `from`, 1 above `to`, smooth between.
pub fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far under the shell a lining's return starts, as a share of the
/// lining's depth.
const RETURN_LIP: f64 = 0.2;

/// A lining inside the skin, `depth` in from it and facing in: a cabin's
/// door cards, pillar trims and headliner, so the inside of every panel
/// is trimmed rather than open. `look(i, j)` says what lines the cell,
/// `None` for none (a window).
pub fn lining(grid: &Grid, depth: f64, look: impl Fn(usize, usize) -> Option<Look>) -> Mesh {
    let (s, r) = (grid.stations, grid.rows);
    let normals = normals(grid);
    let mut bodies: BTreeMap<Look, Body> = BTreeMap::new();
    let mut index: BTreeMap<(Look, usize), u32> = BTreeMap::new();
    for i in 0..s - 1 {
        for j in 0..r - 1 {
            let Some(look) = look(i, j) else {
                continue;
            };
            let body = bodies.entry(look).or_default();
            let mut ids = [0u32; 4];
            let mut at = [DVec3::ZERO; 4];
            for (k, (ii, jj)) in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                .into_iter()
                .enumerate()
            {
                let n = normals[ii * r + jj];
                let on = grid.at(ii, jj);
                let mut p = on - n * depth;
                // Where a twisted cell (a wheel arch starting) leans the
                // normal, still keep the lining in from the side.
                let keep_in = depth * 0.6 * n.x.abs();
                if p.x.abs() > on.x.abs() - keep_in {
                    p.x = on.x.signum() * (on.x.abs() - keep_in).max(0.0);
                }
                at[k] = p;
                ids[k] = *index
                    .entry((look, ii * r + jj))
                    .or_insert_with(|| push(body, p, -n, uv(p, n)));
            }
            let [a, b, c, d] = ids;
            let [pa, pb, pc, pd] = at;
            if (pb - pa).cross(pc - pa).length_squared() > 1e-16 {
                body.indices.extend([a, b, c]);
            }
            if (pc - pa).cross(pd - pa).length_squared() > 1e-16 {
                body.indices.extend([a, c, d]);
            }
        }
    }
    // Returns: where a lined cell meets an open one (a window), a strip
    // from just under the shell back to the lining, facing into the
    // opening, so the panel's edge reads as thick. It stops short of the
    // shell: where the lining simply ends behind a panel, a strip
    // reaching the shell's own surface met it edge on and showed through
    // the paint as a dotted line of single dark pixels.
    let lip = depth * RETURN_LIP;
    let lined = |i: usize, j: usize| i < s - 1 && j < r - 1 && look(i, j).is_some();
    for i in 0..s - 1 {
        for j in 0..r - 1 {
            let Some(look) = look(i, j) else {
                continue;
            };
            let middle = (grid.at(i, j) + grid.at(i + 1, j + 1)) / 2.0;
            let edges = [
                (j > 0 && !lined(i, j - 1), (i, j), (i + 1, j)),
                (
                    j + 1 < r - 1 && !lined(i, j + 1),
                    (i, j + 1),
                    (i + 1, j + 1),
                ),
                (i > 0 && !lined(i - 1, j), (i, j), (i, j + 1)),
                (
                    i + 1 < s - 1 && !lined(i + 1, j),
                    (i + 1, j),
                    (i + 1, j + 1),
                ),
            ];
            for (open, (ai, aj), (bi, bj)) in edges {
                if !open {
                    continue;
                }
                let body = bodies.entry(look).or_default();
                let (na, nb) = (normals[ai * r + aj], normals[bi * r + bj]);
                let (pa, pb) = (grid.at(ai, aj), grid.at(bi, bj));
                let quad = [
                    pa - na * lip,
                    pb - nb * lip,
                    pb - nb * depth,
                    pa - na * depth,
                ];
                let out = ((pa + pb) / 2.0 - middle).normalize_or_zero();
                let base = body.positions.len() as u32;
                for (k, p) in quad.iter().enumerate() {
                    push(body, *p, out, [k as f64 % 2.0 * 0.1, (k / 2) as f64 * 0.1]);
                }
                let facing = (quad[1] - quad[0]).cross(quad[2] - quad[0]).dot(out) > 0.0;
                if facing {
                    body.indices
                        .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                } else {
                    body.indices
                        .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
                }
            }
        }
    }
    let mut mesh = Mesh::default();
    for (look, body) in bodies {
        mesh.add(look, body);
    }
    mesh
}
