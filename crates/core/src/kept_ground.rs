//! The ground roads were laid on (Paul, 2026-12-29: "When deleting
//! elevated roads it should also remove the terrain that it laid on. It
//! should also regrow trees if it removed any"). Each time a road's Apply
//! changes a terrain sample, the terrain keeps what that sample was before
//! any road changed it and what the road laid there; and each painted
//! plant or tree an Apply took away. When the road goes (or moves off), the
//! editor puts back what was there before, where the ground is still as
//! the road left it: a sample sculpted or painted since keeps that edit.
//!
//! Kept by sample index (`z * size_x + x`) in the terrain's own
//! [`TerrainData`](crate::TerrainData), so it goes with the terrain into
//! undo steps and is saved with it.

use std::collections::BTreeMap;

use crate::terrain::{FoliageInstance, PaintWeights};

/// One sample's ground: its height (0 to 1 of the terrain's height), its
/// paint, how far its grass is mown and whether it's a hole.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundSample {
    pub height: f32,
    pub paint: PaintWeights,
    pub mown: u8,
    pub hole: bool,
}

/// A sample a road changed: what it was before any road did, and what the
/// last road to change it laid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeptSample {
    pub before: GroundSample,
    pub laid: GroundSample,
}

/// The ground under a terrain's roads, as it was before them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeptGround {
    /// Each sample a road changed, by index.
    pub samples: BTreeMap<u32, KeptSample>,
    /// The painted plants and trees roads took away, as they stood.
    pub foliage: Vec<FoliageInstance>,
}

impl KeptGround {
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty() && self.foliage.is_empty()
    }

    /// About how many bytes it holds (the editor's undo budget).
    pub fn memory_bytes(&self) -> usize {
        self.samples.len() * (std::mem::size_of::<KeptSample>() + 4 + 16)
            + std::mem::size_of_val(self.foliage.as_slice())
    }
}
