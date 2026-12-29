//! The Climate's sections in Properties (`docs/rendering/climate.md`).
//!
//! **Day and Night**, shown from Lighting, a Climate or a ClimateSeason, in
//! Play too: the date, the clock and the season now, a 24-hour dial with
//! today's daylight on it (drag it to see another time here in the
//! editor), and how long a day, its daylight and its night take in real
//! time. From Lighting it also has the one switch that turns the cycle on
//! (adding a Climate to Lighting) and the few settings most games change:
//! the day's length in minutes, the days in a year, the latitude (how much
//! the days change with the seasons) and whether the seasons bring weather.
//!
//! **Climate**, while editing: biome presets, season overrides, what the
//! climate is doing on its Day, a week's forecast and Preview Day. The
//! climate only runs during Play, so a preview writes the chosen day's
//! Weather, Season and sun into the edit world once, as an undoable edit.

use axcenity_core::climate::{
    BIOME_NAMES, ClimateConfig, SEASON_NAMES, SunDay, YearPlace, clock, find_climate, sun_day_at,
};
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_editor_kit::numeric;
use axcenity_locale::{tr, tr_args};
use eframe::egui;

use crate::theme::{self, icons};

/// What the sections ask the editor to do.
#[derive(Clone, Debug, PartialEq)]
pub enum ClimateInspectorAction {
    /// Set the Biome and rewrite the ClimateSeasons with it.
    ApplyBiome(&'static str),
    /// Add a ClimateSeason for each season without one.
    AddSeasonOverrides,
    /// Set the Day and write that day's weather, season and sun.
    Preview(f64),
    /// Turn the day and night cycle on (adding a Climate to Lighting when
    /// it has none, starting from Lighting's time of day) or off.
    SetCycle(bool),
    /// Set one of the Climate's own settings.
    SetClimate(&'static str, Value),
    /// Set Lighting's `GeographicLatitude`.
    SetLatitude(f64),
    /// Set Lighting's `ClockTime` (hours), with no Climate to run it.
    SetClockTime(f64),
    /// Select the Climate, for all its settings.
    SelectClimate,
}

/// What the Day and Night section is shown for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The Climate it reads, if there is one.
    pub climate: Option<InstanceId>,
    /// Lighting is selected: the switch and the quick settings are shown
    /// (a selected Climate shows them as its own rows).
    pub from_lighting: bool,
}

/// What the sections are shown for with `selected` selected: Lighting
/// (with or without a Climate), a Climate or a ClimateSeason in one.
pub fn shown_for(world: &World, selected: Option<InstanceId>) -> Option<Shown> {
    let from_lighting = selected
        .and_then(|id| world.get(id))
        .is_some_and(|instance| instance.class() == ClassName::Lighting);
    let climate = climate_for(world, selected);
    (climate.is_some() || from_lighting).then_some(Shown {
        climate,
        from_lighting,
    })
}

/// What the sections show with nothing selected: Lighting's (layout A,
/// Paul 2026-12-29: an empty Properties shows the scene's time of day,
/// weather and sun, not a big "Nothing selected").
pub fn shown_for_scene(world: &World) -> Shown {
    Shown {
        climate: find_climate(world),
        from_lighting: true,
    }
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

/// Latitudes to pick from, by how much the days change with the seasons.
fn latitudes() -> [(&'static str, f64); 5] {
    [
        (tr("Equator"), 0.0),
        (tr("Tropics"), 20.0),
        (tr("Mild"), 40.0),
        (tr("North"), 55.0),
        (tr("Arctic"), 68.0),
    ]
}

/// A season's name ([`SEASON_NAMES`]'s), in the editor's language.
fn season_name(season: usize) -> &'static str {
    match SEASON_NAMES.get(season).copied().unwrap_or("Winter") {
        "Spring" => tr("Spring"),
        "Summer" => tr("Summer"),
        "Autumn" => tr("Autumn"),
        _ => tr("Winter"),
    }
}

/// The dial's colours: the sky by day and by night. Fixed rather than the
/// theme's, as a picture of the sky is.
const DAYLIGHT: egui::Color32 = egui::Color32::from_rgb(242, 184, 76);
const NIGHT: egui::Color32 = egui::Color32::from_rgb(52, 66, 112);
const MOON: egui::Color32 = egui::Color32::from_rgb(214, 222, 240);

/// Draws the sections for `shown`; `editing` is off during Play, when they
/// only show the clock as it runs.
pub fn show(
    ui: &mut egui::Ui,
    world: &World,
    shown: Shown,
    editing: bool,
) -> Option<ClimateInspectorAction> {
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    ui.add_space(theme::space::M);
    egui::CollapsingHeader::new(
        egui::RichText::new(theme::with_icon(icons::SUN_HORIZON, tr("Day and Night")))
            .family(theme::heading_family())
            .color(palette.text_strong),
    )
    .id_salt("climate_day_and_night")
    .default_open(true)
    .show(ui, |ui| {
        action = day_and_night(ui, world, shown, editing);
    });
    if editing && let Some(climate) = shown.climate {
        action = climate_section(ui, world, climate).or(action);
    }
    action
}

/// The Day and Night section's body.
fn day_and_night(
    ui: &mut egui::Ui,
    world: &World,
    shown: Shown,
    editing: bool,
) -> Option<ClimateInspectorAction> {
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    let instance = shown.climate.and_then(|id| world.get(id));
    let enabled = instance
        .and_then(|climate| climate.property("Enabled").and_then(Value::as_bool))
        .unwrap_or(false);
    // From Lighting, the switch and the quick settings show in Play too,
    // greyed out: they change the project, so they wait for Stop.
    let quick = shown.from_lighting;
    if quick && !editing {
        ui.label(
            egui::RichText::new(theme::with_icon(
                icons::INFO,
                tr("You're playing: stop the game to turn this on or change it."),
            ))
            .color(palette.warning),
        );
    }
    if quick {
        ui.horizontal(|ui| {
            let mut on = enabled;
            ui.label(tr("Day and night cycle"));
            let toggle = ui.add_enabled_ui(editing, |ui| crate::widgets::toggle(ui, &mut on));
            if toggle
                .inner
                .on_hover_text(tr(
                    "Runs the clock, the seasons and the temperature by themselves during Play, \
                     from a Climate in Lighting",
                ))
                .on_disabled_hover_text(tr("Stop the game to change this."))
                .changed()
            {
                action = Some(ClimateInspectorAction::SetCycle(on));
            }
            if editing && instance.is_some() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(tr("Inspect"))
                        .on_hover_text(tr("Select the Climate to see all its settings"))
                        .clicked()
                    {
                        action = Some(ClimateInspectorAction::SelectClimate);
                    }
                });
            }
        });
    }
    let (Some(climate), Some(instance)) = (shown.climate, instance) else {
        return lighting_clock(ui, world, quick, editing).or(action);
    };
    let config = ClimateConfig::read(world, climate);
    let day = instance
        .property("Day")
        .and_then(Value::as_number)
        .filter(|day| day.is_finite())
        .unwrap_or(0.0);
    let sun = sun_day_at(world, &config, day);
    let calendar = config.calendar(day);
    let hour = day.rem_euclid(1.0) * 24.0;

    // The clock now: the dial, then the date and the sun's times.
    ui.add_space(theme::space::XS);
    ui.horizontal(|ui| {
        if let Some(hour) = dial(ui, hour, &sun, editing) {
            action = Some(ClimateInspectorAction::Preview(day.floor() + hour / 24.0));
        }
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(date_text(
                    calendar.season,
                    calendar.day_of_season,
                    calendar.year,
                ))
                .size(theme::type_scale::HEADING)
                .color(palette.text_strong),
            );
            ui.label(sun_text(&sun));
            let state = config.state(day);
            ui.label(
                egui::RichText::new(format!(
                    "{:.1} °C / {:.0} °F",
                    state.temperature,
                    state.temperature * 9.0 / 5.0 + 32.0
                ))
                .color(palette.text_secondary),
            );
            // One line that follows the switch.
            let (note, color) = if !enabled {
                (
                    tr_args(
                        "The time stays at {time} while you play",
                        &[("time", &clock_text(hour))],
                    ),
                    palette.text_secondary,
                )
            } else if !config.clock_running {
                (
                    tr("Paused: the clock stays at this time").to_owned(),
                    palette.warning,
                )
            } else {
                (
                    tr("Time passes while you play").to_owned(),
                    palette.text_secondary,
                )
            };
            ui.label(egui::RichText::new(note).color(color));
        });
    });

    // How long it all takes in real time.
    let (daylight, night) = config.clock.real_seconds(&sun);
    let endless = tr("never ends");
    let during = |seconds: Option<f64>, hours: f64| match seconds {
        Some(seconds) => duration_text(seconds),
        None if hours > 0.0 => endless.to_owned(),
        None => tr("none").to_owned(),
    };
    let daylight_text = during(daylight, sun.daylight_hours());
    let night_text = during(night, 24.0 - sun.daylight_hours());
    let whole = match (daylight, night) {
        (Some(a), Some(b)) => duration_text(a + b),
        (Some(only), None) | (None, Some(only)) if sun.daylight_hours() % 24.0 == 0.0 => {
            duration_text(only)
        }
        _ => endless.to_owned(),
    };
    ui.label(
        egui::RichText::new(tr_args(
            "A day takes {day} of real time: daylight {daylight}, night {night}",
            &[
                ("day", &whole),
                ("daylight", &daylight_text),
                ("night", &night_text),
            ],
        ))
        .size(theme::type_scale::SMALL)
        .color(palette.text_weak),
    );

    if quick {
        ui.add_space(theme::space::XS);
        let settings = ui.add_enabled_ui(editing, |ui| quick_settings(ui, world, instance));
        action = settings.inner.or(action);
    }
    action
}

/// The section's body with no Climate: Lighting's own time of day on the
/// dial (dragged while editing, as Lighting's `ClockTime`), today's
/// sunrise and sunset, the latitude while editing from Lighting, and what
/// turning the cycle on adds. Until 2026-12-25 it held only that last
/// line, and in Play not even the switch, so it opened to nothing to use
/// (Paul: "I expanded it with nothing there").
fn lighting_clock(
    ui: &mut egui::Ui,
    world: &World,
    quick: bool,
    editing: bool,
) -> Option<ClimateInspectorAction> {
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    let lighting = world.get(world.lighting())?;
    let hour = lighting
        .property("ClockTime")
        .and_then(Value::as_number)
        .filter(|hour| hour.is_finite())
        .unwrap_or(axcenity_core::DEFAULT_CLOCK_TIME)
        .rem_euclid(24.0);
    let sun = clock::sun_day_with(lighting, None);
    ui.add_space(theme::space::XS);
    ui.horizontal(|ui| {
        if let Some(hour) = dial(ui, hour, &sun, editing) {
            action = Some(ClimateInspectorAction::SetClockTime(hour));
        }
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(tr_args(
                    "Time of day {time}",
                    &[("time", &clock_text(hour))],
                ))
                .size(theme::type_scale::HEADING)
                .color(palette.text_strong),
            );
            ui.label(sun_text(&sun));
            // One line, as the switch is (coordinator 2026-12-29: the two
            // lines around the dial were hard to follow).
            ui.label(
                egui::RichText::new(tr_args(
                    "The time stays at {time} while you play",
                    &[("time", &clock_text(hour))],
                ))
                .color(palette.text_secondary),
            );
        });
    });
    if quick {
        let latitude = lighting
            .property("GeographicLatitude")
            .and_then(Value::as_number)
            .unwrap_or(axcenity_core::DEFAULT_LATITUDE);
        ui.add_enabled_ui(editing, |ui| {
            crate::responsive::form(ui, "lighting clock settings", |ui| {
                ui.label(tr("Latitude")).on_hover_text(tr(
                "How far from the equator the world is: the farther, the longer summer days and \
                 the shorter winter ones",
            ));
                let mut shown = latitude;
                let spec = numeric::Scrub {
                    range: [-80.0, 80.0],
                    unit: "°",
                    default: None,
                    scale: numeric::Scale::Linear,
                };
                if numeric::scrub_with(ui, "GeographicLatitude", &mut shown, &spec).changed() {
                    action = Some(ClimateInspectorAction::SetLatitude(shown.round()));
                }
                ui.end_row();
            })
        });
    }
    action
}

/// The settings most games change, on Lighting's Day and Night section.
fn quick_settings(
    ui: &mut egui::Ui,
    world: &World,
    climate: &axcenity_core::Instance,
) -> Option<ClimateInspectorAction> {
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    let number = |name: &str, default: f64| {
        climate
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let lighting = world.get(world.lighting());
    let latitude = lighting
        .and_then(|lighting| lighting.property("GeographicLatitude"))
        .and_then(Value::as_number)
        .unwrap_or(axcenity_core::DEFAULT_LATITUDE);
    crate::responsive::form(ui, "climate quick settings", |ui| {
        ui.label(tr("Day length")).on_hover_text(tr(
            "The real time a full 24-hour day takes, its daylight and night together",
        ));
        let mut minutes = number("DayLength", 1200.0) / 60.0;
        let spec = numeric::Scrub {
            range: [0.1, 1440.0],
            unit: "min",
            default: Some(20.0),
            scale: numeric::Scale::Log,
        };
        if numeric::scrub_with(ui, "DayLength", &mut minutes, &spec).changed() {
            action = Some(ClimateInspectorAction::SetClimate(
                "DayLength",
                Value::Number(minutes * 60.0),
            ));
        }
        ui.end_row();

        ui.label(tr("Days per year")).on_hover_text(tr(
            "Game days from one spring to the next: the four seasons share them",
        ));
        let mut days = number("DaysPerYear", 28.0);
        let spec = numeric::Scrub {
            range: [1.0, 365.0],
            unit: "days",
            default: Some(28.0),
            scale: numeric::Scale::Log,
        };
        if numeric::scrub_with(ui, "DaysPerYear", &mut days, &spec).changed() {
            action = Some(ClimateInspectorAction::SetClimate(
                "DaysPerYear",
                Value::Number(days.round().max(1.0)),
            ));
        }
        ui.end_row();

        ui.label(tr("Seasons bring weather")).on_hover_text(tr(
            "Rain, snow and storms by the season and the temperature. Off, the Weather and \
             Clouds stay as they're set",
        ));
        let mut weather = climate
            .property("DrivesWeather")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if crate::widgets::toggle(ui, &mut weather).changed() {
            action = Some(ClimateInspectorAction::SetClimate(
                "DrivesWeather",
                Value::Bool(weather),
            ));
        }
        ui.end_row();
        ui.label(tr("Latitude")).on_hover_text(tr(
            "How far from the equator the world is: the farther, the longer summer days and the \
             shorter winter ones",
        ));
        let mut shown = latitude;
        let spec = numeric::Scrub {
            range: [-80.0, 80.0],
            unit: "°",
            default: None,
            scale: numeric::Scale::Linear,
        };
        if numeric::scrub_with(ui, "GeographicLatitude", &mut shown, &spec).changed() {
            action = Some(ClimateInspectorAction::SetLatitude(shown.round()));
        }
        ui.end_row();
    });

    ui.horizontal_wrapped(|ui| {
        for (name, at) in latitudes() {
            if ui
                .selectable_label((latitude.abs() - at).abs() < 0.5, name)
                .on_hover_text(format!("{at:.0}°"))
                .clicked()
            {
                let side = if latitude < 0.0 { -1.0 } else { 1.0 };
                action = Some(ClimateInspectorAction::SetLatitude(side * at));
            }
        }
    });
    if let Some(lighting) = lighting {
        let (short, long) = year_daylight(lighting);
        ui.label(
            egui::RichText::new(tr_args(
                "Days from {short} h in winter to {long} h in summer",
                &[
                    ("short", &format!("{short:.1}")),
                    ("long", &format!("{long:.1}")),
                ],
            ))
            .size(theme::type_scale::SMALL)
            .color(palette.text_weak),
        );
    }

    action
}

/// The hours of daylight on the shortest and longest days of the year at
/// `lighting`'s latitude, with the seasons' sun.
fn year_daylight(lighting: &axcenity_core::Instance) -> (f64, f64) {
    let at = |season| {
        let place = YearPlace {
            season,
            into: 0.0,
            progress: 0.5,
        };
        clock::sun_day_with(lighting, Some(clock::season_sun(lighting, place))).daylight_hours()
    };
    let (summer, winter) = (at(1), at(3));
    (summer.min(winter), summer.max(winter))
}

/// The 24-hour dial: midnight at the bottom, noon at the top, today's
/// daylight as the warm arc and the clock as the dot, with the time in the
/// middle. While editing it can be dragged; the hour it's let go at.
fn dial(ui: &mut egui::Ui, hour: f64, sun: &SunDay, editing: bool) -> Option<f64> {
    const SIZE: f32 = 84.0;
    let palette = theme::palette(ui.ctx());
    let sense = if editing {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(SIZE, SIZE), sense);
    let held = egui::Id::new("climate dial hour");
    let center = rect.center();
    let radius = SIZE * 0.5 - 6.0;
    let hour_at = |pos: egui::Pos2| {
        let offset = pos - center;
        let turn = f64::from((-offset.x).atan2(offset.y)) / std::f64::consts::TAU;
        // To the quarter hour.
        ((turn * 24.0).rem_euclid(24.0) * 4.0).round() / 4.0 % 24.0
    };
    let mut picked = None;
    let mut shown = hour;
    if let Some(pos) = response.interact_pointer_pos() {
        shown = hour_at(pos);
        ui.data_mut(|data| data.insert_temp(held, shown));
    }
    if response.drag_stopped() || response.clicked() {
        picked = ui
            .data_mut(|data| data.remove_temp::<f64>(held))
            .or(Some(shown));
    }
    let point = |hour: f64, radius: f32| {
        let turn = (hour / 24.0 * std::f64::consts::TAU) as f32;
        center + radius * egui::vec2(-turn.sin(), turn.cos())
    };
    let painter = ui.painter_at(rect);
    painter.circle_filled(center, radius + 5.0, palette.inset);
    // Night all round, then the daylight over it.
    painter.circle_stroke(center, radius, egui::Stroke::new(6.0, NIGHT));
    let daylight = sun.daylight_hours();
    if daylight > 0.0 {
        let steps = ((daylight * 4.0).ceil() as usize).max(2);
        let arc: Vec<egui::Pos2> = (0..=steps)
            .map(|step| {
                point(
                    sun.sunrise() + daylight * step as f64 / steps as f64,
                    radius,
                )
            })
            .collect();
        painter.add(egui::Shape::line(arc, egui::Stroke::new(6.0, DAYLIGHT)));
    }
    for tick in [0.0, 6.0, 12.0, 18.0] {
        painter.line_segment(
            [point(tick, radius - 9.0), point(tick, radius - 5.0)],
            egui::Stroke::new(1.0, palette.text_muted),
        );
    }
    let up = sun.is_daytime(shown);
    painter.circle(
        point(shown, radius),
        5.0,
        if up { DAYLIGHT } else { MOON },
        egui::Stroke::new(1.5, palette.panel),
    );
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        clock_text(shown),
        egui::FontId::monospace(theme::type_scale::HEADING),
        palette.text_strong,
    );
    painter.text(
        center + egui::vec2(0.0, 15.0),
        egui::Align2::CENTER_CENTER,
        if up { icons::SUN } else { icons::MOON },
        egui::FontId::proportional(theme::size::ICON_SMALL),
        palette.text_weak,
    );
    if editing {
        response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(tr(
                "Drag round the dial to see another time of day here in the editor",
            ));
    }
    picked
}

/// `hour` (0 to 24) as a 24-hour clock, "06:30".
fn clock_text(hour: f64) -> String {
    let minutes = ((hour.rem_euclid(24.0) * 60.0) + 1e-6).floor() as i64 % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// "Spring 3, Year 1": as a script's `GetDate().Text` gives the day.
fn date_text(season: usize, day_of_season: i64, year: i64) -> String {
    tr_args(
        "{season} {day}, Year {year}",
        &[
            ("season", &season_name(season)),
            ("day", &day_of_season),
            ("year", &year),
        ],
    )
}

/// Today's sunrise and sunset, or that the sun stays up or down.
fn sun_text(sun: &SunDay) -> String {
    let daylight = sun.daylight_hours();
    if daylight >= 24.0 - 1e-6 {
        tr("The sun stays up all day").to_owned()
    } else if daylight <= 1e-6 {
        tr("The sun stays down all day").to_owned()
    } else {
        tr_args(
            "Sunrise {sunrise}, sunset {sunset}",
            &[
                ("sunrise", &clock_text(sun.sunrise())),
                ("sunset", &clock_text(sun.sunset())),
            ],
        )
    }
}

/// Real `seconds` as "45 s", "12 min", "2.5 min" or "1 h 20 min".
fn duration_text(seconds: f64) -> String {
    let seconds = seconds.max(0.0);
    if seconds < 60.0 {
        format!("{seconds:.0} s")
    } else if seconds < 600.0 {
        let minutes = seconds / 60.0;
        if (minutes - minutes.round()).abs() < 0.05 {
            format!("{minutes:.0} min")
        } else {
            format!("{minutes:.1} min")
        }
    } else if seconds < 3600.0 {
        format!("{:.0} min", seconds / 60.0)
    } else {
        let minutes = (seconds / 60.0).round() as i64;
        match minutes % 60 {
            0 => format!("{} h", minutes / 60),
            rest => format!("{} h {rest} min", minutes / 60),
        }
    }
}

/// The Climate section: biome, today, forecast and Preview Day.
fn climate_section(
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
        ui.label(format!(
            "{} ({:.0}% through)",
            SEASON_NAMES[state.place.season],
            state.place.progress * 100.0,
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
            let response =
                axcenity_editor_kit::numeric::slider(ui, "preview", &mut preview, 0.0..=year, "");
            if response.drag_stopped() || (response.changed() && !response.dragged()) {
                // Keep the year it's in.
                let base = day - day.rem_euclid(year);
                action = Some(ClimateInspectorAction::Preview(base + preview));
            }
        })
        .response
        .on_hover_text(
            "Shows the Weather, Season and sun of a day of the year here in the editor. \
             The climate itself runs during Play, from the Climate's Day.",
        );
    });
    action
}

/// Does `action` to `climate` (Lighting's first when `None`). Returns
/// whether the world changed. [`ClimateInspectorAction::SelectClimate`]
/// is the editor's to do and changes nothing here.
pub fn apply_action(
    world: &mut World,
    climate: Option<InstanceId>,
    action: ClimateInspectorAction,
) -> bool {
    let climate = climate.or_else(|| find_climate(world));
    match (action, climate) {
        (ClimateInspectorAction::SetCycle(on), None) => on && add_climate(world).is_some(),
        (ClimateInspectorAction::SetCycle(on), Some(climate)) => {
            let set = world.set_property(climate, "Enabled", Value::Bool(on));
            if on {
                axcenity_core::climate::preview(world);
            }
            set.is_ok()
        }
        (ClimateInspectorAction::SetLatitude(latitude), _) => {
            let lighting = world.lighting();
            let set = world.set_property(
                lighting,
                "GeographicLatitude",
                Value::Number(latitude.clamp(-90.0, 90.0)),
            );
            axcenity_core::climate::preview(world);
            set.is_ok()
        }
        (ClimateInspectorAction::SetClockTime(hour), None) => world
            .set_property(
                world.lighting(),
                "ClockTime",
                Value::Number(hour.rem_euclid(24.0)),
            )
            .is_ok(),
        // With a Climate, its Day carries the time: that day at this hour.
        (ClimateInspectorAction::SetClockTime(hour), Some(climate)) => {
            let day = world
                .get(climate)
                .and_then(|climate| climate.property("Day"))
                .and_then(Value::as_number)
                .filter(|day| day.is_finite())
                .unwrap_or(0.0);
            let day = day.floor() + hour.rem_euclid(24.0) / 24.0;
            if world
                .set_property(climate, "Day", Value::Number(day))
                .is_err()
            {
                return false;
            }
            axcenity_core::climate::preview(world);
            true
        }
        (_, None) => false,
        (ClimateInspectorAction::SelectClimate, Some(_)) => false,
        (ClimateInspectorAction::SetClimate(name, value), Some(climate)) => {
            let set = world.set_property(climate, name, value);
            axcenity_core::climate::preview(world);
            set.is_ok()
        }
        (ClimateInspectorAction::ApplyBiome(name), Some(climate)) => {
            axcenity_core::climate::apply_biome(world, climate, name).is_ok()
        }
        (ClimateInspectorAction::AddSeasonOverrides, Some(climate)) => {
            axcenity_core::climate::add_season_overrides(world, climate).is_ok()
        }
        (ClimateInspectorAction::Preview(day), Some(climate)) => {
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

/// Adds a Climate to Lighting, starting on the first day of spring at
/// Lighting's time of day, and shows that day. The new Climate.
fn add_climate(world: &mut World) -> Option<InstanceId> {
    let lighting = world.lighting();
    let clock = world
        .get(lighting)
        .and_then(|lighting| lighting.property("ClockTime"))
        .and_then(Value::as_number)
        .unwrap_or(14.0);
    let climate = world.create(ClassName::Climate).ok()?;
    world.set_parent(climate, Some(lighting)).ok()?;
    world
        .set_property(climate, "Day", Value::Number(clock.rem_euclid(24.0) / 24.0))
        .ok()?;
    axcenity_core::climate::preview(world);
    Some(climate)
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
            Some(climate),
            ClimateInspectorAction::AddSeasonOverrides
        ));
        let seasons = world.get(climate).unwrap().children().to_vec();
        assert_eq!(seasons.len(), 4);
        assert_eq!(climate_for(&world, Some(seasons[0])), Some(climate));
        assert!(apply_action(
            &mut world,
            Some(climate),
            ClimateInspectorAction::ApplyBiome("Alpine")
        ));
        assert!(apply_action(
            &mut world,
            Some(climate),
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

    fn number(world: &World, id: InstanceId, name: &str) -> f64 {
        world
            .get(id)
            .and_then(|instance| instance.property(name))
            .and_then(Value::as_number)
            .unwrap_or(f64::NAN)
    }

    #[test]
    fn the_switch_adds_a_climate_at_lightings_time_and_turns_it_off_and_on() {
        let mut world = World::new();
        let lighting = world.lighting();
        world
            .set_property(lighting, "ClockTime", Value::Number(15.0))
            .unwrap();
        let shown = shown_for(&world, Some(lighting)).expect("Lighting shows the switch");
        assert_eq!(shown.climate, None);
        assert!(shown.from_lighting);

        assert!(apply_action(
            &mut world,
            None,
            ClimateInspectorAction::SetCycle(true)
        ));
        let climate = find_climate(&world).expect("the switch adds a Climate");
        assert!((number(&world, climate, "Day") - 15.0 / 24.0).abs() < 1e-9);
        // Lighting keeps its time of day.
        assert!((number(&world, lighting, "ClockTime") - 15.0).abs() < 0.01);

        assert!(apply_action(
            &mut world,
            Some(climate),
            ClimateInspectorAction::SetCycle(false)
        ));
        let enabled = world.get(climate).unwrap().property("Enabled").cloned();
        assert_eq!(enabled, Some(Value::Bool(false)));
        assert!(apply_action(
            &mut world,
            None,
            ClimateInspectorAction::SetCycle(true)
        ));
        assert_eq!(
            world
                .get(lighting)
                .unwrap()
                .children()
                .iter()
                .filter(|&&id| world.get(id).unwrap().class() == ClassName::Climate)
                .count(),
            1,
            "turning it back on keeps the one Climate"
        );
    }

    #[test]
    fn quick_settings_set_the_day_length_and_latitude_and_show_their_days() {
        let mut world = World::new();
        assert!(apply_action(
            &mut world,
            None,
            ClimateInspectorAction::SetCycle(true)
        ));
        let climate = find_climate(&world).unwrap();
        assert!(apply_action(
            &mut world,
            None,
            ClimateInspectorAction::SetClimate("DayLength", Value::Number(30.0 * 60.0))
        ));
        assert_eq!(number(&world, climate, "DayLength"), 1800.0);
        assert!(apply_action(
            &mut world,
            None,
            ClimateInspectorAction::SetLatitude(55.0)
        ));
        let lighting = world.lighting();
        assert_eq!(number(&world, lighting, "GeographicLatitude"), 55.0);
        let (short, long) = year_daylight(world.get(lighting).unwrap());
        assert!(short < 8.0 && long > 16.0, "{short} to {long} hours");
        // At the equator every day is the same.
        let (short, long) = {
            apply_action(&mut world, None, ClimateInspectorAction::SetLatitude(0.0));
            year_daylight(world.get(lighting).unwrap())
        };
        assert!((long - short).abs() < 0.01, "{short} to {long} hours");
    }

    #[test]
    fn texts_read_like_a_clock_and_a_calendar() {
        assert_eq!(clock_text(6.5), "06:30");
        assert_eq!(clock_text(24.0), "00:00");
        assert_eq!(clock_text(17.999_999_99), "18:00");
        assert_eq!(date_text(0, 3, 1), "Spring 3, Year 1");
        assert_eq!(duration_text(45.0), "45 s");
        assert_eq!(duration_text(12.0 * 60.0), "12 min");
        assert_eq!(duration_text(150.0), "2.5 min");
        assert_eq!(duration_text(80.0 * 60.0), "1 h 20 min");
        let sun = SunDay {
            noon: 12.0,
            half_day: 7.5,
        };
        assert_eq!(sun_text(&sun), "Sunrise 04:30, sunset 19:30");
    }

    /// With no Climate, Lighting's Day and Night section still has things
    /// to use: the switch and the dial while editing, the dial in Play,
    /// and the dial sets Lighting's own time of day (Paul, 2026-12-25: it
    /// opened to its description alone).
    #[test]
    fn the_day_and_night_section_has_controls_with_no_climate() {
        let mut world = World::new();
        let lighting = world.lighting();
        let shown = shown_for(&world, Some(lighting)).unwrap();
        assert_eq!(shown.climate, None);
        let ctx = theme::test_context();
        for editing in [true, false] {
            let mut height = 0.0;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(360.0, 620.0),
                    )),
                    ..Default::default()
                };
                let _ = crate::theme::run(&ctx, input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let top = ui.cursor().top();
                        show(ui, &world, shown, editing);
                        height = ui.min_rect().bottom() - top;
                    });
                });
            }
            // The heading and the description alone came to about 60
            // points; the dial is 84 tall.
            assert!(
                height > 120.0,
                "the section is {height} points tall (editing {editing})"
            );
        }
        assert!(apply_action(
            &mut world,
            None,
            ClimateInspectorAction::SetClockTime(18.5)
        ));
        assert_eq!(number(&world, lighting, "ClockTime"), 18.5);
        assert!(apply_action(
            &mut world,
            None,
            ClimateInspectorAction::SetClockTime(25.0)
        ));
        assert_eq!(number(&world, lighting, "ClockTime"), 1.0);
    }

    /// Lighting's Day and Night section on a midsummer evening: the
    /// switch, the dial, the date and the quick settings, in a narrow
    /// column. `AXCENITY_SNAPSHOTS=dir` saves a picture of it.
    #[test]
    fn the_day_and_night_section_fits_a_narrow_column() {
        let mut world = World::new();
        let lighting = world.lighting();
        world
            .set_property(lighting, "GeographicLatitude", Value::Number(50.0))
            .unwrap();
        apply_action(&mut world, None, ClimateInspectorAction::SetCycle(true));
        let climate = find_climate(&world).unwrap();
        // Mid-summer (day 10.5 of a 28-day year), 19:30.
        apply_action(
            &mut world,
            Some(climate),
            ClimateInspectorAction::Preview(10.0 + 19.5 / 24.0),
        );
        let ctx = theme::test_context();
        let shown = shown_for(&world, Some(lighting)).unwrap();
        for width in [300.0, 420.0] {
            let size = egui::vec2(width, 620.0);
            let mut fit = None;
            let mut draw = |ui: &mut egui::Ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let room = ui.max_rect();
                    show(ui, &world, shown, true);
                    fit = Some((ui.min_rect(), room));
                });
            };
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
            }
            if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
                let path = std::path::PathBuf::from(snapshots)
                    .join(format!("day-and-night-section-{width}.png"));
                crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], &mut draw);
            }
            let (used, room) = fit.expect("the section was drawn");
            assert!(
                used.width() <= room.width() + 0.5,
                "drew {} points wide in {}",
                used.width(),
                room.width()
            );
        }
    }
}
