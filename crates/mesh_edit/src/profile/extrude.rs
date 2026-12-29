//! Pushing a sketch's regions off its plane (sketch modeling, stages 1
//! and 4): a closed solid with a cap at each end and walls round every
//! side, its walls leaning in by a taper, the edges where a cap meets
//! the walls rounded (a fillet) or cut off flat (a chamfer), and the
//! solid hollowed to a wall thickness with one or both ends left open (a
//! shell).
//!
//! The plane's X is the solid's X and the plane's Y is its Z; the solid
//! rises along Y.

use glam::{DVec2, DVec3};

use super::{Body, SAME, SMOOTH_DEGREES, arc_steps, convex_pieces};

/// The most straight steps a rounded edge is cut into.
const MOST_ROUND_STEPS: usize = 16;
/// The most convex pieces a shell's walls collide as.
const MOST_WALL_PIECES: usize = 256;

/// How the edges where a cap meets the walls are finished.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Edge {
    #[default]
    Sharp,
    /// Rounded by a quarter circle of this radius (a fillet).
    Fillet(f64),
    /// Cut off flat this far along both the cap and the wall (a
    /// chamfer).
    Chamfer(f64),
}

impl Edge {
    /// How far in from the edge the finish reaches (0 for a sharp edge
    /// or a size that isn't a number above 0).
    fn size(self) -> f64 {
        match self {
            Edge::Sharp => 0.0,
            Edge::Fillet(size) | Edge::Chamfer(size) => {
                if size.is_finite() && size > SAME {
                    size
                } else {
                    0.0
                }
            }
        }
    }
}

/// Which ends of a [`Shell`] are left open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Open {
    /// A box or cup: open at the top.
    #[default]
    Top,
    /// Open at the bottom, as a cover or a lampshade.
    Bottom,
    /// Open at both ends: a tube or a frame.
    Both,
}

/// A solid hollowed out to walls `thickness` thick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub thickness: f64,
    pub open: Open,
}

/// How an [`extrude`] pushes its regions off the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extrusion {
    /// Heights its bottom and top are at, in units off the plane.
    pub bottom: f64,
    pub top: f64,
    /// Degrees its sides lean in going away from the plane (out when
    /// negative): the plane's own outline is the true one.
    pub taper: f64,
    /// Units one copy of a texture covers.
    pub tile: f64,
    /// How the edges round its bottom and top caps are finished. An open
    /// end of a shell stays sharp.
    pub bottom_edge: Edge,
    pub top_edge: Edge,
    /// Hollowed out, or solid all through when `None`.
    pub shell: Option<Shell>,
}

impl Default for Extrusion {
    fn default() -> Self {
        Self {
            bottom: 0.0,
            top: 1.0,
            taper: 0.0,
            tile: 8.0,
            bottom_edge: Edge::Sharp,
            top_edge: Edge::Sharp,
            shell: None,
        }
    }
}

/// The solid `sides` (from [`super::arrange`]) make pushed up as
/// `extrusion` says: a cap at its bottom and top, walls round every
/// side, holes through it, its edges finished and hollowed as it says.
/// An error says why it can't be made (nothing to push, no height, a
/// taper so steep the shape turns inside out, edges or walls too big for
/// the shape).
pub fn extrude(sides: &[Vec<DVec2>], extrusion: &Extrusion) -> Result<Body, String> {
    let sides: Vec<&Vec<DVec2>> = sides.iter().filter(|s| s.len() >= 3).collect();
    if sides.is_empty() {
        return Err("it has no closed shape to extrude".to_owned());
    }
    let (bottom, top) = if extrusion.bottom <= extrusion.top {
        (extrusion.bottom, extrusion.top)
    } else {
        (extrusion.top, extrusion.bottom)
    };
    let height = top - bottom;
    if !height.is_finite() || height <= SAME {
        return Err("its distance is 0".to_owned());
    }
    let slope = extrusion.taper.to_radians().tan();
    if !slope.is_finite() || extrusion.taper.abs() >= 89.0 {
        return Err("its taper is too steep".to_owned());
    }

    // The shell, if any: how thick, and which ends are open.
    let shell = extrusion
        .shell
        .filter(|s| s.thickness.is_finite() && s.thickness > SAME);
    let thickness = shell.map_or(0.0, |s| s.thickness);
    let (open_bottom, open_top) = match shell.map(|s| s.open) {
        None => (false, false),
        Some(Open::Top) => (false, true),
        Some(Open::Bottom) => (true, false),
        Some(Open::Both) => (true, true),
    };
    let closed_ends = [open_bottom, open_top]
        .iter()
        .filter(|open| !**open)
        .count();
    if shell.is_some() && thickness * closed_ends as f64 >= height - SAME {
        return Err(format!(
            "its wall thickness of {thickness} leaves no room inside it"
        ));
    }

    // The edge finishes: sharp at an open end, and together no taller
    // than the solid.
    let bottom_edge = if open_bottom {
        Edge::Sharp
    } else {
        extrusion.bottom_edge
    };
    let top_edge = if open_top {
        Edge::Sharp
    } else {
        extrusion.top_edge
    };
    let (low_size, high_size) = (bottom_edge.size(), top_edge.size());
    if low_size + high_size > height + SAME {
        return Err(format!(
            "its rounded or bevelled edges ({}) are taller than it is ({height})",
            low_size.max(high_size)
        ));
    }
    if shell.is_some() && low_size.max(high_size) > 2.0 * thickness + SAME {
        return Err(format!(
            "its rounded or bevelled edges ({}) are more than twice its wall thickness \
             ({thickness}), so they'd break through",
            low_size.max(high_size)
        ));
    }

    // The outside's levels, bottom to top: each a height and how much
    // further in than the taper alone the sides are there.
    let mut levels = finish(bottom_edge, bottom, 1.0);
    if slope != 0.0 && bottom + low_size < -SAME && top - high_size > SAME {
        levels.push((0.0, 0.0));
    }
    let mut upper = finish(top_edge, top, -1.0);
    upper.reverse();
    levels.extend(upper);
    levels.dedup_by(|b, a| (b.0 - a.0).abs() <= SAME);
    let heights: Vec<f64> = levels.iter().map(|l| l.0).collect();
    let mut rings: Vec<Vec<Vec<DVec2>>> = Vec::new();
    for &(h, extra) in &levels {
        let mut at = Vec::new();
        for side in &sides {
            let moved = offset(side, h.abs() * slope + extra);
            if !same_way(side, &moved) {
                return Err(if extra > 0.0 {
                    format!(
                        "its rounded or bevelled edges of {} are too big for its shape",
                        low_size.max(high_size)
                    )
                } else {
                    format!(
                        "its taper of {}° turns the shape inside out {} units from the sketch",
                        extrusion.taper,
                        h.abs()
                    )
                });
            }
            at.push(moved);
        }
        rings.push(at);
    }

    // The inside of a shell: its sides moved in by the wall's thickness
    // (outlines shrunk, holes grown), from its floor to its ceiling.
    let inner_bottom = if open_bottom {
        bottom
    } else {
        bottom + thickness
    };
    let inner_top = if open_top { top } else { top - thickness };
    let mut inner_heights = vec![inner_bottom];
    if slope != 0.0 && inner_bottom < -SAME && inner_top > SAME {
        inner_heights.push(0.0);
    }
    inner_heights.push(inner_top);
    let mut inner: Vec<Vec<Vec<DVec2>>> = Vec::new();
    if shell.is_some() {
        for &h in &inner_heights {
            let mut at = Vec::new();
            for side in &sides {
                let moved = offset(side, h.abs() * slope + thickness);
                if !same_way(side, &moved) {
                    return Err(format!(
                        "its wall thickness of {thickness} is too much for its shape"
                    ));
                }
                at.push(moved);
            }
            inner.push(at);
        }
    }

    // The regions filled on the plane. Each level's points line up with
    // the sides' own, so these triangles serve the walls, the collision
    // pieces and any cap whose sides weren't moved; a cap whose sides were
    // (a rounded or bevelled edge, a taper, a shell's inside) is filled
    // again, as moving a hole out and an outline in can turn these over.
    let flat: Vec<DVec2> = sides.iter().flat_map(|s| s.iter().copied()).collect();
    let mut loops = Vec::new();
    let mut first = 0u32;
    for side in &sides {
        loops.push((first..first + side.len() as u32).collect::<Vec<u32>>());
        first += side.len() as u32;
    }
    let triangles = crate::fill::fill(&flat, loops);
    if triangles.is_empty() {
        return Err("its shapes can't be filled (do they cross?)".to_owned());
    }

    let tile = if extrusion.tile.is_finite() && extrusion.tile > 0.0 {
        extrusion.tile
    } else {
        8.0
    };
    let mut body = Body::default();
    let last = levels.len() - 1;
    let down = DVec3::NEG_Y;
    // The caps: whole at a closed end, a rim round the opening at an
    // open one.
    for (ring, open, facing) in [(0, open_bottom, -1.0), (last, open_top, 1.0)] {
        if open {
            let k = if facing < 0.0 { 0 } else { inner.len() - 1 };
            rim(
                &mut body,
                &rings[ring],
                &inner[k],
                heights[ring],
                facing,
                tile,
            )?;
        } else {
            cap(
                &mut body,
                &rings[ring],
                &triangles,
                heights[ring],
                facing,
                tile,
            );
        }
    }
    // A shell's floor and ceiling, facing into it.
    if shell.is_some() {
        if !open_bottom {
            cap(&mut body, &inner[0], &triangles, inner_bottom, 1.0, tile);
        }
        if !open_top {
            let k = inner.len() - 1;
            cap(&mut body, &inner[k], &triangles, inner_top, -1.0, tile);
        }
    }

    // The walls: round every side outside, and round every side of the
    // hollow inside (run backwards, so they face into it).
    for s in 0..sides.len() {
        let outside: Vec<Vec<DVec2>> = rings.iter().map(|at| at[s].clone()).collect();
        wall(
            &mut body,
            &outside,
            &heights,
            [Some(down), Some(DVec3::Y)],
            tile,
        );
        if shell.is_some() {
            let inside: Vec<Vec<DVec2>> = inner
                .iter()
                .map(|at| at[s].iter().rev().copied().collect())
                .collect();
            wall(&mut body, &inside, &inner_heights, [None, None], tile);
        }
    }

    // Convex pieces: the region's convex polygons pushed through the
    // heights; for a shell, its closed ends' slabs and a piece per few
    // stretches of each wall.
    let pieces = convex_pieces(&flat, &triangles);
    let at3 = |p: DVec2, h: f64| [p.x as f32, h as f32, p.y as f32];
    let slab = |body: &mut Body, rings: &[(&Vec<Vec<DVec2>>, f64)]| {
        for piece in &pieces {
            let mut corners = Vec::new();
            for &(ring, h) in rings {
                let points: Vec<DVec2> = ring.iter().flat_map(|s| s.iter().copied()).collect();
                corners.extend(piece.iter().map(|&k| at3(points[k as usize], h)));
            }
            body.pieces.push(corners);
        }
    };
    if shell.is_none() {
        let all: Vec<(&Vec<Vec<DVec2>>, f64)> = rings.iter().zip(heights.iter().copied()).collect();
        slab(&mut body, &all);
        return Ok(body);
    }
    let plain = |h: f64| -> Vec<Vec<DVec2>> {
        sides
            .iter()
            .map(|side| offset(side, h.abs() * slope))
            .collect()
    };
    if !open_bottom {
        let floor = plain(inner_bottom);
        let mut slab_rings: Vec<(&Vec<Vec<DVec2>>, f64)> = rings
            .iter()
            .zip(heights.iter().copied())
            .filter(|(_, h)| *h < inner_bottom - SAME)
            .collect();
        slab_rings.push((&floor, inner_bottom));
        slab(&mut body, &slab_rings);
    }
    if !open_top {
        let ceiling = plain(inner_top);
        let mut slab_rings: Vec<(&Vec<Vec<DVec2>>, f64)> = rings
            .iter()
            .zip(heights.iter().copied())
            .filter(|(_, h)| *h > inner_top + SAME)
            .collect();
        slab_rings.push((&ceiling, inner_top));
        slab(&mut body, &slab_rings);
    }
    let outer: Vec<Vec<Vec<DVec2>>> = inner_heights.iter().map(|&h| plain(h)).collect();
    let group = flat.len().div_ceil(MOST_WALL_PIECES).max(1);
    for s in 0..sides.len() {
        let n = sides[s].len();
        let mut i = 0;
        while i < n {
            let mut corners = Vec::new();
            for k in i..=(i + group).min(n) {
                for (level, &h) in inner_heights.iter().enumerate() {
                    corners.push(at3(outer[level][s][k % n], h));
                    corners.push(at3(inner[level][s][k % n], h));
                }
            }
            body.pieces.push(corners);
            i += group;
        }
    }
    Ok(body)
}

/// The levels an edge finish at `end` makes, from the end in (`toward`
/// is +1 up from a bottom, -1 down from a top): each a height and how
/// far in the sides are moved there.
fn finish(edge: Edge, end: f64, toward: f64) -> Vec<(f64, f64)> {
    let size = edge.size();
    if size == 0.0 {
        return vec![(end, 0.0)];
    }
    match edge {
        Edge::Chamfer(_) => vec![(end, size), (end + toward * size, 0.0)],
        _ => {
            // A quarter circle round the point `size` in and `size` along.
            let steps = arc_steps(size, std::f64::consts::FRAC_PI_2).clamp(2, MOST_ROUND_STEPS);
            (0..=steps)
                .map(|k| {
                    let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
                    (
                        end + toward * size * (1.0 - a.cos()),
                        size * (1.0 - a.sin()),
                    )
                })
                .collect()
        }
    }
}

/// A cap over `rings` (every side at one height) at height `h`, facing
/// up (`facing` 1) or down (-1): its triangles `triangles` (those of the
/// sides on the plane) where they still lie the way they did there, else
/// `rings` filled again.
fn cap(
    body: &mut Body,
    rings: &[Vec<DVec2>],
    triangles: &[[u32; 3]],
    h: f64,
    facing: f64,
    tile: f64,
) {
    let points: Vec<DVec2> = rings.iter().flatten().copied().collect();
    let turn = |&[a, b, c]: &[u32; 3]| {
        let [a, b, c] = [a, b, c].map(|k| points[k as usize]);
        (b - a).perp_dot(c - a)
    };
    // The plane's triangles all turn one way (anticlockwise).
    let refilled;
    let triangles = if triangles.iter().all(|t| turn(t) > 0.0) {
        triangles
    } else {
        let mut loops = Vec::new();
        let mut first = 0u32;
        for side in rings {
            loops.push((first..first + side.len() as u32).collect::<Vec<u32>>());
            first += side.len() as u32;
        }
        refilled = crate::fill::fill(&points, loops);
        if refilled.is_empty() {
            triangles
        } else {
            &refilled
        }
    };
    let base = body.positions.len() as u32;
    for p in &points {
        body.push(
            DVec3::new(p.x, h, p.y),
            DVec3::new(0.0, facing, 0.0),
            // As a Part's top and bottom (`crate::BLOCK_FACES`): unmirrored
            // from outside.
            DVec2::new(p.x, p.y * facing) / tile,
        );
    }
    for &[a, b, c] in triangles {
        // Anticlockwise on the plane faces down (-Y): the plane's Y is
        // the solid's Z.
        if facing < 0.0 {
            body.indices.extend([base + a, base + b, base + c]);
        } else {
            body.indices.extend([base + a, base + c, base + b]);
        }
    }
}

/// The rim round a shell's open end: the region between the outside's
/// sides (`outer`) and the inside's (`inner`), at height `h`.
fn rim(
    body: &mut Body,
    outer: &[Vec<DVec2>],
    inner: &[Vec<DVec2>],
    h: f64,
    facing: f64,
    tile: f64,
) -> Result<(), String> {
    let mut points: Vec<DVec2> = outer.iter().flatten().copied().collect();
    let mut loops = Vec::new();
    let mut first = 0u32;
    for side in outer {
        loops.push((first..first + side.len() as u32).collect::<Vec<u32>>());
        first += side.len() as u32;
    }
    // The inside runs the other way round: the opening is a hole in the
    // rim (and a hole's grown side an island in it).
    for side in inner {
        points.extend(side.iter().rev().copied());
        loops.push((first..first + side.len() as u32).collect());
        first += side.len() as u32;
    }
    let triangles = crate::fill::fill(&points, loops);
    if triangles.is_empty() {
        return Err("its open end can't be filled (is the wall too thick?)".to_owned());
    }
    cap(body, &[points], &triangles, h, facing, tile);
    Ok(())
}

/// The wall round one side, band by band between `heights`: `rings[l]`
/// is the side at `heights[l]`, the solid on its left. Each stretch of
/// each band is a quad, shaded smoothly across corners that hardly turn
/// and between bands (or into the caps `ends`, bottom and top) that
/// hardly bend: round a fillet, but not where a chamfer meets the wall.
fn wall(
    body: &mut Body,
    rings: &[Vec<DVec2>],
    heights: &[f64],
    ends: [Option<DVec3>; 2],
    tile: f64,
) {
    let n = rings[0].len();
    let bands = heights.len() - 1;
    let gentle = SMOOTH_DEGREES.to_radians().cos();
    let at3 = |p: DVec2, h: f64| DVec3::new(p.x, h, p.y);
    let corner = |level: usize, i: usize| at3(rings[level][i % n], heights[level]);
    let side = &rings[0];
    let smooth: Vec<bool> = (0..n)
        .map(|i| {
            let into = side[i] - side[(i + n - 1) % n];
            let out = side[(i + 1) % n] - side[i];
            into.angle_to(out).abs().to_degrees() < SMOOTH_DEGREES
        })
        .collect();
    let mut along = vec![0.0; n + 1];
    for i in 0..n {
        along[i + 1] = along[i] + side[i].distance(side[(i + 1) % n]);
    }
    // Up the wall at each point: the first height, then the slant
    // distance climbed, so a rounded edge's texture isn't squashed.
    let mut up: Vec<Vec<f64>> = vec![vec![heights[0]; n]];
    for level in 1..heights.len() {
        let below = &up[level - 1];
        let climbed = (0..n)
            .map(|i| below[i] + corner(level - 1, i).distance(corner(level, i)))
            .collect();
        up.push(climbed);
    }
    // Each band's stretches' outward normals.
    let face: Vec<Vec<DVec3>> = (0..bands)
        .map(|band| {
            (0..n)
                .map(|i| {
                    let (a, b, c) = (corner(band, i), corner(band, i + 1), corner(band + 1, i));
                    let normal = (c - a).cross(b - a).normalize_or_zero();
                    let edge = side[(i + 1) % n] - side[i];
                    let outward = DVec3::new(edge.y, 0.0, -edge.x);
                    if normal.dot(outward) < 0.0 {
                        -normal
                    } else {
                        normal
                    }
                })
                .collect()
        })
        .collect();
    // Round the corner at point `i` for the stretch `stretch` of `band`.
    let across = |band: usize, i: usize, stretch: usize| {
        let i = i % n;
        if smooth[i] {
            (face[band][(i + n - 1) % n] + face[band][i]).normalize_or_zero()
        } else {
            face[band][stretch]
        }
    };
    // The normal at `level`, point `i`, for the stretch `stretch` of
    // `band` (whose bottom or top `level` is).
    let normal = |band: usize, level: usize, i: usize, stretch: usize| {
        let own = face[band][stretch];
        let mut sum = across(band, i, stretch);
        let other = if level == band {
            band.checked_sub(1)
        } else {
            Some(band + 1).filter(|&b| b < bands)
        };
        if let Some(other) = other
            && face[other][stretch].dot(own) > gentle
        {
            sum += across(other, i, stretch);
        }
        let end = if level == 0 {
            ends[0]
        } else if level == bands {
            ends[1]
        } else {
            None
        };
        if let Some(end) = end
            && end.dot(own) > gentle
        {
            sum += end;
        }
        sum.normalize_or_zero()
    };
    for band in 0..bands {
        for i in 0..n {
            let j = (i + 1) % n;
            let base = body.positions.len() as u32;
            // A picture's U runs right and V down, as on a Part's sides
            // (`crate::BLOCK_FACES`): the sides go round to the left
            // seen from outside, and up.
            let (u0, u1) = (-along[i] / tile, -along[i + 1] / tile);
            body.push(
                corner(band, i),
                normal(band, band, i, i),
                DVec2::new(u0, -up[band][i] / tile),
            );
            body.push(
                corner(band, i + 1),
                normal(band, band, i + 1, i),
                DVec2::new(u1, -up[band][j] / tile),
            );
            body.push(
                corner(band + 1, i + 1),
                normal(band, band + 1, i + 1, i),
                DVec2::new(u1, -up[band + 1][j] / tile),
            );
            body.push(
                corner(band + 1, i),
                normal(band, band + 1, i, i),
                DVec2::new(u0, -up[band + 1][i] / tile),
            );
            body.indices
                .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
}

/// `side` with every point moved `by` units to its left (into the solid
/// for an arranged side), its corners mitred.
fn offset(side: &[DVec2], by: f64) -> Vec<DVec2> {
    if by == 0.0 {
        return side.to_vec();
    }
    let n = side.len();
    (0..n)
        .map(|i| {
            let into = (side[i] - side[(i + n - 1) % n]).normalize_or_zero();
            let out = (side[(i + 1) % n] - side[i]).normalize_or_zero();
            let (a, b) = (into.perp(), out.perp());
            let miter = (a + b).normalize_or_zero();
            let cos = miter.dot(a).max(0.25);
            side[i] + miter * (by / cos)
        })
        .collect()
}

/// True when every stretch of `moved` still runs the way `side`'s does.
fn same_way(side: &[DVec2], moved: &[DVec2]) -> bool {
    let n = side.len();
    (0..n).all(|i| {
        let j = (i + 1) % n;
        (side[j] - side[i]).dot(moved[j] - moved[i]) > 0.0
    })
}
