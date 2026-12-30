use super::*;
use axcenity_locale::{tr, tr_args};

/// The largest a picker's thumbnail is drawn, in points.
const PICK_THUMBNAIL: f32 = 32.0;
/// A map's thumbnail beside its file name, and a layer's in the list.
const MAP_PICTURE: f32 = 16.0;
/// From this many choices, a picker has a search box.
const SEARCH_FROM: usize = 7;

/// One layer's material: a texture set from the project, then its color,
/// maps and how they tile. `textures` is the project's texture sets and
/// textures, for the pickers; `search` is what those are searching for;
/// `pictures` holds the maps' thumbnails by path.
pub(super) fn layer_editor(
    ui: &mut egui::Ui,
    layer: InstanceId,
    instance: &axcenity_core::Instance,
    textures: &[TexturePick],
    pictures: &HashMap<String, egui::TextureHandle>,
    search: &mut String,
    actions: &mut Vec<TerrainAction>,
) {
    let sets: Vec<&TexturePick> = textures
        .iter()
        .filter(|pick| pick.entry.kind == AssetKind::TextureSet)
        .collect();
    let images: Vec<&TexturePick> = textures
        .iter()
        .filter(|pick| pick.entry.kind == AssetKind::Texture)
        .collect();
    ui.horizontal_wrapped(|ui| {
        crate::widgets::menu_button(ui, Some(icons::SQUARES_FOUR), tr("Use texture set"), |ui| {
            if let Some(entry) = texture_menu(
                ui,
                &sets,
                search,
                tr("No texture sets in the project yet. From Depot… below gets one."),
            ) {
                actions.push(TerrainAction::UseTextureSet(layer, entry));
            }
            ui.separator();
            if ui
                .button(theme::with_icon(icons::TOOLBOX, tr("From Depot…")))
                .on_hover_text(tr(
                    "Find a texture on ambientCG or Poly Haven; the one you get fills this layer.",
                ))
                .clicked()
            {
                actions.push(TerrainAction::FromToolbox(layer));
                ui.close();
            }
        })
        .response
        .on_hover_text(tr(
            "Fill every map from a texture set in the project, or from the Depot. You can \
             also drag a set here from the Assets panel.",
        ));
    });
    ui.add_space(2.0);
    let number = |name| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(0.0)
    };
    let flag = |name| instance.property(name).and_then(Value::as_bool) == Some(true);
    responsive::form(ui, ("layer", layer), |ui| {
        if let Some(start) = field_property(ui, tr("Tint"), instance, "Color") {
            actions.push(TerrainAction::SetLayer(layer, "Color", start));
        }
        if let Some(color) = instance.property("Color").and_then(Value::as_color3)
            && let Some(color) = crate::properties::color_control(ui, color)
        {
            actions.push(TerrainAction::SetLayer(
                layer,
                "Color",
                Value::Color3(color),
            ));
        }
        ui.end_row();
        for (name, label) in LAYER_MAPS {
            field(ui, tr(label));
            let row = ui.horizontal(|ui| {
                ui.menu_button(icons::FOLDER_OPEN, |ui| {
                    if let Some(entry) =
                        texture_menu(ui, &images, search, tr("No textures in the project yet."))
                    {
                        actions.push(TerrainAction::SetLayer(
                            layer,
                            name,
                            Value::String(entry.path),
                        ));
                    }
                    ui.separator();
                    if ui
                        .button(theme::with_icon(icons::FOLDER_OPEN, tr("Browse files…")))
                        .on_hover_text(tr(
                            "Choose a file (PNG, JPEG, TGA or BMP), copied into the project",
                        ))
                        .clicked()
                    {
                        actions.push(TerrainAction::PickLayerTexture(layer, name));
                        ui.close();
                    }
                })
                .response
                .on_hover_text(tr("Use a texture in the project, or browse for a file"));
                let path = instance
                    .property(name)
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if path.is_empty() {
                    ui.weak(tr("None"));
                } else {
                    if ui
                        .small_button(icons::X)
                        .on_hover_text(tr("Use no map"))
                        .clicked()
                    {
                        actions.push(TerrainAction::SetLayer(
                            layer,
                            name,
                            Value::String(String::new()),
                        ));
                    }
                    if let Some(picture) = pictures.get(path) {
                        ui.add(
                            egui::Image::new(picture)
                                .fit_to_exact_size(egui::vec2(MAP_PICTURE, MAP_PICTURE))
                                .corner_radius(2),
                        );
                    }
                    ui.add(egui::Label::new(path.rsplit('/').next().unwrap_or(path)).truncate())
                        .on_hover_text(path);
                }
            });
            if let Some(entry) = dropped_asset(ui, &row.response, AssetKind::Texture) {
                actions.push(TerrainAction::SetLayer(
                    layer,
                    name,
                    Value::String(entry.path),
                ));
            }
            ui.end_row();
        }
        let has_map = |name| {
            instance
                .property(name)
                .and_then(Value::as_str)
                .is_some_and(|path| !path.is_empty())
        };
        let mut slider = |ui: &mut egui::Ui,
                          name: &'static str,
                          label: &str,
                          range: std::ops::RangeInclusive<f64>,
                          suffix: &str| {
            if let Some(start) = field_property(ui, label, instance, name) {
                actions.push(TerrainAction::SetLayer(layer, name, start));
            }
            let mut value = number(name);
            let response = numeric::slider(ui, name, &mut value, range, suffix);
            if response.changed() {
                actions.push(TerrainAction::SetLayer(layer, name, Value::Number(value)));
            }
            ui.end_row();
            response
        };
        // With a map these scale it, so 1 is the map as it is.
        for (name, map, label, tip) in [
            (
                "Roughness",
                "RoughnessMap",
                tr("Roughness"),
                tr("Scales the roughness map: 1 shows it as it is, lower is less."),
            ),
            (
                "Metalness",
                "MetalnessMap",
                tr("Metalness"),
                tr("Scales the metalness map: 1 shows it as it is, lower is less."),
            ),
        ] {
            if has_map(map) {
                slider(ui, name, label, 0.0..=1.0, " × map").on_hover_text(tip);
            } else {
                slider(ui, name, label, 0.0..=1.0, "");
            }
        }
        slider(ui, "NormalStrength", "Normal strength", 0.0..=3.0, "");
        slider(ui, "TileSize", "Tile size", 0.25..=256.0, " units");
        // Typed, or one of the common angles (pushed below, once the
        // sliders are done with the actions).
        let turn_reset = field_property(ui, tr("Turn"), instance, "TextureRotation");
        let mut turn = number("TextureRotation");
        let turned = crate::texture_turn::turn_control(ui, &mut turn);
        ui.end_row();
        slider(ui, "AntiTiling", "Anti-tiling", 0.0..=1.0, "");
        slider(ui, "MacroVariation", "Macro variation", 0.0..=1.0, "").on_hover_text(tr(
            "Lets its color and roughness drift in large patches, so a field isn't one flat tone.",
        ));
        slider(ui, "ShoreWetness", "Wet shore", 0.0..=4.0, " units").on_hover_text(tr(
            "How far above the terrain's water this ground stays wet: darker toward the water, \
             then shiny wet mud at the waterline, with an uneven edge. Needs water on the \
             terrain; at 0 it's wet only at the water's edge.",
        ));
        // Pushed below, once the sliders are done with the actions.
        let submerged_reset = field_property(ui, tr("Under water"), instance, "SubmergedColor");
        let submerged = instance
            .property("SubmergedColor")
            .and_then(Value::as_color3)
            .and_then(|color| crate::properties::color_control(ui, color));
        ui.end_row();
        slider(ui, "HeightBlend", "Height blend", 0.0..=1.0, "");
        slider(ui, "ParallaxDepth", "Parallax depth", 0.0..=0.5, " units").on_hover_text(tr(
            "Draws the height map as real depth near the camera: stones stand out of the ground \
             and hide what's behind them. Needs a height map; 0 keeps the layer flat.",
        ));
        // Wind ripples: one slider turns them on; the rest show once it's up.
        slider(ui, "RippleStrength", tr("Wind ripples"), 0.0..=1.0, "").on_hover_text(tr(
            "Draws small wind ripples over the layer, as on sand, snow or a beach: 0 draws \
             none. They run across the wind, fork and break up, leave steep and sheltered faces \
             smooth, and fade out smoothly far off. About 0.3 to 0.5 suits dry sand.",
        ));
        let rippled = number("RippleStrength") > 0.0;
        if rippled {
            slider(ui, "RippleScale", tr("Ripple size"), 0.05..=4.0, " units").on_hover_text(tr(
                "Units from one crest to the next. Finer ripples ride on them and broad \
                    swells under them.",
            ));
            slider(ui, "RippleBreakup", tr("Ripple breakup"), 0.0..=1.0, "").on_hover_text(tr(
                "0 lays them in even rows; higher, crests wander, fork and end, and fade in \
                 patches.",
            ));
            slider(
                ui,
                "RippleMaxSlope",
                tr("Ripple steepest slope"),
                5.0..=60.0,
                "°",
            )
            .on_hover_text(tr(
                "No ripples on ground steeper than this: sand on a slip face slides instead.",
            ));
            slider(
                ui,
                "RippleDirection",
                tr("Wind direction"),
                -180.0..=180.0,
                "°",
            )
            .on_hover_text(tr(
                "The way the wind that made them blew: 0 toward +X, 90 toward +Z, as the \
                     landscape generator's dune direction. Crests run across it.",
            ));
        }
        if let Some(start) = turn_reset {
            actions.push(TerrainAction::SetLayer(layer, "TextureRotation", start));
        }
        if let Some(start) = submerged_reset {
            actions.push(TerrainAction::SetLayer(layer, "SubmergedColor", start));
        }
        if turned {
            actions.push(TerrainAction::SetLayer(
                layer,
                "TextureRotation",
                Value::Number(turn),
            ));
        }
        if let Some(color) = submerged {
            actions.push(TerrainAction::SetLayer(
                layer,
                "SubmergedColor",
                Value::Color3(color),
            ));
        }
        if let Some(start) = field_property(ui, tr("Triplanar"), instance, "Triplanar") {
            actions.push(TerrainAction::SetLayer(layer, "Triplanar", start));
        }
        let mut triplanar = flag("Triplanar");
        if ui
            .checkbox(&mut triplanar, tr("Project from the sides too"))
            .on_hover_text(tr(
                "For cliffs and rock: textures aren't stretched on steep ground.",
            ))
            .changed()
        {
            actions.push(TerrainAction::SetLayer(
                layer,
                "Triplanar",
                Value::Bool(triplanar),
            ));
        }
        ui.end_row();
        if rippled {
            if let Some(start) =
                field_property(ui, tr("Follow the wind"), instance, "RippleFollowWind")
            {
                actions.push(TerrainAction::SetLayer(layer, "RippleFollowWind", start));
            }
            let mut follows = instance
                .property("RippleFollowWind")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            if ui
                .checkbox(&mut follows, tr("Turn ripples with the world's wind"))
                .on_hover_text(tr(
                    "While the Workspace's GlobalWind blows, the ripples run across it in place \
                     of Wind direction.",
                ))
                .changed()
            {
                actions.push(TerrainAction::SetLayer(
                    layer,
                    "RippleFollowWind",
                    Value::Bool(follows),
                ));
            }
            ui.end_row();
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button(theme::with_icon(icons::DOWNLOAD, tr("Import texture set…")))
            .on_hover_text(tr(
                "Pick a material's textures together (BaseColor, Normal, Roughness, ORM…): \
                 each goes to its map by its name.",
            ))
            .clicked()
        {
            actions.push(TerrainAction::ImportTextureSet(layer));
        }
        if ui
            .button(theme::with_icon(icons::IMAGE, tr("From SurfaceAppearance")))
            .on_hover_text(tr(
                "Copy the maps of the SurfaceAppearance selected in the Explorer.",
            ))
            .clicked()
        {
            actions.push(TerrainAction::CopySurfaceAppearance(layer));
        }
        if ui
            .button(theme::with_icon(icons::MAGIC_WAND, tr("Auto settings")))
            .on_hover_text(tr(
                "Set roughness, metalness and normal strength to suit this layer's maps, as a \
                 texture set does when it fills the layer.",
            ))
            .clicked()
        {
            actions.push(TerrainAction::AutoLayerSettings(layer));
        }
    });
}

/// A list of `picks` to choose from, with their thumbnails, searchable
/// when it's long. `empty` says why there's nothing. Returns the one
/// clicked, and closes the menu it's in.
pub(super) fn texture_menu(
    ui: &mut egui::Ui,
    picks: &[&TexturePick],
    search: &mut String,
    empty: &str,
) -> Option<AssetEntry> {
    let palette = theme::palette(ui.ctx());
    if picks.is_empty() {
        ui.set_max_width(260.0);
        ui.label(egui::RichText::new(empty).color(palette.text_weak));
        return None;
    }
    if picks.len() >= SEARCH_FROM {
        widgets::search_field(ui, search, "Search textures", 220.0);
    }
    let needle = search.to_lowercase();
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .max_height(320.0)
        .show(ui, |ui| {
            let mut shown = 0;
            for pick in picks {
                if !needle.is_empty() && !pick.entry.path.to_lowercase().contains(&needle) {
                    continue;
                }
                shown += 1;
                let size = egui::vec2(PICK_THUMBNAIL, PICK_THUMBNAIL);
                let button = match &pick.thumbnail {
                    Some(thumbnail) => egui::Button::image_and_text(
                        egui::Image::new(thumbnail)
                            .fit_to_exact_size(size)
                            .corner_radius(3),
                        &pick.entry.name,
                    ),
                    None => egui::Button::new(theme::with_icon(icons::IMAGE, &pick.entry.name)),
                };
                if ui
                    .add(button.min_size(egui::vec2(220.0, PICK_THUMBNAIL + 4.0)))
                    .on_hover_text(&pick.entry.path)
                    .clicked()
                {
                    chosen = Some(pick.entry.clone());
                    ui.close();
                }
            }
            if shown == 0 {
                ui.label(egui::RichText::new(tr("Nothing matches.")).color(palette.text_weak));
            }
        });
    chosen
}

/// An asset of `kind` dragged from the Assets panel and let go over
/// `response`. While one is held over it, it's outlined.
fn dropped_asset(ui: &egui::Ui, response: &egui::Response, kind: AssetKind) -> Option<AssetEntry> {
    let held = response.dnd_hover_payload::<AssetPayload>()?;
    if held.0.kind != kind {
        return None;
    }
    let palette = theme::palette(ui.ctx());
    ui.painter().rect_stroke(
        response.rect.expand(2.0),
        4,
        egui::Stroke::new(1.5_f32, palette.accent),
        egui::StrokeKind::Outside,
    );
    response
        .dnd_release_payload::<AssetPayload>()
        .map(|payload| payload.0.clone())
}

/// "Covers the layers above where the height is … and the slope is …".
pub(super) fn rule_editor(
    ui: &mut egui::Ui,
    layer: InstanceId,
    instance: &axcenity_core::Instance,
    first: bool,
    actions: &mut Vec<TerrainAction>,
) {
    let palette = theme::palette(ui.ctx());
    let number = |name| {
        instance
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(0.0)
    };
    let mut enabled = instance.property("AutoEnabled").and_then(Value::as_bool) == Some(true);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(instance.name())
                .family(theme::medium_family())
                .color(palette.text_strong),
        );
        if first {
            ui.label(
                egui::RichText::new(tr("covers everything underneath"))
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak),
            );
            return;
        }
        if ui.checkbox(&mut enabled, tr("automatic")).changed() {
            actions.push(TerrainAction::SetLayer(
                layer,
                "AutoEnabled",
                Value::Bool(enabled),
            ));
        }
    });
    if first || !enabled {
        return;
    }
    let mut value = |ui: &mut egui::Ui,
                     name: &'static str,
                     speed: f64,
                     range: std::ops::RangeInclusive<f64>,
                     suffix: &str| {
        let mut current = number(name);
        if ui
            .add(
                egui::DragValue::new(&mut current)
                    .speed(speed)
                    .range(range)
                    .suffix(suffix),
            )
            .changed()
        {
            actions.push(TerrainAction::SetLayer(layer, name, Value::Number(current)));
        }
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("where the height is"));
        value(ui, "MinHeight", 0.5, -100000.0..=100000.0, "");
        ui.label(tr("to"));
        value(ui, "MaxHeight", 0.5, -100000.0..=100000.0, " units,");
        ui.label(tr("fading over"));
        value(ui, "HeightFade", 0.25, 0.0..=10000.0, " units");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("and the slope is"));
        value(ui, "MinSlope", 0.5, 0.0..=90.0, "°");
        ui.label(tr("to"));
        value(ui, "MaxSlope", 0.5, 0.0..=90.0, "°,");
        ui.label(tr("fading over"));
        value(ui, "SlopeFade", 0.25, 0.0..=90.0, "°");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("and the water is"));
        value(ui, "MinWaterDistance", 0.25, 0.0..=10000.0, "");
        ui.label(tr("to"));
        value(ui, "MaxWaterDistance", 0.25, 0.0..=10000.0, " units away,");
        ui.label(tr("fading over"));
        value(ui, "WaterDistanceFade", 0.25, 0.0..=10000.0, " units");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("covering"));
        value(ui, "RuleStrength", 0.01, 0.0..=1.0, "");
        ui.label(tr("with noise"));
        value(ui, "RuleNoise", 0.01, 0.0..=1.0, "");
        ui.label(tr("in patches"));
        value(ui, "NoiseScale", 0.5, 0.1..=10000.0, " units across");
    });
}

/// What the masks are set to, so a brush that does nothing explains why.
pub(super) fn masks_summary(ui: &mut egui::Ui, brush: &Brush) {
    let mut parts = Vec::new();
    if let Some((low, high)) = brush.height_limits {
        parts.push(tr_args(
            "heights {low}–{high} units",
            &[
                ("low", &format!("{:.0}", low)),
                ("high", &format!("{:.0}", high)),
            ],
        ));
    }
    if let Some((low, high)) = brush.slope_limits {
        parts.push(tr_args(
            "slopes {low}–{high}°",
            &[
                ("low", &format!("{:.0}", low)),
                ("high", &format!("{:.0}", high)),
            ],
        ));
    }
    if !parts.is_empty() {
        let palette = theme::palette(ui.ctx());
        ui.label(
            egui::RichText::new(theme::with_icon(
                icons::FUNNEL,
                &tr_args(
                    "Masked: only {parts}.",
                    &[("parts", &parts.join(tr(" and ")))],
                ),
            ))
            .size(theme::type_scale::SMALL)
            .color(palette.warning),
        );
    }
}

impl TerrainStudio {
    /// The terrain's layers, and the open one's material.
    pub(super) fn layers_section(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        painting: bool,
        actions: &mut Vec<TerrainAction>,
    ) {
        let world = cx.world;
        let palette = theme::palette(ui.ctx());
        let layers = axcenity_terrain::materials::layers(world, terrain);
        let all_layers: Vec<InstanceId> = world
            .get(terrain)
            .map(|t| t.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter(|&c| world.get(c).map(|i| i.class()) == Some(ClassName::TerrainLayer))
            .collect();
        if self.paint_layer >= layers.len() {
            self.paint_layer = 0;
        }
        if self.open_layer.is_some_and(|open| !layers.contains(&open)) {
            self.open_layer = None;
        }
        section(ui, tr("Layers"), |ui| {
            if layers.is_empty() {
                ui.label(
                    egui::RichText::new(tr(
                        "No layers: the ground is plain gray. Add one to give it a material.",
                    ))
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak),
                );
            }
            for (index, &layer) in layers.iter().enumerate() {
                let Some(instance) = world.get(layer) else {
                    continue;
                };
                let open = self.open_layer == Some(layer);
                let chosen = painting && self.paint_layer == index;
                let row = ui.horizontal(|ui| {
                    let color = instance
                        .property("Color")
                        .and_then(Value::as_color3)
                        .unwrap_or(Color3::new(0.5, 0.5, 0.5));
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(MAP_PICTURE, MAP_PICTURE), egui::Sense::hover());
                    let tint = egui::Color32::from_rgb(
                        (color.r * 255.0) as u8,
                        (color.g * 255.0) as u8,
                        (color.b * 255.0) as u8,
                    );
                    let color_map = instance
                        .property("ColorMap")
                        .and_then(Value::as_str)
                        .filter(|path| !path.is_empty());
                    // The color map, tinted as the terrain tints it, once its
                    // thumbnail is read; the color with an image icon until then.
                    if let Some(picture) = color_map.and_then(|path| cx.pictures.get(path)) {
                        egui::Image::new(picture)
                            .tint(tint)
                            .corner_radius(4)
                            .paint_at(ui, rect);
                    } else {
                        ui.painter().rect_filled(rect, 4, tint);
                    }
                    if color_map.is_some_and(|path| !cx.pictures.contains_key(path)) {
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            icons::IMAGE,
                            egui::FontId::proportional(crate::theme::size::ICON_TINY),
                            egui::Color32::from_white_alpha(200),
                        );
                    }
                    let name = format!("{}. {}", index + 1, instance.name());
                    let row = ui.selectable_label(chosen || open, name);
                    if row.clicked() {
                        if painting {
                            self.paint_layer = index;
                        }
                        self.open_layer = if open { None } else { Some(layer) };
                    }
                    row.context_menu(|ui| {
                        if ui.button(tr("Select in Explorer")).clicked() {
                            actions.push(TerrainAction::Select(layer));
                            ui.close();
                        }
                        if ui.button(tr("Move up")).clicked() {
                            actions.push(TerrainAction::MoveLayer(layer, true));
                            ui.close();
                        }
                        if ui.button(tr("Move down")).clicked() {
                            actions.push(TerrainAction::MoveLayer(layer, false));
                            ui.close();
                        }
                        if ui.button(tr("Delete")).clicked() {
                            actions.push(TerrainAction::RemoveLayer(layer));
                            ui.close();
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if painting {
                            let locked = &mut self.locked[index];
                            let (icon, tip) = if *locked {
                                (icons::LOCK, tr("Locked: painting doesn't take this layer away. Click to unlock."))
                            } else {
                                (icons::LOCK_OPEN, tr("Lock this layer, so painting doesn't take it away."))
                            };
                            if widgets::icon_button(ui, icon, tip, *locked).clicked() {
                                *locked = !*locked;
                            }
                        }
                        if instance.property("AutoEnabled").and_then(Value::as_bool) == Some(true) {
                            ui.label(egui::RichText::new(icons::MAGIC_WAND).color(palette.text_weak))
                                .on_hover_text(tr("Laid down by its rule"));
                        }
                    });
                });
                // A texture set dragged from the Assets panel fills the layer.
                if let Some(entry) = dropped_asset(ui, &row.response, AssetKind::TextureSet) {
                    actions.push(TerrainAction::UseTextureSet(layer, entry));
                }
                if open {
                    let search = &mut self.texture_search;
                    let card = ui.scope(|ui| {
                        card(ui, |ui| {
                            layer_editor(
                                ui,
                                layer,
                                instance,
                                cx.textures,
                                cx.pictures,
                                search,
                                actions,
                            )
                        })
                    });
                    if let Some(entry) = dropped_asset(ui, &card.response, AssetKind::TextureSet) {
                        actions.push(TerrainAction::UseTextureSet(layer, entry));
                    }
                }
            }
            if all_layers.len() > MAX_TERRAIN_LAYERS {
                ui.colored_label(
                    palette.warning,
                    tr_args(
                        "Only the first {count} layers are drawn.",
                        &[("count", &MAX_TERRAIN_LAYERS)],
                    ),
                );
            }
            responsive::toolbar(ui, |ui| {
                crate::widgets::menu_button(ui, Some(icons::PLUS), tr("Add layer"), |ui| {
                    for preset in presets::ALL {
                        if ui.button(preset.name).clicked() {
                            actions.push(TerrainAction::AddLayer(preset));
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.label(
                        egui::RichText::new(tr("A set for a landscape")).color(palette.text_weak),
                    );
                    for preset in Preset::ALL {
                        if preset == Preset::Custom {
                            continue;
                        }
                        if ui.button(preset.label()).clicked() {
                            actions.push(TerrainAction::AddLayerSet(preset));
                            ui.close();
                        }
                    }
                });
                if ui
                    .add(widgets::button(
                        Role::Ghost,
                        Some(icons::ERASER),
                        tr("Clear painted"),
                        &palette,
                    ))
                    .on_hover_text(tr(
                        "Takes away all painting, leaving the automatic rules. You can undo it.",
                    ))
                    .clicked()
                {
                    actions.push(TerrainAction::ClearPaint);
                }
            });
        });
    }

    pub(super) fn view_section(&mut self, ui: &mut egui::Ui) {
        section(ui, tr("View"), |ui| {
            widgets::segmented(
                ui,
                &mut self.view,
                &[
                    (TerrainView::Shaded, None, tr("Shaded")),
                    (TerrainView::Height, None, tr("Height")),
                    (TerrainView::Slope, None, tr("Slope")),
                ],
            );
            widgets::segmented(
                ui,
                &mut self.view,
                &[
                    (TerrainView::Weights, None, tr("Layers")),
                    (TerrainView::Grid, None, tr("Grid")),
                ],
            );
        });
    }

    /// Resolution and heightmaps, folded away.
    pub(super) fn data_section(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        egui::CollapsingHeader::new(theme::with_icon(icons::GEAR, tr("Terrain data")))
            .id_salt("terrain data")
            .default_open(false)
            .show(ui, |ui| {
                let current = world.terrain(terrain).map_or(0, |data| data.size().0);
                ui.horizontal_wrapped(|ui| {
                    field(ui, tr("Resolution"));
                    let mut samples = current;
                    egui::ComboBox::from_id_salt("terrain resample")
                        .selected_text(tr_args("{count} samples", &[("count", &samples)]))
                        .show_ui(ui, |ui| {
                            for option in RESOLUTIONS {
                                ui.selectable_value(&mut samples, option, tr_args("{count} samples", &[("count", &option)]));
                            }
                        });
                    if samples != current {
                        actions.push(TerrainAction::Resample(samples));
                    }
                });
                responsive::toolbar(ui, |ui| {
                    if ui
                        .button(theme::with_icon(icons::DOWNLOAD, tr("Import heightmap…")))
                        .on_hover_text(tr("A grayscale PNG (8 or 16-bit): black is the bottom of the height range, white the top."))
                        .clicked()
                    {
                        actions.push(TerrainAction::ImportHeightmap);
                    }
                    if ui
                        .button(theme::with_icon(icons::UPLOAD, tr("Export…")))
                        .on_hover_text(tr("Save the heights as a 16-bit grayscale PNG."))
                        .clicked()
                    {
                        actions.push(TerrainAction::ExportHeightmap);
                    }
                });
            });
    }
}
