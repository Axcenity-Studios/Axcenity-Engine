//! Gable ends (building realism item 5): the wall a gable or shed roof
//! raises over its walls' tops, in the outside finish of the wall under
//! it.
//!
//! A gable is drawn in that wall's outside finish (its PlanWall finish,
//! else the plan's Cladding: `cladding::outside_layer`), so brick, siding
//! or stone goes on up to the rake instead of stopping at the eaves under
//! a plain triangle; with neither it's the wall itself.
//!
//! Where a gable's finish meets the wall's at the walls' top, a belly band
//! (a painted trim board under a little drip cap) runs across the gable's
//! foot, covering the joint, as on a sided house.

use super::cladding::{outside_layer, outside_look, outside_reach};
use super::*;
use crate::building::shrink;

/// A belly band's board: how tall it stands (centred on the walls' top)
/// and how far out of the finish's face: 21 cm by 3 cm.
const BAND: (f32, f32) = (0.6, 0.08);
/// The drip cap along its top: how tall, and how far it reaches past the
/// board's face so rain drips clear of it.
const BAND_CAP: (f32, f32) = (0.05, 0.04);
/// How far a corner board stands out of the wall's own face
/// (`cladding::corner_boards`: the skin's 0.01 and the board's 0.1).
const CORNER_BOARD_OUT: f32 = 0.11;

/// How the gable end (or a shed roof's side wall) over the outline edge
/// `a`-`b` (along the walls' middles) looks.
pub(super) fn gable_look(plan: &Plan, (a, b): (Vec2, Vec2)) -> Look {
    let layer = match wall_under(plan, (a + b) / 2.0) {
        Some(index) => outside_layer(plan, index),
        None => plan.settings.cladding.clone(),
    };
    match layer {
        Some(layer) => outside_look(&layer),
        None => plan.wall_look(),
    }
}

/// The outside finish of the gable end over the outline edge `a`-`b`,
/// as the wall under it is finished: its skin's look, the finish's
/// relief (bricks, siding courses) and how far the skin stands out of the
/// wall's face. None where the wall has no outside layer (a bare wall).
pub(super) fn gable_finish(
    plan: &Plan,
    (a, b): (Vec2, Vec2),
) -> Option<(Look, Option<super::wall_sides::Relief>, f32)> {
    let index = wall_under(plan, (a + b) / 2.0);
    let layer = match index {
        Some(index) => outside_layer(plan, index),
        None => plan.settings.cladding.clone(),
    }?;
    let relief = index
        .and_then(|index| super::wall_sides::outside_finish(plan, index))
        .and_then(|side| side.finish.relief());
    let proud = match index {
        Some(index) => outside_reach(plan, index) - relief.map_or(0.0, |r| r.out()),
        None => 0.01,
    };
    Some((outside_look(&layer), relief, proud))
}

/// How the inside face of the gable end over the outline edge `a`-`b`
/// looks, `inward` (unit, on the plan) pointing into the building: as the
/// wall under it looks from the room inside (`wall_sides::inside_finish`),
/// else in that room's WallPaint, else the wall itself.
pub(super) fn gable_inside_look(plan: &Plan, (a, b): (Vec2, Vec2), inward: Vec2) -> Look {
    let middle = (a + b) / 2.0;
    let inside = middle + inward * (plan.settings.wall_thickness / 2.0 + 0.1);
    let spaces = Layout::of(plan).spaces(plan);
    let room = smallest_round(&spaces, inside)
        .and_then(|space| super::wall_sides::room_in(plan, &spaces, space));
    let finish = wall_under(plan, middle)
        .and_then(|index| super::wall_sides::inside_finish(plan, index, room));
    if let Some(side) = finish {
        let layer = side.layer();
        return part(layer.material, layer.color, 0.0).with_variant(layer.variant.as_deref());
    }
    let mut look = plan.wall_look();
    if let (Some(paint), Look::Part { color, .. }) = (room.and_then(|r| r.paint), &mut look) {
        *color = paint;
    }
    look
}

/// The wall whose middle line passes through `middle`.
/// How far the outside of the wall whose middle line passes `middle`
/// stands out of its outer face (`cladding::outside_reach`), 0 where no
/// wall does.
pub(super) fn reach_under(plan: &Plan, middle: Vec2) -> f32 {
    wall_under(plan, middle).map_or(0.0, |index| outside_reach(plan, index))
}

fn wall_under(plan: &Plan, middle: Vec2) -> Option<usize> {
    plan.walls.iter().position(|wall| {
        let d = wall.direction();
        let along = (middle - wall.start).dot(d);
        along > -JOIN
            && along < wall.length() + JOIN
            && (middle - wall.start).perp_dot(d).abs() < JOIN
    })
}

/// Belly bands across the foot of each gable end (and a shed roof's
/// filled-up walls) over `outline` (along the walls' middles), at `top`,
/// the walls' top: a board in the plan's trim colour standing off the
/// wall by its finish's furthest relief (`cladding::outside_reach`), so it
/// lies on the bricks' or courses' faces, under a drip cap. Only where the
/// wall under the gable has an outside finish or cladding, whose joint with
/// the gable's it covers; none with `BellyBand` off.
pub(super) fn belly_bands(plan: &Plan, outline: &[Vec2], roof: &Roof, top: f32) -> Vec<Block> {
    if !roof.belly_band || outline.len() < 3 {
        return Vec::new();
    }
    let half = plan.settings.wall_thickness / 2.0;
    let edges = gable_edges(outline, roof, half);
    let n = outline.len();
    let sign = outline
        .iter()
        .enumerate()
        .map(|(i, p)| p.perp_dot(outline[(i + 1) % n]))
        .sum::<f32>()
        .signum();
    let outer = shrink(outline, -half);
    let direction = |i: usize| (outline[(i + 1) % n] - outline[i]).normalize_or_zero();
    // How far past an outer corner a band runs, `other` the edge beyond it
    // and `turn` how the outline turns there: at an outside corner flush
    // with that wall's corner board (or finish), at an inside one short of
    // that wall's finish.
    let wall_at = |i: usize| wall_under(plan, (outline[i] + outline[(i + 1) % n]) / 2.0);
    let past = |other: usize, turn: f32| {
        let Some(wall) = wall_at(other) else {
            return 0.0;
        };
        let reach = outside_reach(plan, wall);
        let boards = wall_sides::outside_finish(plan, wall)
            .and_then(|side| side.finish.relief())
            .is_some_and(|relief| relief.wants_corner_boards());
        if turn * sign > 0.0 {
            if boards {
                CORNER_BOARD_OUT.max(reach)
            } else {
                reach
            }
        } else {
            -reach
        }
    };
    let look = part(Material::Wood, plan.settings.trim_color, 0.0);
    let (tall, thick) = BAND;
    let (cap_tall, cap_over) = BAND_CAP;
    let mut out = Vec::new();
    for i in edges {
        let Some(wall) = wall_at(i) else { continue };
        if outside_layer(plan, wall).is_none() {
            continue;
        }
        let (prev, next) = ((i + n - 1) % n, (i + 1) % n);
        let d = direction(i);
        let outward = -d.perp() * sign;
        let start = past(prev, direction(prev).perp_dot(d));
        let end = past(next, d.perp_dot(direction(next)));
        let (a, b) = (outer[i] - d * start, outer[next] + d * end);
        let length = (b - a).dot(d);
        if length < 0.1 {
            continue;
        }
        let off = outside_reach(plan, wall);
        let middle = (a + b) / 2.0;
        let mut piece = |name, (low, high): (f32, f32), (from, to): (f32, f32), length: f32| {
            let at = middle + outward * ((from + to) / 2.0);
            out.push(Block {
                name,
                center: Vec3::new(at.x, (low + high) / 2.0, at.y),
                rotation: turn(d),
                size: Vec3::new(length, high - low, to - from),
                look: look.clone(),
            });
        };
        let (low, high) = (top - tall / 2.0, top + tall / 2.0);
        piece("BellyBand", (low, high), (off, off + thick), length);
        // The cap sits on the board, back to the finish, out past its face
        // and its ends by as much.
        piece(
            "BellyBandCap",
            (high, high + cap_tall),
            (off, off + thick + cap_over),
            length + 2.0 * cap_over,
        );
    }
    out
}

/// The outline edges a roof stands a gable end on at the walls' top (or a
/// shed roof fills up): a pitched roof's upright faces with a side at its
/// foot (not a Dutch gable's, on its hips), and every side of a shed but
/// its low one.
fn gable_edges(outline: &[Vec2], roof: &Roof, half: f32) -> Vec<usize> {
    let n = outline.len();
    let mut edges = Vec::new();
    match roof.shape {
        RoofShape::Flat => {}
        RoofShape::Shed => {
            // Its low side is its longest wall, as `roofs::roof_blocks`.
            let length = |i: usize| outline[(i + 1) % n].distance(outline[i]);
            let low = (0..n)
                .max_by(|&a, &b| length(a).total_cmp(&length(b)))
                .unwrap_or(0);
            edges.extend((0..n).filter(|&i| i != low));
        }
        _ => {
            let pitch = super::roofs::pitched(outline, roof, half);
            for (corners, edge) in &pitch.faces {
                let at_foot = corners.iter().filter(|(_, t)| *t < 0.01).count() >= 2;
                if is_upright(corners) && at_foot && !edges.contains(edge) {
                    edges.push(*edge);
                }
            }
        }
    }
    edges.sort_unstable();
    edges
}
