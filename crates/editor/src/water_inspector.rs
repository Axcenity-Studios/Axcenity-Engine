//! The water presets' row in Properties (`docs/rendering/water.md`): for a
//! selected WaterVolume, or a Terrain, one click gives its water the look
//! of a calm lake, a sheltered harbor, a river, the open ocean or a stormy
//! one (`axcenity_core::water::presets`, which scripts apply with
//! `ApplyWaterPreset`), as an undoable edit.

use axcenity_core::water::presets::{WATER_PRESETS, WaterPreset};
use axcenity_core::{ClassName, InstanceId, World};
use eframe::egui;

use crate::theme::{self, icons};

/// The water the selection's presets would set: a selected WaterVolume or
/// Terrain.
pub fn water_for(world: &World, selected: Option<InstanceId>) -> Option<InstanceId> {
    selected.filter(|&id| {
        world.get(id).is_some_and(|instance| {
            matches!(
                instance.class(),
                ClassName::WaterVolume | ClassName::Terrain
            )
        })
    })
}

/// Draws the row; the preset clicked, if any.
pub fn show(ui: &mut egui::Ui) -> Option<&'static WaterPreset> {
    let palette = theme::palette(ui.ctx());
    let mut picked = None;
    ui.add_space(theme::space::M);
    egui::CollapsingHeader::new(
        egui::RichText::new(theme::with_icon(icons::WAVES, "Water Presets"))
            .family(theme::heading_family())
            .color(palette.text_strong),
    )
    .id_salt("water_presets")
    .default_open(true)
    .show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for preset in &WATER_PRESETS {
                if ui.button(preset.name).on_hover_text(preset.about).clicked() {
                    picked = Some(preset);
                }
            }
        });
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::Value;

    #[test]
    fn a_volume_or_a_terrain_takes_presets_and_a_part_doesnt() {
        let mut world = World::new();
        let volume = world.create(ClassName::WaterVolume).unwrap();
        let terrain = world.create(ClassName::Terrain).unwrap();
        let part = world.create(ClassName::Part).unwrap();
        assert_eq!(water_for(&world, Some(volume)), Some(volume));
        assert_eq!(water_for(&world, Some(terrain)), Some(terrain));
        assert_eq!(water_for(&world, Some(part)), None);
        assert_eq!(water_for(&world, None), None);
        WATER_PRESETS[0].apply(&mut world, volume).unwrap();
        assert_eq!(
            world.get(volume).unwrap().property("WaveLength"),
            Some(&Value::Number(WATER_PRESETS[0].wave_length))
        );
    }
}
