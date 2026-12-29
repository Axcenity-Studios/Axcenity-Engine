//! The Biomes section (procedural worlds PW2): the terrain's Biomes, areas
//! with their own ground layer and scatter rules, placed by height, slope
//! and moisture or painted by hand. Added from presets (with their ground
//! layer and rules), edited here or in Properties, painted with the Paint
//! tool on their ground layer (`docs/terrain.md`).

use super::grass::{
    ALPINE_GRASS, FOREST_GRASS, GrassPreset, MARSH_GRASS, WILDFLOWERS, WOODLAND_GRASS,
};
use super::presets::{LayerPreset, Rule as LayerRule, SAND, WetShore};
use super::scatter::{
    DECIDUOUS_FLOOR_SET, DUNE_SET, FOREST_SET, RulePreset, SWAMP_SET, TAIGA_FLOOR_SET,
};
use super::*;
use axcenity_core::water::presets::WaterPreset;
use axcenity_locale::{tr, tr_args};
use axcenity_terrain::pools::Pools;

/// A Biome to start from. Heights are fractions of the terrain's height
/// range, so they suit any size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomePreset {
    pub name: &'static str,
    /// Its ground layer, made if the terrain has no layer of that name.
    pub ground: Option<LayerPreset>,
    /// From and to this fraction of the height range (1 or more: no top).
    pub low: f64,
    pub high: f64,
    pub max_slope: f64,
    /// From and to this moisture (0 dry, 1 wet).
    pub moisture: (f64, f64),
    /// The ScatterRules made inside it.
    pub rules: &'static [RulePreset],
    /// A GrassLayer made in the terrain growing on its ground layer (grass
    /// is drawn on the graphics card, never placed by a rule).
    pub grass: Option<GrassPreset>,
    /// Shallow pools dug into its ground and filled with painted water
    /// when it's added (the Swamp), if any.
    /// (a reference, as a water look would make every biome action large).
    pub pools: Option<&'static BiomePools>,
    /// A forest under whose canopy the air should read clear: adding it
    /// starts the world's Atmosphere fog [`FOREST_FOG_START`] units out,
    /// if its `FogStart` is still the default 0.
    pub clear_air: bool,
    /// How hazy its air is: adding it sets the world's Atmosphere `Haze`
    /// to this if that's still the default 0 (a swamp's damp air; Paul's
    /// target, 2026-12-24). 0 leaves it.
    pub haze: f64,
    /// A second ground laid in patches through its own (moss through a
    /// taiga's needles), made like its ground if the terrain has no layer
    /// of that name and room for one (a reference, as `pools` is).
    pub patches: Option<&'static BiomePatches>,
}

/// A biome's patch layer: `layer` over about `amount` (0 to 1) of its
/// ground, in patches about `scale` units across (the Biome's
/// `PatchLayer`, `PatchAmount` and `PatchScale`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomePatches {
    pub layer: LayerPreset,
    pub amount: f64,
    pub scale: f64,
}

/// A swamp's Atmosphere `Haze`: damp air that softens the far banks (the
/// round 7 shots beside Paul's target: clear blue air where his is misty).
/// Light: at 1 the round 9 shots were grey and foggy even close up, where
/// the target's air is clear enough for the water to mirror the reeds.
pub const SWAMP_HAZE: f64 = 0.3;

/// Where a forest biome starts the Atmosphere's fog, in units (about
/// 20 m): looking toward the sun under a dark canopy, fog from the camera
/// on scatters enough sunlight to grey out the mid-ground trunks and moss
/// (Paul's notes on the engine shots, 2026-12-24), so only the far trees
/// haze.
pub const FOREST_FOG_START: f64 = 60.0;

/// A biome's pools and how their water looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomePools {
    pub pools: Pools,
    /// The terrain's water look, set with the pools when the terrain has
    /// no water yet (a terrain's flood and painted water share one look).
    pub look: WaterPreset,
}

/// A swamp's water: still, dark with peat, and clear only a little way
/// down, so the mud and the reeds' feet show near the bank and the middle
/// holds the sky (Paul's target image, 2026-12-24).
pub const SWAMP_WATER: WaterPreset = WaterPreset {
    name: "Swamp",
    about: "Still, peat-dark water",
    color: [0.05, 0.055, 0.025],
    clarity: 1.5,
    // Calmer than a pond's: still ripples read as a breeze on it in the
    // round 8 shots (Paul likes calm water).
    wave_height: 0.004,
    wave_length: 5.0,
    wave_speed: 0.2,
    wave_variation: 0.4,
    current: 0.0,
    swell_height: 0.0,
    swell_length: 160.0,
    swell_turn: 0.0,
    // Peat silt held in it, browning what's under it with depth, and a
    // few rings from insects and bubbles on its still top. Lightly: at 0.3
    // the pools were one even brown, the floor gone at the edge (the
    // round 10 shots).
    turbidity: 0.1,
    turbidity_color: [0.3, 0.26, 0.15],
    depth_tint: 0.85,
    disturbance: 0.2,
};

impl BiomePreset {
    /// The Biome properties for this preset on a terrain `height` units
    /// tall (not its GroundLayer, which the app sets to the layer it uses).
    pub fn properties(&self, height: f32) -> Vec<(&'static str, Value)> {
        let height = f64::from(height);
        let mut values = vec![
            ("MinHeight", Value::Number((self.low * height).round())),
            (
                "HeightFade",
                Value::Number((height * 0.06).max(4.0).round()),
            ),
            ("MaxSlope", Value::Number(self.max_slope)),
            ("SlopeFade", Value::Number(8.0)),
            ("MinMoisture", Value::Number(self.moisture.0)),
            ("MaxMoisture", Value::Number(self.moisture.1)),
        ];
        if self.high < 1.0 {
            values.push(("MaxHeight", Value::Number((self.high * height).round())));
        }
        if let Some(patches) = self.patches {
            // Its PatchLayer is set by whoever makes the layer, as its
            // GroundLayer is.
            values.push(("PatchAmount", Value::Number(patches.amount)));
            values.push(("PatchScale", Value::Number(patches.scale)));
        }
        values
    }
}

/// A biome's ground: the built-in `textures` tinted by `tint`, or `color`
/// without them.
const fn ground(
    name: &'static str,
    color: [f32; 3],
    roughness: f64,
    textures: &'static str,
    tint: [f32; 3],
) -> LayerPreset {
    LayerPreset {
        name,
        color,
        roughness,
        tile: 6.0,
        triplanar: false,
        rule: LayerRule::None,
        textures: Some(textures),
        shore: None,
        tint,
        ripples: None,
    }
}

/// Moss over a forest's or a swamp's ground, laid in patches through it
/// (`BiomePatches`): Forest Ground 01 graded to a muted olive.
pub const FOREST_MOSS: LayerPreset = ground(
    "Forest Moss",
    [0.29, 0.32, 0.17],
    0.95,
    "forest_moss",
    [0.95, 0.95, 0.9],
);

/// The taiga's moss through its needles.
pub const TAIGA_MOSS_PATCHES: BiomePatches = BiomePatches {
    layer: FOREST_MOSS,
    amount: 0.3,
    // Wide enough to read on a terrain sampled 2 units apart: at 6 the
    // round 10 shots blurred them away.
    scale: 12.0,
};

pub const LOWLAND_FOREST: BiomePreset = BiomePreset {
    name: "Lowland Forest",
    ground: Some(ground(
        "Forest Floor",
        [0.27, 0.33, 0.17],
        0.95,
        "dirt",
        [0.82, 0.8, 0.7],
    )),
    low: 0.1,
    high: 0.55,
    max_slope: 40.0,
    moisture: (0.45, 1.0),
    rules: &FOREST_SET,
    grass: Some(FOREST_GRASS),
    pools: None,
    clear_air: false,
    haze: 0.0,
    patches: None,
};
/// Paul's reference sheet's deciduous forest floor (2026-12-23): oak,
/// maple and birch over a floor of brown leaf litter, with drifts of
/// fallen leaves, moss, ferns, wood sorrel, seedlings, sticks and stones,
/// and only a few tufts of grass.
pub const DECIDUOUS_FOREST: BiomePreset = BiomePreset {
    name: "Deciduous Forest",
    ground: Some(ground(
        "Leaf Litter",
        [0.36, 0.26, 0.17],
        0.9,
        "leaf_litter",
        // Darker and less red than the scan: damp soil between the leaves,
        // so the drifts' fallen leaves read lighter than the ground.
        [0.8, 0.76, 0.72],
    )),
    low: 0.1,
    high: 0.55,
    max_slope: 40.0,
    moisture: (0.4, 1.0),
    rules: &DECIDUOUS_FLOOR_SET,
    grass: Some(WOODLAND_GRASS),
    pools: None,
    clear_air: true,
    haze: 0.0,
    patches: None,
};
/// A northern conifer forest (Paul's biome sheets, 2026-12-23): a floor of
/// fallen needles under pines and spruces, with bilberry, moss, cones and
/// young spruces.
pub const TAIGA_FOREST: BiomePreset = BiomePreset {
    name: "Taiga Forest",
    ground: Some(ground(
        "Needle Litter",
        [0.45, 0.3, 0.19],
        0.9,
        "needle_litter",
        // Neutral: warmer, the floor between the trees read as pale
        // salmon soil in the round 10 shots.
        [0.88, 0.88, 0.88],
    )),
    low: 0.2,
    high: 0.75,
    max_slope: 40.0,
    moisture: (0.3, 1.0),
    rules: &TAIGA_FLOOR_SET,
    // No grass: a pine floor is needles and moss (Paul's notes,
    // 2026-12-24: grass made it read as a meadow).
    grass: None,
    pools: None,
    clear_air: true,
    haze: 0.0,
    // Moss through the needles, patches some 4 m across over nearly a
    // third of the floor, so it reads green and brown from afar as well as close,
    // where the moss plants thin out (Paul's target, 2026-12-24).
    patches: Some(&TAIGA_MOSS_PATCHES),
};
/// The Swamp's open water: over half of it, in wide pools some 8 m
/// across that run into each other, 35 cm deep at their middles (Paul's
/// notes, 2026-12-24: open water that catches the sky between the reeds,
/// then wide, joined-up pools rather than small, separate ones; more of
/// it after the round 7 shots, where the banks read as a lawn with thin
/// water in it).
pub const SWAMP_POOLS: BiomePools = BiomePools {
    pools: Pools {
        share: 0.58,
        depth: 1.0,
        size: 22.0,
        channels: 1.0,
        seed: 163,
    },
    look: SWAMP_WATER,
};
/// The Swamp Mud's wet band round its pools: 1.5 units (half a metre) up
/// the banks, a pale silty tint under the water.
const SWAMP_SHORE: WetShore = WetShore {
    wetness: 1.5,
    submerged: [0.75, 0.7, 0.6],
};
/// Low, wet, flat ground: dark mud with shallow pools of its own, reeds
/// and cattails standing in them, duckweed floating on them, sedges on
/// the banks, a few willows and dead trees.
pub const SWAMP: BiomePreset = BiomePreset {
    name: "Swamp",
    ground: Some(LayerPreset {
        // Soaked and shiny toward its pools, silty under them.
        shore: Some(SWAMP_SHORE),
        ..ground(
            "Swamp Mud",
            [0.3, 0.25, 0.18],
            // Wet, a little shinier than its map: at 0.42 the sun glinted
            // off every grain, and the bank read as pale gravel (the engine
            // shots, 2026-12-24).
            0.62,
            "swamp_mud",
            [0.95, 0.95, 0.9],
        )
    }),
    low: 0.0,
    high: 0.25,
    max_slope: 15.0,
    moisture: (0.6, 1.0),
    rules: &SWAMP_SET,
    grass: Some(MARSH_GRASS),
    pools: Some(&SWAMP_POOLS),
    clear_air: false,
    haze: SWAMP_HAZE,
    // No moss ground: on the banks it read as a flat green lawn (the round
    // 10 shots).
    patches: None,
};
/// Dry, sandy ground: warm sand with sparse dry grass and stones.
pub const DESERT_DUNES: BiomePreset = BiomePreset {
    name: "Desert Dunes",
    ground: Some(LayerPreset {
        // Sand 02's plain grain (graded to a desert's pale tan) on its own
        // 6-unit tile: the wind ripples are drawn over it, square to the
        // landscape generator's dunes.
        ripples: Some(super::presets::DUNE_RIPPLES),
        ..ground(
            "Dune Sand",
            [0.8, 0.66, 0.44],
            0.95,
            "dune_sand",
            [1.0, 0.97, 0.92],
        )
    }),
    low: 0.05,
    high: 0.8,
    max_slope: 35.0,
    moisture: (0.0, 0.35),
    rules: &DUNE_SET,
    grass: None,
    pools: None,
    clear_air: false,
    haze: 0.0,
    patches: None,
};
pub const MEADOW: BiomePreset = BiomePreset {
    name: "Meadow",
    ground: Some(ground(
        "Meadow Grass",
        [0.45, 0.6, 0.26],
        0.95,
        "grass",
        [0.7, 0.86, 0.58],
    )),
    low: 0.1,
    high: 0.55,
    max_slope: 30.0,
    moisture: (0.0, 0.55),
    rules: &[],
    grass: Some(WILDFLOWERS),
    pools: None,
    clear_air: false,
    haze: 0.0,
    patches: None,
};
pub const ALPINE: BiomePreset = BiomePreset {
    name: "Alpine",
    ground: Some(ground(
        "Alpine Turf",
        [0.42, 0.47, 0.33],
        0.9,
        "grass",
        [0.66, 0.74, 0.58],
    )),
    low: 0.55,
    high: 0.8,
    max_slope: 40.0,
    moisture: (0.0, 1.0),
    rules: &[],
    grass: Some(ALPINE_GRASS),
    pools: None,
    clear_air: false,
    haze: 0.0,
    patches: None,
};
pub const BEACH: BiomePreset = BiomePreset {
    name: "Beach",
    ground: Some(LayerPreset {
        rule: LayerRule::None,
        ..SAND
    }),
    low: 0.0,
    high: 0.1,
    max_slope: 25.0,
    moisture: (0.0, 1.0),
    rules: &[],
    grass: None,
    pools: None,
    clear_air: false,
    haze: 0.0,
    patches: None,
};
/// Covers nothing by itself until its settings are changed or its ground
/// is painted; no rules yet.
pub const EMPTY_BIOME: BiomePreset = BiomePreset {
    name: "Biome",
    ground: None,
    low: 0.0,
    high: 1.0,
    max_slope: 90.0,
    moisture: (0.0, 1.0),
    rules: &[],
    grass: None,
    pools: None,
    clear_air: false,
    haze: 0.0,
    patches: None,
};

/// The biomes the Add menu offers.
pub const BIOME_PRESETS: [BiomePreset; 9] = [
    DECIDUOUS_FOREST,
    TAIGA_FOREST,
    SWAMP,
    DESERT_DUNES,
    LOWLAND_FOREST,
    MEADOW,
    ALPINE,
    BEACH,
    EMPTY_BIOME,
];

/// The Biome children of `terrain`, in order (switched off ones too).
pub fn biomes(world: &World, terrain: InstanceId) -> Vec<InstanceId> {
    world
        .get(terrain)
        .map(|t| t.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| world.get(c).map(|i| i.class()) == Some(ClassName::Biome))
        .collect()
}

/// The Biome a selected Biome or rule is, or is in.
pub fn biome_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    match instance.class() {
        ClassName::Biome => Some(id),
        ClassName::ScatterRule => instance
            .parent()
            .filter(|&p| world.get(p).map(|i| i.class()) == Some(ClassName::Biome)),
        _ => None,
    }
}

/// "Forest Floor · 12 to 70 units · 3 rules"
fn biome_summary(world: &World, biome: InstanceId) -> String {
    let Some(instance) = world.get(biome) else {
        return String::new();
    };
    let number = |name: &str| instance.property(name).and_then(Value::as_number);
    let ground = instance
        .property("GroundLayer")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut parts = vec![if ground.is_empty() {
        tr("No ground layer").to_owned()
    } else {
        ground.to_owned()
    }];
    if instance.property("AutoEnabled").and_then(Value::as_bool) == Some(false) {
        parts.push(tr("only where painted").to_owned());
    } else {
        let low = number("MinHeight").unwrap_or(0.0);
        let high = number("MaxHeight").unwrap_or(10000.0);
        parts.push(if high >= 10000.0 && low <= 0.0 {
            tr("any height").to_owned()
        } else if high >= 10000.0 {
            tr_args("above {low} units", &[("low", &format!("{:.0}", low))])
        } else {
            tr_args(
                "{low} to {high} units",
                &[
                    ("low", &format!("{:.0}", low)),
                    ("high", &format!("{:.0}", high)),
                ],
            )
        });
    }
    let rules = instance
        .children()
        .iter()
        .filter(|&&c| world.get(c).map(|i| i.class()) == Some(ClassName::ScatterRule))
        .count();
    parts.push(match rules {
        0 => tr("no rules").to_owned(),
        1 => tr("1 rule").to_owned(),
        n => tr_args("{n} rules", &[("n", &n)]),
    });
    parts.join(" · ")
}

impl TerrainStudio {
    /// The terrain's biomes: each switched on or off, picked to edit,
    /// moved or deleted; the selected one's main settings and Paint; Add.
    pub(super) fn biomes_section(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        actions: &mut Vec<TerrainAction>,
    ) {
        let world = cx.world;
        let palette = theme::palette(ui.ctx());
        let list = biomes(world, terrain);
        let open = cx.selected.and_then(|id| biome_of(world, id));
        sub_section(
            ui,
            tr("Biomes"),
            tr(
                "Areas such as forest low down and turf higher up, each with its own ground and plants.",
            ),
            |ui| {
                for &biome in &list {
                    let Some(instance) = world.get(biome) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        let mut on =
                            instance.property("Enabled").and_then(Value::as_bool) == Some(true);
                        if crate::widgets::toggle(ui, &mut on)
                            .on_hover_text(tr("Switch this biome on or off"))
                            .changed()
                        {
                            actions.push(TerrainAction::SetLayer(
                                biome,
                                "Enabled",
                                Value::Bool(on),
                            ));
                        }
                        let row = ui
                            .selectable_label(open == Some(biome), instance.name())
                            .on_hover_text(tr(
                                "Select it to change it, paint it, or add rules to it",
                            ));
                        if row.clicked() {
                            actions.push(TerrainAction::Select(biome));
                        }
                        row.context_menu(|ui| {
                            if ui.button(tr("Move up")).clicked() {
                                actions.push(TerrainAction::MoveLayer(biome, true));
                                ui.close();
                            }
                            if ui.button(tr("Move down")).clicked() {
                                actions.push(TerrainAction::MoveLayer(biome, false));
                                ui.close();
                            }
                            if ui.button(tr("Delete")).clicked() {
                                actions.push(TerrainAction::RemoveLayer(biome));
                                ui.close();
                            }
                        });
                    });
                    ui.label(
                        egui::RichText::new(biome_summary(world, biome))
                            .size(theme::type_scale::SMALL)
                            .color(palette.text_weak),
                    );
                    if open == Some(biome) {
                        card(ui, |ui| {
                            self.biome_settings(ui, world, terrain, biome, instance, actions)
                        });
                    }
                }
                if list.len() > 1 {
                    hint(
                        ui,
                        tr("Where biomes overlap, the lower one in the list wins."),
                    );
                }
                crate::widgets::menu_button(ui, Some(icons::PLUS), tr("Add biome"), |ui| {
                    for preset in BIOME_PRESETS {
                        let tip = match preset.ground {
                            Some(ground) if !preset.rules.is_empty() => {
                                let rules: Vec<&str> =
                                    preset.rules.iter().map(|r| r.name).collect();
                                tr_args(
                                    "{ground} ground, with {rules}",
                                    &[("ground", &ground.name), ("rules", &(rules.join(", ")))],
                                )
                            }
                            Some(ground) => tr_args("{ground} ground", &[("ground", &ground.name)]),
                            None => tr("Set it up yourself").to_owned(),
                        };
                        if ui.button(preset.name).on_hover_text(tip).clicked() {
                            actions.push(TerrainAction::AddBiome(preset));
                            ui.close();
                        }
                    }
                });
            },
        );
    }

    /// The selected biome's main settings (the rest are in Properties), and
    /// Paint, which picks the Paint tool on its ground layer.
    fn biome_settings(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        terrain: InstanceId,
        biome: InstanceId,
        instance: &axcenity_core::Instance,
        actions: &mut Vec<TerrainAction>,
    ) {
        let number = |name: &str, otherwise: f64| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .unwrap_or(otherwise)
        };
        let mut set = |name: &'static str, value: Value| {
            actions.push(TerrainAction::SetLayer(biome, name, value));
        };
        let top = world
            .get(terrain)
            .and_then(|t| t.property("Size"))
            .and_then(Value::as_vector3)
            .map_or(128.0, |size| f64::from(size.y));
        let layers: Vec<String> = axcenity_terrain::materials::layers(world, terrain)
            .into_iter()
            .filter_map(|layer| world.get(layer).map(|i| i.name().to_owned()))
            .collect();
        let ground = instance
            .property("GroundLayer")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        responsive::form(ui, ("biome", biome), |ui| {
            if let Some(start) = field_property(ui, tr("Ground"), instance, "GroundLayer") {
                set("GroundLayer", start);
            }
            egui::ComboBox::from_id_salt(("biome ground", biome))
                .selected_text(if ground.is_empty() {
                    tr("None")
                } else {
                    ground.as_str()
                })
                .show_ui(ui, |ui| {
                    if ui.selectable_label(ground.is_empty(), tr("None")).clicked() {
                        set("GroundLayer", Value::String(String::new()));
                    }
                    for name in &layers {
                        if ui.selectable_label(*name == ground, name).clicked() {
                            set("GroundLayer", Value::String(name.clone()));
                        }
                    }
                })
                .response
                .on_hover_text(tr(
                    "The material layer under this biome. Painting it paints the biome.",
                ));
            ui.end_row();
            let auto = instance.property("AutoEnabled").and_then(Value::as_bool) != Some(false);
            if let Some(start) = field_property(ui, tr("Placed"), instance, "AutoEnabled") {
                set("AutoEnabled", start);
            }
            let mut painted_only = !auto;
            if ui
                .checkbox(&mut painted_only, tr("Only where painted"))
                .on_hover_text(tr(
                    "Off: it covers ground by itself where the settings below hold, as well as \
                     where you paint it",
                ))
                .changed()
            {
                set("AutoEnabled", Value::Bool(!painted_only));
            }
            ui.end_row();
            if auto {
                for (property, start) in
                    field_properties(ui, tr("Heights"), instance, &["MinHeight", "MaxHeight"])
                {
                    set(property, start);
                }
                ui.horizontal(|ui| {
                    let mut low = number("MinHeight", 0.0);
                    let mut high = number("MaxHeight", 10000.0).min(top);
                    if ui
                        .add(
                            egui::DragValue::new(&mut low)
                                .range(0.0..=top)
                                .speed(0.5)
                                .max_decimals(1),
                        )
                        .on_hover_text(tr("Units above the terrain's bottom where it starts"))
                        .changed()
                    {
                        set("MinHeight", Value::Number(low));
                    }
                    ui.label(tr("to"));
                    if ui
                        .add(
                            egui::DragValue::new(&mut high)
                                .range(0.0..=top)
                                .speed(0.5)
                                .max_decimals(1),
                        )
                        .on_hover_text(tr("Where it ends (the top of the terrain: no end)"))
                        .changed()
                    {
                        let high = if high >= top { 10000.0 } else { high };
                        set("MaxHeight", Value::Number(high));
                    }
                });
                ui.end_row();
                if let Some(start) = field_property(ui, tr("Max slope"), instance, "MaxSlope") {
                    set("MaxSlope", start);
                }
                let mut slope = number("MaxSlope", 90.0);
                if numeric::slider(ui, "slope", &mut slope, 0.0..=90.0, "°")
                    .on_hover_text(tr("It doesn't cover ground steeper than this"))
                    .changed()
                {
                    set("MaxSlope", Value::Number(slope));
                }
                ui.end_row();
                for (name, label, otherwise, tip) in [
                    (
                        "MinMoisture",
                        "Driest",
                        0.0,
                        tr("0 is the driest ground: raise it to keep this biome to wetter places"),
                    ),
                    (
                        "MaxMoisture",
                        "Wettest",
                        1.0,
                        tr("1 is the wettest ground: lower it to keep this biome to drier places"),
                    ),
                    (
                        "EdgeNoise",
                        "Ragged edges",
                        0.3,
                        tr("0 gives smooth edges; 1 breaks them up the most"),
                    ),
                ] {
                    if let Some(start) = field_property(ui, label, instance, name) {
                        set(name, start);
                    }
                    let mut value = number(name, otherwise);
                    if numeric::slider(ui, name, &mut value, 0.0..=1.0, "")
                        .on_hover_text(tip)
                        .changed()
                    {
                        set(name, Value::Number(value));
                    }
                    ui.end_row();
                }
                let patch = instance
                    .property("PatchLayer")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                for (property, start) in
                    field_properties(ui, tr("Patches"), instance, &["PatchLayer"])
                {
                    set(property, start);
                }
                egui::ComboBox::from_id_salt(("biome patches", biome))
                    .selected_text(if patch.is_empty() {
                        tr("None")
                    } else {
                        patch.as_str()
                    })
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(patch.is_empty(), tr("None")).clicked() {
                            set("PatchLayer", Value::String(String::new()));
                        }
                        for name in layers.iter().filter(|name| **name != ground) {
                            if ui.selectable_label(*name == patch, name).clicked() {
                                set("PatchLayer", Value::String(name.clone()));
                                // A first pick shows at once.
                                if number("PatchAmount", 0.0) <= 0.0 {
                                    set("PatchAmount", Value::Number(0.2));
                                }
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr(
                        "A second layer laid in patches through this biome's ground, such as moss \
                         or bare soil through needles",
                    ));
                ui.end_row();
                if !patch.is_empty() {
                    if let Some(start) =
                        field_property(ui, tr("Patch cover"), instance, "PatchAmount")
                    {
                        set("PatchAmount", start);
                    }
                    let mut amount = number("PatchAmount", 0.0);
                    if numeric::slider(ui, "PatchAmount", &mut amount, 0.0..=1.0, "")
                        .on_hover_text(tr("How much of the biome's ground the patches cover"))
                        .changed()
                    {
                        set("PatchAmount", Value::Number(amount));
                    }
                    ui.end_row();
                    if let Some(start) =
                        field_property(ui, tr("Patch size"), instance, "PatchScale")
                    {
                        set("PatchScale", start);
                    }
                    let mut scale = number("PatchScale", 10.0);
                    if ui
                        .add(
                            egui::DragValue::new(&mut scale)
                                .range(0.5..=200.0)
                                .speed(0.2)
                                .max_decimals(1),
                        )
                        .on_hover_text(tr("Units across one patch"))
                        .changed()
                    {
                        set("PatchScale", Value::Number(scale));
                    }
                    ui.end_row();
                }
            }
        });
        let paint_layer = layers.iter().position(|name| *name == ground);
        let painting =
            self.tool == Some(TerrainTool::Paint) && paint_layer == Some(self.paint_layer);
        if ui
            .add_enabled(
                paint_layer.is_some(),
                egui::Button::new(theme::with_icon(icons::PAINT_BRUSH, tr("Paint this biome")))
                    .selected(painting),
            )
            .on_hover_text(if paint_layer.is_some() {
                tr(
                    "Paint its ground layer to spread the biome there; Shift erases back to the \
                 automatic biomes",
                )
            } else {
                tr("Pick a ground layer first")
            })
            .on_disabled_hover_text(tr("Pick a ground layer first"))
            .clicked()
            && let Some(layer) = paint_layer
        {
            self.pick(Some(TerrainTool::Paint));
            self.paint_layer = layer;
        }
    }
}
