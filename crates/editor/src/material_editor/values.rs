//! The Values view's rows: each of a material's values and maps beside its
//! base's, with a reset button for each one the file sets, and the Shading,
//! Toon, Outline and Water sections.

use super::*;
use axcenity_core::sound::ACOUSTIC_PRESETS;
use axcenity_editor_kit::numeric;
use axcenity_locale::{tr, tr_args, tr_key};

/// The values of `file` (the material at `path`), each beside its base's
/// (`chain`), adding a [`Change`] for each one edited.
pub(super) fn values(
    ui: &mut egui::Ui,
    scene: &MaterialScene,
    path: &str,
    file: &MaterialFile,
    chain: Option<&MaterialChain>,
    changes: &mut Vec<Change>,
) {
    let inherited_file = chain.map(|chain| chain.merged.clone()).unwrap_or_default();
    let base = inherited_file.resolve();
    let palette = theme::palette(ui.ctx());

    widgets::section_label(ui, tr("Base"));
    responsive::form(ui, "material base", |ui| {
        ui.label(tr("Builds on"));
        let shown = file.base.as_deref().filter(|base| !base.is_empty());
        egui::ComboBox::from_id_salt("material base")
            .selected_text(shown.map_or(tr("Nothing").to_owned(), short_name))
            .width(ui.available_width().min(220.0) - 24.0)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(shown.is_none(), tr("Nothing"))
                    .clicked()
                {
                    changes.push(("base", Box::new(|file| file.base = None)));
                }
                for other in scene.files.iter().filter(|other| *other != path) {
                    if ui
                        .selectable_label(shown == Some(other.as_str()), other)
                        .clicked()
                    {
                        let other = other.clone();
                        changes.push(("base", Box::new(move |file| file.base = Some(other))));
                    }
                }
            });
        ui.end_row();
    });
    let mut names = vec![short_name(path)];
    match (chain, file.base.as_deref().filter(|base| !base.is_empty())) {
        (Some(chain), _) => names.extend(chain.files.iter().map(|file| short_name(file))),
        (None, Some(base)) => names.push(tr_args(
            "{name} (can't be read)",
            &[("name", &short_name(base))],
        )),
        (None, None) => {}
    }
    ui.label(
        egui::RichText::new(tr_args(
            "{names} → default",
            &[("names", &(names.join(" → ")))],
        ))
        .color(palette.text_secondary),
    )
    .on_hover_text(tr(
        "Each value this material leaves out comes from the next one along.",
    ));
    let unread = file.base.as_deref().is_some_and(|base| !base.is_empty()) && chain.is_none();
    if unread || chain.is_some_and(|chain| chain.broken) {
        ui.colored_label(
            palette.warning,
            tr("A base is missing or leads back around: the default material stands in for it."),
        );
    }

    ui.add_space(6.0);
    widgets::section_label(ui, tr("Presets"));
    responsive::toolbar(ui, |ui| {
        for preset in PRESETS {
            if ui.button(tr(preset.name)).clicked() {
                changes.push(("preset", Box::new(move |file| preset.apply(file))));
            }
        }
    });

    ui.add_space(6.0);
    widgets::section_label(ui, tr("Surface"));
    responsive::form(ui, "material surface", |ui| {
        color_row(
            ui,
            tr("Color"),
            file.color,
            base.color,
            "color",
            changes,
            |file, value| {
                file.color = value;
            },
        );
        number_row(
            ui,
            (tr("Metalness"), "metalness"),
            (file.metalness, base.metalness),
            0.0..=1.0,
            changes,
            |file, value| file.metalness = value,
        );
        number_row(
            ui,
            (tr("Roughness"), "roughness"),
            (file.roughness, base.roughness),
            0.0..=1.0,
            changes,
            |file, value| file.roughness = value,
        );
        number_row(
            ui,
            (tr("Opacity"), "opacity"),
            (file.opacity, base.opacity),
            0.0..=1.0,
            changes,
            |file, value| file.opacity = value,
        );
        number_row(
            ui,
            (tr("Cut out below"), "alpha cutoff"),
            (file.alpha_cutoff, base.alpha_cutoff),
            0.0..=1.0,
            changes,
            |file, value| file.alpha_cutoff = value,
        );
        number_row(
            ui,
            (tr("Clear coat"), "clear coat"),
            (file.clear_coat, base.clear_coat),
            0.0..=1.0,
            changes,
            |file, value| file.clear_coat = value,
        );
        number_row(
            ui,
            (tr("Coat roughness"), "clear coat roughness"),
            (file.clear_coat_roughness, base.clear_coat_roughness),
            0.0..=1.0,
            changes,
            |file, value| file.clear_coat_roughness = value,
        );
        number_row(
            ui,
            (tr("Reflects headlights"), "retroreflection"),
            (file.retroreflection, base.retroreflection),
            0.0..=1.0,
            changes,
            |file, value| file.retroreflection = value,
        );
        color_row(
            ui,
            tr("Glow color"),
            file.emissive_color,
            base.emissive_color,
            "emissive color",
            changes,
            |file, value| file.emissive_color = value,
        );
        number_row(
            ui,
            (tr("Glow strength"), "emissive strength"),
            (file.emissive_strength, base.emissive_strength),
            0.0..=20.0,
            changes,
            |file, value| file.emissive_strength = value,
        );
        let label = value_label(ui, tr("Double-sided"), file.double_sided.is_some());
        label.on_hover_text(tr("Both sides of each face are drawn and lit."));
        ui.horizontal(|ui| {
            let mut on = file.double_sided.unwrap_or(base.double_sided);
            if crate::widgets::toggle(ui, &mut on).changed() {
                changes.push((
                    "double sided",
                    Box::new(move |file| file.double_sided = Some(on)),
                ));
            }
            reset_button(
                ui,
                file.double_sided.is_some(),
                "double sided",
                changes,
                |file| {
                    file.double_sided = None;
                },
            );
        });
        ui.end_row();
        number_row(
            ui,
            (tr("Sway"), "sway"),
            (file.sway, base.sway),
            0.0..=2.0,
            changes,
            |file, value| file.sway = value,
        );
        pair_row(
            ui,
            (tr("Tiling"), "tiling"),
            (file.tiling, base.tiling),
            changes,
            |file, value| file.tiling = value,
        );
        pair_row(
            ui,
            (tr("Offset"), "offset"),
            (file.offset, base.offset),
            changes,
            |file, value| file.offset = value,
        );
        rotation_row(ui, file.rotation, base.rotation, changes);
        let label = value_label(ui, tr("Hide repeats"), file.hide_repeats.is_some());
        label.on_hover_text(tr(
            "Mixes up the copies of the texture and adds soft light and dark patches, so a big surface doesn't show a grid.",
        ));
        ui.horizontal(|ui| {
            let mut value = file.hide_repeats.unwrap_or(base.hide_repeats);
            let slid = leaving_room_for_reset(ui, file.hide_repeats.is_some(), |ui| {
                numeric::slider(ui, "hide repeats", &mut value, 0.0..=1.0, "")
            });
            if slid.changed() {
                changes.push((
                    "hide repeats",
                    Box::new(move |file| file.hide_repeats = Some(value)),
                ));
            }
            reset_button(
                ui,
                file.hide_repeats.is_some(),
                "hide repeats",
                changes,
                |file| {
                    file.hide_repeats = None;
                },
            );
        });
        ui.end_row();
        let label = value_label(
            ui,
            tr("Keep joints lined up"),
            file.keep_joints_lined_up.is_some(),
        );
        label.on_hover_text(tr(
            "For tiles, bricks and planks: Hide repeats only varies the shade, so the joints still meet.",
        ));
        ui.horizontal(|ui| {
            let mut on = file
                .keep_joints_lined_up
                .unwrap_or(base.keep_joints_lined_up);
            if crate::widgets::toggle(ui, &mut on).changed() {
                changes.push((
                    "keep joints lined up",
                    Box::new(move |file| file.keep_joints_lined_up = Some(on)),
                ));
            }
            reset_button(
                ui,
                file.keep_joints_lined_up.is_some(),
                "keep joints lined up",
                changes,
                |file| {
                    file.keep_joints_lined_up = None;
                },
            );
        });
        ui.end_row();
    });

    acoustics_rows(ui, file, &base, changes);

    shading_rows(ui, scene, file, &base, changes);

    outline_rows(ui, file, &base, changes);

    water_rows(ui, file, base.water, changes);

    graph::parameter_rows(ui, scene, path, file, chain, changes);

    ui.add_space(6.0);
    widgets::section_label(ui, tr("Maps"));
    // A graph's textures are its other maps.
    let graph = file.graph.is_some();
    if graph {
        ui.label(
            egui::RichText::new(tr("Its other maps are the images its graph reads."))
                .color(palette.text_secondary),
        );
    }
    for slot in MapSlot::ALL {
        if !graph || matches!(slot, MapSlot::Occlusion | MapSlot::Specular) {
            map_rows(ui, scene, slot, file, &inherited_file, changes);
        }
    }
}

/// An error and its causes on one line.
pub(super) fn with_causes(err: &dyn std::error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        text.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    text
}

/// The file name of `path` without its folder or `.material.json`.
pub(super) fn short_name(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(MATERIAL_SUFFIX)
        .unwrap_or(name)
        .to_owned()
}

/// A value's name, marked as changed (`widgets::changed_bar`, as in
/// Properties) when this material sets it.
pub(super) fn value_label(ui: &mut egui::Ui, name: &str, set: bool) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let label = ui.label(egui::RichText::new(name).color(palette.text_secondary));
    if set {
        widgets::changed_bar(ui, label.rect);
        label.on_hover_text(tr("Set by this material; ↺ leaves it to the base"))
    } else {
        label.on_hover_text(tr("From its base (or the default material)"))
    }
}

/// A reset button, shown when this material sets the value, that leaves it
/// to the base again.
pub(super) fn reset_button(
    ui: &mut egui::Ui,
    set: bool,
    field: &'static str,
    changes: &mut Vec<Change>,
    reset: impl FnOnce(&mut MaterialFile) + 'static,
) {
    if set
        && widgets::icon_button(
            ui,
            icons::ARROW_COUNTER_CLOCKWISE,
            tr("Reset to the base"),
            false,
        )
        .clicked()
    {
        changes.push((field, Box::new(reset)));
    }
}

/// Runs `add` (a slider that fills the rest of its row) in what's left of
/// the row once there's room for the ↺ [`reset_button`] after it, when
/// `set` shows one, so a changed row still fits a narrow column.
fn leaving_room_for_reset<R>(
    ui: &mut egui::Ui,
    set: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    // The button is a square as tall as a control, after the usual gap.
    let button = ui.spacing().interact_size.y + ui.spacing().item_spacing.x;
    let room = if set { button } else { 0.0 };
    let size = egui::vec2(
        (ui.available_width() - room).max(0.0),
        ui.spacing().interact_size.y,
    );
    ui.allocate_ui(size, add).inner
}

pub(super) fn number_row(
    ui: &mut egui::Ui,
    (name, field): (&str, &'static str),
    (own, base): (Option<f32>, f32),
    range: std::ops::RangeInclusive<f32>,
    changes: &mut Vec<Change>,
    set: impl Fn(&mut MaterialFile, Option<f32>) + Copy + 'static,
) {
    value_label(ui, name, own.is_some());
    ui.horizontal(|ui| {
        let mut value = own.unwrap_or(base);
        let slid = leaving_room_for_reset(ui, own.is_some(), |ui| {
            numeric::slider(ui, field, &mut value, range, "")
        });
        if slid.changed() {
            changes.push((field, Box::new(move |file| set(file, Some(value)))));
        }
        reset_button(ui, own.is_some(), field, changes, move |file| {
            set(file, None)
        });
    });
    ui.end_row();
}

/// The maps' turn (`rotation`, degrees): typed, or one of the common
/// angles, as a part's `TextureRotation` is.
fn rotation_row(ui: &mut egui::Ui, own: Option<f32>, base: f32, changes: &mut Vec<Change>) {
    value_label(ui, "Rotation", own.is_some());
    ui.horizontal(|ui| {
        let mut degrees = f64::from(own.unwrap_or(base));
        if crate::texture_turn::turn_control(ui, &mut degrees) {
            let degrees = degrees as f32;
            changes.push((
                "rotation",
                Box::new(move |file| file.rotation = Some(degrees)),
            ));
        }
        reset_button(ui, own.is_some(), "rotation", changes, |file| {
            file.rotation = None;
        });
    });
    ui.end_row();
}

pub(super) fn color_row(
    ui: &mut egui::Ui,
    name: &str,
    own: Option<[f32; 3]>,
    base: [f32; 3],
    field: &'static str,
    changes: &mut Vec<Change>,
    set: impl Fn(&mut MaterialFile, Option<[f32; 3]>) + Copy + 'static,
) {
    value_label(ui, name, own.is_some());
    ui.horizontal(|ui| {
        // Material colors are sRGB, like the picker's bytes.
        let mut bytes = own
            .unwrap_or(base)
            .map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        if crate::color_palette::edit_srgb(ui, &mut bytes).changed() {
            let color = bytes.map(|byte| f32::from(byte) / 255.0);
            changes.push((field, Box::new(move |file| set(file, Some(color)))));
        }
        reset_button(ui, own.is_some(), field, changes, move |file| {
            set(file, None)
        });
    });
    ui.end_row();
}

pub(super) fn pair_row(
    ui: &mut egui::Ui,
    (name, field): (&str, &'static str),
    (own, base): (Option<[f32; 2]>, [f32; 2]),
    changes: &mut Vec<Change>,
    set: impl Fn(&mut MaterialFile, Option<[f32; 2]>) + Copy + 'static,
) {
    value_label(ui, name, own.is_some());
    ui.horizontal(|ui| {
        let mut value = own.unwrap_or(base);
        let across = ui.add(egui::DragValue::new(&mut value[0]).speed(0.01).prefix("U "));
        let down = ui.add(egui::DragValue::new(&mut value[1]).speed(0.01).prefix("V "));
        if across.changed() || down.changed() {
            changes.push((field, Box::new(move |file| set(file, Some(value)))));
        }
        reset_button(ui, own.is_some(), field, changes, move |file| {
            set(file, None)
        });
    });
    ui.end_row();
}

/// The Shading section: how the material is lit, and for Toon its bands,
/// ramp, softness, rim and highlight (`docs/rendering/stylized.md`).
/// `base` is what its bases give.
pub(super) fn shading_rows(
    ui: &mut egui::Ui,
    scene: &MaterialScene,
    file: &MaterialFile,
    base: &StandardMaterial,
    changes: &mut Vec<Change>,
) {
    ui.add_space(6.0);
    widgets::section_label(ui, tr("Shading"));
    let shading = file.shading.unwrap_or(base.shading);
    responsive::form(ui, "material shading", |ui| {
        value_label(ui, tr("Shading"), file.shading.is_some()).on_hover_text(tr(
            "Standard is physically based. Unlit shows its color whatever the light. Toon \
             lights it in flat bands, with a rim light and a sharp highlight.",
        ));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("material shading")
                .selected_text(shading_name(shading))
                .show_ui(ui, |ui| {
                    for choice in [Shading::Standard, Shading::Unlit, Shading::Toon] {
                        if ui
                            .selectable_label(shading == choice, shading_name(choice))
                            .clicked()
                        {
                            changes.push((
                                "shading",
                                Box::new(move |file| file.shading = Some(choice)),
                            ));
                        }
                    }
                });
            reset_button(ui, file.shading.is_some(), "shading", changes, |file| {
                file.shading = None
            });
        });
        ui.end_row();
        if shading != Shading::Toon {
            return;
        }
        // Each value this file leaves out shows its base's (or the default).
        let below = &base.toon;
        let own = file.toon.clone().unwrap_or_default();
        value_label(ui, tr("Bands"), own.steps.is_some())
            .on_hover_text(tr("How many bands of light from dark to fully lit."));
        ui.horizontal(|ui| {
            let mut steps = own.steps.unwrap_or(below.steps);
            let slid = leaving_room_for_reset(ui, own.steps.is_some(), |ui| {
                numeric::slider(ui, "steps", &mut steps, 1..=8, "")
            });
            if slid.changed() {
                changes.push((
                    "toon steps",
                    Box::new(move |file| toon_of(file).steps = Some(steps)),
                ));
            }
            reset_button(ui, own.steps.is_some(), "toon steps", changes, |file| {
                toon_of(file).steps = None
            });
        });
        ui.end_row();
        value_label(ui, tr("Ramp"), own.ramp.is_some()).on_hover_text(tr(
            "An image whose colors, left to right, are the light from none to full, in place \
             of the bands.",
        ));
        ui.horizontal(|ui| {
            let image = own
                .ramp
                .clone()
                .or_else(|| below.ramp.clone())
                .unwrap_or_default();
            let text = if image.is_empty() {
                tr("None").to_owned()
            } else {
                image.rsplit('/').next().unwrap_or(&image).to_owned()
            };
            egui::ComboBox::from_id_salt("toon ramp")
                .selected_text(text)
                .width((ui.available_width() - 40.0).clamp(60.0, 180.0))
                .show_ui(ui, |ui| {
                    for candidate in
                        std::iter::once("").chain(scene.images.iter().map(String::as_str))
                    {
                        let name = if candidate.is_empty() {
                            tr("None")
                        } else {
                            candidate
                        };
                        if ui.selectable_label(candidate == image, name).clicked() {
                            let candidate = candidate.to_owned();
                            changes.push((
                                "toon ramp",
                                Box::new(move |file| toon_of(file).ramp = Some(candidate)),
                            ));
                        }
                    }
                });
            reset_button(ui, own.ramp.is_some(), "toon ramp", changes, |file| {
                toon_of(file).ramp = None
            });
        });
        ui.end_row();
        let mut row = |name, field, (own, below), range, set: ToonSetter| {
            number_row(
                ui,
                (name, field),
                (own, below),
                range,
                changes,
                move |file, value| set(toon_of(file), value),
            );
        };
        row(
            tr("Softness"),
            "toon softness",
            (own.softness, below.softness),
            0.0..=1.0,
            |toon, value| toon.softness = value,
        );
        row(
            tr("Rim light"),
            "toon rim",
            (own.rim, below.rim),
            0.0..=2.0,
            |toon, value| toon.rim = value,
        );
        row(
            tr("Highlight"),
            "toon highlight",
            (own.highlight, below.highlight),
            0.0..=1.0,
            |toon, value| toon.highlight = value,
        );
    });
}

pub(super) fn shading_name(shading: Shading) -> &'static str {
    match shading {
        Shading::Standard => tr("Standard"),
        Shading::Unlit => tr("Unlit"),
        Shading::Toon => tr("Toon"),
    }
}

/// Sets one of toon shading's numbers (`None` leaves it to the base).
pub(super) type ToonSetter = fn(&mut ToonFile, Option<f32>);

/// `file`'s toon values, made if it had none.
pub(super) fn toon_of(file: &mut MaterialFile) -> &mut ToonFile {
    file.toon.get_or_insert_with(ToonFile::default)
}

/// The Outline section: the line drawn around its parts' silhouettes, its
/// width (0 for none) and color (`docs/rendering/stylized.md`). `base` is
/// what its bases give.
pub(super) fn outline_rows(
    ui: &mut egui::Ui,
    file: &MaterialFile,
    base: &StandardMaterial,
    changes: &mut Vec<Change>,
) {
    ui.add_space(6.0);
    widgets::section_label(ui, tr("Outline"));
    let below = base.outline.unwrap_or(StandardOutline {
        width: 0.0,
        ..StandardOutline::default()
    });
    let own = file.outline.clone().unwrap_or_default();
    // An outline block that sets no width anywhere draws the default one.
    let width = own
        .width
        .unwrap_or(if base.outline.is_none() && file.outline.is_some() {
            StandardOutline::default().width
        } else {
            below.width
        });
    // Its width is in pixels at 1080 pixels tall, the same near or far.
    responsive::form(ui, "material outline", |ui| {
        number_row(
            ui,
            (tr("Width"), "outline width"),
            (own.width, width),
            0.0..=10.0,
            changes,
            |file, value| outline_of(file).width = value,
        );
        if width > 0.0 {
            color_row(
                ui,
                tr("Color"),
                own.color,
                below.color,
                "outline color",
                changes,
                |file, value| outline_of(file).color = value,
            );
        }
    });
}

/// `file`'s outline values, made if it had none.
pub(super) fn outline_of(file: &mut MaterialFile) -> &mut OutlineFile {
    file.outline.get_or_insert_with(OutlineFile::default)
}

/// The Water section: whether the material is water, and its waves, color
/// and foam (`docs/rendering/water.md`). `base` is what its bases give.
pub(super) fn water_rows(
    ui: &mut egui::Ui,
    file: &MaterialFile,
    base: Option<StandardWater>,
    changes: &mut Vec<Change>,
) {
    ui.add_space(6.0);
    widgets::section_label(ui, tr("Water"));
    let own = file.water.clone();
    responsive::form(ui, "material water", |ui| {
        let label = value_label(ui, tr("Water"), own.is_some());
        label.on_hover_text(tr(
            "Draws a part with this material as water: its box's top, with waves, what's \
             under seen through it, reflections and foam.",
        ));
        ui.horizontal(|ui| {
            let mut on = own.is_some() || base.is_some();
            if crate::widgets::toggle(ui, &mut on).changed() {
                changes.push((
                    "water",
                    Box::new(move |file| file.water = on.then(WaterFile::default)),
                ));
            }
            reset_button(ui, own.is_some(), "water", changes, |file| {
                file.water = None
            });
        });
        ui.end_row();
        if own.is_none() && base.is_none() {
            return;
        }
        // Each value this file leaves out shows its base's (or the default).
        let below = base.unwrap_or_default();
        let own = own.unwrap_or_default();
        color_row(
            ui,
            tr("Deep color"),
            own.deep_color,
            below.deep_color,
            "water deep color",
            changes,
            |file, value| water_of(file).deep_color = value,
        );
        let mut row = |name, field, (own, below), range, set: WaterSetter| {
            number_row(
                ui,
                (name, field),
                (own, below),
                range,
                changes,
                move |file, value| set(water_of(file), value),
            );
        };
        row(
            tr("Clarity"),
            "water clarity",
            (own.clarity, below.clarity),
            0.1..=50.0,
            |water, value| water.clarity = value,
        );
        row(
            tr("Wave height"),
            "water wave height",
            (own.wave_height, below.wave_height),
            0.0..=5.0,
            |water, value| water.wave_height = value,
        );
        row(
            tr("Wave length"),
            "water wave length",
            (own.wave_length, below.wave_length),
            1.0..=200.0,
            |water, value| water.wave_length = value,
        );
        row(
            tr("Wave speed"),
            "water wave speed",
            (own.wave_speed, below.wave_speed),
            0.0..=4.0,
            |water, value| water.wave_speed = value,
        );
        row(
            tr("Wave direction"),
            "water wave direction",
            (own.wave_direction, below.wave_direction),
            0.0..=360.0,
            |water, value| water.wave_direction = value,
        );
        row(
            tr("Wave variety"),
            "water wave variety",
            (own.wave_variation, below.wave_variation),
            0.0..=1.0,
            |water, value| water.wave_variation = value,
        );
        row(
            tr("Foam"),
            "water foam",
            (own.foam, below.foam),
            0.0..=4.0,
            |water, value| water.foam = value,
        );
        row(
            tr("Refraction"),
            "water refraction",
            (own.refraction, below.refraction),
            0.0..=2.0,
            |water, value| water.refraction = value,
        );
    });
}

/// Sets one of a water material's values (`None` leaves it to the base).
pub(super) type WaterSetter = fn(&mut WaterFile, Option<f32>);

/// `file`'s water values, made water if it wasn't.
pub(super) fn water_of(file: &mut MaterialFile) -> &mut WaterFile {
    file.water.get_or_insert_with(WaterFile::default)
}

/// One of a material's texture maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MapSlot {
    Color,
    Normal,
    Metalness,
    Roughness,
    Occlusion,
    Emissive,
    Opacity,
    Specular,
}

impl MapSlot {
    const ALL: [MapSlot; 8] = [
        MapSlot::Color,
        MapSlot::Normal,
        MapSlot::Metalness,
        MapSlot::Roughness,
        MapSlot::Occlusion,
        MapSlot::Emissive,
        MapSlot::Opacity,
        MapSlot::Specular,
    ];

    fn label(self) -> &'static str {
        match self {
            MapSlot::Color => tr("Color map"),
            MapSlot::Normal => tr("Normal map"),
            MapSlot::Metalness => tr("Metalness map"),
            MapSlot::Roughness => tr("Roughness map"),
            MapSlot::Occlusion => tr("Occlusion map"),
            MapSlot::Emissive => tr("Glow map"),
            MapSlot::Opacity => tr("Opacity map"),
            MapSlot::Specular => tr("Specular map"),
        }
    }

    /// The undo step's name for this map.
    fn field(self) -> &'static str {
        match self {
            MapSlot::Color => "color map",
            MapSlot::Normal => "normal map",
            MapSlot::Metalness => "metalness map",
            MapSlot::Roughness => "roughness map",
            MapSlot::Occlusion => "occlusion map",
            MapSlot::Emissive => "glow map",
            MapSlot::Opacity => "opacity map",
            MapSlot::Specular => "specular map",
        }
    }

    fn of(self, file: &MaterialFile) -> &Option<MapFile> {
        let maps = &file.maps;
        match self {
            MapSlot::Color => &maps.color,
            MapSlot::Normal => &maps.normal,
            MapSlot::Metalness => &maps.metalness,
            MapSlot::Roughness => &maps.roughness,
            MapSlot::Occlusion => &maps.occlusion,
            MapSlot::Emissive => &maps.emissive,
            MapSlot::Opacity => &maps.opacity,
            MapSlot::Specular => &maps.specular,
        }
    }

    fn of_mut(self, file: &mut MaterialFile) -> &mut Option<MapFile> {
        let maps = &mut file.maps;
        match self {
            MapSlot::Color => &mut maps.color,
            MapSlot::Normal => &mut maps.normal,
            MapSlot::Metalness => &mut maps.metalness,
            MapSlot::Roughness => &mut maps.roughness,
            MapSlot::Occlusion => &mut maps.occlusion,
            MapSlot::Emissive => &mut maps.emissive,
            MapSlot::Opacity => &mut maps.opacity,
            MapSlot::Specular => &mut maps.specular,
        }
    }

    /// The channel a map reads its value from, or `None` for a map read in
    /// color (color, normal, glow and specular maps).
    fn default_channel(self) -> Option<Channel> {
        match self {
            MapSlot::Metalness | MapSlot::Roughness | MapSlot::Occlusion => Some(Channel::Red),
            MapSlot::Opacity => Some(Channel::Alpha),
            _ => None,
        }
    }

    fn has_strength(self) -> bool {
        matches!(self, MapSlot::Normal | MapSlot::Occlusion)
    }
}

/// Sets the map in `slot` of the material to its own values with `change`
/// made, filling in a map the material didn't set (so it overrides only
/// what's changed).
pub(super) fn change_map(
    slot: MapSlot,
    change: impl FnOnce(&mut MapFile) + 'static,
) -> Box<dyn FnOnce(&mut MaterialFile)> {
    Box::new(move |file| {
        let map = slot.of_mut(file).get_or_insert_with(MapFile::default);
        change(map);
    })
}

/// A map's rows: its image, and (as the map has them) its channel,
/// inversion, strength and DirectX switch.
pub(super) fn map_rows(
    ui: &mut egui::Ui,
    scene: &MaterialScene,
    slot: MapSlot,
    file: &MaterialFile,
    inherited: &MaterialFile,
    changes: &mut Vec<Change>,
) {
    let own = slot.of(file).clone();
    let below = slot.of(inherited).clone().unwrap_or_default();
    let shown = own.as_ref().map_or(below.clone(), |own| {
        let mut merged = MaterialFile::default();
        *slot.of_mut(&mut merged) = Some(own.clone());
        let mut base = MaterialFile::default();
        *slot.of_mut(&mut base) = Some(below.clone());
        slot.of(&merged.over(&base)).clone().unwrap_or_default()
    });
    let field = slot.field();
    responsive::form(ui, ("material map", field), |ui| {
        value_label(ui, slot.label(), own.is_some());
        ui.horizontal(|ui| {
            let image = shown.path.clone().unwrap_or_default();
            let text = if image.is_empty() {
                tr("None").to_owned()
            } else {
                image.rsplit('/').next().unwrap_or(&image).to_owned()
            };
            egui::ComboBox::from_id_salt(("map image", field))
                .selected_text(text)
                .width((ui.available_width() - 40.0).clamp(60.0, 180.0))
                .show_ui(ui, |ui| {
                    if ui.selectable_label(image.is_empty(), tr("None")).clicked() {
                        changes.push((
                            field,
                            change_map(slot, |map| map.path = Some(String::new())),
                        ));
                    }
                    for candidate in scene.images {
                        if ui
                            .selectable_label(*candidate == image, candidate)
                            .clicked()
                        {
                            let candidate = candidate.clone();
                            changes.push((
                                field,
                                change_map(slot, move |map| map.path = Some(candidate)),
                            ));
                        }
                    }
                });
            reset_button(ui, own.is_some(), field, changes, move |file| {
                *slot.of_mut(file) = None;
            });
        });
        ui.end_row();
        if shown.path.as_deref().is_none_or(str::is_empty) {
            return;
        }
        if let Some(default) = slot.default_channel() {
            ui.label(format!("    {}", tr("Channel")));
            ui.horizontal(|ui| {
                let before = shown.channel.unwrap_or(default);
                let mut channel = before;
                egui::ComboBox::from_id_salt(("map channel", field))
                    .selected_text(channel_name(channel))
                    .show_ui(ui, |ui| {
                        for choice in [Channel::Red, Channel::Green, Channel::Blue, Channel::Alpha]
                        {
                            ui.selectable_value(&mut channel, choice, channel_name(choice));
                        }
                    });
                if channel != before {
                    changes.push((
                        field,
                        change_map(slot, move |map| map.channel = Some(channel)),
                    ));
                }
                let mut invert = shown.invert.unwrap_or(false);
                if ui.checkbox(&mut invert, tr("Inverted")).changed() {
                    changes.push((
                        field,
                        change_map(slot, move |map| map.invert = Some(invert)),
                    ));
                }
            });
            ui.end_row();
        }
        if slot.has_strength() {
            ui.label(format!("    {}", tr("Strength")));
            let mut strength = shown.strength.unwrap_or(1.0);
            if ui
                .scope(|ui| numeric::slider(ui, (field, "strength"), &mut strength, 0.0..=2.0, ""))
                .inner
                .changed()
            {
                changes.push((
                    field,
                    change_map(slot, move |map| map.strength = Some(strength)),
                ));
            }
            ui.end_row();
        }
        if slot == MapSlot::Normal {
            ui.label("    DirectX");
            let mut direct_x = shown.direct_x.unwrap_or(false);
            if ui
                .checkbox(&mut direct_x, tr("Green points down"))
                .changed()
            {
                changes.push((
                    field,
                    change_map(slot, move |map| map.direct_x = Some(direct_x)),
                ));
            }
            ui.end_row();
        }
    });
}

pub(super) fn channel_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Red => tr("Red"),
        Channel::Green => tr("Green"),
        Channel::Blue => tr("Blue"),
        Channel::Alpha => tr("Alpha"),
    }
}

/// The Acoustics presets' names as the editor shows them, in
/// `core::sound::ACOUSTIC_PRESETS`' order (`core` can't mark them for
/// translation).
pub(super) const ACOUSTIC_PRESET_NAMES: [&str; 13] = [
    tr_key("Concrete"),
    tr_key("Brick"),
    tr_key("Plaster"),
    tr_key("Drywall"),
    tr_key("Double glazing"),
    tr_key("Solid door"),
    tr_key("Glass pane"),
    tr_key("Wood panel"),
    tr_key("Hollow door"),
    tr_key("Tile"),
    tr_key("Acoustic panel"),
    tr_key("Curtain"),
    tr_key("Carpet"),
];

/// How the material treats sound (Paul's building acoustics ask,
/// 2026-12-23): what it soaks up of the sound reaching it and what a piece
/// of it stops of the sound through it, with presets for common surfaces.
/// Left unset, each part's `Material` decides.
fn acoustics_rows(
    ui: &mut egui::Ui,
    file: &MaterialFile,
    base: &axcenity_assets::StandardMaterial,
    changes: &mut Vec<Change>,
) {
    let palette = theme::palette(ui.ctx());
    ui.add_space(6.0);
    widgets::section_label(ui, tr("Acoustics"));
    responsive::toolbar(ui, |ui| {
        for (preset, name) in ACOUSTIC_PRESETS.iter().zip(ACOUSTIC_PRESET_NAMES) {
            let (absorption, insulation) = (preset.absorption, preset.insulation);
            if ui
                .button(tr(name))
                .on_hover_text(tr_args(
                    "Soaks up {absorption}% of the sound reaching it and stops {insulation} dB going through.",
                    &[
                        ("absorption", &format!("{:.0}", absorption * 100.0)),
                        ("insulation", &format!("{insulation:.0}")),
                    ],
                ))
                .clicked()
            {
                changes.push((
                    "acoustics preset",
                    Box::new(move |file| {
                        file.sound_absorption = Some(absorption);
                        file.sound_insulation = Some(insulation);
                    }),
                ));
            }
        }
    });
    /// One acoustic value's row: its name and hint, the field it changes,
    /// its own and inherited values, where a new one starts and its range.
    struct Row {
        name: &'static str,
        hint: &'static str,
        field: &'static str,
        own: Option<f32>,
        inherited: Option<f32>,
        start: f32,
        range: std::ops::RangeInclusive<f32>,
        set: fn(&mut MaterialFile, Option<f32>),
    }
    let rows = [
        Row {
            name: tr("Soaks up"),
            hint: tr(
                "The share of the sound reaching it that it soaks up rather than reflects: \
                      how much it shortens a room's echo. A bare wall soaks up a few hundredths, \
                      carpet about a third, an acoustic panel most of it.",
            ),
            field: "sound absorption",
            own: file.sound_absorption,
            inherited: base.sound_absorption,
            start: 0.05,
            range: 0.0..=1.0,
            set: |file, value| file.sound_absorption = value,
        },
        Row {
            name: tr("Stops (dB)"),
            hint: tr(
                "How much a piece of it stops the sound going through, in decibels, as \
                      built and whatever its thickness: a drywall stud wall about 36, a hollow \
                      door 20, a concrete wall 52.",
            ),
            field: "sound insulation",
            own: file.sound_insulation,
            inherited: base.sound_insulation,
            start: 30.0,
            range: 0.0..=80.0,
            set: |file, value| file.sound_insulation = value,
        },
    ];
    responsive::form(ui, "material acoustics", |ui| {
        for row in rows {
            let Row { field, set, .. } = row;
            value_label(ui, row.name, row.own.is_some()).on_hover_text(row.hint);
            ui.horizontal(|ui| {
                match row.own.or(row.inherited) {
                    Some(mut value) => {
                        let slid = leaving_room_for_reset(ui, row.own.is_some(), |ui| {
                            numeric::slider(ui, field, &mut value, row.range, "")
                        });
                        if slid.changed() {
                            changes.push((field, Box::new(move |file| set(file, Some(value)))));
                        }
                    }
                    None => {
                        ui.label(
                            egui::RichText::new(tr("From each part's Material"))
                                .color(palette.text_secondary),
                        );
                        let start = row.start;
                        if ui.button(tr("Set")).clicked() {
                            changes.push((field, Box::new(move |file| set(file, Some(start)))));
                        }
                    }
                }
                reset_button(ui, row.own.is_some(), field, changes, move |file| {
                    set(file, None)
                });
            });
            ui.end_row();
        }
    });
    if let Some(absorption) = file.sound_absorption.or(base.sound_absorption) {
        ui.label(
            egui::RichText::new(tr_args(
                "Reflects {reflected}% of the sound reaching it.",
                &[("reflected", &format!("{:.0}", (1.0 - absorption) * 100.0))],
            ))
            .color(palette.text_secondary),
        );
    }
}

#[cfg(test)]
mod acoustics_tests {
    use super::*;

    #[test]
    fn the_acoustics_presets_are_shown_by_their_own_names() {
        let names: Vec<&str> = ACOUSTIC_PRESETS.iter().map(|preset| preset.name).collect();
        assert_eq!(names, ACOUSTIC_PRESET_NAMES);
    }
}
