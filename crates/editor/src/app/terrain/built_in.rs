//! The files the Terrain Studio's presets name, written into the project
//! when a terrain uses them and they aren't there: the built-in ground
//! textures its layers are drawn with (`assets/terrain/textures/`) and the
//! Tree Studio species (`assets/trees/`), ground plants (`assets/plants/`)
//! and Rocks and wood pieces (`assets/debris/`) its scatter rules place.
//! A file already in the project is kept, so an edited texture or tree
//! recipe stays the project's own.

use axcenity_procedural::tree::{Preset as Species, TreeRecipe};

use super::plants;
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

/// A biome's own take on a Tree Studio species: its recipe with the bark's
/// colour multiplied by `bark_color` (linear), grown as
/// `assets/trees/<stem>.glb`, so a biome can look different without
/// changing the species everyone else grows.
pub(in crate::app) struct TreeVariant {
    pub stem: &'static str,
    pub species: Species,
    pub bark_color: [f32; 3],
}

/// The variants the presets name.
pub(in crate::app) const TREE_VARIANTS: [TreeVariant; 2] = [
    // The taiga's pines: dark grey-brown bark low on the trunk, as in Paul's
    // target, where the Pine's own read orange-brown in the low sun (the
    // round 8 shots). Tree Studio's own pine bark is being reworked
    // (colour along the trunk); this is the taiga's until then.
    TreeVariant {
        stem: "TaigaPine",
        species: Species::Pine,
        bark_color: [0.55, 0.75, 0.95],
    },
    // Its spruces too: the Spruce shares the Pine's plated bark, whose
    // orange-red trunk and boughs showed through its needles as bright
    // patches in the round 10 shots.
    TreeVariant {
        stem: "TaigaSpruce",
        species: Species::Spruce,
        bark_color: [0.55, 0.75, 0.95],
    },
];

impl TreeVariant {
    /// Its recipe: the species' with its bark tinted.
    pub(in crate::app) fn recipe(&self) -> TreeRecipe {
        let mut recipe = TreeRecipe::preset(self.species);
        for (channel, by) in recipe.bark.color.iter_mut().zip(self.bark_color) {
            *channel *= by;
        }
        recipe
    }
}

/// The tree variant whose grown model is `entry`, if it's one.
pub(in crate::app) fn built_in_tree_variant(entry: &str) -> Option<&'static TreeVariant> {
    let stem = entry
        .trim()
        .strip_prefix(trees::TREES_FOLDER)?
        .strip_prefix('/')?
        .strip_suffix(".glb")?;
    TREE_VARIANTS.iter().find(|variant| variant.stem == stem)
}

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

/// About how many units across the crown of the built-in tree `entry`
/// names is (the average of its model's width and depth), grown from its
/// species' recipe once a run, if it names one.
pub(crate) fn built_in_crown(entry: &str) -> Option<f32> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CROWNS: OnceLock<Mutex<HashMap<String, Option<f32>>>> = OnceLock::new();
    let recipe = match built_in_tree(entry) {
        Some(species) => TreeRecipe::preset(species),
        None => built_in_tree_variant(entry)?.recipe(),
    };
    let crowns = CROWNS.get_or_init(Default::default);
    let mut crowns = crowns
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *crowns.entry(entry.trim().to_owned()).or_insert_with(|| {
        let size = axcenity_procedural::tree::generate(&recipe, 0)
            .to_model(&recipe)
            .ok()?
            .size;
        Some((size[0] + size[2]) * 0.5)
    })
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
        let mut variants: Vec<&TreeVariant> = Vec::new();
        let mut plants = Vec::new();
        let mut debris = Vec::new();
        for rule in crate::terrain_studio::scatter_rules(&self.world, terrain) {
            for entry in text(rule, "Models").unwrap_or_default().split(';') {
                if let Some(tree) = built_in_tree(entry)
                    && !species.contains(&tree)
                {
                    species.push(tree);
                } else if let Some(variant) = built_in_tree_variant(entry) {
                    if !variants.iter().any(|v| v.stem == variant.stem) {
                        variants.push(variant);
                    }
                } else if plants::built_in_plant(entry).is_some() {
                    plants.push(entry.trim().to_owned());
                } else if let Some(piece) = crate::app::debris::built_in_debris(entry)
                    && !debris.contains(&piece)
                {
                    debris.push(piece);
                }
            }
        }
        self.write_built_in_assets(&folder, textures, plants, debris);
        let mut grown = Vec::new();
        for tree in species {
            let model = folder
                .join(trees::TREES_FOLDER)
                .join(format!("{}.glb", tree.file_stem()));
            if model.exists() {
                continue;
            }
            match trees::tree_files(&folder, tree) {
                Ok(_) => grown.push(tree.name().to_owned()),
                Err(problem) => self.output.warning(format!(
                    "Couldn't grow the {} tree for the scatter rules: {problem}",
                    tree.name()
                )),
            }
        }
        for variant in variants {
            let model = folder
                .join(trees::TREES_FOLDER)
                .join(format!("{}.glb", variant.stem));
            if model.exists() {
                continue;
            }
            let made = trees::tree_files_named(&folder, variant.stem, || variant.recipe());
            match made {
                Ok(_) => grown.push(variant.stem.to_owned()),
                Err(problem) => self.output.warning(format!(
                    "Couldn't grow the {} tree for the scatter rules: {problem}",
                    variant.stem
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

    /// Writes the ground textures and built-in plants (`assets/plants/`) and
    /// makes the Rocks and wood pieces (`assets/debris/`) the rules name and
    /// the project lacks.
    /// Its own function, so its locals stay off the stack of the callers'
    /// deep editor calls.
    fn write_built_in_assets(
        &mut self,
        folder: &Path,
        mut textures: Vec<String>,
        mut plants: Vec<String>,
        debris: Vec<(
            axcenity_procedural::debris::Kind,
            axcenity_procedural::debris::Environment,
            u32,
        )>,
    ) {
        plants.sort();
        plants.dedup();
        for entry in plants {
            if let Err(problem) = plants::write_plant(folder, &entry) {
                self.output
                    .warning(format!("Couldn't write the plant {entry}: {problem}"));
            }
        }
        for (kind, environment, variant) in debris {
            let stem = crate::app::debris::debris_stem(kind, environment, variant);
            let model = folder
                .join(crate::app::debris::DEBRIS_FOLDER)
                .join(format!("{stem}.glb"));
            if model.exists() {
                continue;
            }
            if let Err(problem) = crate::app::debris::debris_files_named(folder, &stem, || {
                crate::app::debris::variant_recipe(kind, environment, variant)
            }) {
                self.output.warning(format!(
                    "Couldn't make the {stem} piece for the scatter rules: {problem}"
                ));
            }
        }
        textures.sort();
        textures.dedup();
        for file in textures {
            if let Err(problem) = write_ground_texture(folder, &file) {
                self.output.warning(format!(
                    "Couldn't write the ground texture {file}: {problem}"
                ));
            }
        }
    }
}
