//! World presets (procedural worlds PW3): a whole landscape setup in one
//! pick, the generator's settings with the layers, biomes, rules and water
//! that suit them. Six are built in, made here from the studio's own layer,
//! biome and rule presets; the project's own are `.axworld` files in its
//! `presets/` folder (`project::world_presets`, `docs/terrain.md`).

use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_project::WorldPreset;

use super::biomes::{ALPINE, BEACH, BiomePreset, DESERT_DUNES, LOWLAND_FOREST, MEADOW};
use super::grass::{GrassPreset, TUNDRA_GRASS};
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

impl TerrainStudio {
    /// The World Presets section of the Generate tool: picking one puts
    /// its landscape in the Landscape settings below and previews it (Apply
    /// then sets up its layers, biomes, rules and water in the same undo
    /// step), or its materials and rules alone go on the terrain as it is;
    /// and this terrain's setup can be saved as a preset. Picking one never
    /// waits for a button, and nothing set below is put back later: before
    /// 2026-12-29 "Generate with it" overwrote the Landscape settings each
    /// time it was pressed, so changes there seemed to spring back.
    pub(super) fn world_presets_section(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        actions: &mut Vec<TerrainAction>,
    ) {
        let presets = cx.world_presets;
        section(ui, tr("World Presets"), |ui| {
            if presets.is_empty() {
                return;
            }
            self.world_preset = self.world_preset.min(presets.len() - 1);
            let pending = self.pending_world.as_ref().map(|p| p.name.clone());
            responsive::form(ui, "world presets", |ui| {
                field(ui, tr("World"));
                let mut picked = None;
                egui::ComboBox::from_id_salt("world preset")
                    .selected_text(pending.as_deref().unwrap_or(tr("Pick a world…")))
                    .show_ui(ui, |ui| {
                        for (index, preset) in presets.iter().enumerate() {
                            let chosen = pending.as_deref() == Some(preset.name.as_str())
                                && index == self.world_preset;
                            if ui
                                .selectable_label(chosen, &preset.name)
                                .on_hover_text(tr(&preset.description))
                                .clicked()
                            {
                                picked = Some(index);
                            }
                        }
                    });
                if let Some(index) = picked {
                    self.world_preset = index;
                    actions.push(TerrainAction::GenerateWorldPreset(index));
                }
                ui.end_row();
            });
            let chosen = &presets[self.world_preset];
            match &pending {
                Some(name) => {
                    if !chosen.description.is_empty() {
                        hint(ui, tr(&chosen.description));
                    }
                    ui.horizontal_wrapped(|ui| {
                        hint(
                            ui,
                            &tr_args(
                                "Its landscape is in the settings below. Apply also puts in \
                                 {name}'s layers, biomes, plants and water.",
                                &[("name", name)],
                            ),
                        );
                        if ui
                            .small_button(tr("Only the landscape"))
                            .on_hover_text(tr(
                                "Apply keeps this terrain's own layers, biomes and plants",
                            ))
                            .clicked()
                        {
                            self.pending_world = None;
                        }
                    });
                }
                None => hint(
                    ui,
                    tr(
                        "A whole world in one pick: its landscape, ground layers, plants and water.",
                    ),
                ),
            }
            if ui
                .button(tr("Use only its materials and plants"))
                .on_hover_text(tr(
                    "Keeps this terrain's shape and replaces its layers, biomes and scatter \
                     rules (and water) with the world's, as one undo step",
                ))
                .clicked()
            {
                actions.push(TerrainAction::ApplyWorldPreset(self.world_preset));
            }
            ui.separator();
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
                        egui::Button::new(theme::with_icon(
                            icons::FLOPPY_DISK,
                            tr("Save as preset"),
                        )),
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
        });
    }
}
