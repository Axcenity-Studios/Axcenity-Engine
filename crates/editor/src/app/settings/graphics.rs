//! The Graphics page: this computer's preset, its overrides grouped by what
//! they draw, what each costs a frame, and what's in use once the GPU's
//! limits are applied (`docs/rendering/settings.md`).

use super::*;
use crate::responsive;
use crate::widgets::Tip;
use axcenity_locale::{tr, tr_args, tr_key};

/// What a setting costs a frame, as its tag beside the control says.
/// Measured on an RX 9070 XT (the hover note says where); the tags inform
/// and never change a preset's values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cost {
    /// No frame time measured (it may take video memory).
    None,
    /// Under about half a millisecond.
    Low,
    /// About half a millisecond to two.
    Medium,
    /// Over two milliseconds, or heavy work on the CPU.
    High,
}

impl Cost {
    fn label(self) -> &'static str {
        match self {
            Cost::None => tr("Free"),
            Cost::Low => tr("Low"),
            Cost::Medium => tr("Medium"),
            Cost::High => tr("High"),
        }
    }

    fn meaning(self) -> &'static str {
        match self {
            Cost::None => tr("No frame time measured"),
            Cost::Low => tr("Low cost: under about 0.5 ms a frame"),
            Cost::Medium => tr("Medium cost: about 0.5 to 2 ms a frame"),
            Cost::High => tr("High cost: over 2 ms a frame, or heavy CPU work"),
        }
    }

    fn color(self, palette: &Palette) -> egui::Color32 {
        match self {
            Cost::None => palette.text_weak,
            Cost::Low => palette.success,
            Cost::Medium => palette.warning,
            Cost::High => palette.error,
        }
    }
}

/// The rows in the Advanced fold, which search opens to show one.
const ADVANCED: &[&str] = &[
    "Shadow distance",
    "Far shadow detail",
    "Contact shadows",
    "Texture quality",
    "Texture memory",
    "Ray tracing distance",
    "Ray traced shadow resolution",
    "Real-time GI (raster)",
    "Vignette",
    "Film grain",
    "Chromatic aberration",
    "Sharpen",
    "Sun rays",
    "Lens flare",
];

/// This computer's graphics settings: a preset, its overrides, and what's
/// in use once the GPU's limits are applied, with why anything was lowered.
/// True when Restart now was clicked.
///
/// `drawn` is what the viewport's last frame held on the graphics card: a
/// world that needs more than the memory budgets is said so under the
/// quality, where it's seen without scrolling
/// (`RenderStats::memory_warnings`).
pub(super) fn graphics_page(
    ui: &mut egui::Ui,
    settings: &mut GraphicsSettings,
    capabilities: &Capabilities,
    drawn: Option<&axcenity_render::RenderStats>,
) -> bool {
    #[cfg(test)]
    for key in [DRAWN_ROWS, DRAWN_COSTS] {
        ui.data_mut(|data| data.remove::<Vec<String>>(egui::Id::new(key)));
    }
    page_title(
        ui,
        tr("Graphics"),
        tr("This computer's quality, for the viewport and Play. Not saved in projects."),
    );
    caption(
        ui,
        tr(
            "Each tag says what a setting costs a frame, measured on an RX 9070 XT; hover it \
         for the numbers.",
        ),
    );
    ui.add_space(space::S);
    let palette = theme::palette(ui.ctx());
    section(ui, tr_key("Quality"));
    widgets::segmented(
        ui,
        &mut settings.quality,
        &Quality::ALL.map(|quality| (quality, None, quality.label())),
    );
    hand_set_notice(ui, settings);
    // The scene is drawn on this screen: a dense one lowers the preset's
    // render scale on built-in graphics (`render_scale_on`).
    settings.pixels_per_point = Some(ui.ctx().pixels_per_point());
    let preset = GraphicsSettings {
        pixels_per_point: settings.pixels_per_point,
        ..GraphicsSettings::preset(settings.quality)
    };
    let preset_scale = preset.render_scale_on(capabilities);
    let effective = settings.effective(capabilities);
    // What the world in the viewport needs past the memory budgets.
    let memory = drawn
        .map(|stats| stats.memory_warnings(&effective))
        .unwrap_or_default();
    if !memory.is_empty() {
        ui.add_space(space::S);
        for warning in &memory {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(theme::with_icon(icons::WARNING, warning))
                        .size(type_scale::SMALL)
                        .color(palette.warning),
                )
                .wrap(),
            );
        }
    }

    ui.add_space(space::L);
    section(ui, tr_key("Resolution"));
    responsive::form(ui, "graphics resolution", |ui| {
        row(
            ui,
            tr_key("Upscaling"),
            Cost::Low,
            tr_key(
                "Below 100% render scale, takes the scene to the window's size. FSR 1 took 0.13 ms \
             at 1080p and 0.2 to 0.25 ms at 1440p and 4K. Temporal draws TAA at the window's \
             size: sharper, and it smooths edges itself, so it turns TAA on. Automatic is \
             Temporal with TAA and FSR 1 otherwise.",
            ),
            |ui| {
                choice(
                    ui,
                    "upscaler",
                    &mut settings.upscaler,
                    preset.upscaler(),
                    &Upscaler::ALL,
                    named(Upscaler::label),
                );
            },
        );
        row(
            ui,
            tr_key("Upscaling mode"),
            Cost::High,
            tr_key(
                "Sets the render scale: Quality draws 44% of the pixels, Balanced 35%, \
             Performance 25% and Ultra Performance 11%. Desert Homestead's GPU frame was 3.75 \
             ms plus 1.09 ms for each million pixels drawn.",
            ),
            |ui| upscaling_mode(ui, settings, capabilities),
        );
        row(
            ui,
            tr_key("Render scale"),
            Cost::High,
            tr_key(
                "The pixels drawn grow with the square of the scale. Desert Homestead's GPU frame \
             was 3.75 ms plus 1.09 ms for each million pixels (2560 × 1405 is 3.6 million).",
            ),
            |ui| {
                custom_value(
                    ui,
                    &mut settings.render_scale,
                    preset_scale,
                    tr("Off, the preset's scale is used."),
                    (
                        tr_args(
                            "Preset ({value}%)",
                            &[("value", &(preset_scale * 100.0).round())],
                        ),
                        None,
                    ),
                    |ui, scale| {
                        let mut percent = (*scale * 100.0).round();
                        let range = RENDER_SCALE_RANGE;
                        if ui
                            .add(
                                egui::DragValue::new(&mut percent)
                                    .range(range.start() * 100.0..=range.end() * 100.0)
                                    .speed(1.0)
                                    .suffix("%"),
                            )
                            .changed()
                        {
                            *scale = percent / 100.0;
                        }
                    },
                );
            },
        );
        row(
            ui,
            tr_key("Upscale sharpness"),
            Cost::None,
            tr_key(
                "How much the upscale's contrast-adaptive sharpen (FSR's RCAS) sharpens, part of \
             the upscale pass: nothing measurable. 0.9 is FSR's default.",
            ),
            |ui| {
                custom_value(
                    ui,
                    &mut settings.upscale_sharpness,
                    preset.upscale_sharpness(),
                    tr("Off, FSR's default sharpness is used."),
                    (
                        tr_args(
                            "Preset ({value})",
                            &[("value", &format!("{:.2}", preset.upscale_sharpness()))],
                        ),
                        None,
                    ),
                    |ui, sharpness| {
                        ui.allocate_ui(egui::vec2(160.0, ui.spacing().interact_size.y), |ui| {
                            axcenity_editor_kit::numeric::scrub(
                                ui,
                                "upscale sharpness",
                                sharpness,
                                UPSCALE_SHARPNESS_RANGE,
                                "",
                                Some(preset.upscale_sharpness()),
                            )
                        })
                        .inner
                        .tip(tr("1 sharpens most; 0 leaves the upscale soft."));
                    },
                );
            },
        );
        row(
            ui,
            tr_key("Dynamic resolution"),
            Cost::None,
            tr_key(
                "Holds a frame rate by moving the render scale between a lowest and highest \
             while the GPU is what holds frames back; a frame the CPU holds back keeps its \
             scale. The UI stays sharp. In the player; needs a GPU that can time its frames.",
            ),
            |ui| {
                custom_value(
                    ui,
                    &mut settings.dynamic_resolution,
                    DynamicResolution::default(),
                    tr("Off, the render scale stays where it's set."),
                    ("Off".to_owned(), None),
                    |ui, dynamic| {
                        let mut fps = dynamic.target_fps.round();
                        if ui
                            .add(
                                egui::DragValue::new(&mut fps)
                                    .range(TARGET_FPS_RANGE)
                                    .speed(1.0)
                                    .suffix(" fps"),
                            )
                            .tip(tr("The frame rate to hold."))
                            .changed()
                        {
                            dynamic.target_fps = fps;
                        }
                        let range = RENDER_SCALE_RANGE;
                        let percent = |ui: &mut egui::Ui, scale: &mut f32, tip: &str| {
                            let mut value = (*scale * 100.0).round();
                            if ui
                                .add(
                                    egui::DragValue::new(&mut value)
                                        .range(range.start() * 100.0..=range.end() * 100.0)
                                        .speed(5.0)
                                        .suffix("%"),
                                )
                                .tip(tip)
                                .changed()
                            {
                                *scale = value / 100.0;
                            }
                        };
                        percent(ui, &mut dynamic.min_scale, tr("The lowest render scale."));
                        percent(ui, &mut dynamic.max_scale, tr("The highest render scale."));
                        *dynamic = dynamic.checked();
                    },
                );
            },
        );
        row(
            ui,
            tr_key("Anti-aliasing"),
            Cost::Medium,
            tr_key(
                "MSAA 4× cost 0.7 to 1.5 ms at 2560 × 1440 (Dry Patch); FXAA and TAA are one \
             cheap pass. TAA suits ray tracing, which it smooths over frames.",
            ),
            |ui| {
                choice(
                    ui,
                    "anti-aliasing",
                    &mut settings.anti_aliasing,
                    preset.anti_aliasing(),
                    &AntiAliasing::ALL,
                    named(AntiAliasing::label),
                );
            },
        );
    });

    ui.add_space(space::L);
    section(ui, tr_key("Lighting"));
    responsive::form(ui, "graphics lighting", |ui| {
        row(
            ui,
            tr_key("Shadow quality"),
            Cost::High,
            tr_key(
                "The largest raster pass. At 2560 × 1440 (Dry Patch) no shadows at all saved 4.4 \
             to 5.0 ms, and High's maps instead of Ultra's saved 2.6 to 2.9 ms.",
            ),
            |ui| {
                choice(
                    ui,
                    "shadow quality",
                    &mut settings.shadow_quality,
                    preset.shadow_quality(),
                    &ShadowQuality::ALL,
                    named(ShadowQuality::label),
                );
            },
        );
        row(
            ui,
            tr_key("Ambient occlusion"),
            Cost::Low,
            tr_key("Screen-space ambient occlusion took 0.1 to 0.2 ms at 2560 × 1440 (Dry Patch)."),
            |ui| {
                choice(
                    ui,
                    "ambient occlusion",
                    &mut settings.ambient_occlusion,
                    preset.ambient_occlusion(),
                    &AmbientOcclusion::ALL,
                    named(AmbientOcclusion::label),
                );
            },
        );
        row(
            ui,
            tr_key("Global illumination"),
            Cost::Low,
            tr_key(
                "Baked probes cost nothing a frame. Traced in software, on a forest at 1080p, \
             its pass took about 1.7 ms at Low, 3.4 at Medium and 5.9 at High, which is traced \
             at Medium unless Full quality is ticked. With hardware ray tracing it added 0 to \
             2 fps on top of traced shadows and ambient occlusion in Desert Homestead.",
            ),
            |ui| {
                let realtime = settings.realtime_gi();
                let label = |gi: RayTracedGlobalIllumination| match gi {
                    RayTracedGlobalIllumination::Off if realtime => {
                        tr("Real-time probes").to_owned()
                    }
                    RayTracedGlobalIllumination::Off => tr("Baked probes").to_owned(),
                    gi => tr_args("Ray traced {quality}", &[("quality", &tr(gi.label()))]),
                };
                // Without ray queries its rays are traced in software (RL3).
                let how = if capabilities.ray_queries {
                    tr("Traced with hardware ray tracing.")
                } else if capabilities.compute_shaders {
                    tr(
                        "This GPU traces it in software (compute shaders), without hardware ray \
                     tracing.",
                    )
                } else {
                    tr("Ray traced GI needs compute shaders, which this GPU lacks.")
                };
                ui.add_enabled_ui(
                    capabilities.ray_queries || capabilities.compute_shaders,
                    |ui| {
                        choice(
                            ui,
                            "global illumination",
                            &mut settings.ray_traced_global_illumination,
                            preset.ray_traced_global_illumination(),
                            &RayTracedGlobalIllumination::ALL,
                            label,
                        )
                        .tip(tr_args(
                            "Bounced light from light probes around the camera and in \
                             LightProbeVolumes. Baked keeps each volume's bake; ray traced \
                             traces them again as the light changes. {how}",
                            &[("how", &how)],
                        ));
                    },
                );
                software_gi_cap(ui, settings, capabilities);
            },
        );
        row(
            ui,
            tr_key("Screen-space GI"),
            Cost::Low,
            tr_key(
                "Gathered in the ambient occlusion pass from last frame's picture; its cost is \
             not measured yet.",
            ),
            |ui| {
                let gathered = effective.ambient_occlusion != AmbientOcclusion::Off;
                ui.add_enabled_ui(gathered, |ui| {
                    choice(
                        ui,
                        "screen space gi",
                        &mut settings.screen_space_gi,
                        preset.screen_space_gi(),
                        &[true, false],
                        on_off,
                    )
                    .tip(tr(
                        "Light bounces between nearby surfaces on the screen: a red wall tints \
                         the floor beside it. On at High and Ultra.",
                    ));
                });
                if !gathered {
                    note(ui, tr("Needs ambient occlusion"));
                }
            },
        );
    });

    ui.add_space(space::L);
    section(ui, tr_key("Reflections"));
    responsive::form(ui, "graphics reflections", |ui| {
        row(
            ui,
            tr_key("Sky and probe reflections"),
            Cost::None,
            tr_key(
                "No frame time measured: the maps are made again only when the sky or a probe \
             changes. Higher qualities take more video memory (Ultra's are 256² a face).",
            ),
            |ui| {
                choice(
                    ui,
                    "reflection quality",
                    &mut settings.reflection_quality,
                    preset.reflection_quality(),
                    &ReflectionQuality::ALL,
                    named(ReflectionQuality::label),
                )
                .tip(tr(
                    "The sky's environment maps and reflection probes. Low reflects the sky's \
                     gradient only.",
                ));
            },
        );
        row(
            ui,
            tr_key("Screen-space reflections"),
            Cost::Medium,
            tr_key("About 1 ms at 2560 × 1440 in Overgrown Street."),
            |ui| {
                let replaced = effective.ray_traced_reflections != RayTracedReflections::Off;
                ui.add_enabled_ui(!replaced, |ui| {
                    choice(
                        ui,
                        "screen space reflections",
                        &mut settings.screen_space_reflections,
                        preset.screen_space_reflections(),
                        &[true, false],
                        on_off,
                    )
                    .tip(tr("Smooth and wet surfaces reflect what's on the screen."));
                });
                if replaced {
                    note(ui, tr("Replaced by ray traced reflections"));
                }
            },
        );
        row(
            ui,
            tr_key("Camera reflection probe"),
            Cost::Low,
            tr_key(
                "One 128-pixel face of a cube a frame: about 0.45 ms at 2560 × 1373 (Desert Homestead, \
             RX 9070 XT), 0.5 to 0.7 ms in a dense forest.",
            ),
            |ui| {
                let maps = effective.reflection_quality != ReflectionQuality::Low;
                ui.add_enabled_ui(maps, |ui| {
                    choice(
                        ui,
                        "camera reflection probe",
                        &mut settings.camera_reflection_probe,
                        preset.camera_reflection_probe(),
                        &[true, false],
                        on_off,
                    )
                    .on_hover_text(tr(
                        "A reflection probe that follows the camera: canopies, eaves and \
                         buildings hide the sky in reflections, where no reflection probe is.",
                    ));
                });
                if !maps {
                    note(ui, tr("Needs reflection quality Medium or more"));
                }
            },
        );
        row(
            ui,
            tr_key("Reflections in wet weather"),
            Cost::Medium,
            tr_key(
                "While it's wet, screen-space reflections and the camera's probe: about 1 ms at 1440p \
             in Overgrown Street's rain, which held 60 fps at Medium (RX 9070 XT).",
            ),
            |ui| {
                choice(
                    ui,
                    "reflections in wet weather",
                    &mut settings.wet_reflections,
                    preset.wet_reflections(),
                    &[true, false],
                    on_off,
                )
                .on_hover_text(tr(
                    "While it rains and after, screen-space reflections and the camera's probe \
                     are drawn even where they're off, so puddles and wet roofs mirror what \
                     stands around them instead of a bare sky.",
                ));
            },
        );
    });

    ui.add_space(space::L);
    section(ui, tr_key("Atmosphere"));
    responsive::form(ui, "graphics atmosphere", |ui| {
        row(
            ui,
            tr_key("Clouds"),
            Cost::Low,
            tr_key("0.14 to 0.30 ms at 1920 × 1080 on Ultra, traced at half size first."),
            |ui| {
                choice(
                    ui,
                    "cloud quality",
                    &mut settings.cloud_quality,
                    preset.cloud_quality(),
                    &CloudQuality::ALL,
                    named(CloudQuality::label),
                )
                .tip(tr(
                    "How detailed a world's volumetric clouds are. Low is a flat sheet.",
                ));
            },
        );
        row(
            ui,
            tr_key("Grass detail"),
            Cost::Medium,
            tr_key(
                "A meadow filling a 2560 × 1373 view: 2.6 ms at Ultra, 1.9 ms at High (RX 9070 XT).",
            ),
            |ui| {
                choice(
                    ui,
                    "grass detail",
                    &mut settings.grass_detail,
                    preset.grass_detail(),
                    &GrassDetail::ALL,
                    named(GrassDetail::label),
                )
                .tip(tr(
                    "How far terrain grass stays full before it thins out, and how far it's \
                     drawn. Higher hides the ground under far grass.",
                ));
            },
        );
        row(
            ui,
            tr_key("Volumetric fog"),
            Cost::Low,
            tr_key("0.38 ms in Desert Homestead at 1920 × 1080."),
            |ui| {
                choice(
                    ui,
                    "volumetric fog",
                    &mut settings.volumetric_fog,
                    preset.volumetric_fog(),
                    &[true, false],
                    on_off,
                )
                .tip(tr("Sun shafts and lamp light in an Atmosphere's fog."));
            },
        );
    });

    ui.add_space(space::L);
    let restart = ray_tracing_section(ui, settings, capabilities, &preset);

    ui.add_space(space::L);
    section(ui, tr_key("Camera effects"));
    caption(
        ui,
        tr(
            "Only drawn when the world uses them (its Lighting, or an effect such as \
         DepthOfFieldEffect).",
        ),
    );
    responsive::form(ui, "graphics camera effects", |ui| {
        row(
            ui,
            tr_key("Bloom and tone mapping"),
            Cost::Low,
            tr_key("Post-processing took 0.1 ms at 2560 × 1440 (Dry Patch)."),
            |ui| {
                choice(
                    ui,
                    "post-processing",
                    &mut settings.post_processing,
                    preset.post_processing(),
                    &[true, false],
                    on_off,
                )
                .tip(tr(
                    "Off draws no bloom or tone mapping, whatever the world's Lighting asks for.",
                ));
            },
        );
        row(
            ui,
            tr_key("Depth of field"),
            Cost::Low,
            tr_key(
                "A blur pass over the screen while a DepthOfFieldEffect is on; not measured on its \
             own.",
            ),
            |ui| {
                choice(
                    ui,
                    "depth of field",
                    &mut settings.depth_of_field,
                    preset.depth_of_field(),
                    &DepthOfFieldQuality::ALL,
                    named(DepthOfFieldQuality::label),
                );
            },
        );
        row(
            ui,
            tr_key("Motion blur"),
            Cost::Low,
            tr_key(
                "A blur pass over the screen while a MotionBlurEffect is on; not measured on its \
             own.",
            ),
            |ui| {
                choice(
                    ui,
                    "motion blur",
                    &mut settings.motion_blur,
                    preset.motion_blur(),
                    &MotionBlurQuality::ALL,
                    named(MotionBlurQuality::label),
                );
            },
        );
        row(
            ui,
            tr_key("Lens effects"),
            Cost::None,
            tr_key(
                "Vignette, film grain, chromatic aberration, sharpen and sun rays are drawn in the \
             post-processing pass: nothing measurable.",
            ),
            |ui| lens_effects(ui, settings, &preset),
        );
    });

    ui.add_space(space::L);
    advanced_section(ui, settings, capabilities, &preset, &effective);
    ui.add_space(space::L);
    in_use_section(ui, settings, capabilities);
    restart
}

/// One row of a [`responsive::form`]: the name search finds it by, the
/// control, and its cost tag (`note` says what was measured).
fn row<R>(
    ui: &mut egui::Ui,
    name: &str,
    cost: Cost,
    note: &str,
    control: impl FnOnce(&mut egui::Ui) -> R,
) {
    #[cfg(test)]
    remember(ui, DRAWN_ROWS, name);
    found_label(ui, name);
    responsive::toolbar(ui, |ui| {
        control(ui);
        cost_tag(ui, name, cost, note);
    });
    ui.end_row();
}

/// The tag saying what `name` costs a frame, with `note` on hover.
fn cost_tag(ui: &mut egui::Ui, name: &str, cost: Cost, note: &str) {
    #[cfg(test)]
    remember(ui, DRAWN_COSTS, name);
    #[cfg(not(test))]
    let _ = name;
    let palette = theme::palette(ui.ctx());
    pill(
        ui,
        &theme::with_icon(icons::GAUGE, cost.label()),
        cost.color(&palette),
    )
    .tip(tr_args(
        "{meaning}. RX 9070 XT: {note}",
        &[("meaning", &cost.meaning()), ("note", &tr(note))],
    ));
}

/// Where the tests read which rows the page drew, and which had a tag.
#[cfg(test)]
pub(super) const DRAWN_ROWS: &str = "graphics rows drawn";
#[cfg(test)]
pub(super) const DRAWN_COSTS: &str = "graphics costs drawn";

#[cfg(test)]
fn remember(ui: &egui::Ui, key: &str, name: &str) {
    ui.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<String>>(egui::Id::new(key))
            .push(name.to_owned())
    });
}

/// A small rounded tag of `text` tinted with `color`, one widget so a
/// [`responsive::toolbar`] can wrap it.
fn pill(ui: &mut egui::Ui, text: &str, color: egui::Color32) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::new(type_scale::CAPTION, theme::medium_family()),
        color,
    );
    let size = galley.size() + egui::vec2(14.0, 4.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            theme::radius::CONTROL,
            theme::mix(palette.surface, color, 0.16),
            egui::Stroke::new(1.0_f32, theme::mix(palette.surface, color, 0.32)),
            egui::StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    response
}

/// A quiet line of explanation under a section.
fn caption(ui: &mut egui::Ui, text: &str) {
    let palette = theme::palette(ui.ctx());
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .size(type_scale::CAPTION)
                .color(palette.text_weak),
        )
        .wrap(),
    );
}

/// A short remark beside a control, such as why it does nothing now.
fn note(ui: &mut egui::Ui, text: &str) {
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .size(type_scale::CAPTION)
            .color(palette.text_weak),
    );
}

/// The saved settings set by hand on top of the preset, which picking
/// another preset leaves as they are: those whose saved value isn't the
/// preset's. Hardware ray tracing isn't counted: it's a switch of its own
/// that takes a restart.
pub(super) fn hand_set(settings: &GraphicsSettings) -> Vec<String> {
    let saved = |settings: &GraphicsSettings| match serde_json::to_value(settings) {
        Ok(serde_json::Value::Object(fields)) => fields,
        _ => serde_json::Map::new(),
    };
    let preset = saved(&GraphicsSettings::preset(settings.quality));
    saved(settings)
        .into_iter()
        .filter(|(key, value)| {
            !matches!(key.as_str(), "quality" | "automatic" | "ray_tracing")
                && preset.get(key) != Some(value)
        })
        .map(|(key, _)| key)
        .collect()
}

/// Under the presets: how many settings are set by hand, so a preset
/// doesn't change them, with a button that sets them all back to the
/// preset's. Picking Medium left Reflections on Ultra and three ray traced
/// effects on High, and nothing on the page said so (Paul's MacBook,
/// 2026-12-25).
fn hand_set_notice(ui: &mut egui::Ui, settings: &mut GraphicsSettings) {
    let count = hand_set(settings).len();
    if count == 0 {
        return;
    }
    let palette = theme::palette(ui.ctx());
    ui.add_space(space::XS);
    responsive::toolbar(ui, |ui| {
        let text = if count == 1 {
            tr("1 setting below is set by hand, so the preset doesn't change it.").to_owned()
        } else {
            tr_args(
                "{count} settings below are set by hand, so the preset doesn't change them.",
                &[("count", &count)],
            )
        };
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .size(type_scale::SMALL)
                    .color(palette.text_secondary),
            )
            .wrap(),
        );
        if ui
            .add(widgets::button(
                widgets::Role::Secondary,
                Some(icons::ARROW_COUNTER_CLOCKWISE),
                tr("Use the preset for all"),
                &palette,
            ))
            .tip(tr(
                "Sets every setting below back to this preset's value. Hardware ray tracing \
                 stays as it is.",
            ))
            .clicked()
        {
            *settings = GraphicsSettings {
                automatic: settings.automatic,
                ray_tracing: settings.ray_tracing,
                pixels_per_point: settings.pixels_per_point,
                ..GraphicsSettings::preset(settings.quality)
            };
        }
    });
}

/// The upscaling modes, each a render scale (Quality 67%, Balanced 59%...):
/// picking one sets the render scale, and a scale that is none of them
/// shows as Custom.
fn upscaling_mode(ui: &mut egui::Ui, settings: &mut GraphicsSettings, capabilities: &Capabilities) {
    let current = UpscalingMode::of_scale(settings.render_scale_on(capabilities));
    let label = |mode: UpscalingMode| match mode.scale() {
        Some(scale) => format!("{} ({}%)", tr(mode.label()), (scale * 100.0).round()),
        None => tr(mode.label()).to_owned(),
    };
    let mut chosen = current;
    egui::ComboBox::from_id_salt("upscaling mode")
        .selected_text(label(current))
        .show_ui(ui, |ui| {
            for mode in UpscalingMode::NAMED {
                ui.selectable_value(&mut chosen, mode, label(mode));
            }
        });
    if chosen != current {
        settings.render_scale = chosen.scale();
    }
}

/// A `label` method as a function giving a `String`, for [`choice`].
fn named<T>(label: fn(T) -> &'static str) -> impl Fn(T) -> String {
    move |value| label(value).to_owned()
}

fn on_off(on: bool) -> String {
    if on { "On" } else { "Off" }.to_owned()
}

/// A preset-or-override menu: Preset (the preset's `preset` value), then
/// each of `choices`, named by `label`. Returns the menu button's response.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut Option<T>,
    preset: T,
    choices: &[T],
    label: impl Fn(T) -> String,
) -> egui::Response {
    let text = |choice: Option<T>| match choice {
        Some(choice) => label(choice),
        None => tr_args("Preset ({value})", &[("value", &label(preset))]),
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(text(*value))
        .show_ui(ui, |ui| {
            for choice in std::iter::once(None).chain(choices.iter().copied().map(Some)) {
                ui.selectable_value(value, choice, text(choice));
            }
        })
        .response
}

/// A number that's the preset's until its checkbox is ticked: then `edit`
/// draws its own field. While it's the preset's, `shown` is what's said
/// (and why, on hover).
fn custom_value<T: Copy>(
    ui: &mut egui::Ui,
    value: &mut Option<T>,
    preset: T,
    off_tip: &str,
    shown: (String, Option<String>),
    edit: impl FnOnce(&mut egui::Ui, &mut T),
) {
    let palette = theme::palette(ui.ctx());
    let mut custom = value.is_some();
    if ui.checkbox(&mut custom, "").tip(off_tip).changed() {
        *value = custom.then_some(preset);
    }
    match value {
        Some(value) => edit(ui, value),
        None => {
            let (text, why) = shown;
            let label = ui.label(egui::RichText::new(text).color(palette.text_secondary));
            if let Some(why) = why {
                label.tip(why);
            }
        }
    }
}

/// One menu for all six lens effects: Preset, On or Off sets every one;
/// it reads Mixed while they differ (set apart in Advanced).
fn lens_effects(ui: &mut egui::Ui, settings: &mut GraphicsSettings, preset: &GraphicsSettings) {
    let presets = [
        preset.vignette(),
        preset.film_grain(),
        preset.chromatic_aberration(),
        preset.sharpen(),
        preset.sun_rays(),
        preset.lens_flare(),
    ];
    let mut lens = [
        &mut settings.vignette,
        &mut settings.film_grain,
        &mut settings.chromatic_aberration,
        &mut settings.sharpen,
        &mut settings.sun_rays,
        &mut settings.lens_flare,
    ];
    let first = *lens[0];
    let same = lens.iter().all(|value| **value == first);
    let text = |choice: Option<bool>| match choice {
        Some(on) => on_off(on),
        None if presets.iter().all(|on| *on == presets[0]) => {
            tr_args("Preset ({value})", &[("value", &on_off(presets[0]))])
        }
        None => tr("Preset (mixed)").to_owned(),
    };
    egui::ComboBox::from_id_salt("lens effects")
        .selected_text(if same {
            text(first)
        } else {
            tr("Mixed").to_owned()
        })
        .show_ui(ui, |ui| {
            for choice in [None, Some(true), Some(false)] {
                if ui
                    .selectable_label(same && first == choice, text(choice))
                    .clicked()
                {
                    for value in lens.iter_mut() {
                        **value = choice;
                    }
                }
            }
        })
        .response
        .tip(tr(
            "Vignette, film grain, chromatic aberration, sharpen and sun rays at once. Each \
             is set apart under Advanced.",
        ));
}

/// Finer controls the preset sets, folded away unless search asks for one.
fn advanced_section(
    ui: &mut egui::Ui,
    settings: &mut GraphicsSettings,
    capabilities: &Capabilities,
    preset: &GraphicsSettings,
    effective: &EffectiveGraphics,
) {
    let sought = sought_setting(ui.ctx()).is_some_and(|name| ADVANCED.contains(&name));
    egui::CollapsingHeader::new(tr("Advanced"))
        .id_salt("graphics advanced")
        .default_open(false)
        .open(sought.then_some(true))
        .show(ui, |ui| {
            caption(
                ui,
                tr("Finer controls the preset sets. Most change little on their own."),
            );
            ui.add_space(space::XS);
            responsive::form(ui, "graphics advanced", |ui| {
                advanced_rows(ui, settings, capabilities, preset, effective);
            });
        });
}

fn advanced_rows(
    ui: &mut egui::Ui,
    settings: &mut GraphicsSettings,
    capabilities: &Capabilities,
    preset: &GraphicsSettings,
    effective: &EffectiveGraphics,
) {
    row(
        ui,
        tr_key("Shadow distance"),
        Cost::Low,
        tr_key(
            "Shorter isn't cheaper: halving it made Dry Patch's shadows 0.4 to 1.4 ms slower, \
         since the same casters land in denser cascades.",
        ),
        |ui| {
            custom_value(
                ui,
                &mut settings.shadow_distance,
                preset.shadow_distance(),
                tr("Off, the preset's distance is used."),
                (
                    tr_args(
                        "Preset ({value} units)",
                        &[("value", &preset.shadow_distance())],
                    ),
                    None,
                ),
                |ui, distance| {
                    ui.add(
                        egui::DragValue::new(distance)
                            .range(0.0..=5000.0)
                            .speed(1.0)
                            .suffix(" units"),
                    );
                },
            );
        },
    );
    row(
        ui,
        tr_key("Far shadow detail"),
        Cost::Low,
        tr_key(
            "The farthest shadow cascade draws each tree or model at the level of detail its \
         size in that map calls for. On saves GPU time in dense scenes; off draws it as the \
         camera sees it.",
        ),
        |ui| {
            choice(
                ui,
                "far shadow detail",
                &mut settings.shadow_lod,
                preset.shadow_lod(),
                &[true, false],
                on_off,
            );
        },
    );
    row(
        ui,
        tr_key("Contact shadows"),
        Cost::Low,
        tr_key(
            "A short march through the screen's depth for the gaps the shadow maps miss; \
         skipped under ray traced shadows.",
        ),
        |ui| {
            choice(
                ui,
                "contact shadows",
                &mut settings.contact_shadows,
                preset.contact_shadows(),
                &[true, false],
                on_off,
            );
            if effective.ray_traced_shadows != RayTracedShadows::Off {
                note(ui, tr("No effect under ray traced shadows"));
            }
        },
    );
    row(
        ui,
        tr_key("Texture quality"),
        Cost::Low,
        tr_key(
            "Full filters textures at glancing angles: up to about 0.1 ms at 2560 × 1373 \
         (Desert Homestead, Overgrown Street, RX 9070 XT). Lower qualities take less video \
         memory.",
        ),
        |ui| {
            choice(
                ui,
                "texture quality",
                &mut settings.texture_quality,
                preset.texture_quality(),
                &TextureQuality::ALL,
                named(TextureQuality::label),
            );
        },
    );
    row(
        ui,
        tr_key("Texture memory"),
        Cost::None,
        tr_key(
            "No frame time measured: how much video memory textures may hold before the least \
         recently drawn lose detail.",
        ),
        |ui| {
            let (text, why) = automatic_texture_budget(preset, capabilities);
            custom_value(
                ui,
                &mut settings.texture_budget,
                preset.texture_budget_on(capabilities),
                tr(
                    "Off, the budget follows this graphics card's memory, or is the preset's where \
                 that isn't known.",
                ),
                (text, Some(why)),
                |ui, budget| {
                    ui.add(
                        egui::DragValue::new(budget)
                            .range(TEXTURE_BUDGET_RANGE)
                            .speed(4.0)
                            .suffix(" MB"),
                    );
                },
            );
        },
    );
    row(
        ui,
        tr_key("Ray tracing distance"),
        Cost::High,
        tr_key(
            "Mostly the CPU's: Overgrown Street's ray traced scene took 8.6 ms of the frame's \
         thread. Farther keeps more of the world in it. Used only while a ray traced effect \
         is on.",
        ),
        |ui| {
            custom_value(
                ui,
                &mut settings.ray_tracing_distance,
                preset.ray_tracing_distance(),
                tr("Off, the preset's distance is used."),
                (
                    tr_args(
                        "Preset ({value} units)",
                        &[("value", &preset.ray_tracing_distance())],
                    ),
                    None,
                ),
                |ui, distance| {
                    ui.add(
                        egui::DragValue::new(distance)
                            .range(RAY_TRACING_DISTANCE_RANGE)
                            .speed(5.0)
                            .suffix(" units"),
                    );
                },
            );
        },
    );
    row(
        ui,
        tr_key("Ray traced shadow resolution"),
        Cost::Medium,
        tr_key(
            "Half saves about 55% of traced shadows: 12.8 ms at Full and 5.5 ms at Half in \
         Overgrown Street.",
        ),
        |ui| {
            ui.add_enabled_ui(
                capabilities.ray_queries && settings.ray_traced_shadows() != RayTracedShadows::Off,
                |ui| {
                    choice(
                        ui,
                        "ray traced shadow resolution",
                        &mut settings.ray_traced_shadow_resolution,
                        preset.ray_traced_shadow_resolution(),
                        &RayShadowResolution::ALL,
                        named(RayShadowResolution::label),
                    )
                    .tip(tr(
                        "Full traces the sun's rays from every pixel. Half traces one pixel of \
                         each 2 × 2 (a different one each frame under TAA) and fills the rest \
                         from those on the same surface. Half at every preset.",
                    ));
                },
            );
        },
    );
    row(
        ui,
        tr_key("Real-time GI (raster)"),
        Cost::High,
        tr_key(
            "On the CPU: in the editor at Ultra it once took 434 ms a frame (light probes drawn \
         again on one thread in a 36,000-item scene).",
        ),
        |ui| {
            choice(
                ui,
                "realtime gi",
                &mut settings.realtime_gi,
                preset.realtime_gi(),
                &[true, false],
                on_off,
            )
            .tip(tr(
                "Light probe volumes drawn again while the world's light changes, instead of \
                 keeping their bakes, without ray tracing. Off at every preset. On, the preset \
                 sets how much: Low one probe a frame at 8² a face, Medium two at 8², High two \
                 at 16² and Ultra four at 16².",
            ));
            if effective.ray_traced_global_illumination != RayTracedGlobalIllumination::Off {
                note(ui, tr("Ray traced GI takes its place"));
            }
        },
    );
    let switches = [
        ("Vignette", preset.vignette(), &mut settings.vignette),
        ("Film grain", preset.film_grain(), &mut settings.film_grain),
        (
            "Chromatic aberration",
            preset.chromatic_aberration(),
            &mut settings.chromatic_aberration,
        ),
        ("Sharpen", preset.sharpen(), &mut settings.sharpen),
        ("Sun rays", preset.sun_rays(), &mut settings.sun_rays),
        ("Lens flare", preset.lens_flare(), &mut settings.lens_flare),
    ];
    for (name, preset_on, value) in switches {
        row(
            ui,
            name,
            Cost::None,
            tr_key("Drawn in the post-processing pass: nothing measurable."),
            |ui| {
                choice(ui, name, value, preset_on, &[true, false], on_off);
            },
        );
    }
}

/// What the renderer is using after the preset, the overrides and the
/// GPU's limits: a line of tags, and why anything was lowered.
fn in_use_section(ui: &mut egui::Ui, settings: &GraphicsSettings, capabilities: &Capabilities) {
    let palette = theme::palette(ui.ctx());
    section(ui, tr_key("In use"));
    let effective = settings.effective(capabilities);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .corner_radius(theme::radius::CARD)
        .inner_margin(space::margin(space::M, space::S))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            responsive::toolbar(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                pill(
                    ui,
                    &tr_args(
                        "Preset: {preset}",
                        &[("preset", &tr(settings.quality.label()))],
                    ),
                    palette.accent_text,
                );
                let neutral = palette.text_secondary;
                pill(
                    ui,
                    &tr_args(
                        "Scale: {value}%",
                        &[("value", &(effective.render_scale * 100.0).round())],
                    ),
                    neutral,
                );
                if effective.render_scale < 1.0 || effective.dynamic_resolution.is_some() {
                    let upscaler = if effective.fsr3_upscaling() {
                        Upscaler::Fsr3
                    } else if effective.light_upscaling() {
                        Upscaler::Light
                    } else if effective.temporal_upscaling() {
                        Upscaler::Temporal
                    } else {
                        Upscaler::Fsr1
                    };
                    pill(
                        ui,
                        &tr_args(
                            "Upscaled: {upscaler}",
                            &[("upscaler", &tr(upscaler.label()))],
                        ),
                        neutral,
                    );
                }
                pill(
                    ui,
                    &tr_args("AA: {aa}", &[("aa", &tr(effective.anti_aliasing.label()))]),
                    neutral,
                );
                pill(
                    ui,
                    &tr_args(
                        "Shadows: {shadows}",
                        &[("shadows", &tr(effective.shadow_quality.label()))],
                    ),
                    neutral,
                );
                pill(
                    ui,
                    &tr_args(
                        "Textures {textures} MB · meshes {meshes} MB",
                        &[
                            ("textures", &(effective.texture_budget >> 20)),
                            ("meshes", &(effective.mesh_budget >> 20)),
                        ],
                    ),
                    neutral,
                )
                .tip(tr("The memory budgets for textures and meshes."));
                let rt_any = effective.ray_traced_shadows != RayTracedShadows::Off
                    || effective.ray_traced_ambient_occlusion != RayTracedAmbientOcclusion::Off
                    || effective.ray_traced_global_illumination != RayTracedGlobalIllumination::Off
                    || effective.ray_traced_reflections != RayTracedReflections::Off;
                let (text, color) = if effective.ray_queries && rt_any {
                    (tr("Hardware RT active"), palette.success)
                } else if effective.ray_traced_gi_in_software {
                    (tr("Software GI active"), palette.accent_text)
                } else if effective.ray_queries {
                    (tr("Hardware RT ready"), neutral)
                } else {
                    (tr("Raster only"), palette.text_weak)
                };
                pill(ui, text, color).tip(ray_tracing_in_use(&effective));
            });
            for note in &effective.notes {
                ui.add_space(space::XXS);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(theme::with_icon(icons::WARNING, note))
                            .size(type_scale::SMALL)
                            .color(palette.warning),
                    )
                    .wrap(),
                );
            }
        });
    ui.add_space(space::XS);
    caption(
        ui,
        tr(
            "A world's Lighting can ask for less (ShadowsEnabled, ShadowDistance, \
         PostProcessingEnabled), never more.",
        ),
    );
}

/// Hardware ray tracing: whether this GPU can, and each ray traced effect,
/// off unless turned on (`docs/rendering/ray-tracing.md`). True when
/// Restart now was clicked.
fn ray_tracing_section(
    ui: &mut egui::Ui,
    settings: &mut GraphicsSettings,
    capabilities: &Capabilities,
    preset: &GraphicsSettings,
) -> bool {
    let palette = theme::palette(ui.ctx());
    section(ui, tr_key("Ray tracing"));
    let can_rt = axcenity_render::adapters::adapter_can_ray_trace();
    let restart_needed = needs_restart(capabilities.ray_queries, can_rt, settings.ray_tracing());
    let mut restart = false;

    let (status, color) = match (capabilities.ray_queries, can_rt, settings.ray_tracing()) {
        (true, _, true) => (tr("Hardware RT active"), palette.success),
        (true, _, false) | (false, true, true) => (tr("Restart required"), palette.warning),
        (false, true, false) => (tr("Hardware RT available"), palette.text_secondary),
        (false, false, _) => (tr("Software GI only"), palette.text_weak),
    };
    pill(ui, status, color);
    ui.add_space(space::XXS);
    ui.add(
        egui::Label::new(
            egui::RichText::new(ray_tracing_status(
                capabilities.ray_queries,
                can_rt,
                settings.ray_tracing(),
            ))
            .size(type_scale::SMALL)
            .color(palette.text_secondary),
        )
        .wrap(),
    );
    ui.add_space(space::S);

    responsive::form(ui, "graphics ray tracing", |ui| {
        row(
            ui,
            tr_key("Hardware ray tracing"),
            Cost::None,
            tr_key(
                "Opening the GPU with ray tracing costs nothing a frame by itself; each effect \
             below has its own cost. Takes a restart.",
            ),
            |ui| {
                let mut on = settings.ray_tracing();
                if ui
                    .checkbox(&mut on, tr("At the next start"))
                    .tip(tr(
                        "Opens the GPU with hardware ray tracing the next time the editor \
                         starts, for ray traced shadows, ambient occlusion, reflections, \
                         hardware GI and View Mode > Ray Hits.",
                    ))
                    .changed()
                {
                    let kept = ui.data(|data| data.get_temp(gi_before_off_id()));
                    let before = set_hardware_ray_tracing(settings, on, kept);
                    ui.data_mut(|data| match before {
                        Some(gi) => {
                            data.insert_temp(gi_before_off_id(), gi);
                        }
                        None => {
                            data.remove::<RayTracedGlobalIllumination>(gi_before_off_id());
                        }
                    });
                }
            },
        );
    });
    software_gi_notes(ui, settings, capabilities);

    if restart_needed {
        ui.add_space(space::XS);
        responsive::toolbar(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(
                        if settings.ray_tracing()
                            && axcenity_render::adapters::ray_tracing_override() == Some(false)
                        {
                            "AXCENITY_RAY_TRACING=0 keeps ray tracing off. Restart now starts \
                             it without that."
                        } else if settings.ray_tracing() {
                            "Restart the editor to start hardware ray tracing."
                        } else {
                            "Restart the editor to turn hardware ray tracing off."
                        },
                    )
                    .size(type_scale::SMALL)
                    .color(palette.warning),
                )
                .wrap(),
            );
            restart = ui
                .add(widgets::button(
                    widgets::Role::Primary,
                    Some(icons::ARROW_CLOCKWISE),
                    tr("Restart now"),
                    &palette,
                ))
                .tip(tr(
                    "Saves these settings and starts the editor again with this project, \
                     carrying unsaved world and script edits.",
                ))
                .clicked();
        });
    }

    ui.add_space(space::S);
    if !capabilities.ray_queries {
        caption(
            ui,
            tr(
                "Needs hardware ray tracing: shadows, ambient occlusion and reflections below. \
             Global illumination, under Lighting, is traced in software without it.",
            ),
        );
        ui.add_space(space::XS);
    }
    let rt = capabilities.ray_queries;
    responsive::form(ui, "graphics ray traced effects", |ui| {
        row(
            ui,
            tr_key("Ray traced shadows"),
            Cost::High,
            tr_key(
                "4.7 ms in Desert Homestead at 2560 × 1405; in Overgrown Street 12.8 ms at Full \
             resolution and 5.5 ms at Half.",
            ),
            |ui| {
                ui.add_enabled_ui(rt, |ui| {
                    choice(
                        ui,
                        "ray traced shadows",
                        &mut settings.ray_traced_shadows,
                        preset.ray_traced_shadows(),
                        &RayTracedShadows::ALL,
                        named(RayTracedShadows::label),
                    )
                    .tip(tr(
                        "The sun's and lamps' shadows traced as rays: exact up close, with soft \
                         edges by blocker distance.",
                    ));
                });
            },
        );
        row(
            ui,
            tr_key("Ray traced ambient occlusion"),
            Cost::High,
            tr_key("2.3 to 2.9 ms in Desert Homestead; 6.0 ms in Overgrown Street."),
            |ui| {
                ui.add_enabled_ui(rt, |ui| {
                    choice(
                        ui,
                        "ray traced ambient occlusion",
                        &mut settings.ray_traced_ambient_occlusion,
                        preset.ray_traced_ambient_occlusion(),
                        &RayTracedAmbientOcclusion::ALL,
                        named(RayTracedAmbientOcclusion::label),
                    )
                    .tip(tr(
                        "Corners and creases darkened by short rays, including off-screen \
                         occluders. Low traces 2 rays a pixel, Medium and High 4.",
                    ));
                });
            },
        );
        row(
            ui,
            tr_key("Ray traced reflections"),
            Cost::Low,
            tr_key(
                "With ray traced GI, 0 to 2 fps on top of traced shadows and ambient occlusion in \
             Desert Homestead; not measured in other worlds.",
            ),
            |ui| {
                ui.add_enabled_ui(rt, |ui| {
                    choice(
                        ui,
                        "ray traced reflections",
                        &mut settings.ray_traced_reflections,
                        preset.ray_traced_reflections(),
                        &RayTracedReflections::ALL,
                        named(RayTracedReflections::label),
                    )
                    .tip(tr(
                        "Glossy surfaces mirror off-screen geometry with a ray a pixel, in \
                         place of screen-space reflections. Low traces roughness under 0.15 at \
                         half size; Medium under 0.3 and High under 0.5 at full size.",
                    ));
                });
            },
        );
    });
    ui.add_space(space::XS);
    let any_effect_on = settings.ray_traced_shadows() != RayTracedShadows::Off
        || settings.ray_traced_ambient_occlusion() != RayTracedAmbientOcclusion::Off
        || settings.ray_traced_global_illumination() != RayTracedGlobalIllumination::Off
        || settings.ray_traced_reflections() != RayTracedReflections::Off;
    if ui
        .add_enabled(any_effect_on, egui::Button::new(tr("Turn all off")))
        .tip(tr(
            "Turns every ray traced effect off, global illumination too, without changing \
             Hardware ray tracing.",
        ))
        .clicked()
    {
        *settings = settings.without_ray_traced_effects();
    }
    restart
}

/// Where the Ray tracing section keeps the GI level that turning Hardware
/// ray tracing off switched to baked probes, for Keep software GI.
fn gi_before_off_id() -> egui::Id {
    egui::Id::new("graphics gi before hardware ray tracing off")
}

/// Ticks or unticks Hardware ray tracing. Unticking it also switches ray
/// traced GI to probes: without hardware ray tracing GI's rays are traced
/// in software, every frame, and someone turning ray tracing off expects
/// it all off (Paul, 2026-12-29: about 40 fps "without ray tracing", with
/// GI left at High). Returns the GI level it switched from, to offer it
/// back. Ticking it again puts back `kept`, a level an earlier untick
/// switched from, if GI is still off.
pub(super) fn set_hardware_ray_tracing(
    settings: &mut GraphicsSettings,
    on: bool,
    kept: Option<RayTracedGlobalIllumination>,
) -> Option<RayTracedGlobalIllumination> {
    settings.ray_tracing = on.then_some(true);
    let gi = settings.ray_traced_global_illumination();
    if on {
        if gi == RayTracedGlobalIllumination::Off
            && let Some(kept) = kept
        {
            settings.ray_traced_global_illumination = Some(kept);
        }
        return None;
    }
    if gi == RayTracedGlobalIllumination::Off {
        return kept;
    }
    settings.ray_traced_global_illumination = Some(RayTracedGlobalIllumination::Off);
    Some(gi)
}

/// Whether ray traced GI is set to be traced in software: on, with Hardware
/// ray tracing off (or a GPU that can't), on a GPU that runs compute
/// shaders. It may still be traced with the hardware until a restart.
pub(super) fn gi_traced_in_software(
    settings: &GraphicsSettings,
    capabilities: &Capabilities,
) -> bool {
    settings.ray_traced_global_illumination() != RayTracedGlobalIllumination::Off
        && (!settings.ray_tracing() || !axcenity_render::adapters::adapter_can_ray_trace())
        && capabilities.compute_shaders
}

/// Beside Global illumination, while it's traced in software above
/// [`SOFTWARE_GI_CAP`]: that it's traced at the cap there, and why, with
/// Full quality to trace it at the level chosen. High looked the same as
/// Medium on a forest and its pass cost 5.9 ms against 3.4 (RX 9070 XT,
/// 1080p, 2026-12-29).
fn software_gi_cap(
    ui: &mut egui::Ui,
    settings: &mut GraphicsSettings,
    capabilities: &Capabilities,
) {
    let level = settings.ray_traced_global_illumination();
    if level <= SOFTWARE_GI_CAP || !gi_traced_in_software(settings, capabilities) {
        return;
    }
    let palette = theme::palette(ui.ctx());
    let mut full = settings.software_gi_full_quality();
    let text = if full {
        tr_args(
            "Traced in software at {level}.",
            &[("level", &tr(level.label()))],
        )
    } else {
        tr_args(
            "Traced in software at {cap}: {level} looked the same and costs more.",
            &[
                ("cap", &tr(SOFTWARE_GI_CAP.label())),
                ("level", &tr(level.label())),
            ],
        )
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .size(type_scale::SMALL)
                .color(palette.text_secondary),
        )
        .wrap(),
    );
    if ui
        .checkbox(&mut full, tr("Full quality"))
        .tip(tr_args(
            "Traces ray traced GI at {level} in software too. On a forest at 1080p its pass \
             took 5.9 ms at High against 3.4 at Medium.",
            &[("level", &tr(level.label()))],
        ))
        .changed()
    {
        settings.software_gi_full_quality = full.then_some(true);
    }
}

/// Under Hardware ray tracing: that unticking it switched GI to probes, with
/// Keep software GI, or that GI is still traced in software, with Use probes.
fn software_gi_notes(
    ui: &mut egui::Ui,
    settings: &mut GraphicsSettings,
    capabilities: &Capabilities,
) {
    let palette = theme::palette(ui.ctx());
    let switched: Option<RayTracedGlobalIllumination> =
        ui.data(|data| data.get_temp(gi_before_off_id()));
    let note = |ui: &mut egui::Ui, text: String, color| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .size(type_scale::SMALL)
                    .color(color),
            )
            .wrap(),
        );
    };
    if let Some(gi) = switched.filter(|_| {
        !settings.ray_tracing()
            && settings.ray_traced_global_illumination() == RayTracedGlobalIllumination::Off
    }) {
        ui.add_space(space::XS);
        responsive::toolbar(ui, |ui| {
            note(
                ui,
                tr(
                    "Ray traced GI was switched to probes too: without hardware ray tracing it \
                    is traced in software, which costs GPU time every frame.",
                )
                .to_owned(),
                palette.text_secondary,
            );
            if ui
                .button(tr("Keep software GI"))
                .tip(tr_args(
                    "Puts ray traced GI back to {quality}, traced in software.",
                    &[("quality", &tr(gi.label()))],
                ))
                .clicked()
            {
                settings.ray_traced_global_illumination = Some(gi);
                ui.data_mut(|data| data.remove::<RayTracedGlobalIllumination>(gi_before_off_id()));
            }
        });
    } else if gi_traced_in_software(settings, capabilities) {
        ui.add_space(space::XS);
        responsive::toolbar(ui, |ui| {
            pill(ui, tr("Software GI on"), palette.warning);
            let mut traced = settings.ray_traced_global_illumination();
            if !settings.software_gi_full_quality() {
                traced = traced.min(SOFTWARE_GI_CAP);
            }
            note(
                ui,
                tr_args(
                    "Ray traced GI {quality} is still on: without hardware ray tracing it is \
                     traced in software, which costs GPU time every frame.",
                    &[("quality", &tr(traced.label()))],
                ),
                palette.warning,
            );
            if ui
                .button(tr("Use probes"))
                .tip(tr(
                    "Turns ray traced GI off: light probes keep their bakes.",
                ))
                .clicked()
            {
                settings.ray_traced_global_illumination = Some(RayTracedGlobalIllumination::Off);
            }
        });
    }
}

/// Whether the GPU must be opened again for Hardware ray tracing to be as
/// set: `wanted` but not `opened` on a GPU that `can`, or opened but no
/// longer wanted.
pub(super) fn needs_restart(opened: bool, can: bool, wanted: bool) -> bool {
    if wanted { !opened && can } else { opened }
}

/// What the Ray tracing section says about this GPU: whether the device
/// was `opened` with ray tracing, whether its adapter `can` ray trace, and
/// whether it's set to be opened with it (`wanted`) at the next start.
pub(super) fn ray_tracing_status(opened: bool, can: bool, wanted: bool) -> &'static str {
    match (opened, can, wanted) {
        (true, _, true) => {
            "Hardware ray tracing is on. Each ray traced effect is off until turned on; \
             View Mode > Ray Hits shows what rays hit."
        }
        (true, _, false) => "Hardware ray tracing turns off when the editor restarts.",
        (false, true, true) => "Hardware ray tracing turns on when the editor restarts.",
        (false, true, false) => {
            "This GPU can ray trace. Turn on Hardware ray tracing and restart the editor to \
             use it; until then the GPU is opened without it."
        }
        (false, false, _) => {
            "This GPU can't ray trace (it needs DirectX 12 ray tracing tier 1.1, Vulkan ray \
             queries or Metal on macOS 15). Everything is drawn without it."
        }
    }
}

/// The "In use" line for ray tracing: off, or each ray traced effect on.
pub(super) fn ray_tracing_in_use(effective: &EffectiveGraphics) -> String {
    let gi = effective.ray_traced_global_illumination;
    let gi_numbers = |text: &str| {
        tr_args(
            text,
            &[
                ("level", &tr(gi.label())),
                ("probes", &gi.probes_per_frame()),
                ("traced", &gi.probes_traced_per_frame()),
                ("rays", &gi.rays()),
            ],
        )
    };
    if !effective.ray_queries {
        let off =
            tr("Ray tracing: off (Settings > Graphics > Hardware ray tracing) or not available");
        // GI's rays are then traced in software (RL3).
        if effective.ray_traced_gi_in_software {
            return format!(
                "{off}; {}",
                gi_numbers(tr_key(
                    "GI {level} traced in software ({probes} probes a frame, {traced} traced, \
                     {rays} rays each)"
                ))
            );
        }
        return off.to_owned();
    }
    let mut effects = Vec::new();
    if effective.ray_traced_shadows != RayTracedShadows::Off {
        effects.push(tr_args(
            "shadows {level} ({rays} rays a pixel where soft)",
            &[
                ("level", &tr(effective.ray_traced_shadows.label())),
                ("rays", &effective.ray_traced_shadows.rays()),
            ],
        ));
    }
    if effective.ray_traced_ambient_occlusion != RayTracedAmbientOcclusion::Off {
        effects.push(tr_args(
            "ambient occlusion {level} ({rays} rays a pixel)",
            &[
                ("level", &tr(effective.ray_traced_ambient_occlusion.label())),
                ("rays", &effective.ray_traced_ambient_occlusion.rays()),
            ],
        ));
    }
    if gi != RayTracedGlobalIllumination::Off {
        effects.push(gi_numbers(tr_key(
            "GI {level} ({probes} probes a frame, {traced} traced, {rays} rays each)",
        )));
    }
    if effective.ray_traced_reflections != RayTracedReflections::Off {
        let reflections = effective.ray_traced_reflections;
        let args: [(&str, &dyn std::fmt::Display); 2] = [
            ("level", &tr(reflections.label())),
            ("roughness", &reflections.roughness_cutoff()),
        ];
        effects.push(if reflections.downscale() > 1 {
            tr_args(
                "reflections {level} (smoother than {roughness} roughness, half size)",
                &args,
            )
        } else {
            tr_args(
                "reflections {level} (smoother than {roughness} roughness)",
                &args,
            )
        });
    }
    let reach = effective.ray_tracing_distance.round();
    if effects.is_empty() {
        tr_args(
            "Ray tracing: available, up to {reach} units (no ray traced effects on)",
            &[("reach", &reach)],
        )
    } else {
        tr_args(
            "Ray tracing up to {reach} units: {effects}",
            &[("reach", &reach), ("effects", &effects.join(tr(", ")))],
        )
    }
}

/// What the Texture memory row says while no budget is set, and why: the
/// budget the card's memory gives where that is more than the preset's,
/// otherwise the preset's.
pub(super) fn automatic_texture_budget(
    preset: &GraphicsSettings,
    capabilities: &Capabilities,
) -> (String, String) {
    let own = preset.texture_budget();
    let automatic = preset.texture_budget_on(capabilities);
    match capabilities.video_memory {
        Some(memory) if automatic > own => (
            tr_args("Automatic ({automatic} MB)", &[("automatic", &automatic)]),
            tr_args(
                "A quarter of this graphics card's {gib} GB. The preset alone gives {own} MB.",
                &[("gib", &axcenity_render::whole_gib(memory)), ("own", &own)],
            ),
        ),
        Some(memory) => (
            tr_args("Preset ({own} MB)", &[("own", &own)]),
            tr_args(
                "A quarter of this graphics card's {gib} GB is no more than the preset's budget.",
                &[("gib", &axcenity_render::whole_gib(memory))],
            ),
        ),
        None => (
            tr_args("Preset ({own} MB)", &[("own", &own)]),
            tr(
                "This graphics card doesn't say how much memory it has, so the preset's budget \
             is used. Set one by hand if the card has room.",
            )
            .to_owned(),
        ),
    }
}
