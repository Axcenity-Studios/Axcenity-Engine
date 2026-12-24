use super::*;
use axcenity_locale::tr;

impl TerrainStudio {
    /// Size, strength and falloff, then the rest folded away. `extra` adds
    /// rows to the main grid.
    pub(super) fn brush_settings(
        &mut self,
        ui: &mut egui::Ui,
        extra: Option<&mut dyn FnMut(&mut egui::Ui)>,
    ) {
        let brush = &mut self.brush;
        section(ui, tr("Brush"), |ui| {
            responsive::form(ui, "brush", |ui| {
                field(ui, tr("Size")).on_hover_text(tr("The brush's radius. [ and ] change it."));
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
                field(ui, tr("Strength"));
                numeric::slider(ui, "brush.strength", &mut brush.strength, 0.01..=1.0, "");
                ui.end_row();
                field(ui, tr("Falloff"))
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
                        field(ui, tr("Fade"));
                        egui::ComboBox::from_id_salt("brush curve")
                            .selected_text(brush.curve.label())
                            .show_ui(ui, |ui| {
                                for curve in Curve::ALL {
                                    ui.selectable_value(&mut brush.curve, curve, curve.label());
                                }
                            });
                        ui.end_row();
                        field(ui, tr("Shape"));
                        widgets::segmented(
                            ui,
                            &mut brush.shape,
                            &[
                                (Shape::Circle, Some(icons::CIRCLE), tr("Circle")),
                                (Shape::Square, Some(icons::SQUARE), tr("Square")),
                            ],
                        );
                        ui.end_row();
                        field(ui, tr("Spacing")).on_hover_text(tr(
                            "How far apart stamps are along a stroke, as a part of the size.",
                        ));
                        numeric::slider(ui, "brush.spacing", &mut brush.spacing, 0.05..=1.0, "");
                        ui.end_row();
                        field(ui, tr("Symmetry"))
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
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field(ui, tr("Direction"));
                egui::ComboBox::from_id_salt("flatten mode")
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for option in FlattenMode::ALL {
                            ui.selectable_value(&mut mode, option, option.label());
                        }
                    });
                ui.end_row();
                field(ui, tr("Height"));
                ui.vertical(|ui| {
                    ui.checkbox(&mut from_stroke, tr("Where the stroke starts"));
                    ui.add_enabled(
                        !from_stroke,
                        egui::DragValue::new(&mut height).speed(0.25).suffix(" Y"),
                    )
                    .on_hover_text(tr(
                        "The world height to level to. Ctrl+click the ground to pick it.",
                    ));
                });
                ui.end_row();
            }),
        );
        self.flatten_mode = mode;
        self.flatten_from_stroke = from_stroke;
        self.flatten_height = height;
    }

    /// The Water brush: where its surface rests.
    pub(super) fn water_brush_settings(&mut self, ui: &mut egui::Ui) {
        let mut from_stroke = self.water_from_stroke;
        let mut depth = self.water_depth;
        let mut level = self.water_level;
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field(ui, tr("Level"));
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
                            .on_hover_text(tr("The world height of the water's surface. Ctrl+click the ground to pick it."));
                    }
                });
                ui.end_row();
            }),
        );
        self.water_from_stroke = from_stroke;
        self.water_depth = depth;
        self.water_level = level;
    }

    pub(super) fn sculpt_settings(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.sculpt;
        let mut step = self.terrace_step;
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field(ui, tr("Shape"));
                egui::ComboBox::from_id_salt("sculpt mode")
                    .selected_text(mode.label())
                    .show_ui(ui, |ui| {
                        for option in SculptMode::ALL {
                            ui.selectable_value(&mut mode, option, option.label());
                        }
                    });
                ui.end_row();
                if mode == SculptMode::Terrace {
                    field(ui, tr("Step"));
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
                field(ui, tr("Height"));
                ui.add(units(&mut stamp.height, -512.0..=512.0));
                ui.end_row();
                field(ui, tr("Turn"));
                numeric::slider(
                    ui,
                    "stamp.rotation",
                    &mut stamp.rotation,
                    -180.0..=180.0,
                    "°",
                );
                ui.end_row();
                field(ui, tr("Combine"));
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
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field(ui, tr("Bumps"));
                ui.add(units(&mut amplitude, 0.1..=128.0));
                ui.end_row();
                field(ui, tr("Bump size"));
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

    pub(super) fn paint_settings(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.paint_mode;
        self.brush_settings(
            ui,
            Some(&mut |ui: &mut egui::Ui| {
                field(ui, tr("Mode"));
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
        self.paint_mode = mode;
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

    pub(super) fn generate_settings(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        self.world_presets_section(ui, cx, actions);
        let palette = theme::palette(ui.ctx());
        let before = self.generator.clone();
        let settings = &mut self.generator;
        section(ui, tr("Landscape"), |ui| {
            responsive::form(ui, "generate main", |ui| {
                field(ui, tr("Preset"));
                let mut preset = settings.preset;
                egui::ComboBox::from_id_salt("generator preset")
                    .selected_text(preset.label())
                    .show_ui(ui, |ui| {
                        for option in Preset::ALL {
                            ui.selectable_value(&mut preset, option, option.label())
                                .on_hover_text(option.description());
                        }
                    });
                if preset != settings.preset {
                    let seed = settings.seed;
                    *settings = GeneratorSettings {
                        seed,
                        ..preset.settings()
                    };
                }
                ui.end_row();
                field(ui, tr("Seed"));
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut settings.seed));
                    if ui
                        .small_button(icons::DICE_FIVE)
                        .on_hover_text(tr("Randomize the seed: another landscape like it"))
                        .clicked()
                    {
                        settings.seed = random_seed();
                    }
                });
                ui.end_row();
                field(ui, tr("Height"));
                numeric::slider(
                    ui,
                    "settings.amplitude",
                    &mut settings.amplitude,
                    0.0..=1.0,
                    "",
                )
                .on_hover_text(tr(
                    "How much the land rises and falls, as part of the height range.",
                ));
                ui.end_row();
                field(ui, tr("Base elevation"));
                numeric::slider(
                    ui,
                    "settings.base_height",
                    &mut settings.base_height,
                    0.0..=1.0,
                    "",
                );
                ui.end_row();
                field(ui, tr("Feature size"));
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
                );
                ui.end_row();
                field(ui, tr("Mountains"));
                numeric::slider(
                    ui,
                    "settings.mountains",
                    &mut settings.mountains,
                    0.0..=1.0,
                    "",
                );
                ui.end_row();
                field(ui, tr("Valleys"));
                numeric::slider(ui, "settings.valleys", &mut settings.valleys, 0.0..=1.0, "");
                ui.end_row();
                field(ui, tr("Roughness"));
                numeric::slider(
                    ui,
                    "settings.roughness",
                    &mut settings.roughness,
                    0.0..=1.0,
                    "",
                );
                ui.end_row();
                field(ui, tr("Island"));
                numeric::slider(ui, "settings.island", &mut settings.island, 0.0..=1.0, "");
                ui.end_row();
                field(ui, tr("Plains"));
                numeric::slider(ui, "settings.plains", &mut settings.plains, 0.0..=1.0, "")
                    .on_hover_text(tr("Flattens the lowlands."));
                ui.end_row();
            });
            egui::CollapsingHeader::new(tr("Advanced"))
                .id_salt("generate advanced")
                .default_open(false)
                .show(ui, |ui| {
                    responsive::form(ui, "generate advanced grid", |ui| {
                        field(ui, tr("Octaves"));
                        numeric::slider(ui, "settings.octaves", &mut settings.octaves, 1..=10, "");
                        ui.end_row();
                        field(ui, tr("Persistence"));
                        numeric::slider(
                            ui,
                            "settings.persistence",
                            &mut settings.persistence,
                            0.1..=0.9,
                            "",
                        );
                        ui.end_row();
                        field(ui, tr("Lacunarity"));
                        numeric::slider(
                            ui,
                            "settings.lacunarity",
                            &mut settings.lacunarity,
                            1.5..=3.5,
                            "",
                        );
                        ui.end_row();
                        field(ui, tr("Warp"));
                        numeric::slider(ui, "settings.warp", &mut settings.warp, 0.0..=1.0, "")
                            .on_hover_text(tr("Bends shapes so they swirl and branch."));
                        ui.end_row();
                        field(ui, tr("Height curve"));
                        numeric::slider(ui, "settings.curve", &mut settings.curve, 0.3..=3.0, "")
                            .on_hover_text(tr("Above 1: broad valleys and steep peaks."));
                        ui.end_row();
                        field(ui, tr("Terraces"));
                        numeric::slider(
                            ui,
                            "settings.terraces",
                            &mut settings.terraces,
                            0..=24,
                            "",
                        );
                        ui.end_row();
                        field(ui, tr("Terrace sharpness"));
                        numeric::slider(
                            ui,
                            "settings.terrace_strength",
                            &mut settings.terrace_strength,
                            0.0..=1.0,
                            "",
                        );
                        ui.end_row();
                        field(ui, tr("Dunes"));
                        numeric::slider(ui, "settings.dunes", &mut settings.dunes, 0.0..=1.0, "");
                        ui.end_row();
                        field(ui, tr("Dune direction"));
                        numeric::slider(
                            ui,
                            "settings.dune_direction",
                            &mut settings.dune_direction,
                            0.0..=180.0,
                            "°",
                        );
                        ui.end_row();
                        field(ui, tr("Crater"));
                        numeric::slider(ui, "settings.crater", &mut settings.crater, 0.0..=1.0, "");
                        ui.end_row();
                        field(ui, tr("Lowest"));
                        numeric::slider(
                            ui,
                            "settings.min_height",
                            &mut settings.min_height,
                            0.0..=1.0,
                            "",
                        );
                        ui.end_row();
                        field(ui, tr("Highest"));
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
        section(ui, tr("Size"), |ui| {
            ui.label(
                egui::RichText::new(tr(
                    "The terrain gets this size when the landscape is applied.",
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
                    && let (Some(instance), Some(data)) =
                        (cx.world.get(terrain), cx.world.terrain(terrain))
                    && let Some(size) = instance.property("Size").and_then(Value::as_vector3)
                {
                    self.new_terrain = NewTerrain {
                        width: size.x,
                        length: size.z,
                        height: size.y,
                        samples: data.size().0,
                    };
                    self.changed_at = Some(cx.time);
                }
            });
        });
        section(ui, tr("Apply"), |ui| {
            // The choices go under "Result" when narrow.
            responsive::form(ui, "apply result", |ui| {
                field(ui, tr("Result"));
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
            responsive::toolbar(ui, |ui| {
                let label = if self.preview.is_some() {
                    tr("Regenerate")
                } else {
                    tr("Preview")
                };
                if ui
                    .add(widgets::button(
                        Role::Primary,
                        Some(icons::SPARKLE),
                        label,
                        &palette,
                    ))
                    .clicked()
                {
                    actions.push(TerrainAction::StartGenerate);
                }
                if ui
                    .add(widgets::button(
                        Role::Ghost,
                        Some(icons::ARROW_COUNTER_CLOCKWISE),
                        tr("Reset"),
                        &palette,
                    ))
                    .on_hover_text(tr("Back to the preset's own settings"))
                    .clicked()
                {
                    let preset = match self.generator.preset {
                        Preset::Custom => Preset::RollingHills,
                        preset => preset,
                    };
                    self.generator = GeneratorSettings {
                        seed: self.generator.seed,
                        ..preset.settings()
                    };
                    self.changed_at = Some(cx.time);
                }
            });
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
                        .on_hover_text(tr("Make the same landscape again, or change it a little."))
                        .clicked()
                    {
                        self.generator = saved;
                        self.changed_at = Some(cx.time);
                    }
                });
            }
        });
    }

    pub(super) fn erosion_settings(&mut self, ui: &mut egui::Ui, actions: &mut Vec<TerrainAction>) {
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
                    field(ui, tr("Quality"));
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
                    field(ui, tr("Erosion"));
                    numeric::slider(ui, "settings.erosion", &mut settings.erosion, 0.0..=1.0, "");
                    ui.end_row();
                    field(ui, tr("Deposition"));
                    numeric::slider(
                        ui,
                        "settings.deposition",
                        &mut settings.deposition,
                        0.0..=1.0,
                        "",
                    );
                    ui.end_row();
                    field(ui, tr("Evaporation"));
                    numeric::slider(
                        ui,
                        "settings.evaporation",
                        &mut settings.evaporation,
                        0.0..=0.2,
                        "",
                    );
                    ui.end_row();
                    field(ui, tr("Capacity")).on_hover_text(tr("How much soil water carries."));
                    numeric::slider(
                        ui,
                        "settings.capacity",
                        &mut settings.capacity,
                        0.5..=16.0,
                        "",
                    );
                    ui.end_row();
                    field(ui, tr("Inertia"));
                    numeric::slider(ui, "settings.inertia", &mut settings.inertia, 0.0..=0.5, "");
                    ui.end_row();
                    field(ui, tr("Radius"));
                    numeric::slider(
                        ui,
                        "settings.radius",
                        &mut settings.radius,
                        1..=6,
                        "samples",
                    );
                    ui.end_row();
                    field(ui, tr("Drop lifetime"));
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
                    field(ui, tr("Talus angle"));
                    numeric::slider(
                        ui,
                        "settings.talus_angle",
                        &mut settings.talus_angle,
                        5.0..=80.0,
                        "°",
                    );
                    ui.end_row();
                    field(ui, tr("Strength"));
                    numeric::slider(
                        ui,
                        "settings.strength",
                        &mut settings.strength,
                        0.05..=1.0,
                        "",
                    );
                    ui.end_row();
                    field(ui, tr("Iterations"));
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
