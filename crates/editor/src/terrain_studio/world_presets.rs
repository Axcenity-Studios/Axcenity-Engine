//! World presets (procedural worlds PW3): a whole landscape setup in one
//! pick, the generator's settings with the layers, biomes, rules and water
//! that suit them. Six are built in, made here from the studio's own layer,
//! biome and rule presets; the project's own are `.axworld` files in its
//! `presets/` folder (`project::world_presets`, `docs/terrain.md`).

use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_project::WorldPreset;

use super::biomes::{ALPINE, BEACH, BiomePreset, DESERT_DUNES, LOWLAND_FOREST, MEADOW};
use super::grass::{GrassPreset, TUNDRA_GRASS};
use super::land_pictures;
use super::presets::{GRASS, GRAVEL, ROCK, Rule as LayerRule, SAND, SNOW};
use super::scatter::{CONIFERS, RulePreset, UNDERGROWTH};
use super::*;

/// The height range built-in presets are made on (their heights are scaled
/// to the terrain they're applied to).
const BUILT_IN_HEIGHT: f32 = 128.0;

/// A built-in world: its landscape and what's made on it.
struct BuiltInWorld {
    name: &'static str,
    description: &'static str,
    landscape: Preset,
    /// Its layers, bottom first; `None` for the landscape's own.
    layers: Option<Vec<LayerPreset>>,
    biomes: &'static [BiomePreset],
    rules: &'static [RulePreset],
    /// A GrassLayer over the whole terrain, growing on the layer named.
    grass: Option<(GrassPreset, &'static str)>,
    /// Water, as a share of the height range.
    water: Option<f32>,
    /// The Atmosphere's `FogDensity` (`WorldPreset::fog_density`).
    fog_density: Option<f64>,
}

/// The Desert Dunes biome over every dune, wet or dry, high or low, and
/// up its slip faces: a desert world is all one sand, with only the
/// biome's sparse tufts and pebbles on it (the engine shots of
/// 2026-12-24 showed a paler band where the steep faces fell back to the
/// landscape's own Dune Crest layer, and Paul wants no trees or bushes).
/// A biome's ground only takes the bottom layer's place, and a layer with
/// a rule still covers it, so the Desert world lays a plain sand under it
/// ([`DESERT_UNDER`]) rather than the landscape's slope layers.
const DUNE_SEA: BiomePreset = BiomePreset {
    low: 0.0,
    high: 1.0,
    max_slope: 90.0,
    moisture: (0.0, 1.0),
    ..DESERT_DUNES
};

const MOUNTAIN_FOREST: BiomePreset = BiomePreset {
    name: "Mountain Forest",
    rules: &[CONIFERS, UNDERGROWTH],
    ..LOWLAND_FOREST
};
const JUNGLE: BiomePreset = BiomePreset {
    name: "Jungle",
    low: 0.12,
    high: 0.7,
    moisture: (0.0, 1.0),
    ..LOWLAND_FOREST
};

/// The one layer under the Desert world's sand. The Desert Dunes
/// landscape's Dune Crest (above 22 degrees) and, until 2026-12-29, Rock
/// (above 34) covered the biome's sand wherever a brush or a road made it
/// steep: brown and grey blotches with noisy edges beside every cut
/// (Paul's dunes, 2026-12-29).
const DESERT_UNDER: LayerPreset = LayerPreset {
    rule: LayerRule::None,
    ripples: Some(super::presets::DUNE_RIPPLES),
    ..SAND
};

/// How thick the Desert world makes the Atmosphere's fog (`FogDensity`,
/// 1 by default): a third, so dunes a kilometre off still show their
/// sand's colour, not the sky's grey.
pub const DESERT_FOG_DENSITY: f64 = 0.3;

fn built_in_worlds() -> Vec<BuiltInWorld> {
    vec![
        BuiltInWorld {
            name: "Temperate Forest",
            description: tr_key("Rolling hills split between forest and meadow by moisture"),
            landscape: Preset::RollingHills,
            layers: None,
            biomes: &[LOWLAND_FOREST, MEADOW],
            rules: &[],
            grass: None,
            water: None,
            fog_density: None,
        },
        BuiltInWorld {
            name: "Alpine",
            description: tr_key(
                "A valley with forest low down, alpine turf above it, rock faces on the steep sides and snowy peaks",
            ),
            landscape: Preset::AlpineValley,
            layers: None,
            biomes: &[MOUNTAIN_FOREST, ALPINE],
            rules: &[super::scatter::CLIFF_ROCKS],
            grass: None,
            water: None,
            fog_density: None,
        },
        BuiltInWorld {
            name: "Desert",
            description: tr_key("Dunes with scrub here and there"),
            landscape: Preset::DesertDunes,
            layers: Some(vec![DESERT_UNDER]),
            biomes: &[DUNE_SEA],
            rules: &[],
            grass: None,
            water: None,
            // Dry, clear desert air: at the default the far dunes faded to
            // grey (the round 6 engine shots against Paul's target).
            fog_density: Some(DESERT_FOG_DENSITY),
        },
        BuiltInWorld {
            name: "Tropical Island",
            description: tr_key("An island in the sea: beaches round a jungle"),
            landscape: Preset::Island,
            layers: None,
            biomes: &[JUNGLE, BEACH],
            rules: &[],
            grass: None,
            water: Some(0.18),
            fog_density: None,
        },
        BuiltInWorld {
            name: "Tundra",
            description: tr_key("Cold, flat ground: moss, gravel, snow and tufts of grass"),
            landscape: Preset::Flatlands,
            layers: Some(vec![
                LayerPreset {
                    name: "Tundra Moss",
                    color: [0.44, 0.47, 0.36],
                    tint: [0.7, 0.72, 0.6],
                    ..GRASS
                },
                LayerPreset {
                    rule: LayerRule::Patches(0.5),
                    ..GRAVEL
                },
                LayerPreset {
                    rule: LayerRule::HeightAbove {
                        height: 0.3,
                        max_slope: 40.0,
                    },
                    ..SNOW
                },
                ROCK,
            ]),
            biomes: &[],
            rules: &[],
            grass: Some((TUNDRA_GRASS, "Tundra Moss")),
            water: None,
            fog_density: None,
        },
        BuiltInWorld {
            name: "Meadow",
            description: tr_key("Gentle hills of grass and flowers"),
            landscape: Preset::RollingHills,
            layers: None,
            biomes: &[MEADOW],
            rules: &[],
            grass: None,
            water: None,
            fog_density: None,
        },
    ]
}

/// Puts `layers`, then each of `biomes` (its ground layer made if no layer
/// has its name, its rules inside it), then `rules`, then the biomes' grass
/// and `grass` (a preset and the layer it grows on) into `terrain`, as a
/// preset makes them. Nothing here is an undo step.
pub(crate) fn fill(
    world: &mut World,
    terrain: InstanceId,
    height: f32,
    layers: &[LayerPreset],
    biomes: &[BiomePreset],
    rules: &[RulePreset],
    grass: Option<(GrassPreset, &str)>,
) {
    let add = |world: &mut World, class, name: &str, parent, properties: Vec<(&str, Value)>| {
        let id = world.create(class).expect("a preset class");
        for (property, value) in properties {
            let _ = world.set_property(id, property, value);
        }
        let name = crate::tree::unique_name(world, parent, name);
        let _ = world.set_name(id, name);
        let _ = world.set_parent(id, Some(parent));
        id
    };
    let rule_properties = |rule: &RulePreset, in_biome: bool| {
        rule.properties(height)
            .into_iter()
            .filter(|(name, _)| !(in_biome && *name == "MaxHeight"))
            .collect::<Vec<_>>()
    };
    for layer in layers.iter().take(MAX_TERRAIN_LAYERS) {
        add(
            world,
            ClassName::TerrainLayer,
            layer.name,
            terrain,
            layer.properties(height),
        );
    }
    for biome in biomes {
        let have = |world: &World, name: &str| {
            axcenity_terrain::materials::layers(world, terrain)
                .iter()
                .any(|&l| world.get(l).is_some_and(|l| l.name() == name))
        };
        let mut properties = biome.properties(height);
        // The terrain's layer of `layer`'s name, made if it has room.
        let layer_of = |world: &mut World, layer: &LayerPreset| {
            let count = axcenity_terrain::materials::layers(world, terrain).len();
            if !have(world, layer.name) && count >= MAX_TERRAIN_LAYERS {
                return None;
            }
            if !have(world, layer.name) {
                add(
                    world,
                    ClassName::TerrainLayer,
                    layer.name,
                    terrain,
                    layer.properties(height),
                );
            }
            Some(Value::String(layer.name.to_owned()))
        };
        let ground = biome.ground.and_then(|ground| layer_of(world, &ground));
        // Patches only on a ground of its own.
        let patches = biome
            .patches
            .filter(|_| ground.is_some())
            .and_then(|patches| layer_of(world, &patches.layer));
        if let Some(ground) = ground {
            properties.push(("GroundLayer", ground));
        }
        if let Some(patches) = patches {
            properties.push(("PatchLayer", patches));
        }
        let id = add(world, ClassName::Biome, biome.name, terrain, properties);
        for rule in biome.rules {
            add(
                world,
                ClassName::ScatterRule,
                rule.name,
                id,
                rule_properties(rule, true),
            );
        }
    }
    for rule in rules {
        add(
            world,
            ClassName::ScatterRule,
            rule.name,
            terrain,
            rule_properties(rule, false),
        );
    }
    let grass_on = |preset: &GrassPreset, ground: &str| {
        let mut properties = preset.properties();
        properties.push(("Layer", Value::String(ground.to_owned())));
        properties
    };
    for biome in biomes {
        if let (Some(grass), Some(ground)) = (&biome.grass, &biome.ground) {
            add(
                world,
                ClassName::GrassLayer,
                grass.name,
                terrain,
                grass_on(grass, ground.name),
            );
        }
    }
    if let Some((grass, ground)) = grass {
        add(
            world,
            ClassName::GrassLayer,
            grass.name,
            terrain,
            grass_on(&grass, ground),
        );
    }
}

/// The six built-in world presets.
pub fn built_in_world_presets() -> Vec<WorldPreset> {
    built_in_worlds()
        .into_iter()
        .map(|built| {
            let mut world = World::new();
            let terrain = world.create(ClassName::Terrain).expect("a Terrain");
            let _ = world.set_parent(terrain, Some(world.workspace()));
            let _ = world.set_property(
                terrain,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(512.0, BUILT_IN_HEIGHT, 512.0)),
            );
            let layers = built.layers.unwrap_or_else(|| layers_for(built.landscape));
            fill(
                &mut world,
                terrain,
                BUILT_IN_HEIGHT,
                &layers,
                built.biomes,
                built.rules,
                built.grass,
            );
            let mut preset = WorldPreset::capture(
                &world,
                terrain,
                built.name,
                built.description,
                built.landscape.settings(),
            )
            .expect("a built-in world captures");
            preset.water = built.water;
            preset.fog_density = built.fog_density;
            preset
        })
        .collect()
}

/// Points up the Land step's scrolling pictures: two rows, so the sliders
/// and Use this landscape still fit on a small laptop's screen.
const PICTURES_HEIGHT: f32 = 2.0 * (land_pictures::PICTURE.y + CAPTION) + 12.0;

/// Points under a picture for its name.
const CAPTION: f32 = 20.0;

impl TerrainStudio {
    /// The Land step's pictures: every landscape shape, then every world
    /// preset (a shape with its own ground, plants and water; the
    /// built-in ones, then the project's own), in one grid that scrolls.
    /// Picking one puts its settings in the sliders below and previews it,
    /// and nothing set below is put back later: before 2026-12-29 these
    /// were two lists, and "Generate with it" overwrote the sliders each
    /// time it was pressed, so changes there seemed to spring back.
    pub(super) fn landscape_pictures(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        actions: &mut Vec<TerrainAction>,
    ) {
        let pending = self.pending_world.as_ref().map(|p| p.name.clone());
        let shape_lit = match self.generator.preset {
            Preset::Custom => self.generator_base,
            preset => preset,
        };
        let presets = cx.world_presets;
        self.world_preset = self.world_preset.min(presets.len().saturating_sub(1));
        let mut picked_shape = None;
        let mut picked_world = None;
        let roomy = super::roomy(ui);
        let picture_size = if roomy {
            land_pictures::PICTURE
        } else {
            land_pictures::PICTURE * 0.8
        };
        let mut cards = |ui: &mut egui::Ui| {
            for shape in Preset::ALL.into_iter().filter(|p| *p != Preset::Custom) {
                let picture = self.land_pictures.of(ui.ctx(), &shape.settings());
                let lit = pending.is_none() && shape == shape_lit;
                if picture_card(ui, &picture, picture_size, tr(shape.label()), lit, None)
                    .on_hover_text(tr(shape.description()))
                    .clicked()
                {
                    picked_shape = Some(shape);
                }
            }
            for (index, preset) in presets.iter().enumerate() {
                let picture = self.land_pictures.of(ui.ctx(), &preset.generator);
                let lit =
                    pending.as_deref() == Some(preset.name.as_str()) && index == self.world_preset;
                let about = if preset.description.is_empty() {
                    tr("With its own ground, plants and water.").to_owned()
                } else {
                    format!(
                        "{}\n{}",
                        tr(&preset.description),
                        tr("With its own ground, plants and water.")
                    )
                };
                if picture_card(
                    ui,
                    &picture,
                    picture_size,
                    tr(&preset.name),
                    lit,
                    Some(icons::TREE),
                )
                .on_hover_text(about)
                .clicked()
                {
                    picked_world = Some(index);
                }
            }
        };
        // Where the panel is short they're one smaller row that scrolls
        // sideways, so the sliders show under them.
        if roomy {
            egui::ScrollArea::vertical()
                .id_salt("land pictures")
                .max_height(PICTURES_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| ui.horizontal_wrapped(|ui| cards(ui)));
        } else {
            egui::ScrollArea::horizontal()
                .id_salt("land pictures in a row")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| cards(ui));
                    // Room for the scroll bar under the names, so a click
                    // on a name picks it rather than grabbing the bar.
                    let bar = ui.spacing().scroll;
                    ui.add_space(bar.bar_width + bar.bar_inner_margin + bar.bar_outer_margin);
                });
        }
        if let Some(shape) = picked_shape {
            self.generator = GeneratorSettings {
                seed: self.generator.seed,
                ..shape.settings()
            };
            self.generator_base = shape;
            self.pending_world = None;
            self.changed_at = Some(cx.time);
        }
        if let Some(index) = picked_world {
            self.world_preset = index;
            actions.push(TerrainAction::GenerateWorldPreset(index));
        }
        if let Some(name) = &pending {
            ui.horizontal_wrapped(|ui| {
                hint(
                    ui,
                    &tr_args(
                        "Use this landscape also puts in {name}'s ground, plants and water.",
                        &[("name", name)],
                    ),
                );
                if ui
                    .small_button(tr("Only the landscape"))
                    .on_hover_text(tr("Keeps this terrain's own layers, biomes and plants"))
                    .clicked()
                {
                    self.pending_world = None;
                }
            });
        }
    }

    /// Under More settings: the picked world's materials and plants on the
    /// terrain as it is, and this terrain's setup saved as a world preset.
    pub(super) fn world_preset_tools(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<TerrainAction>,
    ) {
        if ui
            .button(tr("Use only the world's materials and plants"))
            .on_hover_text(tr(
                "Keeps this terrain's shape and replaces its layers, biomes and scatter \
                 rules (and water) with the picked world's, as one undo step",
            ))
            .clicked()
        {
            actions.push(TerrainAction::ApplyWorldPreset(self.world_preset));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.preset_name)
                    .hint_text(tr("Preset name"))
                    .desired_width(140.0),
            );
            let name = self.preset_name.trim().to_owned();
            if ui
                .add_enabled(
                    !name.is_empty(),
                    egui::Button::new(theme::with_icon(icons::FLOPPY_DISK, tr("Save as preset"))),
                )
                .on_hover_text(tr(
                    "Saves this terrain's layers, biomes, rules, water and landscape \
                     settings to the project's presets folder",
                ))
                .clicked()
            {
                actions.push(TerrainAction::SaveWorldPreset(name));
            }
        });
    }
}

/// A landscape's picture with its `name` under it, outlined when `lit`,
/// with a small `badge` icon in its corner (a world preset's tree).
fn picture_card(
    ui: &mut egui::Ui,
    picture: &egui::TextureHandle,
    picture_size: egui::Vec2,
    name: &str,
    lit: bool,
    badge: Option<&str>,
) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let size = picture_size + egui::vec2(0.0, CAPTION);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, ui.is_enabled(), lit, name)
    });
    let image = egui::Rect::from_min_size(rect.min, picture_size);
    let painter = ui.painter_at(rect.expand(2.0));
    painter.image(
        picture.id(),
        image,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    let (edge, weight) = if lit {
        (palette.accent, 2.0)
    } else if response.hovered() {
        (palette.text_weak, 1.0)
    } else {
        (palette.border, 1.0)
    };
    painter.rect_stroke(
        image,
        4.0,
        egui::Stroke::new(weight, edge),
        egui::StrokeKind::Outside,
    );
    if let Some(badge) = badge {
        let corner = egui::pos2(image.max.x - 11.0, image.min.y + 11.0);
        painter.circle_filled(corner, 9.0, palette.elevated.gamma_multiply(0.9));
        painter.text(
            corner,
            egui::Align2::CENTER_CENTER,
            badge,
            egui::FontId::proportional(theme::size::ICON_SMALL),
            palette.accent,
        );
    }
    let ink = if lit {
        palette.text_strong
    } else {
        palette.text
    };
    painter.text(
        egui::pos2(image.center().x, image.max.y + CAPTION / 2.0 + 1.0),
        egui::Align2::CENTER_CENTER,
        name,
        egui::FontId::proportional(theme::type_scale::SMALL),
        ink,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
