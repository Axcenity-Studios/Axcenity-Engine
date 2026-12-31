//! Built-in terrain layers (grass, rock, snow…) and the set each landscape
//! preset starts with, so a beginner's first terrain already looks like
//! ground: grass on the flats, rock on the slopes, snow on the peaks.
//!
//! A layer preset is values for a TerrainLayer's properties and, for the
//! built-in grounds, the engine's own CC0 ground textures
//! (`assets/terrain/textures/README.md`), which the editor writes into the
//! project's `assets/terrain/textures/` the first time a layer uses them.
//! Other textures can be put in afterwards (Import texture set…).

use axcenity_core::{Color3, TextureChannel, Value};
use axcenity_terrain::generate::Preset;

/// Where a preset layer lays itself down. Heights are fractions of the
/// terrain's height range, so they suit any size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// Painted only (or underneath everything, as the first layer).
    None,
    /// On slopes steeper than this many degrees.
    SlopeAbove(f64),
    /// On flat-ish ground (below this slope) under this height.
    GentleBelow { slope: f64, height: f64 },
    /// Above this height, on slopes gentler than `max_slope`.
    HeightAbove { height: f64, max_slope: f64 },
    /// Below this height.
    HeightBelow(f64),
    /// Patches everywhere, broken up by noise.
    Patches(f64),
    /// On slopes steeper than `slope` degrees, kept `from_water` units
    /// back from the terrain's water (so grass reaches down to a bank).
    SlopeAway { slope: f64, from_water: f64 },
    /// Like `SlopeAway`, but where it starts it mixes with the ground
    /// under it in tufts and patches a metre or so across
    /// ([`WORN_PATCH`]) over a wider fade ([`WORN_FADE`]): bare earth
    /// where grass gives way on a slope.
    WornSlope { slope: f64, from_water: f64 },
    /// Within about `within` units of the terrain's water, its edge
    /// ragged with noise: a lake's or a river's bank.
    Bank { within: f64 },
}

/// A layer's wet shore: the TerrainLayer's `ShoreWetness` and
/// `SubmergedColor` (`docs/terrain.md`, wet shores).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WetShore {
    /// Units above the water the ground stays wet.
    pub wetness: f64,
    /// Tints the ground under the water.
    pub submerged: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerPreset {
    pub name: &'static str,
    pub color: [f32; 3],
    pub roughness: f64,
    /// Units per copy of the textures.
    pub tile: f64,
    pub triplanar: bool,
    pub rule: Rule,
    /// The built-in ground textures it's drawn with (`grass`, `rock`…, as
    /// in [`GROUND_TEXTURES`]), or `None` for plain `color`.
    pub textures: Option<&'static str>,
    /// How it stays wet near the terrain's water, or `None` for dry.
    pub shore: Option<WetShore>,
    /// Multiplies the textures' colour (`color` is the layer's colour
    /// without them).
    pub tint: [f32; 3],
    /// Wind ripples drawn over it (sand, snow), or `None` for none.
    pub ripples: Option<RippleLook>,
}

/// A layer preset's wind ripples: its `Ripple…` properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleLook {
    pub strength: f64,
    /// Units from crest to crest.
    pub scale: f64,
    /// The degrees the wind blew toward (0 +X, 90 +Z).
    pub direction: f64,
    pub breakup: f64,
}

/// The way the landscape generator's dunes face by default
/// (`GeneratorSettings::dune_direction`): sand's ripples lie square to them.
pub const DUNE_WIND: f64 = 30.0;

/// Dry dune sand's ripples: shallow, about 14 cm apart, broken up.
pub const DUNE_RIPPLES: RippleLook = RippleLook {
    strength: 0.5,
    scale: 0.4,
    direction: DUNE_WIND,
    breakup: 0.6,
};

/// Where the built-in ground textures go in a project.
pub const GROUND_TEXTURES_FOLDER: &str = "assets/terrain/textures";

/// The built-in ground textures, by name: each has `<name>_color.jpg`,
/// `<name>_normal.jpg` and `<name>_height_rough_ao.jpg` (height in red,
/// roughness in green, occlusion in blue).
#[cfg_attr(not(test), allow(dead_code))]
pub const GROUND_TEXTURES: [&str; 16] = [
    "grass",
    "dirt",
    "rock",
    "sand",
    "snow",
    "mud",
    "gravel",
    "leaf_litter",
    "needle_litter",
    "swamp_mud",
    "dune_sand",
    "forest_moss",
    "beach_sand",
    "path_gravel",
    "packed_earth",
    "bark_mulch",
];

/// The files of the built-in ground textures `name`, relative to the
/// project: colour, normal and the packed height, roughness and occlusion.
pub fn ground_texture_files(name: &str) -> [String; 3] {
    ["color", "normal", "height_rough_ao"]
        .map(|map| format!("{GROUND_TEXTURES_FOLDER}/{name}_{map}.jpg"))
}

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

/// The Grass texture is a lawn gone half to leaf litter (sRGB about 151,
/// 131, 89 on average); tinted, it's a living olive green (about 106, 105,
/// 53), far from the old flat lime (Paul's draft 6 review) and from a
/// straw-yellow field in full sun.
pub const GRASS_TINT: [f32; 3] = [0.7, 0.8, 0.6];
pub const GRASS: LayerPreset = LayerPreset {
    name: "Grass",
    color: [0.34, 0.52, 0.22],
    roughness: 0.95,
    tile: 6.0,
    triplanar: false,
    rule: Rule::None,
    textures: Some("grass"),
    shore: None,
    tint: GRASS_TINT,
    ripples: None,
};
pub const DIRT: LayerPreset = LayerPreset {
    name: "Dirt",
    color: [0.45, 0.34, 0.24],
    roughness: 0.95,
    tile: 6.0,
    triplanar: false,
    rule: Rule::SlopeAbove(24.0),
    textures: Some("dirt"),
    shore: None,
    tint: WHITE,
    ripples: None,
};
/// The Rock texture is a pale, dry limestone (sRGB about 168, 155, 140 on
/// average, brighter than the Snow texture), read almost white on a slope
/// in the sun (showcase shoot, 2026-12-21); tinted, it's a weathered grey
/// stone (about 114, 105, 98).
pub const ROCK_TINT: [f32; 3] = [0.68, 0.68, 0.7];
pub const ROCK: LayerPreset = LayerPreset {
    name: "Rock",
    color: [0.47, 0.46, 0.44],
    roughness: 0.85,
    tile: 10.0,
    triplanar: true,
    rule: Rule::SlopeAbove(34.0),
    textures: Some("rock"),
    shore: None,
    tint: ROCK_TINT,
    ripples: None,
};
pub const SAND: LayerPreset = LayerPreset {
    name: "Sand",
    color: [0.82, 0.72, 0.5],
    roughness: 0.9,
    tile: 5.0,
    triplanar: false,
    rule: Rule::HeightBelow(0.18),
    textures: Some("sand"),
    shore: None,
    tint: WHITE,
    // A beach's dry sand: fainter, more broken ripples than a dune's.
    ripples: Some(RippleLook {
        strength: 0.25,
        scale: 0.45,
        direction: DUNE_WIND,
        breakup: 0.75,
    }),
};
pub const SNOW: LayerPreset = LayerPreset {
    name: "Snow",
    color: [0.93, 0.95, 0.98],
    roughness: 0.6,
    tile: 8.0,
    triplanar: false,
    rule: Rule::HeightAbove {
        height: 0.6,
        max_slope: 42.0,
    },
    textures: Some("snow"),
    shore: None,
    tint: WHITE,
    // Wind-packed snow's broad, soft drifts, on its gentler ground.
    ripples: Some(RippleLook {
        strength: 0.2,
        scale: 1.6,
        direction: DUNE_WIND,
        breakup: 0.8,
    }),
};
pub const MUD: LayerPreset = LayerPreset {
    name: "Mud",
    color: [0.3, 0.24, 0.18],
    roughness: 0.55,
    tile: 5.0,
    triplanar: false,
    rule: Rule::GentleBelow {
        slope: 10.0,
        height: 0.2,
    },
    textures: Some("mud"),
    shore: None,
    tint: WHITE,
    ripples: None,
};
pub const GRAVEL: LayerPreset = LayerPreset {
    name: "Gravel",
    color: [0.55, 0.53, 0.5],
    roughness: 0.9,
    tile: 4.0,
    triplanar: false,
    rule: Rule::Patches(0.4),
    textures: Some("gravel"),
    shore: None,
    tint: WHITE,
    ripples: None,
};

/// A park path's gravel: grey-buff angular stones 5 to 20 mm across (Poly
/// Haven's Gravel Floor 02, 2 m a copy, so `tile` keeps the stones their
/// real size). Painted only, by a footpath: the Gravel layer's Gravel
/// Ground 01 reads as warm sand on a path, its stones too small to see
/// (the edging sheet, 2026-12-30).
pub const PATH_GRAVEL: LayerPreset = LayerPreset {
    name: "Path Gravel",
    color: [0.59, 0.57, 0.53],
    roughness: 0.9,
    tile: 2.0 / 0.35,
    triplanar: false,
    rule: Rule::None,
    textures: Some("path_gravel"),
    shore: None,
    tint: WHITE,
    ripples: None,
};
/// A trodden earth path: firm mid-brown soil with grit and bits of straw
/// (Dirt Floor, 2.07 m a copy). Painted only.
pub const PACKED_EARTH: LayerPreset = LayerPreset {
    name: "Packed Earth",
    color: [0.46, 0.42, 0.37],
    roughness: 0.95,
    tile: 2.07 / 0.35,
    triplanar: false,
    rule: Rule::None,
    textures: Some("packed_earth"),
    shore: None,
    tint: WHITE,
    ripples: None,
};
/// A woodland path's bark mulch: dark brown wood chips (Wood Chip Path,
/// 2.1 m a copy). Painted only.
pub const BARK_MULCH: LayerPreset = LayerPreset {
    name: "Bark Mulch",
    color: [0.31, 0.25, 0.2],
    roughness: 0.95,
    tile: 2.1 / 0.35,
    triplanar: false,
    rule: Rule::None,
    textures: Some("bark_mulch"),
    shore: None,
    tint: WHITE,
    ripples: None,
};

/// A beach's wet edge: dark sand a unit up from the water, faintly
/// tinted under it.
pub const BEACH_SHORE: WetShore = WetShore {
    wetness: 1.2,
    submerged: [0.85, 0.8, 0.68],
};
/// A sea beach's pale sand, darker where the water wets it. Painted only:
/// the Coast tool lays it (`terrain_studio/coast.rs`).
pub const BEACH_SAND: LayerPreset = LayerPreset {
    name: "Beach Sand",
    color: [0.86, 0.78, 0.62],
    roughness: 0.9,
    tile: 5.0,
    triplanar: false,
    rule: Rule::None,
    textures: Some("beach_sand"),
    shore: Some(BEACH_SHORE),
    tint: WHITE,
    ripples: Some(RippleLook {
        strength: 0.25,
        scale: 0.45,
        direction: DUNE_WIND,
        breakup: 0.75,
    }),
};
/// A pebble beach: rounded stones, wet at the water. Painted only.
pub const SHINGLE: LayerPreset = LayerPreset {
    name: "Shingle",
    color: [0.55, 0.53, 0.5],
    roughness: 0.85,
    tile: 4.0,
    triplanar: false,
    rule: Rule::None,
    textures: Some("gravel"),
    shore: Some(BEACH_SHORE),
    tint: WHITE,
    ripples: None,
};

/// A bank's soil: wet at the water, silty under it. Wet 0.8 units up, so
/// a darker strip shows along the water from across a lake (at 0.3 the
/// bank read as one smooth brown band down to a clean waterline,
/// 2026-12-30); it only reads darker since the wet film keeps to the
/// waterline (terrain.wgsl `terrain_shore`).
pub const BANK_SHORE: WetShore = WetShore {
    wetness: 0.8,
    submerged: [0.78, 0.8, 0.66],
};
/// The soil along a lake's or a river's bank: brown earth, wet and darker
/// at the water's edge, in a ragged band from the waterline out to about
/// twice `within` units, that grass reaches down to in places. It's the
/// last layer of the grassy landscapes, so it covers the grass, dirt and
/// rock under it, and only near water: a terrain with none never shows it.
/// Paint wins over it, as over any rule. The dirt texture, a little darker
/// and redder: the mud texture's grey read as a dark ring of slate on the
/// first try (2026-12-30).
/// Bank Mud's tint over the dirt texture: little blue, so under the sky's
/// blue light it reads a dull brown. Warmer tints with more blue (0.86,
/// 0.8, 0.72, then 0.95, 0.78, 0.58) read mauve or purple-grey from above,
/// and a wetter band (0.6 up) darker and greyer still (2026-12-30 review);
/// 0.9 red read a touch too red from standing height.
pub const BANK_TINT: [f32; 3] = [0.84, 0.82, 0.52];
pub const BANK_MUD: LayerPreset = LayerPreset {
    name: "Bank Mud",
    color: [0.36, 0.28, 0.2],
    roughness: 0.95,
    tile: 5.0,
    triplanar: false,
    rule: Rule::Bank { within: 2.5 },
    textures: Some("dirt"),
    shore: Some(BANK_SHORE),
    tint: BANK_TINT,
    ripples: None,
};

/// Degrees of slope the grassy landscapes' earth (Dirt) and rock start
/// at. Grass holds on slopes to about 45 degrees, so the earth breaks
/// through in patches over [`WORN_FADE`] round 43; the rock fades in
/// over 6 round 48.
pub const GRASSY_EARTH_SLOPE: f64 = 43.0;
pub const GRASSY_ROCK_SLOPE: f64 = 48.0;

/// Degrees a worn slope's earth mixes with the grass over
/// (`Rule::WornSlope`).
pub const WORN_FADE: f64 = 8.0;

/// Units across one patch of a worn slope's earth (1.4 m; its noise's
/// finer octaves give tufts down to a sample).
pub const WORN_PATCH: f64 = 4.0;

/// Units the grassy landscapes' dirt and rock keep back from the water.
pub const BANK_CLEAR: f64 = 5.0;

/// The built-in layer a path paints by `name` (its `Layer`): Gravel, Dirt,
/// Path Gravel, Packed Earth or Bark Mulch.
pub fn path_layer(name: &str) -> Option<LayerPreset> {
    [GRAVEL, DIRT, PATH_GRAVEL, PACKED_EARTH, BARK_MULCH]
        .into_iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(name.trim()))
}

/// Every built-in layer, for the Add layer menu.
pub const ALL: [LayerPreset; 12] = [
    GRASS,
    DIRT,
    ROCK,
    SAND,
    SNOW,
    MUD,
    GRAVEL,
    BEACH_SAND,
    SHINGLE,
    PATH_GRAVEL,
    PACKED_EARTH,
    BARK_MULCH,
];

/// The layers a landscape preset starts with, bottom first.
pub fn layers_for(preset: Preset) -> Vec<LayerPreset> {
    match preset {
        // Dirt and rock keep back from the water, so grass reaches down to
        // the bank's mud (until 2026-12-30 a lake's dug sides, steeper than
        // either's slope, ringed it in even grey stone).
        Preset::RollingHills | Preset::Custom | Preset::Flatlands => vec![
            GRASS,
            LayerPreset {
                rule: Rule::WornSlope {
                    slope: GRASSY_EARTH_SLOPE,
                    from_water: BANK_CLEAR,
                },
                ..DIRT
            },
            // Rock only on the really steep: a small grassy hill raised
            // with the brush (10 units, about 42 degrees at its steepest)
            // stays green with a few scraped spots of earth at its
            // steepest, and only a tall one's sides go to stone (2026-12-30
            // beginner's walk: at 34 degrees a 3.5 m hill had grey rock
            // sides, and with earth from 24 the rest of it was bare brown).
            // Terrains made before keep the slopes their layers were saved
            // with.
            LayerPreset {
                rule: Rule::SlopeAway {
                    slope: GRASSY_ROCK_SLOPE,
                    from_water: BANK_CLEAR,
                },
                ..ROCK
            },
            BANK_MUD,
        ],
        Preset::MountainRange | Preset::AlpineValley => vec![GRASS, ROCK, SNOW],
        Preset::SnowyMountains => vec![
            GRASS,
            ROCK,
            LayerPreset {
                rule: Rule::HeightAbove {
                    height: 0.42,
                    max_slope: 45.0,
                },
                ..SNOW
            },
        ],
        Preset::DesertDunes => vec![
            LayerPreset {
                rule: Rule::None,
                ripples: Some(DUNE_RIPPLES),
                ..SAND
            },
            LayerPreset {
                name: "Dune Crest",
                color: [0.76, 0.62, 0.42],
                tint: [0.95, 0.86, 0.76],
                rule: Rule::SlopeAbove(22.0),
                ..SAND
            },
            // No Rock: a dune is sand all through. Until 2026-12-29 Rock
            // came in above 34 degrees, sand's own steepest, so slip faces
            // and every bank a brush or a road cut steeper turned to grey
            // stones in blotches (Paul's dunes beside a road).
        ],
        Preset::RockyHighlands => vec![
            LayerPreset {
                rule: Rule::None,
                ..GRAVEL
            },
            LayerPreset {
                rule: Rule::GentleBelow {
                    slope: 18.0,
                    height: 0.6,
                },
                ..GRASS
            },
            ROCK,
        ],
        Preset::Island => vec![
            LayerPreset {
                rule: Rule::None,
                ..SAND
            },
            LayerPreset {
                rule: Rule::HeightAbove {
                    height: 0.17,
                    max_slope: 40.0,
                },
                ..GRASS
            },
            ROCK,
        ],
        Preset::Crater => vec![
            LayerPreset {
                rule: Rule::None,
                ..DIRT
            },
            GRAVEL,
            ROCK,
        ],
    }
}

impl LayerPreset {
    /// The TerrainLayer properties for this layer on a terrain `height`
    /// units tall.
    pub fn properties(&self, height: f32) -> Vec<(&'static str, Value)> {
        let height = f64::from(height);
        let [r, g, b] = self.color;
        let mut values = vec![
            ("Color", Value::Color3(Color3::new(r, g, b))),
            ("Roughness", Value::Number(self.roughness)),
            ("TileSize", Value::Number(self.tile)),
            ("Triplanar", Value::Bool(self.triplanar)),
        ];
        if let Some(ripples) = self.ripples {
            values.extend([
                ("RippleStrength", Value::Number(ripples.strength)),
                ("RippleScale", Value::Number(ripples.scale)),
                ("RippleDirection", Value::Number(ripples.direction)),
                ("RippleBreakup", Value::Number(ripples.breakup)),
            ]);
        }
        if let Some(name) = self.textures {
            let [color, normal, packed] = ground_texture_files(name);
            let [r, g, b] = self.tint;
            let channel = |channel| Value::TextureChannel(channel);
            values[0] = ("Color", Value::Color3(Color3::new(r, g, b)));
            values.extend([
                ("ColorMap", Value::String(color)),
                ("NormalMap", Value::String(normal)),
                ("NormalMapDirectX", Value::Bool(false)),
                ("RoughnessMap", Value::String(packed.clone())),
                ("RoughnessChannel", channel(TextureChannel::Green)),
                ("AmbientOcclusionMap", Value::String(packed.clone())),
                ("AmbientOcclusionChannel", channel(TextureChannel::Blue)),
                // Height (red) lets stones and clumps show through where
                // layers meet.
                ("HeightMap", Value::String(packed)),
                // A photographed ground repeats visibly at a few units:
                // more of the larger turned copy, and patches of colour.
                ("AntiTiling", Value::Number(0.55)),
                ("MacroVariation", Value::Number(0.45)),
            ]);
        }
        let mut rule = |pairs: &[(&'static str, f64)]| {
            values.push(("AutoEnabled", Value::Bool(true)));
            for &(name, value) in pairs {
                values.push((name, Value::Number(value)));
            }
        };
        match self.rule {
            Rule::None => {}
            Rule::SlopeAbove(slope) => rule(&[("MinSlope", slope), ("SlopeFade", 6.0)]),
            Rule::GentleBelow { slope, height: top } => rule(&[
                ("MaxSlope", slope),
                ("SlopeFade", 6.0),
                ("MaxHeight", (top * height).round()),
                ("HeightFade", (height * 0.04).max(2.0).round()),
            ]),
            Rule::HeightAbove {
                height: bottom,
                max_slope,
            } => rule(&[
                ("MinHeight", (bottom * height).round()),
                ("HeightFade", (height * 0.06).max(2.0).round()),
                ("MaxSlope", max_slope),
                ("SlopeFade", 8.0),
            ]),
            Rule::HeightBelow(top) => rule(&[
                ("MaxHeight", (top * height).round()),
                ("HeightFade", (height * 0.03).max(2.0).round()),
            ]),
            Rule::SlopeAway { slope, from_water } => rule(&[
                ("MinSlope", slope),
                ("SlopeFade", 6.0),
                ("MinWaterDistance", from_water),
                ("WaterDistanceFade", 3.0),
            ]),
            // Full noise moves its edge by up to twice its fade, so it
            // starts and stops in patches, not along an even line.
            Rule::WornSlope { slope, from_water } => rule(&[
                ("MinSlope", slope),
                ("SlopeFade", WORN_FADE),
                ("RuleNoise", 1.0),
                ("NoiseScale", WORN_PATCH),
                ("MinWaterDistance", from_water),
                ("WaterDistanceFade", 3.0),
            ]),
            // Its edge wanders from the water's edge to about twice
            // `within` out, in bumps a few units across, and a second
            // noise four times as large leaves about a third of the shore
            // bare and widens it elsewhere (`materials::SHORE_STRETCHES`).
            Rule::Bank { within } => rule(&[
                ("MaxWaterDistance", within),
                ("WaterDistanceFade", 1.5),
                ("RuleNoise", 0.8),
                ("NoiseScale", 7.0),
            ]),
            Rule::Patches(strength) => rule(&[
                ("RuleStrength", strength),
                ("RuleNoise", 1.0),
                ("MinSlope", 0.0),
                ("MaxSlope", 30.0),
                ("SlopeFade", 20.0),
            ]),
        }
        // Wet near the terrain's water (`docs/terrain.md`, wet shores).
        if let Some(shore) = self.shore {
            let [r, g, b] = shore.submerged;
            values.extend([
                ("ShoreWetness", Value::Number(shore.wetness)),
                ("SubmergedColor", Value::Color3(Color3::new(r, g, b))),
            ]);
        }
        values
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, World};

    #[test]
    fn every_built_in_layer_uses_one_of_the_ground_textures() {
        for preset in ALL.iter().chain(
            Preset::ALL
                .iter()
                .flat_map(|p| layers_for(*p).leak().iter()),
        ) {
            let name = preset.textures.expect("built-in layers are textured");
            assert!(GROUND_TEXTURES.contains(&name), "{}: {name}", preset.name);
        }
        for name in GROUND_TEXTURES {
            for file in ground_texture_files(name) {
                let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../..")
                    .join(&file);
                assert!(source.is_file(), "{file} is in the engine's assets");
            }
        }
    }

    #[test]
    fn every_preset_layer_sets_real_properties() {
        let mut world = World::new();
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        for preset in ALL.iter().chain(
            Preset::ALL
                .iter()
                .flat_map(|p| layers_for(*p).leak().iter()),
        ) {
            for (name, value) in preset.properties(128.0) {
                world
                    .set_property(layer, name, value)
                    .unwrap_or_else(|error| panic!("{}: {error}", preset.name));
            }
        }
    }

    #[test]
    fn snow_sits_high_on_a_tall_terrain() {
        let values = SNOW.properties(200.0);
        assert!(values.contains(&("MinHeight", Value::Number(120.0))));
        assert!(values.contains(&("AutoEnabled", Value::Bool(true))));
        // The first layer of every set covers everything: no rule.
        for preset in Preset::ALL {
            assert_eq!(layers_for(preset)[0].rule, Rule::None, "{preset:?}");
        }
    }
}
