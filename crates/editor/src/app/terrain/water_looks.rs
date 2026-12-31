//! A terrain's water look (colour, clarity, silt and depth tint) from a
//! preset, the first time its tools make water while the look is still
//! the default, so a new lake isn't the default's steel blue and a new
//! coast's sea isn't its navy. The waves are left as they are: water's
//! size sets those (`core::water::sizes`). A look set by hand is kept.

use axcenity_core::water::presets::water_preset;
use axcenity_core::{ClassName, InstanceId, World};

/// The preset for a terrain's painted lakes and rivers.
pub(super) const INLAND: &str = "Pond";

/// The preset for its sea, when a coast is shaped.
pub(super) const COASTAL: &str = "Coastal Sea";

/// The look properties this sets, which must all still be the Terrain
/// class's defaults for it to.
const LOOK: [&str; 4] = ["WaterColor", "DepthTint", "WaterTurbidity", "WaterClarity"];

/// Gives `terrain`'s water the colour, clarity, silt and depth tint of
/// the preset `name` if its look is still the default. Whether it did.
pub(super) fn preset_if_default(world: &mut World, terrain: InstanceId, name: &str) -> bool {
    let defaults = ClassName::Terrain.default_properties();
    let Some(instance) = world.get(terrain) else {
        return false;
    };
    let unchanged = LOOK.iter().all(|look| {
        let default = defaults.iter().find(|(n, _)| n == look).map(|(_, v)| v);
        instance.property(look) == default
    });
    let Some(preset) = water_preset(name) else {
        return false;
    };
    if !unchanged {
        return false;
    }
    for (name, value) in preset.look() {
        if world.set_property(terrain, name, value).is_err() {
            return false;
        }
    }
    true
}

impl crate::app::EditorApp {
    /// Gives `terrain`'s water the look of the preset `name`, as one undo
    /// step: the Coast and water tools' offer when the look the terrain's
    /// other water gave it doesn't suit (`TerrainStudio::water_look_hint`).
    pub(super) fn water_look(&mut self, terrain: InstanceId, name: &'static str) {
        let Some(preset) = water_preset(name) else {
            return;
        };
        let edits = preset
            .look()
            .into_iter()
            .map(|(property, value)| crate::app::Edit::Property(property, value))
            .collect();
        self.change(
            terrain,
            crate::history::Field::Property("WaterColor"),
            format!("Give the Water the {name} Look"),
            edits,
        );
    }
}

/// The line the Output panel shows when a coast or an island's sea took
/// [`COASTAL`]'s look.
pub(super) const COASTAL_NOTE: &str =
    "Gave the sea the Coastal Sea preset's clear green-blue look (it had the default look).";

/// The line the Output panel shows when painted water or a river took
/// [`INLAND`]'s look.
pub(super) const INLAND_NOTE: &str =
    "Gave the water the Pond preset's dark green-brown colour (it had the default look).";

/// What tests compare a terrain's water look by.
#[cfg(test)]
pub(in crate::app) mod looks {
    use axcenity_core::{InstanceId, Value};
    /// `terrain`'s water colour, clarity, silt and depth tint.
    pub(in crate::app) fn water_look(
        app: &crate::app::EditorApp,
        terrain: InstanceId,
    ) -> Vec<Option<Value>> {
        let instance = app.world.get(terrain).unwrap();
        ["WaterColor", "WaterClarity", "WaterTurbidity", "DepthTint"]
            .map(|name| instance.property(name).cloned())
            .to_vec()
    }

    /// [`water_look`] as a new Terrain has it.
    pub(in crate::app) fn default_water_look() -> Vec<Option<Value>> {
        let defaults = axcenity_core::ClassName::Terrain.default_properties();
        ["WaterColor", "WaterClarity", "WaterTurbidity", "DepthTint"]
            .map(|name| {
                defaults
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| v.clone())
            })
            .to_vec()
    }

    /// [`water_look`] as the Pond preset sets it.
    pub(in crate::app) fn pond_look() -> Vec<Option<Value>> {
        let pond = axcenity_core::water::presets::water_preset("Pond").unwrap();
        let [r, g, b] = pond.color;
        vec![
            Some(Value::Color3(axcenity_core::Color3::new(r, g, b))),
            Some(Value::Number(pond.clarity)),
            Some(Value::Number(pond.turbidity)),
            Some(Value::Number(pond.depth_tint)),
        ]
    }
}
