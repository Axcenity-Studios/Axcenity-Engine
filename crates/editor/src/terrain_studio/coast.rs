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
    /// Paint a beach with sand or shingle, a cliff's face with the
    /// terrain's rock layer.
    pub paint: bool,
    /// What a painted beach is made of.
    pub beach: BeachGround,
    /// Stand rock models along a cliff's top edge and against its face
    /// (`terrain::coast_rocks`).
    pub rocks: bool,
    /// Along the waterline so far (world, on the ground), in the order
    /// clicked.
    pub points: Vec<Vec3>,
    /// The earth the coast so far would dig and build up, for the panel.
    pub earth: Option<(f32, f32)>,
    /// Put that sea on the side of the line it wouldn't choose.
    pub swap_sea: bool,
}

impl Default for CoastTool {
    fn default() -> Self {
        CoastTool {
            shore: Shore::Beach,
            width: BEACH_WIDTH,
            height: CLIFF_HEIGHT,
            paint: true,
            beach: BeachGround::Sand,
            rocks: true,
            points: Vec::new(),
            earth: None,
            swap_sea: false,
        }
    }
}

/// Whether `terrain` has no water yet: its flood is off, or under all of
/// its ground (as a new terrain's is). Its painted ponds and rivers don't
/// count. The Coast tool then makes a sea along its line (`terrain::sea`).
pub fn no_sea(world: &World, terrain: InstanceId) -> bool {
    let Some(instance) = world.get(terrain) else {
        return true;
    };
    if instance.property("Water").and_then(Value::as_bool) != Some(true) {
        return true;
    }
    let level = instance
        .property("WaterLevel")
        .and_then(Value::as_number)
        .unwrap_or(0.0) as f32;
    let (Some(placement), Some(data)) = (
        axcenity_terrain::Placement::of(instance),
        world.terrain(terrain),
    ) else {
        return true;
    };
    let level = placement.height_of(level);
    data.heights().iter().all(|&height| height >= level)
}

/// What a beach is painted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeachGround {
    /// Pale sand ([`presets::BEACH_SAND`]).
    Sand,
    /// Pebbles ([`presets::SHINGLE`]).
    Shingle,
}

impl BeachGround {
    /// Words in a layer's name that make it this ground: a plain "Sand"
    /// layer is the landscape's sand, browner than a sea beach's, so it
    /// doesn't count.
    fn words(self) -> &'static [&'static str] {
        match self {
            BeachGround::Sand => &["beach", "dune", "white sand"],
            BeachGround::Shingle => &["shingle", "pebble", "gravel"],
        }
    }

    /// The layer the Coast tool adds when the terrain has none.
    pub fn preset(self) -> LayerPreset {
        match self {
            BeachGround::Sand => presets::BEACH_SAND,
            BeachGround::Shingle => presets::SHINGLE,
        }
    }
}

/// Words in a layer's name that make it a cliff's paint.
const ROCK_WORDS: [&str; 5] = ["rock", "cliff", "stone", "granite", "chalk"];

impl CoastTool {
    /// The slot of the layer it paints on `terrain` (sand or shingle for
    /// a beach, rock for a cliff, none for a quay) and that layer's name.
    pub fn paint_layer(&self, world: &World, terrain: InstanceId) -> Option<(usize, String)> {
        let words: &[&str] = match self.shore {
            _ if !self.paint => return None,
            Shore::Beach => self.beach.words(),
            Shore::Cliff => &ROCK_WORDS,
            Shore::Quay => return None,
        };
        layer_named(world, terrain, words)
    }

    /// The layer a cliff paints over the strips of beach at its foot: the
    /// terrain's gravel, if it has one.
    pub fn foot_layer(&self, world: &World, terrain: InstanceId) -> Option<usize> {
        if !self.paint || self.shore != Shore::Cliff {
            return None;
        }
        layer_named(world, terrain, BeachGround::Shingle.words()).map(|(slot, _)| slot)
    }

    /// The layer a painted beach adds to `terrain` first, because it has
    /// none of its ground.
    pub fn layer_to_add(&self, world: &World, terrain: InstanceId) -> Option<LayerPreset> {
        (self.paint && self.shore == Shore::Beach && self.paint_layer(world, terrain).is_none())
            .then(|| self.beach.preset())
    }
}

/// The first of `terrain`'s layers whose name has one of `words` in it
/// (in any case): its slot and name.
fn layer_named(world: &World, terrain: InstanceId, words: &[&str]) -> Option<(usize, String)> {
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
        let adds = self.coast.layer_to_add(world, terrain);
        let making_sea = no_sea(world, terrain);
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
                if coast.shore == Shore::Beach {
                    field_reset(ui, tr("Ground"), &mut coast.beach, start.beach)
                        .on_hover_text(tr("Pale sand, darker where it's wet, or pebbles."));
                    widgets::segmented(
                        ui,
                        &mut coast.beach,
                        &[
                            (BeachGround::Sand, None, tr("Sand")),
                            (BeachGround::Shingle, None, tr("Shingle")),
                        ],
                    );
                    ui.end_row();
                }
                if coast.shore == Shore::Cliff {
                    field_reset(ui, tr("Rocks"), &mut coast.rocks, start.rocks).on_hover_text(
                        tr("Build the cliff's face from tall rock blocks stepping in and out, with a dark wet band along the waterline and rubble at its foot, and lay the soil over the top blocks. They're models written into the project's assets/debris folder."),
                    );
                    to_edge(ui, |ui| {
                        ui.checkbox(&mut coast.rocks, tr("Build its face from rock blocks"))
                    });
                    ui.end_row();
                }
                if coast.shore != Shore::Quay {
                    field_reset(ui, tr("Paint"), &mut coast.paint, start.paint).on_hover_text(
                        tr("Paint a beach with its sand or shingle (added as a layer if the terrain has none), a cliff's face with the terrain's rock layer."),
                    );
                    let text = match (&painted, adds) {
                        (Some((_, name)), _) => name.clone(),
                        (None, Some(preset)) => {
                            tr_args("{layer} (adds the layer)", &[("layer", &preset.name)])
                        }
                        (None, None) if coast.shore == Shore::Beach => {
                            tr("No sand layer on this terrain").to_owned()
                        }
                        (None, None) => tr("No rock layer on this terrain").to_owned(),
                    };
                    to_edge(ui, |ui| ui.checkbox(&mut coast.paint, text));
                    ui.end_row();
                }
            });
            let next = match (coast.points.len(), making_sea) {
                (0, false) => tr("Click on the water's edge where the coast starts."),
                (1, false) => tr("Click along the water's edge."),
                (0, true) => tr(
                    "There's no sea yet: click where it should meet the land. The land on one side of the line is lowered and filled as the sea.",
                ),
                (1, true) => tr("Click along where the sea meets the land."),
                (_, false) => tr(
                    "Click on, or double-click or press Enter to shape it. The blue outline is what will be made. Backspace takes back a point; Esc lets go.",
                ),
                (_, true) => tr(
                    "Click on, or double-click or press Enter to make it. The dashed outline is the sea, the blue one the coast. Backspace takes back a point; Esc lets go.",
                ),
            };
            ui.add_space(4.0);
            ui.label(egui::RichText::new(next).weak());
            if making_sea && coast.points.len() >= 2 {
                let palette = theme::palette(ui.ctx());
                if ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icons::ARROWS_LEFT_RIGHT),
                        tr("Put the sea on the other side"),
                        &palette,
                    ))
                    .clicked()
                {
                    coast.swap_sea = !coast.swap_sea;
                }
            }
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
