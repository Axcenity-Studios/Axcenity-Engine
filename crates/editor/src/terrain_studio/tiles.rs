//! The Tiles section: grow the landscape with more Terrains of the same
//! size, edge to edge (`axcenity_terrain::tiles`, `docs/terrain.md`).

use axcenity_locale::{tr, tr_args};
use axcenity_terrain::tiles::{self, Side};

use super::*;

impl TerrainStudio {
    /// How many tiles the landscape has, how a new one is filled, and an
    /// Add button for each side of this tile (off where one is already).
    pub(super) fn tiles_section(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        let count = tiles::connected(world, terrain).len();
        let free = tiles::free_sides(world, terrain);
        section_folded(ui, tr("Tiles"), |ui| {
            hint(
                ui,
                &match count {
                    1 => tr("One tile. Add another beside it to grow the landscape: same size, edge to edge.").to_owned(),
                    n => tr_args("This landscape has {n} tiles.", &[("n", &n)]),
                },
            );
            responsive::form(ui, "terrain tile fill", |ui| {
                field_reset(
                    ui,
                    tr("New ground"),
                    &mut self.tile_fill,
                    TerrainStudio::default().tile_fill,
                );
                widgets::segmented(
                    ui,
                    &mut self.tile_fill,
                    &[
                        (TileFill::Continue, None, tr("Continues it")),
                        (TileFill::Flat, None, tr("Flat")),
                    ],
                );
                ui.end_row();
            });
            let busy = self.job.is_some();
            let mut button = |ui: &mut egui::Ui, side: Side| {
                let open = free.contains(&side) && !busy;
                let tip = if busy {
                    tr("Wait for the job to finish.").to_owned()
                } else if open {
                    tr_args(
                        "Add a tile on this tile's {side} side.",
                        &[("side", &side.label())],
                    )
                } else {
                    tr_args(
                        "There's already a terrain on the {side} side.",
                        &[("side", &side.label())],
                    )
                };
                let clicked = ui
                    .add_enabled(
                        open,
                        widgets::button(Role::Secondary, Some(icons::PLUS), side.label(), &palette),
                    )
                    .on_hover_text(tip)
                    .on_disabled_hover_text(if busy {
                        tr("Wait for the job to finish.")
                    } else {
                        tr("That side already has a terrain.")
                    })
                    .clicked();
                if clicked {
                    actions.push(TerrainAction::AddTile(side));
                }
            };
            // Laid out as seen from above, -Z away from the viewer.
            egui::Grid::new(("terrain tiles", terrain))
                .num_columns(3)
                .spacing([4.0, 4.0])
                .show(ui, |ui| {
                    ui.label("");
                    button(ui, Side::NegZ);
                    ui.label("");
                    ui.end_row();
                    button(ui, Side::NegX);
                    ui.label(
                        egui::RichText::new(tr("This tile"))
                            .size(theme::type_scale::SMALL)
                            .color(palette.text_weak),
                    );
                    button(ui, Side::PosX);
                    ui.end_row();
                    ui.label("");
                    button(ui, Side::PosZ);
                    ui.label("");
                    ui.end_row();
                });
        });
    }
}
