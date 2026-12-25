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
    /// Its middle so far (world, on the ground), in the order clicked.
    pub points: Vec<Vec3>,
}

impl Default for RiverTool {
    fn default() -> Self {
        RiverTool {
            width: RIVER_WIDTH,
            depth: RIVER_DEPTH,
            bank_slope: BANK_SLOPE,
            points: Vec::new(),
        }
    }
}

impl TerrainStudio {
    /// The River tool's panel: the next river's width, depth and banks.
    pub(super) fn river_settings(&mut self, ui: &mut egui::Ui) {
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
        });
    }
}
