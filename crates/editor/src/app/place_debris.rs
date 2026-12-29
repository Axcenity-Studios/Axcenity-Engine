//! The Place panel's Rocks and wood group (`place_browser.rs`): a tile per
//! kind of piece Insert ▸ Nature ▸ Rocks and wood makes (boulders to
//! pebbles, sticks to stumps), each pictured as the forest's. Armed, its
//! ghost (the piece itself, made quickly in memory) lies on the ground
//! under the mouse (`,` and `.` turn it) and a row under the tile picks the
//! environment new pieces are made for, as the menu's "Made for" does; a
//! click writes the next variant's files into the project and drops it
//! there ([`EditorApp::put_debris`]).

use std::sync::OnceLock;

use axcenity_locale::tr;
use axcenity_procedural::debris::{self, Detail, Environment, Kind};

use super::*;

/// Each kind the group lists: its id in the panel (`debris:Boulder`) and
/// its kind. The ids are made once (a `&'static str` each, as every
/// tile's id is).
pub(in crate::app) fn kinds() -> &'static [(&'static str, Kind)] {
    static KINDS: OnceLock<Vec<(&'static str, Kind)>> = OnceLock::new();
    KINDS.get_or_init(|| {
        Kind::ALL
            .into_iter()
            .map(|kind| {
                let id: &'static str =
                    Box::leak(format!("{}{}", DEBRIS, kind.name()).into_boxed_str());
                (id, kind)
            })
            .collect()
    })
}

/// What a Rocks and wood tile's id starts with.
pub(in crate::app) const DEBRIS: &str = "debris:";

/// The kind a Rocks and wood tile's id names.
pub(in crate::app) fn kind_of(piece: &str) -> Option<Kind> {
    kinds()
        .iter()
        .find(|(id, _)| *id == piece)
        .map(|(_, kind)| *kind)
}

/// `kind`'s usual longest side, as a tile's badge shows it: to a tenth of
/// the length unit shown (a pebble's `0.1 m`, a boulder's `1.8 m`), since
/// each picture is framed to fit and so shows no size. With lengths shown
/// in the world's own units, in metres: a bare `5` says nothing of size.
pub(in crate::app) fn size_label(kind: Kind) -> String {
    use axcenity_core::units::{LengthUnit, format_length};
    let unit = match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Units => LengthUnit::Metres,
        unit => unit,
    };
    let per = unit.in_units();
    let tenths = if unit == LengthUnit::Millimetres {
        1.0
    } else {
        10.0
    };
    let units = f64::from(kind.default_size());
    format_length(
        ((units / per * tenths).round() / tenths).max(1.0 / tenths) * per,
        unit,
    )
}

/// `kind`'s ghost model for `environment`: its first variant, made at low
/// detail (quick, while the mouse waits) and kept in `assets` in memory
/// under a name of its own, never written; its `MeshId` and size.
pub(in crate::app) fn ghost_model(
    assets: &axcenity_assets::Assets,
    kind: Kind,
    environment: Environment,
) -> Option<(String, Vector3)> {
    let mesh_id = format!(
        ":runtime/place-debris/{}.glb",
        super::debris::debris_stem(kind, environment, 0)
    );
    let model = match assets.model_slot(&mesh_id) {
        axcenity_assets::Slot::Ready(model) => model,
        _ => {
            let recipe = axcenity_procedural::debris::DebrisRecipe {
                detail: Detail::Low,
                ..super::debris::variant_recipe(kind, environment, 0)
            };
            let model = debris::generate(&recipe).to_model(&recipe).ok()?;
            assets.insert(&mesh_id, model)
        }
    };
    let [x, y, z] = model.size;
    Some((mesh_id, Vector3::new(x, y, z)))
}

impl EditorApp {
    /// Under the picked Rocks and wood tile: the environment new pieces
    /// are made for (the Insert ▸ Nature menu's "Made for"), on a panel of
    /// its own.
    pub(in crate::app) fn place_debris_row(&mut self, ui: &mut egui::Ui) {
        if !self
            .placing
            .as_ref()
            .is_some_and(|placing| kind_of(placing.piece).is_some())
        {
            return;
        }
        let picked = self.debris_environment();
        let palette = theme::palette(ui.ctx());
        let mut chosen = None;
        egui::Frame::new()
            .fill(palette.control_hover.gamma_multiply(0.6))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                crate::widgets::section_label(ui, tr("Made for"));
                ui.horizontal_wrapped(|ui| {
                    for environment in Environment::ALL {
                        let label = format!(
                            "{}  {}",
                            crate::debris_studio::environment_icon(environment),
                            tr(environment.name())
                        );
                        if crate::widgets::chip(ui, &label, environment == picked)
                            .on_hover_text(tr(environment.description()))
                            .clicked()
                        {
                            chosen = Some(environment);
                        }
                    }
                });
            });
        ui.add_space(8.0);
        if let Some(environment) = chosen {
            self.debris_environment = Some(environment);
            // The ghost is made again for it.
            if let Some(placing) = self.placing.as_mut() {
                placing.look = None;
            }
            self.viewport.ghost.clear();
        }
    }
}
