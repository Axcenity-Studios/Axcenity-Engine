//! The Grass section (foliage plan G1): the terrain's GrassLayers, wild
//! grass drawn on the graphics card with weeds, flowers and dead brush
//! among it. Layers are added from presets and edited in Properties
//! (`docs/terrain.md`).

use super::*;

/// A GrassLayer to start from: its name and the properties it changes
/// from a new GrassLayer's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassPreset {
    pub name: &'static str,
    pub hint: &'static str,
    pub numbers: &'static [(&'static str, f64)],
    pub colors: &'static [(&'static str, [f32; 3])],
}

impl GrassPreset {
    /// The properties a new layer from this preset gets.
    pub fn properties(&self) -> Vec<(&'static str, Value)> {
        let numbers = self
            .numbers
            .iter()
            .map(|&(name, value)| (name, Value::Number(value)));
        let colors = self
            .colors
            .iter()
            .map(|&(name, [r, g, b])| (name, Value::Color3(Color3::new(r, g, b))));
        numbers.chain(colors).collect()
    }
}

pub const GRASS_PRESETS: [GrassPreset; 5] = [
    GrassPreset {
        name: "Wild Meadow",
        hint: "Knee-high grass in patches, with weeds, flowers and seed heads among it",
        numbers: &[("Weeds", 0.1), ("Flowers", 0.06), ("SeedHeads", 0.06)],
        colors: &[],
    },
    GrassPreset {
        name: "Lawn",
        hint: "Short, even and thick, with a few weeds",
        numbers: &[
            ("BladeHeight", 0.35),
            ("Density", 30.0),
            ("Clumping", 0.1),
            ("Lean", 0.2),
            ("Dryness", 0.05),
            ("ColorVariation", 0.3),
            ("Weeds", 0.05),
            ("Flowers", 0.0),
            ("SeedHeads", 0.0),
            ("DeadBrush", 0.0),
        ],
        colors: &[],
    },
    GrassPreset {
        name: "Tall Grass",
        hint: "Waist-high tussocks gone to seed",
        numbers: &[
            ("BladeHeight", 2.6),
            ("Density", 9.0),
            ("Clumping", 0.55),
            ("Curvature", 0.7),
            ("SeedHeads", 0.12),
            ("Weeds", 0.05),
            ("Flowers", 0.02),
        ],
        colors: &[],
    },
    GrassPreset {
        name: "Dry Steppe",
        hint: "Sparse, sun-bleached tussocks with dead brush between",
        numbers: &[
            ("BladeHeight", 1.1),
            ("Density", 8.0),
            ("Clumping", 0.65),
            ("Dryness", 0.7),
            ("DeadBrush", 0.12),
            ("SeedHeads", 0.08),
            ("Weeds", 0.04),
            ("Flowers", 0.01),
        ],
        colors: &[("TipColor", [0.5, 0.5, 0.24])],
    },
    GrassPreset {
        name: "Weedy Field",
        hint: "Rough ground taken over by docks, clover and wildflowers",
        numbers: &[
            ("Weeds", 0.35),
            ("Flowers", 0.12),
            ("SeedHeads", 0.12),
            ("DeadBrush", 0.06),
        ],
        colors: &[],
    },
];

/// The terrain's GrassLayers, in order.
pub fn grass_layers(world: &World, terrain: InstanceId) -> Vec<InstanceId> {
    world
        .get(terrain)
        .map(|t| t.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| world.get(c).map(|i| i.class()) == Some(ClassName::GrassLayer))
        .collect()
}

impl TerrainStudio {
    /// The terrain's grass layers: each switched on or off, picked to edit
    /// in Properties, or deleted; and Add grass.
    pub(super) fn grass_section(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let world = cx.world;
        let layers = grass_layers(world, terrain);
        section(ui, "Grass", |ui| {
            if layers.is_empty() {
                hint(
                    ui,
                    "Wild grass over the ground, with weeds, flowers and dead brush, \
                     drawn on the graphics card. It sways in the wind and takes snow and \
                     rain. Set its Layer in Properties to grow it only where that's painted.",
                );
            }
            for &layer in &layers {
                let Some(instance) = world.get(layer) else {
                    continue;
                };
                ui.horizontal(|ui| {
                    let mut on =
                        instance.property("Enabled").and_then(Value::as_bool) != Some(false);
                    if ui
                        .checkbox(&mut on, "")
                        .on_hover_text("Show or hide this grass")
                        .changed()
                    {
                        actions.push(TerrainAction::SetLayer(layer, "Enabled", Value::Bool(on)));
                    }
                    let row = ui
                        .selectable_label(cx.selected == Some(layer), instance.name())
                        .on_hover_text("Select it to change its look in Properties");
                    if row.clicked() {
                        actions.push(TerrainAction::Select(layer));
                    }
                    row.context_menu(|ui| {
                        if ui.button("Delete").clicked() {
                            actions.push(TerrainAction::RemoveLayer(layer));
                            ui.close();
                        }
                    });
                });
            }
            crate::widgets::menu_button(ui, Some(icons::PLANT), "Add grass", |ui| {
                for preset in GRASS_PRESETS {
                    if ui.button(preset.name).on_hover_text(preset.hint).clicked() {
                        actions.push(TerrainAction::AddGrass(preset));
                        ui.close();
                    }
                }
            });
        });
    }
}
