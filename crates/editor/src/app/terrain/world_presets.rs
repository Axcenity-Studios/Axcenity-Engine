//! World presets in the editor (procedural worlds PW3): generating with
//! one (Apply puts in its layers, biomes, rules and water in the same undo
//! step), using only its objects on the terrain as it is, and saving the
//! terrain's setup to the project's `presets/` folder.

use std::path::PathBuf;

use axcenity_project::{WORLD_PRESETS_FOLDER, WorldPreset};

use super::*;
use crate::terrain_studio::{Preview, built_in_world_presets};

/// The world presets the Terrain Studio lists: the built-in ones, then the
/// project's, read again when the project changes or one is saved.
#[derive(Default)]
pub(in crate::app) struct WorldPresets {
    /// The project folder `list` was read for (`Some(None)`: no project).
    read_for: Option<Option<PathBuf>>,
    pub list: Vec<WorldPreset>,
}

impl EditorApp {
    /// Reads the presets again if the project changed since they were read.
    pub(super) fn refresh_world_presets(&mut self) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        if self.world_presets.read_for.as_ref() == Some(&folder) {
            return;
        }
        let mut list = built_in_world_presets();
        if let Some(folder) = &folder {
            let (found, problems) =
                axcenity_project::list_world_presets(&folder.join(WORLD_PRESETS_FOLDER));
            for (file, problem) in problems {
                self.output.warning(format!(
                    "Couldn't read the world preset {}: {problem}",
                    file.display()
                ));
            }
            list.extend(found.into_iter().map(|(_, preset)| preset));
        }
        self.world_presets = WorldPresets {
            read_for: Some(folder),
            list,
        };
    }

    /// Generate the landscape of preset `index`; Apply on the preview then
    /// also sets up its objects and water.
    pub(super) fn generate_world_preset(&mut self, index: usize) {
        let Some(preset) = self.world_presets.list.get(index).cloned() else {
            return;
        };
        self.terrain.generator = GeneratorSettings {
            seed: self.terrain.generator.seed,
            ..preset.generator.clone()
        };
        self.terrain.pending_world = Some(preset);
        self.start_generate();
    }

    /// Applies a generated preview made from a world preset: the new
    /// landscape, the preset's objects and its water, as one undo step.
    /// False (nothing done) if there's no such preset or preview.
    pub(super) fn apply_world_preview(&mut self, preview: &Preview) -> bool {
        let Some(preset) = self.terrain.pending_world.take() else {
            return false;
        };
        if preview.erosion {
            return false;
        }
        let terrain = preview.terrain;
        let before = self.world.clone();
        // Its own layers come in, so the old paint (by layer) doesn't stay.
        if !self.new_ground(terrain, preview, false) {
            self.world = before;
            return true;
        }
        if let Err(problem) = preset.apply_objects(&mut self.world, terrain) {
            self.world = before;
            self.output.error(format!(
                "Could not use the world preset {}: {problem}",
                preset.name
            ));
            return true;
        }
        if let Some(density) = preset.fog_density {
            self.thin_default_fog(&preset.name, density);
        }
        self.island_sea(terrain, &preset);
        self.write_built_in_files(terrain);
        self.lay_kept_roads();
        self.history
            .record_world(&mut self.world, format!("Generate {}", preset.name), before);
        self.generate_frame();
        true
    }

    /// Replaces `terrain`'s layers, biomes, rules and water with preset
    /// `index`'s, keeping its shape, as one undo step.
    pub(super) fn apply_world_preset(&mut self, terrain: InstanceId, index: usize) {
        let Some(preset) = self.world_presets.list.get(index).cloned() else {
            return;
        };
        let before = self.world.clone();
        match preset.apply_objects(&mut self.world, terrain) {
            Ok(_) => {
                if let Some(density) = preset.fog_density {
                    self.thin_default_fog(&preset.name, density);
                }
                self.island_sea(terrain, &preset);
                self.write_built_in_files(terrain);
                self.history.record_world(
                    &mut self.world,
                    format!("Use {} Materials and Rules", preset.name),
                    before,
                );
                self.generate_frame();
            }
            Err(problem) => {
                self.world = before;
                self.output.error(format!(
                    "Could not use the world preset {}: {problem}",
                    preset.name
                ));
            }
        }
    }

    /// Gives an island world's sea (a preset with water whose landscape
    /// sinks at its edges) the Coastal Sea's look, as the Coast tool gives
    /// a coast's, if the terrain's water look is still the default: the
    /// Tropical Island's sea was the default's murky navy (2026-12-31).
    fn island_sea(&mut self, terrain: InstanceId, preset: &WorldPreset) {
        if preset.water.is_none() || preset.generator.island <= 0.0 {
            return;
        }
        if super::water_looks::preset_if_default(
            &mut self.world,
            terrain,
            super::water_looks::COASTAL,
        ) {
            self.output.info(super::water_looks::COASTAL_NOTE);
        }
    }

    /// Sets the world's Atmosphere's `FogDensity` to `density` if it's
    /// still the default 1, saying so in Output (a world preset's air,
    /// `WorldPreset::fog_density`): a density set by hand is kept.
    fn thin_default_fog(&mut self, preset: &str, density: f64) {
        let Some(lighting) = self.world.get(self.world.lighting()) else {
            return;
        };
        let atmosphere = lighting.children().iter().copied().find(|&id| {
            self.world.get(id).is_some_and(|child| {
                child.class() == ClassName::Atmosphere
                    && matches!(child.property("FogDensity"), Some(Value::Number(d)) if *d == 1.0)
            })
        });
        let Some(atmosphere) = atmosphere else {
            return;
        };
        if self
            .world
            .set_property(atmosphere, "FogDensity", Value::Number(density))
            .is_ok()
        {
            self.output.info(format!(
                "Thinned the haze for {preset}: the Atmosphere's fog is now {density} as thick \
                 (FogDensity), so far ground keeps its colour."
            ));
        }
    }

    /// Saves `terrain`'s setup as the world preset `name` in the project's
    /// presets folder: its layers, biomes, rules and water, and the
    /// settings its landscape was generated with (or the Generate tool's).
    pub(super) fn save_world_preset(&mut self, terrain: InstanceId, name: &str) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let generator = self
            .world
            .terrain(terrain)
            .and_then(|data| data.generation.as_deref())
            .and_then(|text| GeneratorSettings::from_json(text).ok())
            .unwrap_or_else(|| self.terrain.generator.clone());
        let saved =
            WorldPreset::capture(&self.world, terrain, name, "", generator).and_then(|preset| {
                axcenity_project::save_world_preset(&folder.join(WORLD_PRESETS_FOLDER), &preset)
            });
        match saved {
            Ok(file) => {
                self.output.info(format!(
                    "Saved the world preset {name} ({}).",
                    file.strip_prefix(&folder).unwrap_or(&file).display()
                ));
                // Listed again, and picked.
                self.world_presets.read_for = None;
                self.refresh_world_presets();
                if let Some(index) = self.world_presets.list.iter().rposition(|p| p.name == name) {
                    self.terrain.world_preset = index;
                }
                self.terrain.preset_name.clear();
            }
            Err(problem) => self
                .output
                .error(format!("Could not save the world preset {name}: {problem}")),
        }
    }
}
