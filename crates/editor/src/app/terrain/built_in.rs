//! The files the Terrain Studio's presets name, written into the project
//! when a terrain uses them and they aren't there: the built-in ground
//! textures its layers are drawn with (`assets/terrain/textures/`) and the
//! Tree Studio species its scatter rules place (`assets/trees/`).
//! A file already in the project is kept, so an edited texture or tree
//! recipe stays the project's own.

use axcenity_procedural::tree::Preset as Species;

use super::*;
use crate::app::trees;

/// A TerrainLayer's picture properties.
const LAYER_MAPS: [&str; 6] = [
    "ColorMap",
    "NormalMap",
    "RoughnessMap",
    "AmbientOcclusionMap",
    "HeightMap",
    "MetalnessMap",
];

/// The Tree Studio species whose grown model is `entry` (a rule's `Models`
/// entry such as `assets/trees/Oak.glb`), if it's one.
pub(in crate::app) fn built_in_tree(entry: &str) -> Option<Species> {
    let stem = entry
        .trim()
        .strip_prefix(trees::TREES_FOLDER)?
        .strip_prefix('/')?
        .strip_suffix(".glb")?;
    Species::ALL
        .into_iter()
        .find(|species| species.file_stem() == stem)
}

impl EditorApp {
    /// Writes into the project the built-in files `terrain`'s layers and
    /// scatter rules (its Biomes' too) name and it hasn't got: ground
    /// textures, and Tree Studio trees grown from their species' recipes.
    /// Without a project there's nowhere to write them.
    pub(super) fn write_built_in_files(&mut self, terrain: InstanceId) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let text = |id: InstanceId, property: &str| {
            self.world
                .get(id)
                .and_then(|i| i.property(property))
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let mut textures = Vec::new();
        for layer in materials::layers(&self.world, terrain) {
            textures.extend(LAYER_MAPS.iter().filter_map(|map| text(layer, map)));
        }
        let mut species = Vec::new();
        for rule in crate::terrain_studio::scatter_rules(&self.world, terrain) {
            for entry in text(rule, "Models").unwrap_or_default().split(';') {
                if let Some(tree) = built_in_tree(entry)
                    && !species.contains(&tree)
                {
                    species.push(tree);
                }
            }
        }
        textures.sort();
        textures.dedup();
        for file in textures {
            if let Err(problem) = write_ground_texture(&folder, &file) {
                self.output.warning(format!(
                    "Couldn't write the ground texture {file}: {problem}"
                ));
            }
        }
        let mut grown = Vec::new();
        for tree in species {
            let model = folder
                .join(trees::TREES_FOLDER)
                .join(format!("{}.glb", tree.file_stem()));
            if model.exists() {
                continue;
            }
            match trees::tree_files(&folder, tree) {
                Ok(_) => grown.push(tree.name()),
                Err(problem) => self.output.warning(format!(
                    "Couldn't grow the {} tree for the scatter rules: {problem}",
                    tree.name()
                )),
            }
        }
        if !grown.is_empty() {
            self.output.info(format!(
                "Grew {} from Tree Studio into {} for the scatter rules. Open one in Tree \
                 Studio to change it: the rules' trees follow.",
                grown.join(", "),
                trees::TREES_FOLDER
            ));
        }
    }
}
