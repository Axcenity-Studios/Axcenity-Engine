//! Gable ends (building realism item 5): the wall a gable or shed roof
//! raises over its walls' tops, in the outside walls' finish.
//!
//! A gable is drawn in the cladding when the plan has one (brick, siding,
//! stone), so the siding goes on up to the rake instead of stopping at the
//! eaves under a plain triangle; with no cladding it's the wall itself.

use super::cladding::Layer;
use super::*;

/// How `plan`'s gable ends (and a shed roof's side walls) look.
pub(super) fn gable_look(plan: &Plan) -> Look {
    match &plan.settings.cladding {
        Some(layer) => layer_look(layer),
        None => plan.wall_look(),
    }
}

fn layer_look(layer: &Layer) -> Look {
    part(layer.material, layer.color, 0.0).with_variant(layer.variant.as_deref())
}
