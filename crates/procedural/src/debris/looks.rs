//! What each environment makes debris look like: the photographed stone
//! and bark it's baked from, what settles on it (moss, sand, snow, ash)
//! and how much, how weathered its shape is, and its colour.
//!
//! The photographs ([`MapSet`]) are CC0 scans in the repository: the
//! debris set (`assets/debris/textures`), the terrain's sand and snow (so a
//! sandy rock matches the sand it lies on) and the trees' bark. The editor
//! embeds them and hands them to [`super::bake`] decoded.

use super::recipe::Environment;

/// One photographed surface: a colour map, an OpenGL normal map and one
/// packed map of the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapSet {
    Granite,
    Lichen,
    Sandstone,
    Basalt,
    Riverstone,
    Moss,
    Sand,
    Snow,
    BarkOak,
    BarkPine,
    BarkBirch,
    BarkMossy,
    BarkSmooth,
}

/// How a set's third map is packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packing {
    /// Height in red, roughness in green, ambient occlusion in blue (the
    /// terrain's and the debris sets').
    HeightRoughAo,
    /// glTF's: occlusion in red, roughness in green, metalness in blue (the
    /// trees' bark). Its height is taken from the colour's brightness.
    Orm,
}

/// A set's three files: `<folder>/<name>_color.jpg`, `_normal.jpg` and
/// `_<packed>.jpg`.
macro_rules! files {
    ($folder:literal, $name:literal, $packed:literal) => {
        [
            concat!($folder, "/", $name, "_color.jpg"),
            concat!($folder, "/", $name, "_normal.jpg"),
            concat!($folder, "/", $name, "_", $packed, ".jpg"),
        ]
    };
}

impl MapSet {
    pub const ALL: [MapSet; 13] = [
        MapSet::Granite,
        MapSet::Lichen,
        MapSet::Sandstone,
        MapSet::Basalt,
        MapSet::Riverstone,
        MapSet::Moss,
        MapSet::Sand,
        MapSet::Snow,
        MapSet::BarkOak,
        MapSet::BarkPine,
        MapSet::BarkBirch,
        MapSet::BarkMossy,
        MapSet::BarkSmooth,
    ];

    /// Its colour, normal and packed maps, relative to the repository.
    pub fn files(self) -> [&'static str; 3] {
        match self {
            MapSet::Granite => files!("assets/debris/textures", "granite", "height_rough_ao"),
            MapSet::Lichen => files!("assets/debris/textures", "lichen", "height_rough_ao"),
            MapSet::Sandstone => files!("assets/debris/textures", "sandstone", "height_rough_ao"),
            MapSet::Basalt => files!("assets/debris/textures", "basalt", "height_rough_ao"),
            MapSet::Riverstone => files!("assets/debris/textures", "riverstone", "height_rough_ao"),
            MapSet::Moss => files!("assets/debris/textures", "moss", "height_rough_ao"),
            MapSet::Sand => files!("assets/terrain/textures", "sand", "height_rough_ao"),
            MapSet::Snow => files!("assets/terrain/textures", "snow", "height_rough_ao"),
            MapSet::BarkOak => files!("assets/trees/textures", "bark_oak", "orm"),
            MapSet::BarkPine => files!("assets/trees/textures", "bark_pine", "orm"),
            MapSet::BarkBirch => files!("assets/trees/textures", "bark_birch", "orm"),
            MapSet::BarkMossy => files!("assets/trees/textures", "bark_mossy", "orm"),
            MapSet::BarkSmooth => files!("assets/trees/textures", "bark_smooth", "orm"),
        }
    }

    pub fn packing(self) -> Packing {
        match self {
            MapSet::BarkOak
            | MapSet::BarkPine
            | MapSet::BarkBirch
            | MapSet::BarkMossy
            | MapSet::BarkSmooth => Packing::Orm,
            _ => Packing::HeightRoughAo,
        }
    }

    /// Units one copy of the photograph covers (its real size: 1 unit is
    /// 0.35 m).
    pub fn tile(self) -> f32 {
        match self {
            // Poly Haven's measured sizes: 1.5 m, 3 m, 2 m, 2 m, 2 m, 1 m.
            MapSet::Granite => 4.3,
            MapSet::Lichen => 8.6,
            MapSet::Sandstone => 5.7,
            MapSet::Basalt => 5.7,
            MapSet::Riverstone => 5.7,
            MapSet::Moss => 2.9,
            // The ground's sand is a wide 15 m aerial shot; the grains it
            // drops on a rock are finer.
            MapSet::Sand => 3.0,
            MapSet::Snow => 5.7,
            // The trees' bark tiles (`tree/looks.rs`).
            MapSet::BarkOak => 2.5,
            MapSet::BarkPine | MapSet::BarkMossy => 2.5,
            MapSet::BarkBirch | MapSet::BarkSmooth => 2.0,
        }
    }
}

/// What settles on top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    /// Its photograph, or none for a plain colour (ash).
    pub maps: Option<MapSet>,
    /// Multiplies its colour, linear.
    pub tint: [f32; 3],
    /// How much of the surface it takes at the recipe's middle cover (0.5),
    /// 0 to 1: 0.5 reaches about halfway down the sides.
    pub amount: f32,
    /// How far it follows the faces turned up (1, snow) rather than the
    /// hollows and cracks (0, dust).
    pub on_top: f32,
    /// How soft its edge is, 0 to 1 (snow's is soft, moss's patchy).
    pub softness: f32,
    /// How patchy it is, 0 (even) to 1 (in islands).
    pub patchiness: f32,
}

/// An environment's look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub stone: MapSet,
    /// Multiplies the stone's colour, linear.
    pub stone_tint: [f32; 3],
    /// Multiplies its roughness (below 1: damp, polished).
    pub stone_roughness: f32,
    pub bark: MapSet,
    pub bark_tint: [f32; 3],
    /// The colour of cut and broken wood, linear.
    pub heartwood: [f32; 3],
    /// How much of dead wood's bark has fallen away, 0 to 1 (driftwood is
    /// bare all over).
    pub peeled: f32,
    /// How many fungi grow on its logs and stumps (0 none, 1 a damp forest's).
    pub fungi: f32,
    /// The colour of wood left bare and weathered, linear.
    pub bare_wood: [f32; 3],
    pub cover: Cover,
    /// How much water and sand have worn the stone round, 0 to 1 (added to
    /// the recipe's own rounding).
    pub worn: f32,
    /// How strongly the stone shows its layers, added to the recipe's.
    pub layered: f32,
    /// How pitted it is (gas holes in basalt), 0 to 1.
    pub pitted: f32,
}

impl Environment {
    pub fn look(self) -> Look {
        let moss = Cover {
            maps: Some(MapSet::Moss),
            // Made in `bake.rs` (`moss_at`), already its own colour.
            tint: [1.0, 1.0, 1.0],
            amount: 0.5,
            on_top: 0.7,
            softness: 0.35,
            patchiness: 0.6,
        };
        match self {
            Environment::Forest => Look {
                stone: MapSet::Granite,
                // The scan is a warm brown; forest boulders are grey.
                stone_tint: [1.0, 1.25, 1.6],
                stone_roughness: 0.9,
                bark: MapSet::BarkOak,
                // Warm weathered brown dead wood (a cooler grey-brown read
                // as charcoal on a dark forest floor, Paul's taiga review);
                // moss settles on it like on the rocks.
                bark_tint: [0.96, 0.8, 0.62],
                heartwood: [0.32, 0.22, 0.13],
                peeled: 0.45,
                fungi: 1.0,
                bare_wood: [0.3, 0.23, 0.15],
                cover: moss,
                worn: 0.1,
                layered: 0.0,
                pitted: 0.0,
            },
            Environment::Desert => Look {
                stone: MapSet::Sandstone,
                stone_tint: [0.95, 0.9, 0.86],
                stone_roughness: 1.0,
                bark: MapSet::BarkSmooth,
                // Sun-bleached, grey.
                bark_tint: [1.05, 1.0, 0.95],
                heartwood: [0.55, 0.47, 0.37],
                peeled: 0.8,
                fungi: 0.0,
                bare_wood: [0.5, 0.45, 0.38],
                cover: Cover {
                    maps: Some(MapSet::Sand),
                    // The ground's sand, warmed to the sandstone's.
                    tint: [1.3, 1.05, 0.78],
                    amount: 0.22,
                    on_top: 0.35,
                    softness: 0.6,
                    patchiness: 0.3,
                },
                worn: 0.2,
                layered: 0.55,
                pitted: 0.0,
            },
            Environment::Snow => Look {
                stone: MapSet::Granite,
                stone_tint: [0.95, 1.2, 1.55],
                stone_roughness: 0.85,
                bark: MapSet::BarkPine,
                bark_tint: [0.7, 0.7, 0.72],
                heartwood: [0.3, 0.22, 0.15],
                peeled: 0.2,
                fungi: 0.25,
                bare_wood: [0.3, 0.28, 0.25],
                cover: Cover {
                    maps: Some(MapSet::Snow),
                    tint: [1.0, 1.0, 1.0],
                    amount: 0.5,
                    on_top: 1.0,
                    softness: 0.8,
                    patchiness: 0.15,
                },
                worn: 0.15,
                layered: 0.0,
                pitted: 0.0,
            },
            Environment::Riverbed => Look {
                stone: MapSet::Riverstone,
                stone_tint: [0.95, 0.95, 0.95],
                // Smoothed by the water.
                stone_roughness: 0.7,
                bark: MapSet::BarkSmooth,
                // Driftwood: pale grey.
                bark_tint: [1.15, 1.12, 1.1],
                heartwood: [0.6, 0.57, 0.52],
                peeled: 1.0,
                fungi: 0.0,
                bare_wood: [0.6, 0.58, 0.53],
                cover: Cover {
                    maps: Some(MapSet::Moss),
                    tint: [1.0, 1.0, 1.0],
                    amount: 0.06,
                    on_top: 0.2,
                    softness: 0.4,
                    patchiness: 0.9,
                },
                worn: 0.8,
                layered: 0.0,
                pitted: 0.0,
            },
            Environment::Mountain => Look {
                stone: MapSet::Lichen,
                stone_tint: [0.95, 0.95, 0.95],
                stone_roughness: 1.0,
                bark: MapSet::BarkPine,
                bark_tint: [0.9, 0.88, 0.86],
                heartwood: [0.42, 0.34, 0.25],
                peeled: 0.5,
                fungi: 0.45,
                bare_wood: [0.33, 0.3, 0.26],
                cover: Cover {
                    maps: Some(MapSet::Snow),
                    tint: [1.0, 1.0, 1.0],
                    amount: 0.08,
                    on_top: 1.0,
                    softness: 0.6,
                    patchiness: 0.8,
                },
                worn: 0.0,
                layered: 0.15,
                pitted: 0.0,
            },
            Environment::Volcanic => Look {
                stone: MapSet::Basalt,
                // Near black.
                stone_tint: [0.42, 0.43, 0.47],
                stone_roughness: 1.0,
                bark: MapSet::BarkOak,
                // Charred.
                bark_tint: [0.3, 0.28, 0.27],
                heartwood: [0.08, 0.07, 0.065],
                peeled: 0.15,
                fungi: 0.0,
                bare_wood: [0.05, 0.045, 0.04],
                cover: Cover {
                    maps: None,
                    tint: [0.05, 0.048, 0.046],
                    amount: 0.25,
                    on_top: 0.4,
                    softness: 0.7,
                    patchiness: 0.4,
                },
                worn: 0.0,
                layered: 0.1,
                pitted: 0.7,
            },
        }
    }

    /// Every photograph its look uses.
    pub fn map_sets(self) -> Vec<MapSet> {
        let look = self.look();
        let mut sets = vec![look.stone, look.bark];
        sets.extend(look.cover.maps);
        sets
    }
}
