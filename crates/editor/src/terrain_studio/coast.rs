//! The Coast tool's settings (`terrain::coast`): the ground along a
//! waterline shaped as a beach, a cliff or a quay. The clicks are
//! `app/terrain/coasts.rs`.

use super::*;
use axcenity_render::glam::Vec3;
use axcenity_terrain::coast::{BEACH_WIDTH, CLIFF_HEIGHT, Shore};

/// The Coast tool's settings and the points clicked so far.
#[derive(Clone, Debug, PartialEq)]
pub struct CoastTool {
    pub shore: Shore,
    /// How far inland a beach runs.
    pub width: f32,
    /// How high over the water a cliff stands.
    pub height: f32,
    /// Paint a beach with the terrain's sand layer, a cliff's face with
    /// its rock layer.
    pub paint: bool,
    /// Along the waterline so far (world, on the ground), in the order
    /// clicked.
    pub points: Vec<Vec3>,
    /// The earth the coast so far would dig and build up, for the panel.
    pub earth: Option<(f32, f32)>,
}

impl Default for CoastTool {
    fn default() -> Self {
        CoastTool {
            shore: Shore::Beach,
            width: BEACH_WIDTH,
            height: CLIFF_HEIGHT,
            paint: true,
            points: Vec::new(),
            earth: None,
        }
    }
}

/// Words in a layer's name that make it a beach's or a cliff's paint.
const SAND_WORDS: [&str; 3] = ["sand", "shingle", "pebble"];
const ROCK_WORDS: [&str; 5] = ["rock", "cliff", "stone", "granite", "chalk"];

impl CoastTool {
    /// The slot of the layer it paints on `terrain` (sand for a beach,
    /// rock for a cliff, none for a quay) and that layer's name.
    pub fn paint_layer(&self, world: &World, terrain: InstanceId) -> Option<(usize, String)> {
        let words: &[&str] = match self.shore {
            _ if !self.paint => return None,
            Shore::Beach => &SAND_WORDS,
            Shore::Cliff => &ROCK_WORDS,
            Shore::Quay => return None,
        };
        axcenity_terrain::materials::layers(world, terrain)
            .into_iter()
            .map(|layer| {
                world
                    .get(layer)
                    .map(|i| i.name().to_owned())
                    .unwrap_or_default()
            })
            .enumerate()
            .find(|(_, name)| {
                let name = name.to_lowercase();
                words.iter().any(|word| name.contains(word))
            })
    }
}

/// A shore's name, as the panel and the preview say it.
pub fn shore_label(shore: Shore) -> &'static str {
    match shore {
        Shore::Beach => tr("Beach"),
        Shore::Cliff => tr("Cliff"),
        Shore::Quay => tr("Quay"),
    }
}

impl TerrainStudio {
    /// The Coast tool's panel: Beach, Cliff or Quay, then its size and
    /// paint.
    pub(super) fn coast_settings(&mut self, ui: &mut egui::Ui, world: &World, terrain: InstanceId) {
        let start = CoastTool::default();
        let painted = self.coast.paint_layer(world, terrain);
        let coast = &mut self.coast;
        section(ui, tr("Coast"), |ui| {
            responsive::form(ui, "coast", |ui| {
                field_reset(ui, tr("Make"), &mut coast.shore, start.shore);
                widgets::segmented(
                    ui,
                    &mut coast.shore,
                    &[
                        (Shore::Beach, Some(icons::UMBRELLA), tr("Beach")),
                        (Shore::Cliff, Some(icons::MOUNTAINS), tr("Cliff")),
                        (Shore::Quay, Some(icons::ANCHOR), tr("Quay")),
                    ],
                );
                ui.end_row();
                match coast.shore {
                    Shore::Beach => {
                        field_number(ui, tr("Width"), &mut coast.width, start.width)
                            .on_hover_text(tr("How far inland the beach runs from the water."));
                        numeric::scrub_with(
                            ui,
                            "coast.width",
                            &mut coast.width,
                            &numeric::Scrub {
                                range: [4.0, 200.0],
                                unit: "units",
                                default: None,
                                scale: numeric::Scale::Log,
                            },
                        );
                        ui.end_row();
                    }
                    Shore::Cliff => {
                        field_number(ui, tr("Height"), &mut coast.height, start.height)
                            .on_hover_text(tr("How high the cliff stands over the water."));
                        numeric::scrub_with(
                            ui,
                            "coast.height",
                            &mut coast.height,
                            &numeric::Scrub {
                                range: [1.0, 120.0],
                                unit: "units",
                                default: None,
                                scale: numeric::Scale::Log,
                            },
                        );
                        ui.end_row();
                    }
                    Shore::Quay => {}
                }
                if coast.shore != Shore::Quay {
                    field_reset(ui, tr("Paint"), &mut coast.paint, start.paint).on_hover_text(
                        tr("Paint a beach with the terrain's sand layer, a cliff's face with its rock layer."),
                    );
                    let text = match &painted {
                        Some((_, name)) => name.clone(),
                        None if coast.shore == Shore::Beach => {
                            tr("No sand layer on this terrain").to_owned()
                        }
                        None => tr("No rock layer on this terrain").to_owned(),
                    };
                    ui.checkbox(&mut coast.paint, text);
                    ui.end_row();
                }
            });
            let next = match coast.points.len() {
                0 => tr("Click on the water's edge where the coast starts."),
                1 => tr("Click along the water's edge."),
                _ => tr(
                    "Click on, or double-click or press Enter to shape it. The blue outline is what will be made. Backspace takes back a point; Esc lets go.",
                ),
            };
            ui.add_space(4.0);
            ui.label(egui::RichText::new(next).weak());
            if let (false, Some((dug, built))) = (coast.points.is_empty(), coast.earth) {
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
