//! Grass blades where grass is painted (2026-12-30, a beginner's walk:
//! new ground, the Grass layer painted, a lake dug, and no blades
//! anywhere, the ground a flat photo of grass that smears at eye height).
//! With "Grow grass blades" ticked in the Paint brush's options (on by
//! default, `TerrainStudio::grow_blades`), painting a terrain layer named
//! for grass also paints the Wild Meadow grass type under the same brush:
//! the terrain's painted Wild Meadow layer if it has one, else a new one
//! in a free paint slot, put into the tree in the stroke's undo step. So
//! the blades grow only where the person painted; saved scenes are as
//! they were until they paint grass.

use super::*;
use crate::terrain_studio::grass::{GRASS_PRESETS, GrassPreset, is_grass_layer, painted_grass};

/// The grass type painted grass grows: field grass for rolling hills,
/// read by name, so its tuning carries over (the foliage thread's choice:
/// a lawn looks odd on open hills).
fn blades_preset() -> &'static GrassPreset {
    GRASS_PRESETS
        .iter()
        .find(|preset| preset.name == "Wild Meadow")
        .unwrap_or(&GRASS_PRESETS[0])
}

/// The move putting `added` where it is now, for the undo step.
pub(super) fn added_move(world: &World, added: InstanceId) -> Move {
    Move {
        id: added,
        before: None,
        after: history::place_of(world, added),
    }
}

impl EditorApp {
    /// For a stroke of `operation` on `terrain`: with "Grow grass blades"
    /// on and a grass layer painted, the grass painting that goes with it
    /// and the GrassLayer it added for that (none if the terrain has a
    /// painted Wild Meadow already); with Shift (erasing paint) while a
    /// grass layer is picked, erasing those blades. Nothing otherwise, or
    /// when every painted grass slot is taken.
    pub(super) fn blades_for(
        &mut self,
        terrain: InstanceId,
        operation: &Operation,
    ) -> (Option<Operation>, Option<InstanceId>) {
        // Shift erases the picked layer's paint: its blades go with it.
        let (layer, erase) = match *operation {
            Operation::Paint { layer, .. } => (layer, false),
            Operation::Erase { .. } => (self.terrain.paint_layer, true),
            _ => return (None, None),
        };
        if !self.terrain.grow_blades {
            return (None, None);
        }
        let painted = materials::layers(&self.world, terrain)
            .get(layer)
            .and_then(|&id| self.world.get(id))
            .is_some_and(|layer| is_grass_layer(layer.name()));
        if !painted {
            return (None, None);
        }
        let preset = blades_preset();
        let existing = painted_grass(&self.world, terrain)
            .into_iter()
            .find(|&(id, _)| self.world.get(id).is_some_and(|l| l.name() == preset.name));
        let (slot, added) = match existing {
            Some((_, slot)) => (slot, None),
            None if erase => return (None, None),
            None => {
                let Some(slot) = self.free_grass_slot(terrain) else {
                    return (None, None);
                };
                let Some(layer) = self.new_grass_layer(terrain, preset) else {
                    return (None, None);
                };
                self.world
                    .set_property(layer, "PaintSlot", Value::Number(slot as f64))
                    .expect("GrassLayers have a PaintSlot");
                if self.put_layer(terrain, layer).is_none() {
                    let _ = self.world.destroy(layer);
                    return (None, None);
                }
                // `PaintSlot` counts from 1; the brush's slot from 0.
                (slot - 1, Some(layer))
            }
        };
        let grass = Operation::Grass {
            slot,
            erase,
            all: false,
        };
        (Some(grass), added)
    }
}

#[cfg(test)]
#[path = "grass_blades_tests.rs"]
mod tests;
