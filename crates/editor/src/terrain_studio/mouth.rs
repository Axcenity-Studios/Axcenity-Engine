//! The Tunnel Mouth tool's settings (`terrain::mouth`): a level cutting
//! into a hill up to an upright face, with the tunnel's opening holed in
//! it. The clicks are `app/terrain/mouths.rs`.

use super::*;

/// The Tunnel Mouth tool's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct MouthTool {
    /// The opening's width and height, in units.
    pub width: f32,
    pub height: f32,
    /// The earth the mouth under the mouse would dig, for the panel.
    pub earth: Option<f32>,
}

/// A single-track road's or railway's opening: 8 units (2.8 m) wide, 6
/// (2.1 m) high.
pub const MOUTH_WIDTH: f32 = 8.0;
pub const MOUTH_HEIGHT: f32 = 6.0;

impl Default for MouthTool {
    fn default() -> Self {
        MouthTool {
            width: MOUTH_WIDTH,
            height: MOUTH_HEIGHT,
            earth: None,
        }
    }
}

impl TerrainStudio {
    /// The Tunnel Mouth tool's panel: the opening's size.
    pub(super) fn mouth_settings(&mut self, ui: &mut egui::Ui) {
        let start = MouthTool::default();
        let mouth = &mut self.mouth;
        section(ui, tr("Tunnel Mouth"), |ui| {
            responsive::form(ui, "tunnel mouth", |ui| {
                field_number(ui, tr("Width"), &mut mouth.width, start.width)
                    .on_hover_text(tr("How wide the tunnel's opening is."));
                numeric::scrub_with(
                    ui,
                    "mouth.width",
                    &mut mouth.width,
                    &numeric::Scrub {
                        range: [2.0, 80.0],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Log,
                    },
                );
                ui.end_row();
                field_number(ui, tr("Height"), &mut mouth.height, start.height)
                    .on_hover_text(tr("How high the tunnel's opening is."));
                numeric::scrub_with(
                    ui,
                    "mouth.height",
                    &mut mouth.height,
                    &numeric::Scrub {
                        range: [2.0, 60.0],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Log,
                    },
                );
                ui.end_row();
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(tr(
                    "Click at the foot of a slope where the tunnel starts. The blue outline is the cutting and the opening at its face.",
                ))
                .weak(),
            );
            if let Some(dug) = mouth.earth {
                let dug = axcenity_editor_kit::lengths::volume_text(f64::from(dug).round());
                ui.label(
                    egui::RichText::new(tr_args("This one digs {dug}.", &[("dug", &dug)])).weak(),
                );
            }
        });
    }
}
