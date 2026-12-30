//! The bark and leaf looks a recipe can pick from (the editor's Tree
//! Studio): each sets the pictures, their tiling or cells, and a colour
//! that suits them. A recipe keeps only the file names, so a look is found
//! again from them ([`BarkLook::of`], [`LeafLook::of`]); a recipe naming a
//! project's own pictures has none.

use super::recipe::{Bark, Leaves, TreeRecipe, textures};

/// One kind of bark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarkLook {
    pub name: &'static str,
    /// Its colour, normal and ORM (occlusion, roughness, metalness) maps,
    /// relative to the recipe's folder; empty for plain bark of its colour.
    pub texture: &'static str,
    pub normal_map: &'static str,
    pub orm_map: &'static str,
    /// Units one copy of the picture covers around a limb and along it:
    /// about the patch of bark the scan was taken of, so the bark is
    /// its real size (a stud is about 35 cm).
    pub uv_tile: [f32; 2],
    /// Linear colour, multiplied with the picture (its own colour is
    /// calibrated to real bark's).
    pub color: [f32; 3],
    /// Multiplies the ORM map's roughness.
    pub roughness: f32,
}

/// The bark looks, in the editor's order.
pub const BARK_LOOKS: [BarkLook; 6] = [
    BarkLook {
        name: "Rough (oak)",
        texture: textures::OAK_BARK,
        normal_map: textures::OAK_BARK_NORMAL,
        orm_map: textures::OAK_BARK_ORM,
        uv_tile: [2.5, 5.0],
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
    },
    BarkLook {
        name: "Plated (pine)",
        texture: textures::PINE_BARK,
        normal_map: textures::PINE_BARK_NORMAL,
        orm_map: textures::PINE_BARK_ORM,
        uv_tile: [2.5, 2.5],
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
    },
    BarkLook {
        name: "Papery (birch)",
        texture: textures::BIRCH_BARK,
        normal_map: textures::BIRCH_BARK_NORMAL,
        orm_map: textures::BIRCH_BARK_ORM,
        uv_tile: [2.0, 2.0],
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
    },
    BarkLook {
        name: "Mossy",
        texture: textures::MOSSY_BARK,
        normal_map: textures::MOSSY_BARK_NORMAL,
        orm_map: textures::MOSSY_BARK_ORM,
        uv_tile: [2.5, 2.5],
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
    },
    BarkLook {
        name: "Smooth",
        texture: textures::SMOOTH_BARK,
        normal_map: textures::SMOOTH_BARK_NORMAL,
        orm_map: textures::SMOOTH_BARK_ORM,
        uv_tile: [2.0, 2.0],
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
    },
    BarkLook {
        name: "Plain color",
        texture: "",
        normal_map: "",
        orm_map: "",
        uv_tile: [4.0, 6.0],
        color: [0.08, 0.06, 0.045],
        roughness: 0.9,
    },
];

impl BarkLook {
    /// Gives `bark` this look: its pictures, tiling, colour and roughness
    /// (its twist and weathering stay).
    pub fn apply(&self, bark: &mut Bark) {
        bark.texture = self.texture.to_owned();
        bark.normal_map = self.normal_map.to_owned();
        bark.orm_map = self.orm_map.to_owned();
        bark.uv_tile = self.uv_tile;
        bark.color = self.color;
        bark.roughness = self.roughness;
    }

    /// Which look `bark` has, by its picture; `None` for a project's own.
    pub fn of(bark: &Bark) -> Option<usize> {
        BARK_LOOKS
            .iter()
            .position(|look| look.texture == bark.texture)
    }

    /// The look called `name`.
    ///
    /// # Panics
    /// If there is none (a preset naming a look that was renamed).
    pub fn named(name: &str) -> &'static BarkLook {
        BARK_LOOKS
            .iter()
            .find(|look| look.name == name)
            .unwrap_or_else(|| panic!("no bark look named {name:?}"))
    }

    /// Default bark with this look.
    pub fn bark(&self) -> Bark {
        let mut bark = Bark::default();
        self.apply(&mut bark);
        bark
    }
}

/// One kind of leaf.
#[derive(Clone, Copy, Debug)]
pub struct LeafLook {
    pub name: &'static str,
    /// Its picture (cut out by its alpha), normal and ORM maps; empty for
    /// plain blades of its colour.
    pub texture: &'static str,
    pub normal_map: &'static str,
    pub orm_map: &'static str,
    /// Where each spray (or leaf) is in the picture, and whether stems are
    /// at the right rather than the bottom.
    pub cells: fn() -> Vec<[f32; 4]>,
    pub stem_right: bool,
    /// A card's width as a share of its length.
    pub width: f32,
    /// Linear colour, multiplied with the picture (whose own colour is
    /// calibrated to real leaves').
    pub color: [f32; 3],
    /// Multiplies the ORM map's roughness.
    pub roughness: f32,
    /// How much light passes through from behind.
    pub translucency: f32,
    /// The picture is in greys, so the colour is the leaves' own: any
    /// colour comes out as picked.
    pub paintable: bool,
    /// Needles: kept all year, whatever the Season ([`Leaves::evergreen`]).
    pub evergreen: bool,
    /// How much earlier (up to 1) or later (down to -1) the species turns
    /// in autumn (`ModelMaterial::season_shift`): birch early, oak and
    /// willow late.
    pub season_shift: f32,
}

/// The leaf looks, in the editor's order. Each picture is eight twigs of
/// leaves (or needles) at their real size, so a card is a spray, as in a
/// real crown, never one giant leaf.
pub const LEAF_LOOKS: [LeafLook; 22] = [
    LeafLook {
        name: "Broad (green)",
        texture: textures::BROAD_SPRAYS,
        normal_map: textures::BROAD_SPRAYS_NORMAL,
        orm_map: textures::BROAD_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.42,
        paintable: false,
        evergreen: false,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Broad (any color)",
        texture: textures::BROAD_SPRAYS_PAINT,
        normal_map: textures::BROAD_SPRAYS_NORMAL,
        orm_map: textures::BROAD_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.08, 0.115, 0.022],
        roughness: 1.0,
        translucency: 0.42,
        paintable: true,
        evergreen: false,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Maple",
        texture: textures::MAPLE_SPRAYS,
        normal_map: textures::MAPLE_SPRAYS_NORMAL,
        orm_map: textures::MAPLE_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.42,
        paintable: false,
        evergreen: false,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Maple (any color)",
        texture: textures::MAPLE_SPRAYS_PAINT,
        normal_map: textures::MAPLE_SPRAYS_NORMAL,
        orm_map: textures::MAPLE_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.16, 0.24, 0.07],
        roughness: 1.0,
        translucency: 0.42,
        paintable: true,
        evergreen: false,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Oak",
        texture: textures::OAK_SHOOTS,
        normal_map: textures::OAK_SHOOTS_NORMAL,
        orm_map: textures::OAK_SHOOTS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.42,
        paintable: false,
        evergreen: false,
        season_shift: -0.3,
    },
    LeafLook {
        name: "Oak (any color)",
        texture: textures::OAK_SHOOTS_PAINT,
        normal_map: textures::OAK_SHOOTS_NORMAL,
        orm_map: textures::OAK_SHOOTS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.17, 0.23, 0.08],
        roughness: 1.0,
        translucency: 0.42,
        paintable: true,
        evergreen: false,
        season_shift: -0.3,
    },
    LeafLook {
        name: "Birch",
        texture: textures::BIRCH_SHOOTS,
        normal_map: textures::BIRCH_SHOOTS_NORMAL,
        orm_map: textures::BIRCH_SHOOTS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.45,
        paintable: false,
        evergreen: false,
        season_shift: 0.4,
    },
    LeafLook {
        name: "Birch (any color)",
        texture: textures::BIRCH_SHOOTS_PAINT,
        normal_map: textures::BIRCH_SHOOTS_NORMAL,
        orm_map: textures::BIRCH_SHOOTS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.3, 0.38, 0.18],
        roughness: 1.0,
        translucency: 0.45,
        paintable: true,
        evergreen: false,
        season_shift: 0.4,
    },
    LeafLook {
        name: "Small (birch)",
        texture: textures::SMALL_SPRAYS,
        normal_map: textures::SMALL_SPRAYS_NORMAL,
        orm_map: textures::SMALL_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.45,
        paintable: false,
        evergreen: false,
        season_shift: 0.4,
    },
    LeafLook {
        name: "Small (any color)",
        texture: textures::SMALL_SPRAYS_PAINT,
        normal_map: textures::SMALL_SPRAYS_NORMAL,
        orm_map: textures::SMALL_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.1, 0.135, 0.025],
        roughness: 1.0,
        translucency: 0.45,
        paintable: true,
        evergreen: false,
        season_shift: 0.0,
    },
    // A shrub's whole shoot on a card: 8 to 14 pairs of small leaves on a
    // thin stem, lighter toward its tip, so a bush is a few hundred shoots.
    LeafLook {
        name: "Shrub shoots",
        texture: textures::SHRUB_SHOOTS,
        normal_map: textures::SHRUB_SHOOTS_NORMAL,
        orm_map: textures::SHRUB_SHOOTS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.45,
        paintable: false,
        evergreen: false,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Shrub shoots (any color)",
        texture: textures::SHRUB_SHOOTS_PAINT,
        normal_map: textures::SHRUB_SHOOTS_NORMAL,
        orm_map: textures::SHRUB_SHOOTS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.1, 0.135, 0.025],
        roughness: 1.0,
        translucency: 0.45,
        paintable: true,
        evergreen: false,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Narrow (willow)",
        texture: textures::WILLOW_SPRAYS,
        normal_map: textures::WILLOW_SPRAYS_NORMAL,
        orm_map: textures::WILLOW_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.4,
        paintable: false,
        evergreen: false,
        season_shift: -0.4,
    },
    LeafLook {
        name: "Narrow (any color)",
        texture: textures::WILLOW_SPRAYS_PAINT,
        normal_map: textures::WILLOW_SPRAYS_NORMAL,
        orm_map: textures::WILLOW_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.3, 0.37, 0.16],
        roughness: 1.0,
        translucency: 0.4,
        paintable: true,
        evergreen: false,
        season_shift: -0.4,
    },
    LeafLook {
        name: "Autumn oak",
        texture: textures::AUTUMN_SPRAYS,
        normal_map: textures::AUTUMN_SPRAYS_NORMAL,
        orm_map: textures::AUTUMN_SPRAYS_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.5,
        paintable: false,
        evergreen: false,
        season_shift: -0.5,
    },
    LeafLook {
        name: "Pine needles",
        texture: textures::PINE_NEEDLES,
        normal_map: textures::PINE_NEEDLES_NORMAL,
        orm_map: textures::PINE_NEEDLES_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.25,
        paintable: false,
        evergreen: true,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Pine needles (any color)",
        texture: textures::PINE_NEEDLES_PAINT,
        normal_map: textures::PINE_NEEDLES_NORMAL,
        orm_map: textures::PINE_NEEDLES_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.06, 0.09, 0.03],
        roughness: 1.0,
        translucency: 0.25,
        paintable: true,
        evergreen: true,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Long pine needles",
        texture: textures::LONG_PINE_NEEDLES,
        normal_map: textures::LONG_PINE_NEEDLES_NORMAL,
        orm_map: textures::LONG_PINE_NEEDLES_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.25,
        paintable: false,
        evergreen: true,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Long pine needles (any color)",
        texture: textures::LONG_PINE_NEEDLES_PAINT,
        normal_map: textures::LONG_PINE_NEEDLES_NORMAL,
        orm_map: textures::LONG_PINE_NEEDLES_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.29, 0.4, 0.17],
        roughness: 1.0,
        translucency: 0.25,
        paintable: true,
        evergreen: true,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Spruce needles",
        texture: textures::SPRUCE_NEEDLES,
        normal_map: textures::SPRUCE_NEEDLES_NORMAL,
        orm_map: textures::SPRUCE_NEEDLES_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [1.0, 1.0, 1.0],
        roughness: 1.0,
        translucency: 0.2,
        paintable: false,
        evergreen: true,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Needles (any color)",
        texture: textures::SPRUCE_NEEDLES_PAINT,
        normal_map: textures::SPRUCE_NEEDLES_NORMAL,
        orm_map: textures::SPRUCE_NEEDLES_ORM,
        cells: textures::spray_cells,
        stem_right: false,
        width: 0.5,
        color: [0.037, 0.065, 0.031],
        roughness: 1.0,
        translucency: 0.2,
        paintable: true,
        evergreen: true,
        season_shift: 0.0,
    },
    LeafLook {
        name: "Plain blades",
        texture: "",
        normal_map: "",
        orm_map: "",
        cells: Vec::new,
        stem_right: false,
        width: 0.5,
        color: [0.08, 0.115, 0.022],
        roughness: 0.55,
        translucency: 0.42,
        paintable: true,
        evergreen: false,
        season_shift: 0.0,
    },
];

impl LeafLook {
    /// Gives `leaves` this look: its picture, cells, width, colour,
    /// roughness and translucency (how many, how big and how they hang
    /// stay).
    pub fn apply(&self, leaves: &mut Leaves) {
        leaves.texture = self.texture.to_owned();
        leaves.normal_map = self.normal_map.to_owned();
        leaves.orm_map = self.orm_map.to_owned();
        leaves.cells = (self.cells)();
        leaves.stem_right = self.stem_right;
        leaves.width = self.width;
        leaves.color = self.color;
        leaves.roughness = self.roughness;
        leaves.translucency = self.translucency;
        leaves.evergreen = self.evergreen;
    }

    /// Which look `leaves` have, by their picture; `None` for a project's
    /// own.
    pub fn of(leaves: &Leaves) -> Option<usize> {
        LEAF_LOOKS
            .iter()
            .position(|look| look.texture == leaves.texture)
    }

    /// The look called `name`.
    ///
    /// # Panics
    /// If there is none (a preset naming a look that was renamed).
    pub fn named(name: &str) -> &'static LeafLook {
        LEAF_LOOKS
            .iter()
            .find(|look| look.name == name)
            .unwrap_or_else(|| panic!("no leaf look named {name:?}"))
    }

    /// Default leaves with this look.
    pub fn leaves(&self) -> Leaves {
        let mut leaves = Leaves::default();
        self.apply(&mut leaves);
        leaves
    }
}

/// The shortest and tallest a tree may be made, in units.
pub const HEIGHT_RANGE: (f32, f32) = (1.0, 120.0);

impl TreeRecipe {
    /// About how tall it grows, in units: its trunk's length (limbs reach
    /// a little higher or lower).
    pub fn height(&self) -> f32 {
        self.trunk.length
    }

    /// Makes the whole tree `height` units tall, keeping its shape: the
    /// trunk's length, thickness, flare, buttresses and wander all scale
    /// together, and so do the limbs, as they're shares of the trunk.
    /// Leaves grow only by the square root of it: a real big tree has many
    /// more leaves of the same size, more than its triangles allow, so a
    /// little bigger ones keep its crown about as full.
    pub fn set_height(&mut self, height: f32) {
        let height = height.clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1);
        let scale = height / self.trunk.length.max(0.01);
        if !scale.is_finite() || (scale - 1.0).abs() < 1e-6 {
            return;
        }
        let trunk = &mut self.trunk;
        trunk.length = height;
        trunk.radius *= scale;
        trunk.flare_height *= scale;
        trunk.wobble *= scale;
        trunk.wobble_length *= scale;
        trunk.sink *= scale;
        trunk.buttress_height *= scale;
        // The finely meshed base and the bark's pictures go with the
        // trunk, so a small tree isn't all base and a big one isn't
        // smeared.
        self.mesh.base_height *= scale;
        // Which limbs are too thin to make goes with it too, so a small
        // tree keeps its twigs.
        self.mesh.min_radius *= scale;
        for lod in self.mesh.lods.iter_mut().chain(&mut self.mesh.proxy) {
            lod.min_radius *= scale;
        }
        self.mesh.segment_length = (self.mesh.segment_length * scale.sqrt()).clamp(0.2, 4.0);
        // A grown tree's crown is in shares of the trunk; its twigs grow
        // with it, as many along each limb.
        self.growth.twig_length *= scale;
        self.growth.twigs /= scale;
        self.leaves.size *= scale.sqrt();
        self.bark.uv_tile = self.bark.uv_tile.map(|tile| tile * scale.sqrt());
    }
}
