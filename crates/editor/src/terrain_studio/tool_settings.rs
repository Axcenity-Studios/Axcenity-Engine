use super::*;
use axcenity_locale::{tr, tr_args};

impl TerrainStudio {
    /// Size, strength and falloff, then the rest folded away. `extra` adds
    /// rows to the main grid.
    pub(super) fn brush_settings(
        &mut self,
        ui: &mut egui::Ui,
        extra: Option<&mut dyn FnMut(&mut egui::Ui)>,
    ) {
        let brush = &mut self.brush;
        let start = Brush::default();
        section(ui, tr("Brush"), |ui| {
            responsive::form(ui, "brush", |ui| {
                field_number(ui, tr("Size"), &mut brush.radius, start.radius)
                    .on_hover_text(tr("The brush's radius. [ and ] change it."));
                numeric::scrub_with(
                    ui,
                    "brush.radius",
                    &mut brush.radius,
                    &numeric::Scrub {
                        range: [0.5, 256.0],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Log,
                    },
                );
                ui.end_row();
                field_number(ui, tr("Strength"), &mut brush.strength, start.strength);
                numeric::slider(ui, "brush.strength", &mut brush.strength, 0.01..=1.0, "");
                ui.end_row();
                field_number(ui, tr("Falloff"), &mut brush.falloff, start.falloff)
                    .on_hover_text(tr("How much of the brush fades toward its rim."));
                numeric::slider(ui, "brush.falloff", &mut brush.falloff, 0.0..=1.0, "");
                ui.end_row();
                if let Some(extra) = extra {
                    extra(ui);
                }
            });
            egui::CollapsingHeader::new(tr("More brush settings"))
                .id_salt("brush more")
                .default_open(false)
                .show(ui, |ui| {
                    responsive::form(ui, "brush more grid", |ui| {
                        field_reset(ui, tr("Fade"), &mut brush.curve, start.curve);
                        egui::ComboBox::from_id_salt("brush curve")
                            .selected_text(brush.curve.label())
                            .show_ui(ui, |ui| {
                                for curve in Curve::ALL {
                                    ui.selectable_value(&mut brush.curve, curve, curve.label());
                                }
                            });
                        ui.end_row();
                        field_reset(ui, tr("Shape"), &mut brush.shape, start.shape);
                        widgets::segmented(
                            ui,
                            &mut brush.shape,
                            &[
                                (Shape::Circle, Some(icons::CIRCLE), tr("Circle")),
                                (Shape::Square, Some(icons::SQUARE), tr("Square")),
                            ],
                        );
                        ui.end_row();
                        field_number(ui, tr("Spacing"), &mut brush.spacing, start.spacing)
                            .on_hover_text(tr(
                                "How far apart stamps are along a stroke, as a part of the size.",
                            ));
                        numeric::slider(ui, "brush.spacing", &mut brush.spacing, 0.05..=1.0, "");
                        ui.end_row();
                        field_reset(ui, tr("Symmetry"), &mut brush.symmetry, start.symmetry)
                            .on_hover_text(tr("Mirror every stamp across the terrain's middle."));
                        egui::ComboBox::from_id_salt("brush symmetry")
                            .selected_text(brush.symmetry.label())
                            .show_ui(ui, |ui| {
                                for symmetry in Symmetry::ALL {
                                    ui.selectable_value(
                                        &mut brush.symmetry,
                                        symmetry,
                                        symmetry.label(),
                                    );
                                }
                            });
                        ui.end_row();
                    });
                    masks_summary(ui, brush);
                });
        });
    }

    pub(super) fn flatten_settings(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.flatten_mode;
        let mut from_stroke = self.flatten_from_stroke;
        let mut height = self.flatten_height;
        let start = TerrainStudio::default();
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field_reset(ui, tr("Direction"), &mut mode, start.flatten_mode);
                egui::ComboBox::from_id_salt("flatten mode")
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for option in FlattenMode::ALL {
                            ui.selectable_value(&mut mode, option, option.label());
                        }
                    });
                ui.end_row();
                let mut level = (from_stroke, height);
                if field_reset(
                    ui,
                    tr("Height"),
                    &mut level,
                    (start.flatten_from_stroke, start.flatten_height),
                )
                .changed()
                {
                    (from_stroke, height) = level;
                }
                ui.vertical(|ui| {
                    ui.checkbox(&mut from_stroke, tr("Where the stroke starts"));
                    ui.add_enabled(
                        !from_stroke,
                        egui::DragValue::new(&mut height).speed(0.25).suffix(" Y"),
                    )
                    .on_hover_text(tr(
                        "The world height to level to. Alt+click the ground to pick it.",
                    ));
                });
                ui.end_row();
            }),
        );
        self.flatten_mode = mode;
        self.flatten_from_stroke = from_stroke;
        self.flatten_height = height;
    }

    /// The Water brush: dug into the ground, or where its surface rests.
    pub(super) fn water_brush_settings(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
    ) {
        let mut plant = self.plant_banks;
        let mut from_stroke = self.water_from_stroke;
        let mut depth = self.water_depth;
        let mut level = self.water_level;
        let mut dig = self.water_dig;
        let mut pond = self.pond_depth;
        let start = TerrainStudio::default();
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field_reset(ui, tr("Dig it out"), &mut dig, start.water_dig);
                to_edge(ui, |ui| ui.checkbox(&mut dig, tr("Dig the pond into the ground")))
                    .on_hover_text(tr("Digs a pond under the brush with its water just under the ground where the stroke starts, so the water meets a sloping bank. Untick to pour water at a set height into a hollow that's already there."));
                ui.end_row();
                if dig {
                    field_reset(ui, tr("Depth"), &mut pond, start.pond_depth);
                    ui.add(
                        egui::DragValue::new(&mut pond)
                            .speed(0.1)
                            .range(0.1..=64.0)
                            .suffix(" units deep"),
                    )
                    .on_hover_text(tr("How far under its water the middle of the pond is dug."));
                    ui.end_row();
                } else {
                    let mut surface = (from_stroke, depth, level);
                    if field_reset(
                        ui,
                        tr("Level"),
                        &mut surface,
                        (start.water_from_stroke, start.water_depth, start.water_level),
                    )
                    .changed()
                    {
                        (from_stroke, depth, level) = surface;
                    }
                    ui.vertical(|ui| {
                        ui.checkbox(&mut from_stroke, tr("Above where the stroke starts"))
                            .on_hover_text(tr("Start the stroke at the bottom of a hollow and the water rises the depth above it."));
                        if from_stroke {
                            ui.add(
                                egui::DragValue::new(&mut depth)
                                    .speed(0.1)
                                    .range(0.0..=256.0)
                                    .suffix(" units deep"),
                            )
                            .on_hover_text(tr("How far above where the stroke starts the water's surface rests."));
                        } else {
                            ui.add(egui::DragValue::new(&mut level).speed(0.25).suffix(" Y"))
                                .on_hover_text(tr("The world height of the water's surface. Alt+click the ground to pick it."));
                        }
                    });
                    ui.end_row();
                }
                TerrainStudio::plant_banks_row(ui, world, terrain, &mut plant);
            }),
        );
        self.plant_banks = plant;
        self.water_from_stroke = from_stroke;
        self.water_depth = depth;
        self.water_level = level;
        self.water_dig = dig;
        self.pond_depth = pond;
    }

    pub(super) fn sculpt_settings(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.sculpt;
        let mut step = self.terrace_step;
        let start = TerrainStudio::default();
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field_reset(ui, tr("Shape"), &mut mode, start.sculpt);
                egui::ComboBox::from_id_salt("sculpt mode")
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for option in SculptMode::ALL {
                            ui.selectable_value(&mut mode, option, option.label());
                        }
                    });
                ui.end_row();
                if mode == SculptMode::Terrace {
                    field_number(ui, tr("Step"), &mut step, start.terrace_step);
                    ui.add(units(&mut step, 0.5..=256.0));
                    ui.end_row();
                }
            }),
        );
        self.sculpt = mode;
        self.terrace_step = step;
    }

    pub(super) fn stamp_settings(&mut self, ui: &mut egui::Ui, actions: &mut Vec<TerrainAction>) {
        let mut stamp = self.stamp.clone();
        let mut image = self.stamp_image.clone();
        let mut pick = false;
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field(ui, tr("Shape"));
                ui.vertical(|ui| {
                    egui::ComboBox::from_id_salt("stamp shape")
                        .selected_text(if image.is_some() {
                            tr("Image")
                        } else {
                            stamp.shape.label()
                        })
                        .show_ui(ui, |ui| {
                            for shape in StampShape::ALL {
                                if ui
                                    .selectable_label(
                                        image.is_none() && stamp.shape == shape,
                                        shape.label(),
                                    )
                                    .clicked()
                                {
                                    stamp.shape = shape;
                                    image = None;
                                }
                            }
                        });
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(theme::with_icon(icons::IMAGE, tr("Heightmap…")))
                            .on_hover_text(tr("Stamp a grayscale PNG: white is high."))
                            .clicked()
                        {
                            pick = true;
                        }
                        if let Some(path) = &image {
                            ui.weak(path.rsplit('/').next().unwrap_or(path));
                        }
                    });
                });
                ui.end_row();
                let start = Stamp::default();
                field_number(ui, tr("Height"), &mut stamp.height, start.height);
                ui.add(units(&mut stamp.height, -512.0..=512.0));
                ui.end_row();
                field_number(ui, tr("Turn"), &mut stamp.rotation, start.rotation);
                numeric::slider(
                    ui,
                    "stamp.rotation",
                    &mut stamp.rotation,
                    -180.0..=180.0,
                    "°",
                );
                ui.end_row();
                field_reset(ui, tr("Combine"), &mut stamp.mode, start.mode);
                egui::ComboBox::from_id_salt("stamp mode")
                    .selected_text(stamp.mode.label())
                    .show_ui(ui, |ui| {
                        for mode in StampMode::ALL {
                            ui.selectable_value(&mut stamp.mode, mode, mode.label());
                        }
                    });
                ui.end_row();
            }),
        );
        if image.is_none() {
            stamp.image = None;
        }
        self.stamp = stamp;
        self.stamp_image = image;
        if pick {
            actions.push(TerrainAction::PickStampImage);
        }
    }

    pub(super) fn noise_settings(&mut self, ui: &mut egui::Ui) {
        let (mut amplitude, mut scale, mut seed) =
            (self.noise_amplitude, self.noise_scale, self.noise_seed);
        let start = TerrainStudio::default();
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field_number(ui, tr("Bumps"), &mut amplitude, start.noise_amplitude);
                ui.add(units(&mut amplitude, 0.1..=128.0));
                ui.end_row();
                field_number(ui, tr("Bump size"), &mut scale, start.noise_scale);
                ui.add(units(&mut scale, 0.5..=512.0));
                ui.end_row();
                field(ui, tr("Seed"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut seed));
                    if ui
                        .small_button(icons::DICE_FIVE)
                        .on_hover_text(tr("Another pattern"))
                        .clicked()
                    {
                        seed = random_seed();
                    }
                });
                ui.end_row();
            }),
        );
        self.noise_amplitude = amplitude;
        self.noise_scale = scale;
        self.noise_seed = seed;
    }

    pub(super) fn paint_settings(&mut self, ui: &mut egui::Ui, world: &World, terrain: InstanceId) {
        let mut mode = self.paint_mode;
        if !self.blades_restored {
            self.blades_restored = true;
            if let Some(kind) = super::grass::PaintedBlades::remembered(ui.ctx()) {
                self.blades = kind;
            }
        }
        let mut blades = self.blades;
        let start = TerrainStudio::default();
        // Only while a grass layer is picked: it's what grows blades.
        let grassy = axcenity_terrain::materials::layers(world, terrain)
            .get(self.paint_layer)
            .and_then(|&id| world.get(id))
            .is_some_and(|layer| super::grass::is_grass_layer(layer.name()));
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field_reset(ui, tr("Mode"), &mut mode, start.paint_mode);
                widgets::segmented(
                    ui,
                    &mut mode,
                    &[
                        (PaintMode::Blend, None, tr("Blend")),
                        (PaintMode::Replace, None, tr("Replace")),
                    ],
                );
                ui.end_row();
            }),
        );
        // Only while a grass layer is picked, under the brush: the grass
        // it grows, by picture, the whole width (a row of four fits).
        if grassy {
            ui.add_space(4.0);
            field_reset(ui, tr("Grass blades"), &mut blades, start.blades).on_hover_text(tr(
                "The grass that grows where you paint this layer, as a painted grass type you can change in the Plants step. It changes only what you paint next; painting another kind over grass takes its place.",
            ));
            to_edge(ui, |ui| super::grass::blades_choice(ui, &mut blades));
        }
        self.paint_mode = mode;
        if blades != self.blades {
            blades.remember(ui.ctx());
        }
        self.blades = blades;
    }

    pub(super) fn mask_settings(&mut self, ui: &mut egui::Ui) {
        let brush = &mut self.brush;
        section(ui, tr("Masks"), |ui| {
            ui.label(
                egui::RichText::new(tr("Every brush only changes ground that passes these."))
                    .size(theme::type_scale::SMALL)
                    .color(theme::palette(ui.ctx()).text_weak),
            );
            let mut heights = brush.height_limits.is_some();
            let (mut low, mut high) = brush.height_limits.unwrap_or((0.0, 64.0));
            ui.checkbox(&mut heights, tr("Only between heights"))
                .on_hover_text(tr(
                    "Units above the terrain's bottom. Raising stops at the top.",
                ));
            if heights {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut low).speed(0.5).suffix(" units"));
                    ui.label(tr("to"));
                    ui.add(egui::DragValue::new(&mut high).speed(0.5).suffix(" units"));
                });
            }
            brush.height_limits = heights.then_some((low.min(high), high.max(low)));
            let mut slopes = brush.slope_limits.is_some();
            let (mut low, mut high) = brush.slope_limits.unwrap_or((0.0, 30.0));
            ui.checkbox(&mut slopes, tr("Only between slopes"))
                .on_hover_text(tr(
                    "0° is flat, 90° a wall. Show the Slope view to see them.",
                ));
            if slopes {
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut low).range(0.0..=90.0).suffix("°"));
                    ui.label(tr("to"));
                    ui.add(
                        egui::DragValue::new(&mut high)
                            .range(0.0..=90.0)
                            .suffix("°"),
                    );
                });
            }
            brush.slope_limits = slopes.then_some((low.min(high), high.max(low)));
        });
        masks_summary(ui, brush);
    }

    pub(super) fn auto_settings(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        section(ui, tr("Rules"), |ui| {
            ui.label(
                egui::RichText::new(tr(
                    "The first layer covers everything. Each later layer whose rule holds \
                     covers the layers above it in this list. Painting still wins, and \
                     erasing paint shows the rules again.",
                ))
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
            );
            let layers = axcenity_terrain::materials::layers(world, terrain);
            if layers.is_empty() {
                ui.weak(tr("Add a layer below first."));
            }
            for (index, &layer) in layers.iter().enumerate() {
                let Some(instance) = world.get(layer) else {
                    continue;
                };
                ui.add_space(4.0);
                card(ui, |ui| {
                    rule_editor(ui, layer, instance, index == 0, actions);
                });
            }
        });
    }

    /// The Land step's new landscape (the Generate tool): pictures to pick
    /// one by, four plain sliders, and the rest under More settings. Its
    /// Use this landscape and Cancel are below the scrolling part
    /// ([`Self::generate_footer`]), so they show on a small screen too.
    /// Before 2026-12-29 a World Presets list and a Landscape preset list
    /// sat one above the other with a dozen sliders under them (Paul: "why
    /// is there a preset and landscape tab").
    pub(super) fn generate_settings(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        // A terrain is generated at its own size until that's changed.
        if self.size_of != Some(terrain) {
            self.match_terrain_size(cx.world, terrain);
        }
        let palette = theme::palette(ui.ctx());
        if self.generator.preset != Preset::Custom {
            self.generator_base = self.generator.preset;
        }
        let before = self.generator.clone();
        let studio = TerrainStudio::default();
        self.landscape_pictures(ui, cx, actions);
        let start = GeneratorSettings {
            seed: self.generator.seed,
            ..self.generator_base.settings()
        };
        let tall = self.new_terrain.height.max(1.0);
        let settings = &mut self.generator;
        // Where the panel is short its sliders go without a heading, so
        // all four show over the buttons.
        let mut adjust = |ui: &mut egui::Ui| {
            responsive::form(ui, "generate main", |ui| {
                // In the terrain's own units, not as a share of its height.
                let mut rise = settings.amplitude * tall;
                let rise_was = rise;
                field_number(ui, tr("Hill height"), &mut rise, start.amplitude * tall);
                numeric::scrub_with(
                    ui,
                    "settings.amplitude",
                    &mut rise,
                    &numeric::Scrub {
                        range: [0.0, tall],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Linear,
                    },
                )
                .on_hover_text(tr("How high the hills rise above the valleys."));
                if rise != rise_was {
                    settings.amplitude = (rise / tall).clamp(0.0, 1.0);
                }
                ui.end_row();
                field_number(
                    ui,
                    tr("Hill size"),
                    &mut settings.feature_size,
                    start.feature_size,
                );
                numeric::scrub_with(
                    ui,
                    "settings.feature_size",
                    &mut settings.feature_size,
                    &numeric::Scrub {
                        range: [8.0, 4096.0],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Log,
                    },
                )
                .on_hover_text(tr(
                    "How far across a hill is: bigger makes fewer, broader hills.",
                ));
                ui.end_row();
                percent(
                    ui,
                    tr("Roughness"),
                    "settings.roughness",
                    &mut settings.roughness,
                    start.roughness,
                )
                .on_hover_text(tr("Smooth slopes at 0%, broken rocky ground at 100%."));
                ui.end_row();
                percent(
                    ui,
                    tr("Valleys"),
                    "settings.valleys",
                    &mut settings.valleys,
                    start.valleys,
                )
                .on_hover_text(tr("Cuts winding valleys between the hills."));
                ui.end_row();
            });
            responsive::toolbar(ui, |ui| {
                if ui
                    .add(widgets::button(
                        Role::Ghost,
                        Some(icons::DICE_FIVE),
                        tr("New variation"),
                        &palette,
                    ))
                    .on_hover_text(tr(
                        "Another landscape like this one, with the same settings",
                    ))
                    .clicked()
                {
                    settings.seed = random_seed();
                }
                if ui
                    .add(widgets::button(
                        Role::Ghost,
                        Some(icons::ARROW_COUNTER_CLOCKWISE),
                        tr("Reset"),
                        &palette,
                    ))
                    .on_hover_text(tr("Back to the landscape's own settings"))
                    .clicked()
                {
                    let preset = match settings.preset {
                        Preset::Custom => start.preset,
                        preset => preset,
                    };
                    *settings = GeneratorSettings {
                        seed: settings.seed,
                        ..preset.settings()
                    };
                }
            });
        };
        if super::roomy(ui) {
            section(ui, tr("Adjust"), adjust);
        } else {
            adjust(ui);
        }
        egui::CollapsingHeader::new(tr("More settings"))
            .id_salt("generate more")
            .default_open(false)
            .show(ui, |ui| {
                responsive::form(ui, "generate more grid", |ui| {
                    field(ui, tr("Seed"));
                    ui.add(egui::DragValue::new(&mut settings.seed));
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Base elevation"),
                        &mut settings.base_height,
                        start.base_height,
                    );
                    numeric::slider(
                        ui,
                        "settings.base_height",
                        &mut settings.base_height,
                        0.0..=1.0,
                        "",
                    );
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Mountains"),
                        &mut settings.mountains,
                        start.mountains,
                    );
                    numeric::slider(
                        ui,
                        "settings.mountains",
                        &mut settings.mountains,
                        0.0..=1.0,
                        "",
                    );
                    ui.end_row();
                    field_number(ui, tr("Island"), &mut settings.island, start.island);
                    numeric::slider(ui, "settings.island", &mut settings.island, 0.0..=1.0, "");
                    ui.end_row();
                    field_number(ui, tr("Plains"), &mut settings.plains, start.plains);
                    numeric::slider(ui, "settings.plains", &mut settings.plains, 0.0..=1.0, "")
                        .on_hover_text(tr("Flattens the lowlands."));
                    ui.end_row();
                });
                responsive::form(ui, "generate advanced grid", |ui| {
                    field_number(ui, tr("Octaves"), &mut settings.octaves, start.octaves);
                    numeric::slider(ui, "settings.octaves", &mut settings.octaves, 1..=10, "");
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Persistence"),
                        &mut settings.persistence,
                        start.persistence,
                    );
                    numeric::slider(
                        ui,
                        "settings.persistence",
                        &mut settings.persistence,
                        0.1..=0.9,
                        "",
                    );
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Lacunarity"),
                        &mut settings.lacunarity,
                        start.lacunarity,
                    );
                    numeric::slider(
                        ui,
                        "settings.lacunarity",
                        &mut settings.lacunarity,
                        1.5..=3.5,
                        "",
                    );
                    ui.end_row();
                    field_number(ui, tr("Warp"), &mut settings.warp, start.warp);
                    numeric::slider(ui, "settings.warp", &mut settings.warp, 0.0..=1.0, "")
                        .on_hover_text(tr("Bends shapes so they swirl and branch."));
                    ui.end_row();
                    field_number(ui, tr("Height curve"), &mut settings.curve, start.curve);
                    numeric::slider(ui, "settings.curve", &mut settings.curve, 0.3..=3.0, "")
                        .on_hover_text(tr("Above 1: broad valleys and steep peaks."));
                    ui.end_row();
                    field_number(ui, tr("Terraces"), &mut settings.terraces, start.terraces);
                    numeric::slider(ui, "settings.terraces", &mut settings.terraces, 0..=24, "");
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Terrace sharpness"),
                        &mut settings.terrace_strength,
                        start.terrace_strength,
                    );
                    numeric::slider(
                        ui,
                        "settings.terrace_strength",
                        &mut settings.terrace_strength,
                        0.0..=1.0,
                        "",
                    );
                    ui.end_row();
                    field_number(ui, tr("Dunes"), &mut settings.dunes, start.dunes);
                    numeric::slider(ui, "settings.dunes", &mut settings.dunes, 0.0..=1.0, "");
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Dune direction"),
                        &mut settings.dune_direction,
                        start.dune_direction,
                    );
                    numeric::slider(
                        ui,
                        "settings.dune_direction",
                        &mut settings.dune_direction,
                        0.0..=180.0,
                        "°",
                    );
                    ui.end_row();
                    field_number(ui, tr("Crater"), &mut settings.crater, start.crater);
                    numeric::slider(ui, "settings.crater", &mut settings.crater, 0.0..=1.0, "");
                    ui.end_row();
                    field_number(ui, tr("Lowest"), &mut settings.min_height, start.min_height);
                    numeric::slider(
                        ui,
                        "settings.min_height",
                        &mut settings.min_height,
                        0.0..=1.0,
                        "",
                    );
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Highest"),
                        &mut settings.max_height,
                        start.max_height,
                    );
                    numeric::slider(
                        ui,
                        "settings.max_height",
                        &mut settings.max_height,
                        0.0..=1.0,
                        "",
                    );
                    ui.end_row();
                });
            });
        // Changing anything but the seed makes the settings your own.
        let only_seed = GeneratorSettings {
            seed: self.generator.seed,
            ..before.clone()
        };
        if self.generator.preset == before.preset && self.generator != only_seed {
            self.generator.preset = Preset::Custom;
        }
        if self.generator != before {
            self.changed_at = Some(cx.time);
        }
        egui::CollapsingHeader::new(tr("Size, result and presets"))
            .id_salt("generate size")
            .default_open(false)
            .show(ui, |ui| {
                section(ui, tr("Size"), |ui| {
                    TerrainStudio::size_line(ui, cx.world, terrain);
                    ui.label(
                        egui::RichText::new(tr(
                            "The terrain's own size. Change it here to make the new landscape \
                         bigger, smaller or more detailed.",
                        ))
                        .size(theme::type_scale::SMALL)
                        .color(palette.text_weak),
                    );
                    let size_before = self.new_terrain;
                    self.size_controls(ui);
                    if self.new_terrain != size_before {
                        self.changed_at = Some(cx.time);
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(tr("Use the terrain's size"))
                            .on_hover_text(tr("Keep the terrain's current size and resolution."))
                            .clicked()
                            && self.match_terrain_size(cx.world, terrain)
                        {
                            self.changed_at = Some(cx.time);
                        }
                    });
                });
                section(ui, tr("Apply"), |ui| {
                    // The choices go under "Result" when narrow.
                    responsive::form(ui, "apply result", |ui| {
                        field_reset(ui, tr("Result"), &mut self.combine, studio.combine);
                        if widgets::segmented(
                            ui,
                            &mut self.combine,
                            &[
                                (Combine::Replace, None, tr("Replaces the ground")),
                                (Combine::Add, None, tr("Adds to it")),
                            ],
                        ) {
                            self.changed_at = Some(cx.time);
                        }
                        ui.end_row();
                    });
                    ui.checkbox(
                        &mut self.setup_materials,
                        tr("Add matching layers if the terrain has none"),
                    )
                    .on_hover_text(tr(
                        "Grass, rock, snow and so on, with rules that lay them down by themselves.",
                    ));
                    ui.checkbox(
                        &mut self.live_preview,
                        tr("Update the preview as settings change"),
                    );
                    self.world_preset_tools(ui, actions);
                    // The settings this terrain was last made with, to make it again.
                    let saved = cx
                        .world
                        .terrain(terrain)
                        .and_then(|data| data.generation.clone())
                        .and_then(|text| GeneratorSettings::from_json(&text).ok());
                    if let Some(saved) = saved {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Made with {} v{}, seed {}.",
                                    saved.algorithm, saved.version, saved.seed
                                ))
                                .size(theme::type_scale::SMALL)
                                .color(palette.text_weak),
                            );
                            if ui
                                .small_button(tr("Load its settings"))
                                .on_hover_text(tr(
                                    "Make the same landscape again, or change it a little.",
                                ))
                                .clicked()
                            {
                                self.generator = saved;
                                self.changed_at = Some(cx.time);
                            }
                        });
                    }
                });
            });
    }

    /// The Land step's foot, under its scrolling part: what happens to
    /// what's on the old ground (only when there's something), then Use
    /// this landscape, Cancel and Hold to compare. Use this landscape is
    /// one undo step.
    pub(super) fn generate_footer(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        widgets::divider(ui);
        self.old_ground_choice(ui, cx.world, terrain);
        let ready = self.preview.as_ref().is_some_and(|p| !p.erosion);
        let making = self.job.as_ref().is_some_and(|j| !j.erosion);
        let mut comparing = false;
        responsive::toolbar(ui, |ui| {
            let why = if making {
                tr("The landscape is still being made.")
            } else {
                tr("Pick a landscape first.")
            };
            if ui
                .add_enabled(
                    ready,
                    widgets::button(
                        Role::Primary,
                        Some(icons::CHECK),
                        tr("Use this landscape"),
                        &palette,
                    ),
                )
                .on_disabled_hover_text(why)
                .clicked()
            {
                actions.push(TerrainAction::ApplyPreview);
            }
            if ui
                .add_enabled(
                    ready || making,
                    widgets::button(Role::Secondary, None, tr("Cancel"), &palette),
                )
                .on_hover_text(tr("Leaves the terrain as it was"))
                .clicked()
            {
                if making {
                    actions.push(TerrainAction::CancelJob);
                }
                actions.push(TerrainAction::CancelPreview);
            }
            if !self.live_preview
                && ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icons::SPARKLE),
                        tr("Preview"),
                        &palette,
                    ))
                    .on_hover_text(tr("Makes the landscape with these settings, to look at"))
                    .clicked()
            {
                actions.push(TerrainAction::StartGenerate);
            }
            if ready {
                // On Cancel's row, said shorter where the panel is narrow,
                // down to its icon (the hover says to hold it).
                let full = tr("Hold to compare");
                let room = ui.available_size_before_wrap().x;
                let width = |ui: &egui::Ui, text: String| {
                    egui::WidgetText::from(text)
                        .into_galley(
                            ui,
                            Some(egui::TextWrapMode::Extend),
                            f32::INFINITY,
                            egui::TextStyle::Button,
                        )
                        .size()
                        .x
                        + 2.0 * ui.spacing().button_padding.x
                };
                let label = if room >= width(ui, theme::with_icon(icons::SCALES, full)) {
                    Some(full)
                } else if room >= width(ui, theme::with_icon(icons::SCALES, tr("Compare"))) {
                    Some(tr("Compare"))
                } else {
                    None
                };
                let hover = format!(
                    "{full}\n{}",
                    tr("Shows the terrain as it is now while held.")
                );
                let compare = match label {
                    Some(label) => ui.add(widgets::button(
                        Role::Ghost,
                        Some(icons::SCALES),
                        label,
                        &palette,
                    )),
                    None => ui.add(
                        widgets::button(Role::Ghost, None, icons::SCALES, &palette).min_size(
                            egui::vec2(theme::size::BUTTON_HEIGHT, theme::size::BUTTON_HEIGHT),
                        ),
                    ),
                }
                .on_hover_text(hover);
                comparing = compare.is_pointer_button_down_on();
            }
        });
        self.comparing = comparing;
    }

    /// Sets the size a landscape is generated at to `terrain`'s own. False
    /// if it isn't a terrain with a size.
    pub(super) fn match_terrain_size(&mut self, world: &World, terrain: InstanceId) -> bool {
        let (Some(instance), Some(data)) = (world.get(terrain), world.terrain(terrain)) else {
            return false;
        };
        let Some(size) = instance.property("Size").and_then(Value::as_vector3) else {
            return false;
        };
        self.new_terrain = NewTerrain {
            width: size.x,
            length: size.z,
            height: size.y,
            samples: data.size().0,
        };
        self.size_of = Some(terrain);
        true
    }

    /// What happens to what's on the old ground when a new landscape is
    /// applied: kept (roads laid again, paint, holes and painted plants
    /// stay) or cleared. Shown only when there's something on it.
    fn old_ground_choice(&mut self, ui: &mut egui::Ui, world: &World, terrain: InstanceId) {
        let on_it = OnGround::of(world, terrain);
        if on_it.is_empty() {
            return;
        }
        let studio = TerrainStudio::default();
        responsive::form(ui, "old ground", |ui| {
            field_reset(
                ui,
                tr("On the old ground"),
                &mut self.keep_on_ground,
                studio.keep_on_ground,
            );
            widgets::segmented(
                ui,
                &mut self.keep_on_ground,
                &[(true, None, tr("Keep")), (false, None, tr("Clear"))],
            );
            ui.end_row();
        });
        if self.keep_on_ground {
            let what = on_it.describe(true);
            hint(
                ui,
                &tr_args(
                    "Keeps {what}: roads are laid again on the new ground, and plants stand \
                     on it. Hand sculpting is replaced (Adds to it keeps it).",
                    &[("what", &what)],
                ),
            );
        } else {
            let what = on_it.describe(false);
            hint(
                ui,
                &tr_args(
                    "Starts bare, without {what}. Roads stay but aren't laid on the new \
                     ground again.",
                    &[("what", &what)],
                ),
            );
        }
    }

    pub(super) fn erosion_settings(&mut self, ui: &mut egui::Ui, actions: &mut Vec<TerrainAction>) {
        let studio = TerrainStudio::default();
        let palette = theme::palette(ui.ctx());
        section(ui, tr("Erosion"), |ui| {
            widgets::segmented(
                ui,
                &mut self.erosion,
                &[
                    (ErosionKind::Hydraulic, Some(icons::DROP), tr("Rain")),
                    (ErosionKind::Thermal, Some(icons::MOUNTAINS), tr("Scree")),
                ],
            );
            ui.label(
                egui::RichText::new(match self.erosion {
                    ErosionKind::Hydraulic => {
                        tr("Raindrops run downhill, carving gullies and filling valley floors.")
                    }
                    ErosionKind::Thermal => {
                        tr("Loose ground slides off slopes steeper than the talus angle.")
                    }
                })
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
            );
            responsive::form(ui, "erosion", |ui| match self.erosion {
                ErosionKind::Hydraulic => {
                    let settings = &mut self.hydraulic;
                    let start = HydraulicSettings::default();
                    field_reset(ui, tr("Quality"), &mut self.quality, studio.quality);
                    widgets::segmented(
                        ui,
                        &mut self.quality,
                        &[
                            (Quality::Draft, None, tr("Draft")),
                            (Quality::Normal, None, tr("Normal")),
                            (Quality::High, None, tr("High")),
                        ],
                    );
                    ui.end_row();
                    field_number(ui, tr("Erosion"), &mut settings.erosion, start.erosion);
                    numeric::slider(ui, "settings.erosion", &mut settings.erosion, 0.0..=1.0, "");
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Deposition"),
                        &mut settings.deposition,
                        start.deposition,
                    );
                    numeric::slider(
                        ui,
                        "settings.deposition",
                        &mut settings.deposition,
                        0.0..=1.0,
                        "",
                    );
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Evaporation"),
                        &mut settings.evaporation,
                        start.evaporation,
                    );
                    numeric::slider(
                        ui,
                        "settings.evaporation",
                        &mut settings.evaporation,
                        0.0..=0.2,
                        "",
                    );
                    ui.end_row();
                    field_number(ui, tr("Capacity"), &mut settings.capacity, start.capacity)
                        .on_hover_text(tr("How much soil water carries."));
                    numeric::slider(
                        ui,
                        "settings.capacity",
                        &mut settings.capacity,
                        0.5..=16.0,
                        "",
                    );
                    ui.end_row();
                    field_number(ui, tr("Inertia"), &mut settings.inertia, start.inertia);
                    numeric::slider(ui, "settings.inertia", &mut settings.inertia, 0.0..=0.5, "");
                    ui.end_row();
                    field_number(ui, tr("Radius"), &mut settings.radius, start.radius);
                    numeric::slider(
                        ui,
                        "settings.radius",
                        &mut settings.radius,
                        1..=6,
                        "samples",
                    );
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Drop lifetime"),
                        &mut settings.lifetime,
                        start.lifetime,
                    );
                    numeric::slider(
                        ui,
                        "settings.lifetime",
                        &mut settings.lifetime,
                        8..=96,
                        "steps",
                    );
                    ui.end_row();
                    field(ui, tr("Seed"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut settings.seed));
                        if ui.small_button(icons::DICE_FIVE).clicked() {
                            settings.seed = random_seed();
                        }
                    });
                    ui.end_row();
                }
                ErosionKind::Thermal => {
                    let settings = &mut self.thermal;
                    let start = ThermalSettings::default();
                    field_number(
                        ui,
                        tr("Talus angle"),
                        &mut settings.talus_angle,
                        start.talus_angle,
                    );
                    numeric::slider(
                        ui,
                        "settings.talus_angle",
                        &mut settings.talus_angle,
                        5.0..=80.0,
                        "°",
                    );
                    ui.end_row();
                    field_number(ui, tr("Strength"), &mut settings.strength, start.strength);
                    numeric::slider(
                        ui,
                        "settings.strength",
                        &mut settings.strength,
                        0.05..=1.0,
                        "",
                    );
                    ui.end_row();
                    field_number(
                        ui,
                        tr("Iterations"),
                        &mut settings.iterations,
                        start.iterations,
                    );
                    numeric::slider(
                        ui,
                        "settings.iterations",
                        &mut settings.iterations,
                        1..=400,
                        "",
                    );
                    ui.end_row();
                }
            });
            if ui
                .add(widgets::button(
                    Role::Primary,
                    Some(icons::CLOUD_RAIN),
                    tr("Preview erosion"),
                    &palette,
                ))
                .on_hover_text(tr(
                    "Runs on a copy: the terrain only changes when you apply it.",
                ))
                .clicked()
            {
                actions.push(TerrainAction::StartErode);
            }
        });
    }
}

/// What's on a terrain's ground that a new landscape could keep or clear
/// (the Generate tool's "On the old ground").
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct OnGround {
    roads: usize,
    plants: usize,
    holes: bool,
    grass: bool,
}

impl OnGround {
    fn of(world: &World, terrain: InstanceId) -> OnGround {
        let roads = world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter(|&id| {
                world
                    .get(id)
                    .and_then(|path| path.property("Enabled"))
                    .and_then(Value::as_bool)
                    != Some(false)
            })
            .count();
        let Some(data) = world.terrain(terrain) else {
            return OnGround {
                roads,
                ..OnGround::default()
            };
        };
        OnGround {
            roads,
            plants: data.foliage().len(),
            holes: !data.holes().is_empty(),
            grass: !data.grass().is_empty(),
        }
    }

    fn is_empty(self) -> bool {
        self == OnGround::default()
    }

    /// "its paint, 2 roads and 340 painted plants" (with `roads`).
    fn describe(self, roads: bool) -> String {
        let mut parts = vec![tr("its paint").to_owned()];
        match if roads { self.roads } else { 0 } {
            0 => {}
            1 => parts.push(tr("1 road").to_owned()),
            n => parts.push(tr_args("{n} roads", &[("n", &n.to_string())])),
        }
        match self.plants {
            0 => {}
            1 => parts.push(tr("1 painted plant").to_owned()),
            n => parts.push(tr_args("{n} painted plants", &[("n", &n.to_string())])),
        }
        if self.grass {
            parts.push(tr("painted grass").to_owned());
        }
        if self.holes {
            parts.push(tr("holes").to_owned());
        }
        match parts.split_last() {
            Some((last, rest)) if !rest.is_empty() => {
                format!("{} {} {last}", rest.join(", "), tr("and"))
            }
            _ => parts.join(""),
        }
    }
}

/// A row for a 0 to 1 setting shown as a percent, 0 to 100: its name (with
/// ↺ back to `start`) and its slider. `value` changes only when the slider
/// is moved, so drawing never rounds a value that isn't a whole percent.
fn percent(
    ui: &mut egui::Ui,
    name: &str,
    id_salt: &str,
    value: &mut f32,
    start: f32,
) -> egui::Response {
    let mut shown = *value * 100.0;
    let was = shown;
    field_number(ui, name, &mut shown, start * 100.0);
    let response = numeric::slider(ui, id_salt, &mut shown, 0.0..=100.0, "%");
    if shown != was {
        *value = (shown / 100.0).clamp(0.0, 1.0);
    }
    response
}
