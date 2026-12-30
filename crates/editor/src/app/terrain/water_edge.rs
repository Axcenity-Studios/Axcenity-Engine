//! The banks the first lake or river on a terrain plants (2026-12-30
//! review: the waterline was one clean curve, "a hard, polished rim"):
//! with the Lake brush's and River tool's "Bank plants" on, water
//! painted or dug on a terrain none of whose scatter rules keep to the
//! water yet adds `BANK_SET`'s reeds, sedge tufts and stones as scatter
//! rules, in the same undo step as the water. They keep to every water's
//! edge (`ShoreWidth`), so later lakes and rivers get them too.

use super::*;
use crate::terrain_studio::scatter::BANK_SET;
use crate::terrain_studio::{BankPlanting, bank_planting};

/// What the Output says when the banks are planted.
pub(super) const BANKS_NOTE: &str = "Planted the banks with reeds, sedge tufts and stones (the scatter rules Bank Stones, Bank Sedges and Bank Reeds on the terrain). Untick Bank plants in the tool's options to leave the next terrain's bare.";

impl EditorApp {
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
