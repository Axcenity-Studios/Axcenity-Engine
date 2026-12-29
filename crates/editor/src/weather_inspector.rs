//! Environment Weather Inspector & Manual Interior/Exterior Surface Mask Paint
//! Tool (Section 4).
//!
//! Shown inside the Properties panel whenever `Lighting`, `Weather`, or the
//! empty Place Settings view is open:
//! - Quick enable/disable toggle for the world's `Weather`
//! - One-click precipitation swap (`None`, `Rain`, `Snow`) and intensity/snow
//!   thickness sliders
//! - Built-in weather presets (`Clear`, `Drizzle`, `Rain`, `Storm`, `Light Snow`,
//!   `Heavy Snow`, `Blizzard`, `Wet After Rain`) plus custom saved profiles
//!   stored in `.axcenity/weather_profiles.json`
//! - Manual Interior / Exterior surface mask paint brush (`Interior`,
//!   `Exterior`, `Erase`) with viewport overlay & raycast painting.

use axcenity_locale::{tr, tr_args};
use std::path::{Path, PathBuf};

use axcenity_core::weather::WEATHER_PRESETS;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use axcenity_editor_kit::numeric;
use axcenity_render::DEFAULT_SNOW_THICKNESS;
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_scene::{
    CameraView, SurfaceMaskKind, format_surface_mask, paint_surface_mask, parse_surface_mask,
    part_box_edges, pick_surface,
};
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::theme::{self, icons};

/// A named weather configuration that can be applied in one click or saved as
/// a custom project profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeatherProfile {
    pub name: String,
    pub enabled: bool,
    /// `"None"`, `"Rain"`, or `"Snow"`.
    pub precipitation: String,
    pub intensity: f64,
    pub wetness: f64,
    pub snow_cover: f64,
    pub snow_thickness: f64,
    pub transition_time: f64,
    pub wind: [f32; 3],
}

/// Built-in one-click weather presets: core's, which scripts apply with
/// `Weather:ApplyPreset` (`axcenity_core::weather::WEATHER_PRESETS`).
pub fn built_in_profiles() -> Vec<WeatherProfile> {
    WEATHER_PRESETS
        .iter()
        .map(|preset| WeatherProfile {
            name: preset.name.to_owned(),
            enabled: preset.enabled,
            precipitation: preset.precipitation.to_owned(),
            intensity: preset.intensity,
            wetness: preset.wetness,
            snow_cover: preset.snow_cover,
            snow_thickness: preset.snow_thickness,
            transition_time: preset.transition_time,
            wind: preset.wind,
        })
        .collect()
}

/// Active mode of the manual Interior / Exterior surface mask paint brush.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaskBrushMode {
    #[default]
    Off,
    Interior,
    Exterior,
    Erase,
}

impl MaskBrushMode {
    pub fn is_active(self) -> bool {
        self != Self::Off
    }

    pub fn mask_kind(self) -> Option<SurfaceMaskKind> {
        match self {
            Self::Interior => Some(SurfaceMaskKind::Interior),
            Self::Exterior => Some(SurfaceMaskKind::Exterior),
            Self::Off | Self::Erase => None,
        }
    }
}

/// State of the manual Interior/Exterior paint tool.
#[derive(Clone, Debug)]
pub struct MaskBrushState {
    pub mode: MaskBrushMode,
    pub radius: f32,
    pub show_overlay: bool,
}

impl Default for MaskBrushState {
    fn default() -> Self {
        Self {
            mode: MaskBrushMode::Off,
            radius: 3.0,
            show_overlay: true,
        }
    }
}

impl MaskBrushState {
    pub fn is_active(&self) -> bool {
        self.mode.is_active()
    }
}

/// Editor-side UI state for the Environment Weather Inspector and custom
/// profiles.
#[derive(Clone, Debug, Default)]
pub struct WeatherInspectorState {
    pub brush: MaskBrushState,
    pub custom_profiles: Vec<WeatherProfile>,
    pub new_profile_name: String,
    loaded_project: Option<PathBuf>,
}

impl WeatherInspectorState {
    /// Lazily loads `.axcenity/weather_profiles.json` when the project changes.
    pub fn sync_project(&mut self, project_root: Option<&Path>) {
        let target = project_root.map(Path::to_path_buf);
        if self.loaded_project == target {
            return;
        }
        self.loaded_project = target;
        self.custom_profiles = project_root.map(load_custom_profiles).unwrap_or_default();
    }

    pub fn save_custom_profile(&mut self, project_root: Option<&Path>, profile: WeatherProfile) {
        if let Some(existing) = self
            .custom_profiles
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&profile.name))
        {
            *existing = profile;
        } else {
            self.custom_profiles.push(profile);
        }
        if let Some(root) = project_root {
            let _ = persist_custom_profiles(root, &self.custom_profiles);
        }
    }

    pub fn delete_custom_profile(&mut self, project_root: Option<&Path>, index: usize) {
        if index < self.custom_profiles.len() {
            self.custom_profiles.remove(index);
            if let Some(root) = project_root {
                let _ = persist_custom_profiles(root, &self.custom_profiles);
            }
        }
    }
}

fn profiles_path(project_root: &Path) -> PathBuf {
    project_root.join(".axcenity").join("weather_profiles.json")
}

fn load_custom_profiles(project_root: &Path) -> Vec<WeatherProfile> {
    let path = profiles_path(project_root);
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn persist_custom_profiles(
    project_root: &Path,
    profiles: &[WeatherProfile],
) -> std::io::Result<()> {
    let path = profiles_path(project_root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(profiles).unwrap_or_else(|_| "[]".to_owned());
    std::fs::write(path, json)
}

/// An edit requested by the Weather Inspector UI.
#[derive(Clone, Debug)]
pub enum WeatherInspectorAction {
    ToggleEnabled(bool),
    ApplyProfile(WeatherProfile),
    SetPrecipitation(&'static str),
    SetBool(&'static str, bool),
    SetNumber(&'static str, f64),
    ClearSurfaceMask,
    SelectWeather,
}

/// Finds Lighting's first `Weather` instance, if any.
pub fn find_weather(world: &World) -> Option<InstanceId> {
    axcenity_core::weather::find_weather(world)
}

/// Captures the world's current weather and wind settings as a `WeatherProfile`.
pub fn current_profile(world: &World, name: String) -> WeatherProfile {
    let weather = find_weather(world).and_then(|id| world.get(id));
    let enabled = weather
        .and_then(|w| w.property("Enabled").and_then(Value::as_bool))
        .unwrap_or(false);
    let precipitation = weather
        .and_then(|w| match w.property("Precipitation") {
            Some(Value::EnumItem(item)) => Some(item.item.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "None".to_owned());
    let num = |prop: &str, default: f64| {
        weather
            .and_then(|w| w.property(prop).and_then(Value::as_number))
            .unwrap_or(default)
    };
    let wind = world
        .get(world.workspace())
        .and_then(|ws| match ws.property("GlobalWind") {
            Some(Value::Vector3(v)) => Some([v.x, v.y, v.z]),
            _ => None,
        })
        .unwrap_or([0.0; 3]);
    WeatherProfile {
        name,
        enabled,
        precipitation,
        intensity: num("Intensity", 0.5),
        wetness: num("Wetness", 0.0),
        snow_cover: num("SnowCover", 0.0),
        snow_thickness: num("SnowThickness", DEFAULT_SNOW_THICKNESS as f64),
        transition_time: num("TransitionTime", 10.0),
        wind,
    }
}

/// Draws the Environment Weather quick controls, presets, custom profiles, and
/// manual Interior/Exterior surface mask paint tools.
pub fn show(
    ui: &mut egui::Ui,
    world: &World,
    state: &mut WeatherInspectorState,
    project_root: Option<&Path>,
    show_select_button: bool,
) -> Option<WeatherInspectorAction> {
    draw(ui, world, state, project_root, show_select_button, false)
}

/// The weather with nothing selected, among the scene's quick settings
/// (coordinator 2026-12-29): "Weather", its presets (each turns the
/// weather on, Clear off; the one in use lit) and how hard it falls; the
/// rest (particles, surfaces, the mask brush, own profiles) is the full
/// panel's, from Lighting or the Weather.
pub fn show_scene(
    ui: &mut egui::Ui,
    world: &World,
    state: &mut WeatherInspectorState,
    project_root: Option<&Path>,
) -> Option<WeatherInspectorAction> {
    draw(ui, world, state, project_root, true, true)
}

/// Whether `preset` is the weather now: on with its particles and
/// strength, or off for a preset that turns it off (Clear).
pub fn in_use(world: &World, preset: &WeatherProfile) -> bool {
    let weather = find_weather(world).and_then(|id| world.get(id));
    let now = current_profile(world, String::new());
    if !preset.enabled || weather.is_none() {
        return !preset.enabled && !now.enabled;
    }
    now.enabled
        && now.precipitation == preset.precipitation
        && (now.intensity - preset.intensity).abs() < 0.01
}

fn draw(
    ui: &mut egui::Ui,
    world: &World,
    state: &mut WeatherInspectorState,
    project_root: Option<&Path>,
    show_select_button: bool,
    scene: bool,
) -> Option<WeatherInspectorAction> {
    // Shown from Lighting or with nothing selected; the Weather selected
    // shows its own rows.
    let quick = show_select_button;
    state.sync_project(project_root);
    let palette = theme::palette(ui.ctx());
    let mut action = None;

    let weather_id = find_weather(world);
    let weather = weather_id.and_then(|id| world.get(id));
    let enabled = weather
        .and_then(|w| w.property("Enabled").and_then(Value::as_bool))
        .unwrap_or(false);
    let precip = weather
        .and_then(|w| match w.property("Precipitation") {
            Some(Value::EnumItem(item)) => Some(item.item.as_str()),
            _ => None,
        })
        .unwrap_or("None");
    let intensity = weather
        .and_then(|w| w.property("Intensity").and_then(Value::as_number))
        .unwrap_or(0.5);
    let snow_thickness = weather
        .and_then(|w| w.property("SnowThickness").and_then(Value::as_number))
        .unwrap_or(DEFAULT_SNOW_THICKNESS as f64);
    let occlusion = weather
        .and_then(|w| w.property("OcclusionEnabled").and_then(Value::as_bool))
        .unwrap_or(true);
    let footprints = weather
        .and_then(|w| w.property("FootprintsEnabled").and_then(Value::as_bool))
        .unwrap_or(true);
    let mask_count = weather
        .and_then(|w| match w.property("SurfaceMask") {
            Some(Value::String(s)) => Some(parse_surface_mask(s).len()),
            _ => None,
        })
        .unwrap_or(0);

    ui.add_space(theme::space::M);
    egui::CollapsingHeader::new(
        egui::RichText::new(theme::with_icon(
            icons::CLOUD_RAIN,
            if scene {
                tr("Weather")
            } else {
                tr("Weather & Surface Detection")
            },
        ))
            .family(theme::heading_family())
            .color(palette.text_strong),
    )
    .id_salt("environment_weather_inspector")
    .default_open(true)
    .show(ui, |ui| {
        // The quick controls, for when the Weather itself isn't selected:
        // with it selected, its own rows in Properties (and the preset in
        // its section's header) do all of this (inspector overhaul).
        if quick {
            // Enable toggle + quick jump to Weather instance; in the scene's
            // settings a preset turns it on or off instead.
            if !scene { ui.horizontal(|ui| {
                let mut on = enabled;
                if ui
                    .checkbox(&mut on, tr("Weather Enabled"))
                    .on_hover_text(tr("Quickly enable or disable precipitation and weathered surfaces"))
                    .changed()
                {
                    action = Some(WeatherInspectorAction::ToggleEnabled(on));
                }
                if show_select_button && weather_id.is_some() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(tr("Inspect"))
                            .on_hover_text(tr("Select Lighting/Weather to inspect all properties"))
                            .clicked()
                        {
                            action = Some(WeatherInspectorAction::SelectWeather);
                        }
                    });
                }
            }); }

            // Quick precipitation type swap (not in the scene's settings,
            // where the presets do it).
            if !scene { ui.add_space(theme::space::XS);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(tr("Particles:")).color(palette.text_weak));
                for (label, value) in [
                    (tr("None"), "None"),
                    (tr("Rain"), "Rain"),
                    (tr("Snow"), "Snow"),
                    (tr("Sleet"), "Sleet"),
                ] {
                    let active = enabled && precip == value;
                    if ui.selectable_label(active, label).clicked() {
                        action = Some(WeatherInspectorAction::SetPrecipitation(value));
                    }
                }
            }); }

            // Quick Intensity and Snow Thickness sliders: under the presets
            // in the scene's settings, only while it's on, and Snow Depth
            // only while snow falls there.
            let sliders = |ui: &mut egui::Ui| {
                let mut picked = None;
                let mut int_val = intensity;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tr("Intensity")).color(palette.text_weak));
                    if numeric::slider(ui, "int_val", &mut int_val, 0.0..=1.0, "").changed() {
                        picked = Some(WeatherInspectorAction::SetNumber("Intensity", int_val));
                    }
                });
                if scene && !matches!(precip, "Snow" | "Sleet") {
                    return picked;
                }
                // In the project's length unit, not "st" (coordinator
                // 2026-12-29: it means nothing to someone new).
                let (per, word) = axcenity_editor_kit::lengths::unit();
                let mut thick_val = snow_thickness / per;
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(tr("Snow Depth")).color(palette.text_weak));
                    if numeric::slider(ui, "thick_val", &mut thick_val, 0.0..=2.0 / per, word)
                        .changed()
                    {
                        picked = Some(WeatherInspectorAction::SetNumber(
                            "SnowThickness",
                            thick_val * per,
                        ));
                    }
                });
                picked
            };
            if weather.is_some() && !scene
                && let Some(picked) = sliders(ui)
            {
                action = Some(picked);
            }

            // Quick presets grid.
            ui.add_space(theme::space::XS);
            ui.label(
                egui::RichText::new(tr("Presets"))
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak),
            );
            ui.horizontal_wrapped(|ui| {
                for preset in built_in_profiles() {
                    // The one in use lit, in the scene's settings.
                    let lit = scene && in_use(world, &preset);
                    let button = if scene {
                        ui.selectable_label(lit, &preset.name)
                    } else {
                        ui.small_button(&preset.name)
                    };
                    if button
                        .on_hover_text(format!(
                            "Apply {} ({} {:.0}%)",
                            preset.name,
                            preset.precipitation,
                            preset.intensity * 100.0
                        ))
                        .clicked()
                    {
                        action = Some(WeatherInspectorAction::ApplyProfile(preset));
                    }
                }
            });
            if scene {
                if weather.is_some() && enabled
                    && let Some(picked) = sliders(ui)
                {
                    action = Some(picked);
                }
                return;
            }

            // Surface occlusion & footprints toggles + manual paint brush.
            ui.add_space(theme::space::S);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let mut occ = occlusion;
                if ui
                    .checkbox(&mut occ, tr("Roof Occlusion"))
                    .on_hover_text(
                        tr("Auto-detect exposed exterior surfaces via sky raycasts and stop rain/snow under roofs"),
                    )
                    .changed()
                {
                    action = Some(WeatherInspectorAction::SetBool("OcclusionEnabled", occ));
                }
                let mut fp = footprints;
                if ui
                    .checkbox(&mut fp, tr("Snow Footprints"))
                    .on_hover_text(tr("Stamp dynamic trails and footprints into snow as characters move"))
                    .changed()
                {
                    action = Some(WeatherInspectorAction::SetBool("FootprintsEnabled", fp));
                }
            });
        }

        ui.add_space(theme::space::XS);
        ui.label(
            egui::RichText::new(tr("Surface Mask Paint Tool"))
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
        );
        ui.horizontal_wrapped(|ui| {
            for (mode, label, tip) in [
                (
                    MaskBrushMode::Interior,
                    tr("Paint Interior"),
                    tr("Click/drag in Scene View: the objects under the brush stay dry and snow-free (the ground takes interior cells)"),
                ),
                (
                    MaskBrushMode::Exterior,
                    tr("Paint Exterior"),
                    tr("Click/drag in Scene View: the objects under the brush get rain and snow even under a roof (the ground takes exterior cells)"),
                ),
                (
                    MaskBrushMode::Erase,
                    tr("Erase (Auto)"),
                    tr("Click/drag in Scene View: the objects and ground cells under the brush go back to automatic sky detection"),
                ),
            ] {
                let selected = state.brush.mode == mode;
                if ui.selectable_label(selected, label).on_hover_text(tip).clicked() {
                    state.brush.mode = if selected { MaskBrushMode::Off } else { mode };
                }
            }
        });
        // Finding the painted objects walks the whole place: only while
        // the brush is on.
        let object_count = if state.brush.is_active() {
            painted_parts(world).len()
        } else {
            0
        };
        if state.brush.is_active() || mask_count > 0 {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(tr("Brush")).color(palette.text_weak));
                let radius = &mut state.brush.radius;
                numeric::slider(ui, "brush radius", radius, 1.0..=16.0, "st");
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut state.brush.show_overlay, tr("Show Mask"));
                if mask_count > 0 || object_count > 0 {
                    ui.label(
                        egui::RichText::new(tr_args("{mask_count} cells, {object_count} objects", &[("mask_count", &mask_count), ("object_count", &object_count)]))
                            .size(theme::type_scale::SMALL)
                            .color(palette.text_weak),
                    );
                    if ui
                        .small_button(tr("Clear"))
                        .on_hover_text(
                            tr("Set every painted object and ground cell back to automatic sky detection"),
                        )
                        .clicked()
                    {
                        action = Some(WeatherInspectorAction::ClearSurfaceMask);
                    }
                }
            });
        }

        // Custom Weather Profiles.
        ui.add_space(theme::space::S);
        ui.separator();
        ui.label(
            egui::RichText::new(tr("Custom Profiles"))
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.new_profile_name)
                    .hint_text(tr("Profile name…"))
                    .desired_width((ui.available_width() - 62.0).max(80.0)),
            );
            let can_save = !state.new_profile_name.trim().is_empty();
            if ui
                .add_enabled(can_save, egui::Button::new(tr("Save")))
                .on_hover_text(tr("Save current weather and wind settings as a reusable profile"))
                .clicked()
            {
                let name = state.new_profile_name.trim().to_owned();
                let profile = current_profile(world, name);
                state.save_custom_profile(project_root, profile);
                state.new_profile_name.clear();
            }
        });
        let mut delete_index = None;
        for (idx, profile) in state.custom_profiles.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui
                    .small_button(&profile.name)
                    .on_hover_text(tr("Apply this custom weather profile"))
                    .clicked()
                {
                    action = Some(WeatherInspectorAction::ApplyProfile(profile.clone()));
                }
                if ui
                    .small_button("×")
                    .on_hover_text(tr("Delete custom profile"))
                    .clicked()
                {
                    delete_index = Some(idx);
                }
            });
        }
        if let Some(idx) = delete_index {
            state.delete_custom_profile(project_root, idx);
        }
    });

    action
}

/// Applies a [`WeatherInspectorAction`] to `world`, creating `Lighting/Weather`
/// automatically if needed. Returns the `Weather` instance id if touched.
pub fn apply_action(world: &mut World, action: WeatherInspectorAction) -> Option<InstanceId> {
    let ensure_weather = |world: &mut World| -> Option<InstanceId> {
        if let Some(id) = find_weather(world) {
            return Some(id);
        }
        let id = world.create(ClassName::Weather).ok()?;
        world.set_parent(id, Some(world.lighting())).ok()?;
        Some(id)
    };
    let set_enum = |world: &mut World, id: InstanceId, item: &str| {
        let _ = world.set_property(
            id,
            "Precipitation",
            Value::EnumItem(EnumItem {
                enum_name: "Precipitation".to_owned(),
                item: item.to_owned(),
            }),
        );
    };

    match action {
        WeatherInspectorAction::ToggleEnabled(on) => {
            let id = ensure_weather(world)?;
            let _ = world.set_property(id, "Enabled", Value::Bool(on));
            Some(id)
        }
        WeatherInspectorAction::ApplyProfile(profile) => {
            let id = ensure_weather(world)?;
            let _ = world.set_property(id, "Enabled", Value::Bool(profile.enabled));
            set_enum(world, id, &profile.precipitation);
            let _ = world.set_property(id, "Intensity", Value::Number(profile.intensity));
            let _ = world.set_property(id, "Wetness", Value::Number(profile.wetness));
            let _ = world.set_property(id, "SnowCover", Value::Number(profile.snow_cover));
            let _ = world.set_property(id, "SnowThickness", Value::Number(profile.snow_thickness));
            let _ =
                world.set_property(id, "TransitionTime", Value::Number(profile.transition_time));
            let ws = world.workspace();
            let _ = world.set_property(
                ws,
                "GlobalWind",
                Value::Vector3(Vector3::new(
                    profile.wind[0],
                    profile.wind[1],
                    profile.wind[2],
                )),
            );
            Some(id)
        }
        WeatherInspectorAction::SetPrecipitation(item) => {
            let id = ensure_weather(world)?;
            let _ = world.set_property(id, "Enabled", Value::Bool(true));
            set_enum(world, id, item);
            Some(id)
        }
        WeatherInspectorAction::SetBool(prop, value) => {
            let id = ensure_weather(world)?;
            let _ = world.set_property(id, prop, Value::Bool(value));
            Some(id)
        }
        WeatherInspectorAction::SetNumber(prop, value) => {
            let id = ensure_weather(world)?;
            let _ = world.set_property(id, prop, Value::Number(value));
            Some(id)
        }
        WeatherInspectorAction::ClearSurfaceMask => {
            let painted = painted_parts(world);
            for &(part, _) in &painted {
                let _ = world.set_property(
                    part,
                    "WeatherSurface",
                    Value::EnumItem(EnumItem {
                        enum_name: "WeatherSurface".to_owned(),
                        item: "Auto".to_owned(),
                    }),
                );
            }
            match find_weather(world) {
                Some(id) => {
                    let _ = world.set_property(id, "SurfaceMask", Value::String(String::new()));
                    Some(id)
                }
                None => painted.first().map(|&(part, _)| part),
            }
        }
        WeatherInspectorAction::SelectWeather => find_weather(world),
    }
}

/// What one frame of the Interior/Exterior brush paints: the ground's
/// cells (a new `Weather.SurfaceMask`), and the parts it touched with the
/// `WeatherSurface` item each now takes (only those that change).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrushStroke {
    pub mask: Option<String>,
    pub parts: Vec<(InstanceId, &'static str)>,
}

impl BrushStroke {
    pub fn is_empty(&self) -> bool {
        self.mask.is_none() && self.parts.is_empty()
    }
}

/// The `WeatherSurface` item the brush in `mode` paints a part with.
fn surface_item(mode: MaskBrushMode) -> Option<&'static str> {
    match mode {
        MaskBrushMode::Interior => Some("Interior"),
        MaskBrushMode::Exterior => Some("Exterior"),
        MaskBrushMode::Erase => Some("Auto"),
        MaskBrushMode::Off => None,
    }
}

/// A part's `WeatherSurface` item, or `None` for what has none (a volume,
/// a terrain, anything that isn't a part).
fn weather_surface_of(world: &World, id: InstanceId) -> Option<&str> {
    match world.get(id)?.property("WeatherSurface")? {
        Value::EnumItem(item) => Some(item.item.as_str()),
        _ => None,
    }
}

/// Whether the brush can land on `instance`: a part that the weather can
/// land on (it has a `WeatherSurface`) and that can be seen.
fn brushable(instance: &axcenity_core::Instance) -> bool {
    instance.property("WeatherSurface").is_some()
        && instance
            .property("Transparency")
            .and_then(Value::as_number)
            .is_none_or(|transparency| transparency < 1.0)
}

/// Where the brush is over: the point, the way the surface there faces,
/// and the part it's on (`None` for a terrain's ground, or the level
/// ground at height 0 where the ray meets nothing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushSpot {
    pub point: Vec3,
    pub normal: Vec3,
    pub part: Option<InstanceId>,
}

/// What the brush is over along `ray`: the surface as it's drawn (a
/// MeshPart by its model, not its box), else the level ground.
pub fn brush_spot(
    world: &World,
    assets: &axcenity_assets::Assets,
    ray: axcenity_scene::Ray,
) -> Option<BrushSpot> {
    if let Some(hit) = pick_surface(world, assets, ray, |_, instance| brushable(instance)) {
        let part = world
            .get(hit.part)
            .is_some_and(brushable)
            .then_some(hit.part);
        return Some(BrushSpot {
            point: ray.at(hit.distance),
            normal: hit.normal,
            part,
        });
    }
    if ray.direction.y.abs() > 1e-4 {
        let t = -ray.origin.y / ray.direction.y;
        if t > 0.0 && t < 500.0 {
            return Some(BrushSpot {
                point: ray.at(t),
                normal: Vec3::Y,
                part: None,
            });
        }
    }
    None
}

/// Two directions along a surface facing `normal`, square to it and each
/// other: the plane the brush's ring lies in.
fn along_surface(normal: Vec3) -> (Vec3, Vec3) {
    let normal = normal.normalize_or(Vec3::Y);
    let helper = if normal.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let first = normal.cross(helper).normalize();
    (first, normal.cross(first))
}

/// How many points round each of the brush's rings it looks through to
/// find the parts under it, and the rings' sizes as shares of its radius.
const BRUSH_SAMPLES: usize = 8;
const BRUSH_RINGS: [f32; 2] = [0.5, 1.0];

/// The parts under the brush at `spot`, seen from `eye`: the one it's on,
/// and those met looking through points on its disc (lying along the
/// surface), each no farther from the spot than the brush is wide, so
/// what shows past the disc's edge far behind isn't painted.
pub fn parts_under_brush(
    world: &World,
    assets: &axcenity_assets::Assets,
    eye: Vec3,
    spot: BrushSpot,
    radius: f32,
) -> Vec<InstanceId> {
    let mut parts: Vec<InstanceId> = spot.part.into_iter().collect();
    let (first, second) = along_surface(spot.normal);
    let lift = spot.normal * 0.05;
    for share in BRUSH_RINGS {
        for k in 0..BRUSH_SAMPLES {
            let angle = (k as f32 / BRUSH_SAMPLES as f32) * std::f32::consts::TAU;
            let target =
                spot.point + lift + (first * angle.cos() + second * angle.sin()) * radius * share;
            let direction = (target - eye).normalize_or_zero();
            if direction == Vec3::ZERO {
                continue;
            }
            let ray = axcenity_scene::Ray {
                origin: eye,
                direction,
            };
            let Some(hit) = pick_surface(world, assets, ray, |_, instance| brushable(instance))
            else {
                continue;
            };
            if world.get(hit.part).is_some_and(brushable)
                && ray.at(hit.distance).distance(spot.point) <= radius * 1.5
                && !parts.contains(&hit.part)
            {
                parts.push(hit.part);
            }
        }
    }
    parts
}

/// What a dab of the brush in `mode` at `spot` paints: each part under it
/// (`parts`) that isn't yet painted so, and, on the ground (no part at the
/// spot), its cells in `mask` round the spot.
pub fn brush_dab(
    world: &World,
    mask: &mut std::collections::BTreeMap<(i32, i32), SurfaceMaskKind>,
    mode: MaskBrushMode,
    spot: BrushSpot,
    parts: &[InstanceId],
    radius: f32,
) -> BrushStroke {
    let Some(item) = surface_item(mode) else {
        return BrushStroke::default();
    };
    let parts = parts
        .iter()
        .filter(|&&id| weather_surface_of(world, id).is_some_and(|now| now != item))
        .map(|&id| (id, item))
        .collect();
    let mask = (spot.part.is_none()
        && paint_surface_mask(mask, spot.point.x, spot.point.z, radius, mode.mask_kind()))
    .then(|| format_surface_mask(mask));
    BrushStroke { mask, parts }
}

/// The parts painted Interior or Exterior (their `WeatherSurface`), with
/// which.
pub fn painted_parts(world: &World) -> Vec<(InstanceId, SurfaceMaskKind)> {
    world
        .descendants_iter(world.workspace())
        .filter_map(|id| match weather_surface_of(world, id)? {
            "Interior" => Some((id, SurfaceMaskKind::Interior)),
            "Exterior" => Some((id, SurfaceMaskKind::Exterior)),
            _ => None,
        })
        .collect()
}

/// The colour the brush and its overlay show `kind` in.
fn kind_color(kind: SurfaceMaskKind, alpha: u8) -> egui::Color32 {
    match kind {
        SurfaceMaskKind::Interior => egui::Color32::from_rgba_unmultiplied(80, 160, 255, alpha),
        SurfaceMaskKind::Exterior => egui::Color32::from_rgba_unmultiplied(245, 180, 60, alpha),
    }
}

/// Draws the outline of `id`'s box in `stroke`, through `project`.
fn outline_part(
    painter: &egui::Painter,
    world: &World,
    id: InstanceId,
    stroke: egui::Stroke,
    project: impl Fn(Vec3) -> Option<egui::Pos2>,
) {
    let Some(edges) = part_box_edges(world, id) else {
        return;
    };
    for (a, b) in edges {
        if let (Some(a), Some(b)) = (project(a), project(b)) {
            painter.line_segment([a, b], stroke);
        }
    }
}

/// Paints the Interior/Exterior brush's ring on the surface under the
/// pointer, the ground's painted cells and (while the brush is on) the
/// painted parts' outlines onto `rect`, and returns what the user painted
/// this frame by clicking or dragging: the parts the brush touched, or the
/// ground's cells where it's over the ground.
pub fn viewport_paint_and_overlay(
    ctx: &egui::Context,
    rect: egui::Rect,
    (camera, shown): (axcenity_render::Camera, axcenity_render::View),
    world: &World,
    assets: &axcenity_assets::Assets,
    brush: &MaskBrushState,
) -> Option<BrushStroke> {
    if !brush.is_active() && !brush.show_overlay {
        return None;
    }
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);
    let view = CameraView::with_view(camera, width / height, shown);
    let screen = axcenity_editor_kit::screen::Screen::with_view(camera, shown, rect);
    let project = |p: Vec3| -> Option<egui::Pos2> { screen.point(p) };

    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("weather_mask_brush_overlay"),
    ));
    let painter = painter.with_clip_rect(rect);

    // Draw existing painted Interior (blue) / Exterior (amber) cells around camera.
    let weather_raw = find_weather(world)
        .and_then(|id| world.get(id))
        .and_then(|w| match w.property("SurfaceMask") {
            Some(Value::String(s)) => Some(s.as_str()),
            _ => None,
        })
        .unwrap_or("");
    let mut mask = parse_surface_mask(weather_raw);
    if brush.show_overlay && !mask.is_empty() {
        for (&(cx, cz), &kind) in &mask {
            let center = Vec3::new(cx as f32 + 0.5, 0.15, cz as f32 + 0.5);
            if (center - camera.position).length_squared() > 64.0 * 64.0 {
                continue;
            }
            if let Some(screen_pos) = project(center) {
                painter.circle_filled(screen_pos, 3.0, kind_color(kind, 190));
            }
        }
    }

    if !brush.is_active() {
        return None;
    }

    // The parts painted so far, outlined (only while the brush is on:
    // finding them walks the whole place).
    if brush.show_overlay {
        for (id, kind) in painted_parts(world) {
            let near = axcenity_scene::placement(world, id).is_some_and(|transform| {
                transform.w_axis.truncate().distance(camera.position) < 96.0
            });
            if near {
                outline_part(
                    &painter,
                    world,
                    id,
                    egui::Stroke::new(1.0, kind_color(kind, 150)),
                    project,
                );
            }
        }
    }

    let (pointer_pos, primary_down) = ctx.input(|input| {
        (
            input.pointer.hover_pos(),
            input.pointer.primary_down() && !input.modifiers.alt,
        )
    });
    let pointer = pointer_pos.filter(|pos| rect.contains(*pos))?;
    let uv = Vec2::new(
        (pointer.x - rect.left()) / width,
        (pointer.y - rect.top()) / height,
    );
    let ray = view.ray(uv);
    let spot = brush_spot(world, assets, ray)?;

    // The ring lies on the surface under the pointer, whichever way it
    // faces (a sill's top, a wall, a slope), a hair off it.
    let ring_color = match brush.mode {
        MaskBrushMode::Interior => egui::Color32::from_rgb(80, 170, 255),
        MaskBrushMode::Exterior => egui::Color32::from_rgb(245, 185, 65),
        MaskBrushMode::Erase => egui::Color32::from_rgb(235, 100, 100),
        MaskBrushMode::Off => egui::Color32::TRANSPARENT,
    };
    let (first, second) = along_surface(spot.normal);
    let lift = spot.normal * 0.05;
    const SEGMENTS: usize = 32;
    let ring: Vec<egui::Pos2> = (0..=SEGMENTS)
        .filter_map(|i| {
            let angle = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
            project(spot.point + lift + (first * angle.cos() + second * angle.sin()) * brush.radius)
        })
        .collect();
    if ring.len() >= 2 {
        painter.add(egui::Shape::line(ring, egui::Stroke::new(2.0, ring_color)));
    }
    // The part it's on, outlined, and named by the pointer: that's what a
    // click paints (the ground's cells where it isn't on a part).
    let label = match spot.part {
        Some(part) => {
            outline_part(
                &painter,
                world,
                part,
                egui::Stroke::new(1.5, ring_color),
                project,
            );
            world
                .get(part)
                .map(|instance| instance.name().to_owned())
                .unwrap_or_default()
        }
        None => tr("Ground cells").to_owned(),
    };
    painter.text(
        pointer + egui::vec2(14.0, 14.0),
        egui::Align2::LEFT_TOP,
        label,
        egui::FontId::proportional(theme::type_scale::SMALL),
        ring_color,
    );

    if !primary_down {
        return None;
    }
    let parts = match spot.part {
        Some(_) => parts_under_brush(world, assets, ray.origin, spot, brush.radius),
        None => Vec::new(),
    };
    let stroke = brush_dab(world, &mut mask, brush.mode, spot, &parts, brush.radius);
    (!stroke.is_empty()).then_some(stroke)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(world: &mut World, size: Vec3, position: Vec3) -> InstanceId {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        world
            .set_property(
                part,
                "Size",
                Value::Vector3(Vector3::new(size.x, size.y, size.z)),
            )
            .unwrap();
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(Vector3::new(position.x, position.y, position.z)),
            )
            .unwrap();
        part
    }

    fn toward(eye: Vec3, target: Vec3) -> axcenity_scene::Ray {
        axcenity_scene::Ray {
            origin: eye,
            direction: (target - eye).normalize(),
        }
    }

    #[test]
    fn the_brush_paints_the_parts_it_is_on_and_the_ground_s_cells_off_them() {
        let assets = axcenity_assets::Assets::default();
        let mut world = World::new();
        // A sill, and a wall far behind it that shows past its edge.
        let sill = block(
            &mut world,
            Vec3::new(2.0, 0.2, 0.5),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let far = block(
            &mut world,
            Vec3::new(8.0, 8.0, 1.0),
            Vec3::new(0.0, 4.0, -30.0),
        );
        let eye = Vec3::new(0.0, 6.0, 4.0);

        let spot = brush_spot(&world, &assets, toward(eye, Vec3::new(0.0, 1.1, 0.0))).unwrap();
        assert_eq!(spot.part, Some(sill));
        assert!(spot.normal.y > 0.99, "on the sill's top: {}", spot.normal);
        let parts = parts_under_brush(&world, &assets, eye, spot, 1.0);
        assert!(parts.contains(&sill));
        assert!(
            !parts.contains(&far),
            "what shows past the brush far behind"
        );

        let mut mask = Default::default();
        let stroke = brush_dab(
            &world,
            &mut mask,
            MaskBrushMode::Interior,
            spot,
            &parts,
            1.0,
        );
        assert_eq!(stroke.parts, vec![(sill, "Interior")]);
        assert_eq!(stroke.mask, None, "no ground cells under a part");
        world
            .set_property(
                sill,
                "WeatherSurface",
                Value::EnumItem(EnumItem {
                    enum_name: "WeatherSurface".to_owned(),
                    item: "Interior".to_owned(),
                }),
            )
            .unwrap();
        assert!(
            brush_dab(
                &world,
                &mut mask,
                MaskBrushMode::Interior,
                spot,
                &parts,
                1.0
            )
            .is_empty(),
            "painted already"
        );
        assert_eq!(
            painted_parts(&world),
            vec![(sill, SurfaceMaskKind::Interior)]
        );

        // Off the parts, on the level ground: its cells.
        let ground = brush_spot(&world, &assets, toward(eye, Vec3::new(6.0, 0.0, 6.0))).unwrap();
        assert_eq!(ground.part, None);
        let stroke = brush_dab(&world, &mut mask, MaskBrushMode::Exterior, ground, &[], 1.0);
        assert!(stroke.parts.is_empty());
        let cells = parse_surface_mask(stroke.mask.as_deref().unwrap());
        assert_eq!(cells.get(&(6, 6)), Some(&SurfaceMaskKind::Exterior));

        // Clear sets the painted parts back to Auto.
        apply_action(&mut world, WeatherInspectorAction::ClearSurfaceMask);
        assert!(painted_parts(&world).is_empty());
    }

    #[test]
    fn built_in_profiles_apply_to_world_and_round_trip() {
        let mut world = World::new();
        let blizzard = built_in_profiles()
            .into_iter()
            .find(|p| p.name == "Blizzard")
            .unwrap();
        let id = apply_action(
            &mut world,
            WeatherInspectorAction::ApplyProfile(blizzard.clone()),
        )
        .expect("creates Lighting/Weather");
        assert_eq!(find_weather(&world), Some(id));
        let read_back = current_profile(&world, "Blizzard".to_owned());
        assert_eq!(read_back, blizzard);

        apply_action(&mut world, WeatherInspectorAction::ToggleEnabled(false));
        assert!(!current_profile(&world, "Off".to_owned()).enabled);
    }

    #[test]
    fn custom_profiles_persist_to_disk() {
        let temp = std::env::temp_dir().join(format!(
            "axcenity_weather_profiles_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        let mut state = WeatherInspectorState::default();
        state.sync_project(Some(temp.as_path()));
        let profile = WeatherProfile {
            name: "Arctic Gale".to_owned(),
            enabled: true,
            precipitation: "Snow".to_owned(),
            intensity: 0.9,
            wetness: 0.0,
            snow_cover: 1.0,
            snow_thickness: 1.5,
            transition_time: 4.0,
            wind: [35.0, 0.0, 5.0],
        };
        state.save_custom_profile(Some(temp.as_path()), profile.clone());

        let mut reloaded = WeatherInspectorState::default();
        reloaded.sync_project(Some(temp.as_path()));
        assert_eq!(reloaded.custom_profiles, vec![profile]);

        reloaded.delete_custom_profile(Some(temp.as_path()), 0);
        let mut after_delete = WeatherInspectorState::default();
        after_delete.sync_project(Some(temp.as_path()));
        assert!(after_delete.custom_profiles.is_empty());
        let _ = std::fs::remove_dir_all(&temp);
    }
}
