//! The Climate's section in Properties (`docs/world/climate.md`): biome
//! presets, season overrides, what the climate is doing on its Day, a week's
//! forecast and Preview Day. The climate only runs during Play, so Preview
//! writes the chosen day's Weather and Season into the edit world once, as
//! an undoable edit.

use axcenity_core::climate::{BIOME_NAMES, ClimateConfig, SEASON_NAMES, find_climate};
use axcenity_core::{ClassName, InstanceId, Value, World};
use eframe::egui;

use crate::theme::{self, icons};

/// What the section asks the editor to do.
#[derive(Clone, Debug, PartialEq)]
pub enum ClimateInspectorAction {
    /// Set the Biome and rewrite the ClimateSeasons with it.
    ApplyBiome(&'static str),
    /// Add a ClimateSeason for each season without one.
    AddSeasonOverrides,
    /// Set the Day and write that day's weather and season.
    Preview(f64),
}

/// The Climate the selection belongs to: the selected Climate, the
/// Climate a selected ClimateSeason is in, or Lighting's first.
pub fn climate_for(world: &World, selected: Option<InstanceId>) -> Option<InstanceId> {
    let instance = selected.and_then(|id| world.get(id))?;
    match instance.class() {
        ClassName::Climate => selected,
        ClassName::ClimateSeason => instance.parent().filter(|&parent| {
            world
                .get(parent)
                .is_some_and(|p| p.class() == ClassName::Climate)
        }),
        ClassName::Lighting => find_climate(world),
        _ => None,
    }
}

/// Draws the section for `climate`.
pub fn show(
    ui: &mut egui::Ui,
    world: &World,
    climate: InstanceId,
) -> Option<ClimateInspectorAction> {
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    let instance = world.get(climate)?;
    let mut config = ClimateConfig::read(world, climate);
    if config.seed == 0 {
        config.seed = 1;
    }
    let day = instance
        .property("Day")
        .and_then(Value::as_number)
        .filter(|day| day.is_finite())
        .unwrap_or(0.0);
    let biome = match instance.property("Biome") {
        Some(Value::EnumItem(item)) => item.item.clone(),
        _ => String::new(),
    };

    ui.add_space(theme::space::M);
    egui::CollapsingHeader::new(
        egui::RichText::new(theme::with_icon(icons::THERMOMETER, "Climate"))
            .family(theme::heading_family())
            .color(palette.text_strong),
    )
    .id_salt("climate_inspector")
    .default_open(true)
    .show(ui, |ui| {
        ui.label(
            egui::RichText::new("Biome")
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
        );
        ui.horizontal_wrapped(|ui| {
            for name in BIOME_NAMES {
                if ui
                    .selectable_label(biome == name, name)
                    .on_hover_text("Use this biome's seasons and rewrite any ClimateSeasons with them")
                    .clicked()
                {
                    action = Some(ClimateInspectorAction::ApplyBiome(name));
                }
            }
        });
        if ui
            .small_button("Customize Seasons")
            .on_hover_text("Add a ClimateSeason for each season, filled with the biome's values, to tune one by one")
            .clicked()
        {
            action = Some(ClimateInspectorAction::AddSeasonOverrides);
        }

        // What the climate is doing on its Day.
        ui.add_space(theme::space::S);
        let state = config.state(day);
        let hour = day.rem_euclid(1.0) * 24.0;
        ui.label(format!(
            "Day {:.0}, {:02.0}:{:02.0}: {} ({:.0}%), {:.1} °C / {:.0} °F",
            day.floor(),
            hour.floor(),
            (hour.fract() * 60.0).floor(),
            SEASON_NAMES[state.place.season],
            state.place.progress * 100.0,
            state.temperature,
            state.temperature * 9.0 / 5.0 + 32.0,
        ));
        match state.phase {
            Some(phase) => ui.label(format!(
                "{} falling at {:.0}%",
                phase.name(),
                state.intensity * 100.0
            )),
            None => ui.label(egui::RichText::new("Dry").color(palette.text_weak)),
        };
        // What lies, as Play or Preview Day last worked it out.
        let depth = |name| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .unwrap_or(0.0)
        };
        let (open, canopy) = (depth("SnowDepth"), depth("CanopySnowDepth"));
        if open > 0.0 || canopy > 0.0 {
            ui.label(format!(
                "Snow {:.2} studs in the open, {:.2} under trees",
                open, canopy
            ));
        }

        // A week's forecast.
        ui.add_space(theme::space::XS);
        ui.label(
            egui::RichText::new("Forecast")
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
        );
        egui::Grid::new("climate_forecast")
            .num_columns(4)
            .spacing([theme::space::S, 2.0])
            .show(ui, |ui| {
                for line in config.forecast(day, 7) {
                    ui.label(format!("Day {:.0}", line.day));
                    ui.label(line.season);
                    ui.label(format!("{:.0} to {:.0} °C", line.low, line.high));
                    ui.label(match line.phase {
                        Some(phase) => format!("{} {:.0} h", phase.name(), line.storm_hours),
                        None => "Dry".to_owned(),
                    });
                    ui.end_row();
                }
            });

        // Preview Day.
        ui.add_space(theme::space::S);
        let year = config.year_length();
        let mut preview = day.rem_euclid(year);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Preview Day").color(palette.text_weak));
            let response = ui.add(
                egui::Slider::new(&mut preview, 0.0..=year)
                    .clamping(egui::SliderClamping::Always)
                    .fixed_decimals(2),
            );
            if response.drag_stopped() || (response.changed() && !response.dragged()) {
                // Keep the year it's in.
                let base = day - day.rem_euclid(year);
                action = Some(ClimateInspectorAction::Preview(base + preview));
            }
        })
        .response
        .on_hover_text(
            "Shows the Weather and Season of a day of the year here in the editor. \
             The climate itself runs during Play, from the Climate's Day.",
        );
    });
    action
}

/// Does `action` to `climate`. Returns whether the world changed.
pub fn apply_action(
    world: &mut World,
    climate: InstanceId,
    action: ClimateInspectorAction,
) -> bool {
    match action {
        ClimateInspectorAction::ApplyBiome(name) => {
            axcenity_core::climate::apply_biome(world, climate, name).is_ok()
        }
        ClimateInspectorAction::AddSeasonOverrides => {
            axcenity_core::climate::add_season_overrides(world, climate).is_ok()
        }
        ClimateInspectorAction::Preview(day) => {
            if world
                .set_property(climate, "Day", Value::Number(day))
                .is_err()
            {
                return false;
            }
            axcenity_core::climate::preview(world);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_set_the_biome_add_seasons_and_preview_a_day() {
        let mut world = World::new();
        let climate = world.create(ClassName::Climate).unwrap();
        world.set_parent(climate, Some(world.lighting())).unwrap();
        assert_eq!(climate_for(&world, Some(world.lighting())), Some(climate));
        assert!(apply_action(
            &mut world,
            climate,
            ClimateInspectorAction::AddSeasonOverrides
        ));
        let seasons = world.get(climate).unwrap().children().to_vec();
        assert_eq!(seasons.len(), 4);
        assert_eq!(climate_for(&world, Some(seasons[0])), Some(climate));
        assert!(apply_action(
            &mut world,
            climate,
            ClimateInspectorAction::ApplyBiome("Alpine")
        ));
        assert!(apply_action(
            &mut world,
            climate,
            ClimateInspectorAction::Preview(26.5)
        ));
        let season = world
            .get(climate)
            .unwrap()
            .property("CurrentSeason")
            .cloned();
        assert!(
            matches!(season, Some(Value::EnumItem(ref item)) if item.item == "Winter"),
            "{season:?}"
        );
        assert!(axcenity_core::weather::find_weather(&world).is_some());
    }
}
