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
    /// Its colour and normal maps, relative to the recipe's folder; empty
    /// for plain bark of its colour.
    pub texture: &'static str,
    pub normal_map: &'static str,
    /// Studs one copy of the picture covers around a limb and along it.
    pub uv_tile: [f32; 2],
    /// Linear colour, multiplied with the picture.
    pub color: [f32; 3],
    pub roughness: f32,
}

/// The bark looks, in the editor's order.
pub const BARK_LOOKS: [BarkLook; 6] = [
    BarkLook {
        name: "Rough (oak)",
        texture: textures::OAK_BARK,
        normal_map: textures::OAK_BARK_NORMAL,
        uv_tile: [4.0, 8.0],
        color: [0.85, 0.8, 0.72],
        roughness: 0.9,
    },
    BarkLook {
        name: "Plated (pine)",
        texture: textures::PINE_BARK,
        normal_map: textures::PINE_BARK_NORMAL,
        uv_tile: [3.0, 6.0],
        color: [1.0, 1.0, 1.0],
        roughness: 0.9,
    },
    BarkLook {
        name: "Papery (birch)",
        texture: textures::BIRCH_BARK,
        normal_map: textures::BIRCH_BARK_NORMAL,
        uv_tile: [3.0, 4.0],
        color: [1.0, 1.0, 0.95],
        roughness: 0.8,
    },
    BarkLook {
        name: "Mossy",
        texture: textures::MOSSY_BARK,
        normal_map: textures::MOSSY_BARK_NORMAL,
        uv_tile: [3.0, 5.0],
        color: [0.9, 0.9, 0.85],
        roughness: 0.95,
    },
    BarkLook {
        name: "Smooth",
        texture: textures::SMOOTH_BARK,
        normal_map: textures::SMOOTH_BARK_NORMAL,
        uv_tile: [3.0, 5.0],
        color: [0.85, 0.85, 0.82],
        roughness: 0.75,
    },
    BarkLook {
        name: "Plain colour",
        texture: "",
        normal_map: "",
        uv_tile: [4.0, 6.0],
        color: [0.24, 0.17, 0.11],
        roughness: 0.9,
    },
];

impl BarkLook {
    /// Gives `bark` this look: its pictures, tiling, colour and roughness
    /// (its twist and weathering stay).
    pub fn apply(&self, bark: &mut Bark) {
        bark.texture = self.texture.to_owned();
        bark.normal_map = self.normal_map.to_owned();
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
}

/// One kind of leaf.
#[derive(Clone, Copy, Debug)]
pub struct LeafLook {
    pub name: &'static str,
    /// Its picture (cut out by its alpha) and normal map; empty for plain
    /// blades of its colour.
    pub texture: &'static str,
    pub normal_map: &'static str,
    /// Where each leaf is in the picture, and whether stems are at the
    /// right rather than the bottom.
    pub cells: fn() -> Vec<[f32; 4]>,
    pub stem_right: bool,
    /// A leaf's width as a share of its length.
    pub width: f32,
    /// Linear colour, multiplied with the picture.
    pub color: [f32; 3],
    /// The picture is in greys, so the colour is the leaves' own: any
    /// colour comes out as picked.
    pub paintable: bool,
}

/// The leaf looks, in the editor's order.
pub const LEAF_LOOKS: [LeafLook; 6] = [
    LeafLook {
        name: "Broad (green)",
        texture: textures::BROAD_LEAVES,
        normal_map: textures::BROAD_LEAVES_NORMAL,
        cells: broad_cells,
        stem_right: false,
        width: 0.5,
        color: [0.85, 0.95, 0.8],
        paintable: false,
    },
    LeafLook {
        name: "Broad (any colour)",
        texture: textures::BROAD_LEAVES_PAINT,
        normal_map: textures::BROAD_LEAVES_NORMAL,
        cells: broad_cells,
        stem_right: false,
        width: 0.5,
        color: [0.17, 0.3, 0.07],
        paintable: true,
    },
    LeafLook {
        name: "Autumn oak",
        texture: textures::AUTUMN_LEAVES,
        normal_map: textures::AUTUMN_LEAVES_NORMAL,
        cells: autumn_cells,
        stem_right: true,
        width: 0.6,
        color: [1.0, 1.0, 1.0],
        paintable: false,
    },
    LeafLook {
        name: "Needles (green)",
        texture: textures::CONIFER,
        normal_map: textures::CONIFER_NORMAL,
        cells: conifer_cells,
        stem_right: true,
        width: 0.5,
        color: [0.9, 1.0, 0.9],
        paintable: false,
    },
    LeafLook {
        name: "Needles (any colour)",
        texture: textures::CONIFER_PAINT,
        normal_map: textures::CONIFER_NORMAL,
        cells: conifer_cells,
        stem_right: true,
        width: 0.5,
        color: [0.08, 0.2, 0.09],
        paintable: true,
    },
    LeafLook {
        name: "Plain blades",
        texture: "",
        normal_map: "",
        cells: Vec::new,
        stem_right: false,
        width: 0.5,
        color: [0.09, 0.2, 0.045],
        paintable: true,
    },
];

fn broad_cells() -> Vec<[f32; 4]> {
    Leaves::grid(3, 3)
}

fn autumn_cells() -> Vec<[f32; 4]> {
    textures::AUTUMN_LEAF_CELLS.to_vec()
}

fn conifer_cells() -> Vec<[f32; 4]> {
    textures::CONIFER_SPRAYS.to_vec()
}

impl LeafLook {
    /// Gives `leaves` this look: its picture, cells, width and colour (how
    /// many, how big and how they hang stay).
    pub fn apply(&self, leaves: &mut Leaves) {
        leaves.texture = self.texture.to_owned();
        leaves.normal_map = self.normal_map.to_owned();
        leaves.cells = (self.cells)();
        leaves.stem_right = self.stem_right;
        leaves.width = self.width;
        leaves.color = self.color;
    }

    /// Which look `leaves` have, by their picture; `None` for a project's
    /// own.
    pub fn of(leaves: &Leaves) -> Option<usize> {
        LEAF_LOOKS
            .iter()
            .position(|look| look.texture == leaves.texture)
    }
}

/// The shortest and tallest a tree may be made, in studs.
pub const HEIGHT_RANGE: (f32, f32) = (1.0, 120.0);

impl TreeRecipe {
    /// About how tall it grows, in studs: its trunk's length (limbs reach
    /// a little higher or lower).
    pub fn height(&self) -> f32 {
        self.trunk.length
    }

    /// Makes the whole tree `height` studs tall, keeping its shape: the
    /// trunk's length, thickness, flare, buttresses and wander all scale
    /// together, and so do the limbs, as they're shares of the trunk.
    /// Leaves keep their size, as a big tree's leaves are a small one's.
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
        self.bark.uv_tile = self.bark.uv_tile.map(|tile| tile * scale.sqrt());
    }
}
