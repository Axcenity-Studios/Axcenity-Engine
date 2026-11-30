//! Grass layers in the editor (foliage plan G1): adding one from a preset.
//! The grass itself is drawn by the renderer each frame, never an edit.

use super::*;
use crate::terrain_studio::GrassPreset;

impl EditorApp {
    /// Adds a GrassLayer from `preset` to the end of `terrain`'s children,
    /// selected, as one undo step.
    pub(super) fn add_grass_layer(&mut self, terrain: InstanceId, preset: &GrassPreset) {
        let Ok(layer) = self.world.create(ClassName::GrassLayer) else {
            return;
        };
        for (property, value) in preset.properties() {
            self.world
                .set_property(layer, property, value)
                .expect("presets set GrassLayer properties");
        }
        let name = tree::unique_name(&self.world, terrain, preset.name);
        self.world.set_name(layer, name).expect("just made");
        let index = self.world.get(terrain).map_or(0, |t| t.children().len());
        let place = Place {
            parent: terrain,
            index,
        };
        if history::put(&mut self.world, layer, Some(place)).is_ok() {
            self.history.record_tree(
                &mut self.world,
                format!("Add {}", preset.name),
                vec![Move {
                    id: layer,
                    before: None,
                    after: Some(place),
                }],
            );
            self.select_from_viewport(Some(layer));
        }
    }
}
