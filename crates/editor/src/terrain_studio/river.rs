//! The River tool's settings (`terrain::river`): a channel dug along the
//! points clicked, with water that runs downhill. The clicks themselves
//! are `app/terrain/rivers.rs`.

use super::*;
use axcenity_render::glam::Vec3;
use axcenity_terrain::grade::{GENTLEST_SIDE, STEEPEST_SIDE};
use axcenity_terrain::river::{BANK_SLOPE, RIVER_DEPTH, RIVER_WIDTH};

/// The River tool's settings and the points clicked so far.
#[derive(Clone, Debug, PartialEq)]
pub struct RiverTool {
    /// Units across at the top of its banks.
    pub width: f32,
    /// Units from the water down to the middle of its bed.
    pub depth: f32,
    /// Units across for each unit up its banks slope.
    pub bank_slope: f32,
    /// What its water's edge is painted with.
    pub edge: RiverEdge,
    /// Its middle so far (world, on the ground), in the order clicked.
    pub points: Vec<Vec3>,
    /// The earth the river so far would dig and build up, for the panel.
    pub earth: Option<(f32, f32)>,
}

/// What a river's edge is painted with.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum RiverEdge {
    /// The terrain's first layer named for sand, gravel, mud or shingle
    /// that doesn't lay itself along the water already (Bank Mud).
    #[default]
    Automatic,
    /// Nothing: the ground stays as it is painted.
    Nothing,
    /// The layer of this name.
    Layer(String),
}

/// Words in a layer's name that make it a river's edge by default.
const EDGE_WORDS: [&str; 6] = ["sand", "gravel", "mud", "pebble", "shingle", "silt"];
/// Words in a layer's name that make it the stones along a river's edge.
const STONE_WORDS: [&str; 5] = ["gravel", "pebble", "stone", "shingle", "cobble"];

/// The names of `terrain`'s layers, by slot.
fn layer_names(world: &World, terrain: InstanceId) -> impl Iterator<Item = (usize, String)> {
    axcenity_terrain::materials::layers(world, terrain)
        .into_iter()
        .map(|layer| {
            world
                .get(layer)
                .map(|i| i.name().to_owned())
                .unwrap_or_default()
        })
        .enumerate()
}

/// Whether `terrain`'s layer in `slot` covers by its rule only near water.
fn keeps_to_water(world: &World, terrain: InstanceId, slot: usize) -> bool {
    axcenity_terrain::materials::layers(world, terrain)
        .get(slot)
        .and_then(|&layer| world.get(layer))
        .and_then(axcenity_terrain::materials::LayerRule::of)
        .is_some_and(|rule| rule.max_water < axcenity_terrain::materials::NO_LIMIT)
}

impl RiverEdge {
    /// The slot of the layer scattered in spots of stones along the edge
    /// (`edge`, the edge's own slot): with the edge picked automatically,
    /// the terrain's first other layer named for gravel, pebbles, stones,
    /// shingle or cobbles; none with a layer picked by hand or nothing.
    pub fn stones(&self, world: &World, terrain: InstanceId, edge: Option<usize>) -> Option<usize> {
        if *self != RiverEdge::Automatic {
            return None;
        }
        layer_names(world, terrain)
            .find(|(slot, name)| {
                let name = name.to_lowercase();
                Some(*slot) != edge && STONE_WORDS.iter().any(|word| name.contains(word))
            })
            .map(|(slot, _)| slot)
    }

    /// The slot of the layer it paints on `terrain`, and that layer's name.
    pub fn layer(&self, world: &World, terrain: InstanceId) -> Option<(usize, String)> {
        let mut names = layer_names(world, terrain);
        match self {
            RiverEdge::Nothing => None,
            RiverEdge::Layer(wanted) => names.find(|(_, name)| name == wanted),
            // A layer that already lays itself along the water (a bank's
            // mud) is left to its rule: painting it too would give the
            // river an even band of it.
            RiverEdge::Automatic => names.find(|(slot, name)| {
                let name = name.to_lowercase();
                EDGE_WORDS.iter().any(|word| name.contains(word))
                    && !keeps_to_water(world, terrain, *slot)
            }),
        }
    }
}

impl Default for RiverTool {
    fn default() -> Self {
        RiverTool {
            width: RIVER_WIDTH,
            depth: RIVER_DEPTH,
            bank_slope: BANK_SLOPE,
            edge: RiverEdge::Automatic,
            points: Vec::new(),
            earth: None,
        }
    }
}

impl TerrainStudio {
    /// The River tool's panel: the next river's width, depth, banks and
    /// edge.
    pub(super) fn river_settings(&mut self, ui: &mut egui::Ui, world: &World, terrain: InstanceId) {
        let start = RiverTool::default();
        let river = &mut self.river;
        section(ui, tr("River"), |ui| {
            responsive::form(ui, "river", |ui| {
                field_number(ui, tr("Width"), &mut river.width, start.width)
                    .on_hover_text(tr("How wide the river is from bank to bank."));
                numeric::scrub_with(
                    ui,
                    "river.width",
                    &mut river.width,
                    &numeric::Scrub {
                        range: [2.0, 200.0],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Log,
                    },
                );
                ui.end_row();
                field_number(ui, tr("Depth"), &mut river.depth, start.depth)
                    .on_hover_text(tr("How deep the water is in the middle."));
                numeric::scrub_with(
                    ui,
                    "river.depth",
                    &mut river.depth,
                    &numeric::Scrub {
                        range: [0.25, 40.0],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Log,
                    },
                );
                ui.end_row();
                field_number(ui, tr("Banks"), &mut river.bank_slope, start.bank_slope)
                    .on_hover_text(tr(
                        "How steep the banks are: across for each unit up. 1 in 3 is a grassy bank, 1 in 1 a steep cut.",
                    ));
                numeric::scrub_with(
                    ui,
                    "river.bank_slope",
                    &mut river.bank_slope,
                    &numeric::Scrub {
                        range: [STEEPEST_SIDE, GENTLEST_SIDE],
                        unit: "across per unit up",
                        default: None,
                        scale: numeric::Scale::Linear,
                    },
                );
                ui.end_row();
                field_reset(ui, tr("Edge"), &mut river.edge, start.edge.clone()).on_hover_text(tr(
                    "What the water's edge is painted with: sand, gravel or mud.",
                ));
                // Only "Automatic" in the box, so it fits; which layer it
                // takes is on hover.
                let automatic = tr("Automatic").to_owned();
                let takes = match RiverEdge::Automatic.layer(world, terrain) {
                    Some((_, name)) => tr_args("Automatic: {layer}", &[("layer", &name)]),
                    None => tr("Automatic: no sand, gravel or mud layer").to_owned(),
                };
                let names: Vec<String> = axcenity_terrain::materials::layers(world, terrain)
                    .into_iter()
                    .filter_map(|layer| world.get(layer).map(|i| i.name().to_owned()))
                    .collect();
                let shown = match &river.edge {
                    RiverEdge::Automatic => automatic.clone(),
                    RiverEdge::Nothing => tr("Nothing").to_owned(),
                    RiverEdge::Layer(name) => name.clone(),
                };
                egui::ComboBox::from_id_salt("river edge")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut river.edge, RiverEdge::Automatic, automatic)
                            .on_hover_text(&takes);
                        ui.selectable_value(&mut river.edge, RiverEdge::Nothing, tr("Nothing"));
                        for name in names {
                            let option = RiverEdge::Layer(name.clone());
                            ui.selectable_value(&mut river.edge, option, name);
                        }
                    })
                    .response
                    .on_hover_text(&takes);
                ui.end_row();
                TerrainStudio::plant_banks_row(ui, world, terrain, &mut self.plant_banks);
            });
            let next = match river.points.len() {
                0 => tr("Click where the river starts."),
                1 => tr("Click along where it runs."),
                _ => tr(
                    "Click on, or double-click or press Enter to dig it. The blue outline is what will be made. Backspace takes back a point; Esc lets go.",
                ),
            };
            ui.add_space(4.0);
            ui.label(egui::RichText::new(next).weak());
            if let (false, Some((dug, built))) = (river.points.is_empty(), river.earth) {
                let volume =
                    |v: f32| axcenity_editor_kit::lengths::volume_text(f64::from(v).round());
                ui.label(
                    egui::RichText::new(tr_args(
                        "This one digs {dug} and builds up {built}.",
                        &[("dug", &volume(dug)), ("built", &volume(built))],
                    ))
                    .weak(),
                );
            }
        });
    }
}
