//! The banks the first lake or river on a terrain plants (2026-12-30
//! review: the waterline was one clean curve, "a hard, polished rim"):
//! with the Lake brush's and River tool's "Bank plants" on, water
//! painted or dug on a terrain none of whose scatter rules keep to the
//! water yet adds `BANK_SET`'s reeds, sedge tufts and stones as scatter
//! rules, in the same undo step as the water. They keep to every water's
//! edge (`ShoreWidth`), so later lakes and rivers get them too.
//!
//! And every new lake's or river's waterline wanders a little: the ground
//! by the water the step added moves up or down by a smooth noise
//! (`axcenity_terrain::waterline`), in the same undo step, but not by
//! water there before, ground a road laid, or a part (a floor plan, a
//! road piece, a ferry slip) or its [`PART_MARGIN`].

use super::*;
use crate::terrain_studio::scatter::BANK_SET;
use crate::terrain_studio::{BankPlanting, bank_planting};
use axcenity_procedural::obstacles::Obstacles;
use axcenity_terrain::waterline::{Waterline, roughen_new_waterline};

/// What the Output says when the banks are planted.
pub(super) const BANKS_NOTE: &str = "Planted the banks with reeds, sedge tufts and stones (the scatter rules Bank Stones, Bank Sedges and Bank Reeds on the terrain). Untick Bank plants in the tool's options to leave the next terrain's bare.";

/// Units round an anchored, colliding part's box (seen from above) the
/// waterline's ground keeps as it was, so a floor plan's foundation, a
/// road piece or a ferry slip at the edge still sits on its ground.
pub(super) const PART_MARGIN: f32 = 2.0;

impl EditorApp {
    /// Makes the waterline of the water `recorder`'s step added to
    /// `terrain` a little uneven, as `kind`'s, keeping what it changes in
    /// `recorder`.
    pub(super) fn roughen_waterline(
        &mut self,
        terrain: InstanceId,
        kind: Waterline,
        recorder: &mut EditRecorder,
    ) {
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        let parts = Obstacles::default().update(&self.world).to_vec();
        let flood = rivers::flood_of(&self.world, terrain);
        let Some(data) = self.world.terrain_mut(terrain) else {
            return;
        };
        roughen_new_waterline(data, &placement, kind, flood, recorder, |at, ground| {
            parts
                .iter()
                .any(|part| part.blocks(at, ground, PART_MARGIN))
        });
    }

    /// With "Bank plants" on and `terrain` planted by none of its
    /// rules yet, adds `BANK_SET`'s rules to it and returns their moves,
    /// for the water's undo step to hold (none otherwise).
    pub(super) fn plant_banks(&mut self, terrain: InstanceId) -> Vec<Move> {
        let mut moves = Vec::new();
        if !self.terrain.plant_banks || bank_planting(&self.world, terrain) != BankPlanting::Adds {
            return moves;
        }
        self.make_scatter_rules(terrain, terrain, &BANK_SET, &mut moves);
        if !moves.is_empty() {
            // Their models, from the editor's own plants and debris.
            self.write_built_in_files(terrain);
            self.output.info(BANKS_NOTE);
        }
        moves
    }
}

#[cfg(test)]
#[path = "water_edge_tests.rs"]
mod tests;
