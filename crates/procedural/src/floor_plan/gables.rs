//! Gable ends (building realism item 5): the wall a gable or shed roof
//! raises over its walls' tops, in the outside finish of the wall under
//! it.
//!
//! A gable is drawn in that wall's outside finish (its PlanWall finish,
//! else the plan's Cladding: `cladding::outside_layer`), so brick, siding
//! or stone goes on up to the rake instead of stopping at the eaves under
//! a plain triangle; with neither it's the wall itself.

use super::cladding::{outside_layer, outside_look};
use super::*;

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

/// The wall whose middle line passes through `middle`.
fn wall_under(plan: &Plan, middle: Vec2) -> Option<usize> {
    plan.walls.iter().position(|wall| {
        let d = wall.direction();
        let along = (middle - wall.start).dot(d);
        along > -JOIN
            && along < wall.length() + JOIN
            && (middle - wall.start).perp_dot(d).abs() < JOIN
    })
}
