//! Grass blades where grass is painted (2026-12-30, a beginner's walk:
//! new ground, the Grass layer painted, a lake dug, and no blades
//! anywhere, the ground a flat photo of grass that smears at eye height).
//! Painting a terrain layer named for grass also paints the kind of grass
//! picked beside the brush (`TerrainStudio::blades`: Short Grass unless
//! changed; Lawn, Wild Meadow or None), under the same brush: the
//! terrain's painted layer of that kind if it has one, else a new one in
//! a free paint slot, put into the tree in the stroke's undo step. So the
//! blades grow only where the person painted; saved scenes are as they
//! were until they paint grass. Painting a kind over another takes its
//! place, as the Grass brush does; Shift (erasing paint) erases all three
//! kinds' blades.

use super::*;
use crate::terrain_studio::grass::{PaintedBlades, is_grass_layer, painted_grass};

/// The move putting `added` where it is now, for the undo step.
pub(super) fn added_move(world: &World, added: InstanceId) -> Move {
    Move {
        id: added,
        before: None,
        after: history::place_of(world, added),
    }
}

/// Whether a layer named `name` was made from the preset `preset`: its
/// name, or its name and a number after it ("Short Grass2") where a layer
/// of the terrain already had the name (`tree::unique_name`).
fn made_from(name: &str, preset: &str) -> bool {
    name == preset
        || name
            .strip_prefix(preset)
            .map(|rest| rest.trim_start_matches(' '))
            .is_some_and(|number| number.parse::<u32>().is_ok())
}

impl EditorApp {
    /// For a stroke of `operation` on `terrain` with a grass layer: the
    /// grass painting that goes with it, and the GrassLayer it added for
    /// that (none if the terrain has a painted layer of the picked kind
    /// already). Shift (erasing paint) erases each kind's blades. Nothing
    /// for other layers, with None picked, or when every painted grass
    /// slot is taken.
    pub(super) fn blades_for(
        &mut self,
        terrain: InstanceId,
        operation: &Operation,
    ) -> (Vec<Operation>, Option<InstanceId>) {
        let (layer, erase) = match *operation {
            Operation::Paint { layer, .. } => (layer, false),
            Operation::Erase { .. } => (self.terrain.paint_layer, true),
            _ => return (Vec::new(), None),
        };
        let grassy = materials::layers(&self.world, terrain)
            .get(layer)
            .and_then(|&id| self.world.get(id))
            .is_some_and(|layer| is_grass_layer(layer.name()));
        if !grassy {
            return (Vec::new(), None);
        }
        // The painted slot (0-based) of the layer of each kind's name.
        let painted = painted_grass(&self.world, terrain);
        let slot_of = |name: &str| {
            painted
                .iter()
                .find(|&&(id, _)| {
                    self.world
                        .get(id)
                        .is_some_and(|l| made_from(l.name(), name))
                })
                .map(|&(_, slot)| slot)
        };
        if erase {
            let erasing = PaintedBlades::ALL
                .iter()
                .filter_map(|kind| slot_of(kind.preset()?.name))
                .map(|slot| Operation::Grass {
                    slot,
                    erase: true,
                    all: false,
                })
                .collect();
            return (erasing, None);
        }
        let Some(preset) = self.terrain.blades.preset() else {
            return (Vec::new(), None);
        };
        let (slot, added) = match slot_of(preset.name) {
            Some(slot) => (slot, None),
            None => {
                let Some(slot) = self.free_grass_slot(terrain) else {
                    return (Vec::new(), None);
                };
                let Some(layer) = self.new_grass_layer(terrain, preset) else {
                    return (Vec::new(), None);
                };
                self.world
                    .set_property(layer, "PaintSlot", Value::Number(slot as f64))
                    .expect("GrassLayers have a PaintSlot");
                if self.put_layer(terrain, layer).is_none() {
                    let _ = self.world.destroy(layer);
                    return (Vec::new(), None);
                }
                // `PaintSlot` counts from 1; the brush's slot from 0.
                (slot - 1, Some(layer))
            }
        };
        let grass = Operation::Grass {
            slot,
            erase: false,
            all: false,
        };
        (vec![grass], added)
    }
}

#[cfg(test)]
#[path = "grass_blades_tests.rs"]
mod tests;
