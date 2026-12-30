//! Foundations (world building, building list item 7): under the plan's
//! outside walls, a stem wall as thick as the wall above it runs down
//! `FoundationDepth` below the floors, onto a footing a step wider on
//! both sides, in its own material (concrete). On a slope, or with the
//! house set above the ground, the house stands on it instead of
//! floating; on level ground it's out of sight below. Over terrain it
//! reaches further down when it must: its footing's underside is
//! `FoundationBelowGround` under the lowest ground under the footing
//! ([`Grade`]), so no corner stands over a gap.
//!
//! It follows the plan's outlines (the centre lines round the outside
//! walls) moved out and in by half of each wall's thickness (and the
//! step for the footing), so it's mitred round every corner, whatever
//! the angle, with nothing doubled where walls meet. Each outline edge's
//! piece is made by the wall along it. Only the ground floor has one: a
//! level above stands on the walls below.

use super::*;

/// Units the footing reaches out past the stem wall on each side.
const STEP: f32 = 0.6;
/// The footing's height, most of it.
const FOOTING: f32 = 1.0;

/// A plan's foundation.
#[derive(Clone, Debug, PartialEq)]
pub struct Foundation {
    /// Units below the floors' undersides it reaches, at least.
    pub depth: f32,
    /// Units its footing's underside goes below the lowest ground under
    /// the house, so no corner stands over a gap on a slope.
    pub below_ground: f32,
    pub material: Material,
    pub color: Color3,
}

/// The wall along the outline edge from `a` to `b`, if any.
pub(super) fn wall_along(plan: &Plan, a: Vec2, b: Vec2) -> Option<usize> {
    let middle = (a + b) / 2.0;
    plan.walls.iter().position(|wall| {
        let d = wall.direction();
        let along = (middle - wall.start).dot(d);
        along > -0.01
            && along < wall.length() + 0.01
            && (middle - wall.start).perp_dot(d).abs() < 0.01
    })
}

/// Whether the wall at `index` is an outside wall: along one of the
/// plan's outlines.
pub(super) fn is_outside(plan: &Plan, layout: &Layout, index: usize) -> bool {
    layout.outlines(plan).iter().any(|outline| {
        let n = outline.len();
        (0..n).any(|i| wall_along(plan, outline[i], outline[(i + 1) % n]) == Some(index))
    })
}

/// `outline` (anticlockwise) with each edge moved out by `by(i)` (in for
/// a negative one), mitred at the corners.
fn moved(outline: &[Vec2], by: impl Fn(usize) -> f32) -> Vec<Vec2> {
    let n = outline.len();
    // Anticlockwise, the inside is each edge's left: out is its right.
    let normal = |i: usize| {
        (outline[(i + 1) % n] - outline[i])
            .normalize_or_zero()
            .perp()
    };
    (0..n)
        .map(|k| {
            let before = (k + n - 1) % n;
            outline[k] - roofs::velocity((normal(before), by(before)), (normal(k), by(k)))
        })
        .collect()
}

/// Where the footing's underside is under `outline`, below the floors'
/// undersides at `top`: `depth` below them, or further down to
/// `below_ground` under the lowest ground under the footing.
fn bottom(plan: &Plan, foundation: &Foundation, outline: &[Vec2], top: f32) -> f32 {
    let deepest = top - foundation.depth;
    let footing = moved(outline, |_| plan.settings.wall_thickness / 2.0 + STEP);
    plan.grade
        .as_ref()
        .and_then(|grade| grade.lowest_under(&footing))
        .map_or(deepest, |lowest| {
            deepest.min(lowest - foundation.below_ground)
        })
}

/// The foundation under the wall at `index`: its pieces under each
/// outline edge along it.
pub(super) fn foundation_blocks(plan: &Plan, layout: &Layout, index: usize) -> Vec<Block> {
    let Some(foundation) = &plan.settings.foundation else {
        return Vec::new();
    };
    let look = part(foundation.material, foundation.color, 0.0);
    let top = -plan.settings.floor_thickness;
    let mut out = Vec::new();
    for outline in layout.outlines(plan) {
        let n = outline.len();
        if n < 3 {
            continue;
        }
        let bottom = bottom(plan, foundation, &outline, top);
        let footing = FOOTING.min((top - bottom) / 2.0);
        let walls: Vec<Option<usize>> = (0..n)
            .map(|i| wall_along(plan, outline[i], outline[(i + 1) % n]))
            .collect();
        let half = |i: usize| {
            walls[i].map_or(plan.settings.wall_thickness, |w| plan.walls[w].thickness) / 2.0
        };
        for (step, name, (low, high)) in [
            (0.0, "Foundation", (bottom + footing, top)),
            (STEP, "Footing", (bottom, bottom + footing)),
        ] {
            let outer = moved(&outline, |i| half(i) + step);
            let inner = moved(&outline, |i| -(half(i) + step));
            for i in (0..n).filter(|&i| walls[i] == Some(index)) {
                let j = (i + 1) % n;
                // Anticlockwise: in along the inside, back along the out.
                let quad = [inner[i], inner[j], outer[j], outer[i]];
                let quad = if area(&quad) < 0.0 {
                    [quad[3], quad[2], quad[1], quad[0]]
                } else {
                    quad
                };
                out.extend(band_blocks(name, quad, (low, high - low), &look));
            }
        }
    }
    out
}

/// The band `quad` (along one edge and back along the other, the two
/// parallel), from `low` up `height`: one box where both edges run, and
/// wedges over each mitred end. Cut into two long thin triangles instead,
/// each triangle's wedges were boxes that, seen from above, reached far
/// past the band, and the lawn (which keeps off a part's box) stopped a
/// unit short of the wall.
fn band_blocks(
    name: &'static str,
    [a, b, c, d]: [Vec2; 4],
    (low, height): (f32, f32),
    look: &Look,
) -> Vec<Block> {
    let whole = || slab_blocks(name, &[a, b, c, d], low, height, false, look);
    let u = (b - a).normalize_or_zero();
    if u == Vec2::ZERO || (c - d).normalize_or_zero().dot(u) < 0.999 {
        return whole();
    }
    let along = |p: Vec2| (p - a).dot(u);
    // Where both edges run: `a` to `b` on one, `d` to `c` on the other.
    let (from, to) = (along(d).max(0.0), along(b).min(along(c)));
    if to - from < 0.05 {
        return whole();
    }
    let one = |t: f32| a + u * t;
    let other = |t: f32| d + u * (t - along(d));
    let mut out = slab_blocks(
        name,
        &[one(from), one(to), other(to), other(from)],
        low,
        height,
        true,
        look,
    );
    for end in [[a, one(from), other(from), d], [one(to), b, c, other(to)]] {
        let mut corners: Vec<Vec2> = Vec::new();
        for p in end {
            if corners.last().is_none_or(|q| q.distance(p) > 1e-3) {
                corners.push(p);
            }
        }
        if corners.len() > 3 && corners[0].distance(corners[corners.len() - 1]) <= 1e-3 {
            corners.pop();
        }
        if corners.len() >= 3 && area(&corners).abs() > 1e-4 {
            out.extend(slab_blocks(name, &corners, low, height, false, look));
        }
    }
    out
}
