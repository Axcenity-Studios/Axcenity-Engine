//! A half wall's cap: a 3 cm board in the trim's look, its edges eased, on top of an inside wall
//! that stops short of the ceiling, a little proud of both its faces and
//! of a free end, as a pony wall or a kitchen's half wall is finished.
//! Where it meets another wall it stops at that wall's face, or, meeting
//! another half wall's end at a corner, one cap runs through the corner
//! and the other butts into it.

use super::fixture_shapes::{CM, Face, Piece, plate, rounded};
use super::*;
use glam::DQuat;

/// Units a wall's top must be under the plan's wall height to be capped.
const LOWER: f32 = 0.5;
/// Cm thick: a cap board; how round its top edges are eased, and its
/// corners seen from above (rounder than the ease, which runs inside them).
const CAP_CM: f32 = 3.0;
const EASED_CM: f32 = 0.5;
const CORNER_CM: f32 = 1.0;
/// Units a cap stands proud of each face and of a free end (2 cm).
const OUT: f32 = 0.06;

/// Whether the wall at `index` is a half wall that takes a cap: an inside
/// wall, level along its top, well under the plan's wall height.
pub(super) fn is_capped(plan: &Plan, layout: &Layout, index: usize) -> bool {
    let wall = &plan.walls[index];
    wall.rise.abs() < 1e-3
        && wall.length() > 0.1
        && wall.height < plan.settings.wall_height - LOWER
        && !foundation::is_outside(plan, layout, index)
}

/// The cap on the wall at `index`, if it's a half wall.
pub(super) fn cap_blocks(plan: &Plan, layout: &Layout, index: usize) -> Vec<Block> {
    if !is_capped(plan, layout, index) {
        return Vec::new();
    }
    let wall = &plan.walls[index];
    let d = wall.direction();
    // How far past the end at `p` the cap runs, `out` the way out of the
    // wall there: to the face of a full height wall it meets; through a
    // corner where it meets one other half wall's end (the first of the
    // two runs through, the other butts into its side); else to the edge
    // of the other half walls' caps. In line with a wall it meets at the
    // joint, and a free end runs past it.
    let reach = |p: Vec2, out: Vec2| {
        let mut full: Option<f32> = None;
        let mut capped = Vec::new();
        for k in hosts(plan, p, index) {
            let other = &plan.walls[k];
            let sin = out.perp_dot(other.direction()).abs();
            if sin < 0.3 {
                continue;
            }
            // From the other wall's middle line to its face, along this one.
            let face = other.thickness / 2.0 / sin;
            if is_capped(plan, layout, k) {
                // Butting into its cap at a slant, this one's square end
                // stands back so its nearer corner clears that cap's edge
                // (caps level with each other would show through each
                // other where they overlapped).
                let slant = out.dot(other.direction()).abs() / sin;
                let butt = face + OUT / sin + (wall.thickness / 2.0 + OUT) * slant;
                capped.push((k, face, sin, butt));
            } else {
                full = Some(full.map_or(face, |f: f32| f.max(face)));
            }
        }
        if let Some(face) = full {
            return -face;
        }
        match capped[..] {
            [] if hosts(plan, p, index).is_empty() => OUT,
            [] => 0.0,
            [(k, face, sin, butt)] => {
                let other = &plan.walls[k];
                let at_its_end = p.distance(other.start).min(p.distance(other.end)) < JOIN + 1e-3;
                if at_its_end && index < k {
                    face + OUT / sin
                } else {
                    -butt
                }
            }
            _ => capped
                .iter()
                .map(|&(.., butt)| -butt)
                .fold(f32::MAX, f32::min),
        }
    };
    let from = -reach(wall.start, -d);
    let to = wall.length() + reach(wall.end, d);
    if to - from < 0.05 {
        return Vec::new();
    }
    let face = Face {
        origin: wall.start,
        x: d,
        out: d.perp(),
    };
    let piece = Piece {
        face,
        u: (from + to) / 2.0,
        y: wall.height,
    };
    let width = wall.thickness + 2.0 * OUT;
    // A board lying on the top, its corners and top edges eased (a plate
    // is extruded up from its outline, which lies flat).
    let board = plate(
        rounded((to - from) / CM, width / CM, CORNER_CM),
        0.0,
        CAP_CM,
        EASED_CM,
    );
    let look = trim_look(&plan.settings, Material::Wood);
    board
        .and_then(|body| piece.solid("WallCap", body, DQuat::IDENTITY, &look))
        .into_iter()
        .collect()
}

/// The other walls the end `p` of wall `me` is on.
fn hosts(plan: &Plan, p: Vec2, me: usize) -> Vec<usize> {
    plan.walls
        .iter()
        .enumerate()
        .filter(|&(k, wall)| {
            let length = wall.length();
            if k == me || length < 1e-4 {
                return false;
            }
            let d = wall.direction();
            let along = (p - wall.start).dot(d).clamp(0.0, length);
            (wall.start + d * along).distance(p) < JOIN + 1e-3
        })
        .map(|(k, _)| k)
        .collect()
}
