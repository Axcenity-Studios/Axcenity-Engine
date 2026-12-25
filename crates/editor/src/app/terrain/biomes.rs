//! Biomes in the editor (procedural worlds PW2): adding one from a preset,
//! with its ground layer, scatter rules and grass, as one undo step. Painting a
//! biome is the Paint tool on its ground layer, so it needs nothing here.

use super::layers::new_layer;
use super::*;
use crate::terrain_studio::BiomePreset;
use crate::terrain_studio::LayerPreset;
use crate::terrain_studio::biomes::FOREST_FOG_START;
use axcenity_terrain::pools::{Pools, dig_pools};

impl EditorApp {
    /// Adds a Biome like `preset` to the end of `terrain`'s children, its
    /// ground layer (unless the terrain has a layer of that name, or no
    /// room for one) and its rules inside it, as one undo step, and
    /// selects it. A preset with pools also digs them into the ground it
    /// covers and fills them with painted water, in the same step.
    pub(super) fn add_biome(&mut self, terrain: InstanceId, preset: &BiomePreset) {
        let Some(instance) = self.world.get(terrain) else {
            return;
        };
        // A forest clears the air under its canopy where the world's fog
        // still starts at the camera (`BiomePreset::clear_air`).
        let atmosphere = preset
            .clear_air
            .then(|| self.default_fog_atmosphere())
            .flatten();
        // A swamp hazes the air where the world's Atmosphere is still clear
        // (`BiomePreset::haze`).
        let hazy = (preset.haze > 0.0)
            .then(|| self.atmosphere_where("Haze", 0.0))
            .flatten();
        // Pools change the landscape too, and the fog is the Atmosphere's
        // property, neither of which a tree step can undo, so that step is
        // the whole world's.
        let before = (preset.pools.is_some() || atmosphere.is_some() || hazy.is_some())
            .then(|| self.world.clone());
        let height = instance
            .property("Size")
            .and_then(Value::as_vector3)
            .map_or(128.0, |size| size.y);
        let mut moves = Vec::new();
        let mut put = |world: &mut World, id: InstanceId, parent: InstanceId| {
            let index = world.get(parent).map_or(0, |t| t.children().len());
            let place = Place { parent, index };
            if history::put(world, id, Some(place)).is_ok() {
                moves.push(Move {
                    id,
                    before: None,
                    after: Some(place),
                });
            }
        };
        // The terrain's layer of `layer`'s name, made if it has none and
        // has room for one (`what` names it in the warning when not).
        let mut layer_of = |world: &mut World, layer: LayerPreset, what: &str| {
            let layers = materials::layers(world, terrain);
            let have = layers
                .iter()
                .any(|&l| world.get(l).is_some_and(|l| l.name() == layer.name));
            if have {
                return Some(layer.name.to_owned());
            }
            if layers.len() >= MAX_TERRAIN_LAYERS {
                self.output.warning(format!(
                    "A terrain draws up to {MAX_TERRAIN_LAYERS} layers, so {} has no {what}; \
                     pick one of the terrain's in its settings.",
                    preset.name
                ));
                return None;
            }
            let folder = self.project.as_ref().map(|project| project.folder.clone());
            let made = new_layer(world, folder.as_deref(), terrain, &layer, height)?;
            put(world, made, terrain);
            world.get(made).map(|l| l.name().to_owned())
        };
        let ground = preset
            .ground
            .and_then(|ground| layer_of(&mut self.world, ground, "ground layer"));
        // Patches only on a ground of its own.
        let patches = preset
            .patches
            .filter(|_| ground.is_some())
            .and_then(|patches| layer_of(&mut self.world, patches.layer, "patch layer"));
        let Ok(biome) = self.world.create(ClassName::Biome) else {
            return;
        };
        for (property, value) in preset.properties(height) {
            self.world
                .set_property(biome, property, value)
                .expect("presets set Biome properties");
        }
        if let Some(ground) = ground.clone() {
            self.world
                .set_property(biome, "GroundLayer", Value::String(ground))
                .expect("a Biome has a GroundLayer");
        }
        if let Some(patches) = patches {
            self.world
                .set_property(biome, "PatchLayer", Value::String(patches))
                .expect("a Biome has a PatchLayer");
        }
        let name = tree::unique_name(&self.world, terrain, preset.name);
        self.world.set_name(biome, name).expect("just made");
        put(&mut self.world, biome, terrain);
        self.make_scatter_rules(terrain, biome, preset.rules, &mut moves);
        // Grass grows on the biome's ground; with none it would cover the
        // whole terrain, so it's left out.
        if let (Some(grass), Some(ground)) = (&preset.grass, &ground) {
            self.make_grass(terrain, grass, Some(ground), &mut moves);
        }
        if moves.is_empty() {
            return;
        }
        if let Some(pools) = preset.pools {
            // A terrain's water shares one look: set the pools' only where
            // the terrain had no water to keep.
            let dry = self.world.get(terrain).and_then(|t| t.property("Water"))
                != Some(&Value::Bool(true))
                && self
                    .world
                    .terrain(terrain)
                    .is_some_and(|data| !data.has_water());
            self.dig_pools(terrain, biome, &pools.pools);
            if dry {
                let _ = pools.look.apply(&mut self.world, terrain);
            }
        }
        if let Some(atmosphere) = atmosphere {
            let start = Value::Number(FOREST_FOG_START);
            if self
                .world
                .set_property(atmosphere, "FogStart", start)
                .is_ok()
            {
                self.output.info(format!(
                    "Moved the haze back for {}: the Atmosphere's fog now starts \
                     {FOREST_FOG_START} units out (FogStart), so the trees nearer read clear.",
                    preset.name
                ));
            }
        }
        if let Some(atmosphere) = hazy {
            let haze = Value::Number(preset.haze);
            if self.world.set_property(atmosphere, "Haze", haze).is_ok() {
                self.output.info(format!(
                    "Hazed the air for {}: the Atmosphere's Haze is now {}, so the far banks \
                     grey out and the still water mirrors a paler sky.",
                    preset.name, preset.haze
                ));
            }
        }
        self.write_built_in_files(terrain);
        let label = format!("Add {} Biome", preset.name);
        match before {
            Some(before) => self.history.record_world(&mut self.world, label, before),
            None => self.history.record_tree(&mut self.world, label, moves),
        }
        self.select_from_viewport(Some(biome));
        self.generate_frame();
    }

    /// The world's Atmosphere, if its fog still starts at the camera
    /// (`FogStart` 0, the default): one a forest biome may clear.
    fn default_fog_atmosphere(&self) -> Option<InstanceId> {
        self.atmosphere_where("FogStart", 0.0)
    }

    /// The world's Atmosphere, if its `property` is still `default`.
    fn atmosphere_where(&self, property: &str, default: f64) -> Option<InstanceId> {
        let lighting = self.world.get(self.world.lighting())?;
        lighting.children().iter().copied().find(|&id| {
            self.world.get(id).is_some_and(|child| {
                child.class() == ClassName::Atmosphere
                    && matches!(child.property(property), Some(Value::Number(value)) if *value == default)
            })
        })
    }

    /// Digs `pools` into where `biome` covers `terrain` and fills them
    /// with painted water (`axcenity_terrain::pools`).
    fn dig_pools(&mut self, terrain: InstanceId, biome: InstanceId, pools: &Pools) {
        let Some(index) = axcenity_terrain::biomes::biomes(&self.world, terrain)
            .iter()
            .position(|&b| b == biome)
        else {
            return;
        };
        let rules = materials::MaterialRules::of(&self.world, terrain);
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return;
        };
        if let Some(data) = self.world.terrain_mut(terrain) {
            dig_pools(data, &placement, &rules, index, pools);
        }
    }
}
