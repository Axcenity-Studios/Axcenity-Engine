//! Ivy grown over parts (`.axivy` recipes): stems that start where a wall,
//! a fence, a post or a trunk meets the ground and creep up and across it
//! (`grow`), round its edges and into its corners, branching, kept apart,
//! hanging free where they run out of surface; then leaves on stalks all
//! along them, from photographed CC0 ivy leaves (`mesh`, atlas baked by
//! `assets/ivy/textures/bake.py`).
//!
//! The caller gives the surface as triangles (in units, already where they
//! are in the world, less an origin it chooses) and gets back the model's
//! objects: `Ivy` and its simpler `Ivy_LOD1` and `Ivy_LOD2` copies.
//!
//! Deterministic: the same recipe on the same triangles gives the same
//! plant ([`IVY_GENERATOR_VERSION`] changes when the output does).

mod grow;
mod mesh;
mod surface;
#[cfg(test)]
mod tests;

use axcenity_assets::{AlphaMode, ModelMaterial, Primitive};
use glam::Vec3;
use serde::{Deserialize, Serialize};

pub use grow::{Plant, STEP, roots};
pub use mesh::LEAF;
pub use surface::{Hit, Surface};

/// Bump when the same recipe on the same surface would give a different
/// plant.
pub const IVY_GENERATOR_VERSION: u32 = 1;

/// The newest recipe format this engine reads.
pub const IVY_FORMAT: u32 = 1;

/// Which ivy it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IvyLook {
    /// Common ivy (Hedera helix): dark, glossy, evergreen leaves, lobed when
    /// old, pointed when young.
    #[default]
    EnglishIvy,
    /// Ivy that died on its wall: bare brown stems with a few dry leaves
    /// left, for abandoned buildings.
    DeadIvy,
}

impl IvyLook {
    pub const ALL: [IvyLook; 2] = [IvyLook::EnglishIvy, IvyLook::DeadIvy];

    pub fn name(self) -> &'static str {
        match self {
            IvyLook::EnglishIvy => "Ivy",
            IvyLook::DeadIvy => "Dead Ivy",
        }
    }

    /// Its leaves' material's name, which its maps are linked by.
    pub fn leaf_material(self) -> &'static str {
        match self {
            IvyLook::EnglishIvy => "IvyLeaves",
            IvyLook::DeadIvy => "DeadIvyLeaves",
        }
    }

    /// Its leaves' colour map, in `assets/ivy/textures/`.
    pub fn leaf_texture(self) -> &'static str {
        match self {
            IvyLook::EnglishIvy => "ivy_leaves.png",
            IvyLook::DeadIvy => "ivy_dead_leaves.png",
        }
    }
}

/// The leaves' normal and ORM maps, which both looks share.
pub const LEAF_NORMAL_MAP: &str = "ivy_leaves_normal.jpg";
pub const LEAF_ORM_MAP: &str = "ivy_leaves_orm.jpg";

/// The occlusion-roughness-metal map `look`'s leaves use: none for dead
/// ivy, whose dry leaves are matte all over (the map's roughness is the
/// living leaves' waxy shine).
pub fn leaf_orm_map(look: IvyLook) -> Option<&'static str> {
    match look {
        IvyLook::EnglishIvy => Some(LEAF_ORM_MAP),
        IvyLook::DeadIvy => None,
    }
}

/// The stems' material's name.
pub const STEM_MATERIAL: &str = "IvyStems";

/// What to grow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IvyRecipe {
    pub format: u32,
    pub look: IvyLook,
    pub seed: u32,
    /// How grown it is, 0.05 (a few young stems) to 1 (an old plant over the
    /// whole wall).
    pub amount: f32,
    /// How many plants start along the foot, about one every 1.2 units at
    /// 1 (0.1 to 4).
    pub density: f32,
    /// Its leaves' size, 1 for full-grown ivy's (about 7.5 cm across).
    pub leaf_size: f32,
    /// How far stems hang free past an edge, 0 (none) to 1 (about 1.5 m).
    pub hang: f32,
    /// How thick the mat of leaves stands off the wall, in units: 0 lies
    /// flat, 0.4 (14 cm) is an old plant's bulging cover, leaves heaped on
    /// leaves with shade inside (0 to 1).
    pub depth: f32,
}

impl Default for IvyRecipe {
    fn default() -> Self {
        IvyRecipe {
            format: IVY_FORMAT,
            look: IvyLook::EnglishIvy,
            seed: 1,
            amount: 0.6,
            density: 1.0,
            leaf_size: 1.0,
            hang: 0.5,
            depth: 0.08,
        }
    }
}

impl IvyRecipe {
    pub fn from_json(text: &str) -> Result<IvyRecipe, String> {
        let recipe: IvyRecipe =
            serde_json::from_str(text).map_err(|error| format!("isn't an ivy recipe: {error}"))?;
        if recipe.format > IVY_FORMAT {
            return Err(format!(
                "was written by a newer engine (format {}, this one reads {IVY_FORMAT})",
                recipe.format
            ));
        }
        Ok(recipe)
    }

    pub fn to_json(&self) -> String {
        let mut value = serde_json::to_value(self).expect("a recipe is plain data");
        if let Some(fields) = value.as_object_mut() {
            fields.insert("generator".to_owned(), IVY_GENERATOR_VERSION.into());
        }
        serde_json::to_string_pretty(&value).expect("a recipe is plain data") + "\n"
    }
}

/// One copy's triangles, in units.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IvyMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl IvyMesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

/// How big a box each piece of a plant fills, in units (3.5 m): a piece
/// is drawn, culled and simplified with distance on its own.
pub const PIECE_SIZE: f32 = 10.0;

/// One piece of a grown plant: its full copy, then the two simpler ones,
/// each as (stems, leaves).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IvyPiece {
    pub levels: Vec<(IvyMesh, IvyMesh)>,
}

/// A grown plant, in pieces.
pub struct Ivy {
    pub look: IvyLook,
    pub pieces: Vec<IvyPiece>,
    /// How many leaves the full copy has.
    pub leaves: usize,
    /// How many stems.
    pub stems: usize,
}

/// Grows `recipe` over `surface`, cut into pieces [`PIECE_SIZE`] across.
pub fn generate(recipe: &IvyRecipe, surface: &Surface) -> Ivy {
    generate_in_pieces(recipe, surface, PIECE_SIZE)
}

/// [`generate`] with pieces `size` units across (`f32::INFINITY` for one).
pub fn generate_in_pieces(recipe: &IvyRecipe, surface: &Surface, size: f32) -> Ivy {
    let plant = grow::grow(recipe, surface);
    let leaves = mesh::place_leaves(&plant, recipe);
    let parts = if size.is_finite() && !surface.is_empty() {
        mesh::split(&plant, &leaves, surface.bounds().0, size)
    } else {
        vec![mesh::whole(&plant, &leaves)]
    };
    let pieces = parts
        .iter()
        .map(|part| IvyPiece {
            levels: mesh::levels(&plant, &leaves, part)
                .into_iter()
                .map(|level| (level.stems, level.leaves))
                .collect(),
        })
        .filter(|piece| !piece.is_empty())
        .collect();
    Ivy {
        look: recipe.look,
        pieces,
        leaves: leaves.len(),
        stems: plant.stems.len(),
    }
}

impl IvyPiece {
    /// Whether it has nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.levels
            .first()
            .is_none_or(|(stems, leaves)| stems.indices.is_empty() && leaves.indices.is_empty())
    }

    /// The triangles of copy `level`.
    pub fn triangles(&self, level: usize) -> usize {
        self.levels
            .get(level)
            .map_or(0, |(stems, leaves)| stems.triangles() + leaves.triangles())
    }

    /// The box round the full copy, in units.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let (stems, leaves) = self.levels.first()?;
        let mut points = stems
            .positions
            .iter()
            .chain(&leaves.positions)
            .map(|&p| Vec3::from(p));
        let first = points.next()?;
        Some(points.fold((first, first), |(low, high), p| (low.min(p), high.max(p))))
    }

    /// The piece's model objects (`Ivy`, `Ivy_LOD1`, `Ivy_LOD2`), each
    /// with its stems and leaves, moved by `offset` (to centre them).
    pub fn objects(&self, look: IvyLook, offset: Vec3) -> Vec<(String, Vec<Primitive>)> {
        let stems = stem_material(look);
        let leaves = leaf_material(look);
        let primitive = |mesh: &IvyMesh, material: &ModelMaterial| {
            Primitive::new(
                mesh.positions
                    .iter()
                    .map(|&p| (Vec3::from(p) + offset).to_array())
                    .collect(),
                mesh.normals.clone(),
                mesh.uvs.clone(),
                mesh.indices.clone(),
                material.clone(),
            )
        };
        self.levels
            .iter()
            .enumerate()
            .map(|(index, (stem_mesh, leaf_mesh))| {
                let name = match index {
                    0 => "Ivy".to_owned(),
                    _ => format!("Ivy_LOD{index}"),
                };
                let mut primitives = Vec::new();
                if !stem_mesh.indices.is_empty() {
                    primitives.push(primitive(stem_mesh, &stems));
                }
                if !leaf_mesh.indices.is_empty() {
                    primitives.push(primitive(leaf_mesh, &leaves));
                }
                (name, primitives)
            })
            .collect()
    }
}

impl Ivy {
    /// Whether nothing grew (no steep face at the foot to start from).
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// The triangles of copy `level`, all pieces together.
    pub fn triangles(&self, level: usize) -> usize {
        self.pieces.iter().map(|piece| piece.triangles(level)).sum()
    }

    /// The box round the whole plant, in units.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.pieces
            .iter()
            .filter_map(IvyPiece::bounds)
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
    }
}

/// The stems: woody, grey-brown, rough; still in the wind.
pub fn stem_material(look: IvyLook) -> ModelMaterial {
    let color = match look {
        IvyLook::EnglishIvy => [0.2, 0.15, 0.1],
        IvyLook::DeadIvy => [0.21, 0.17, 0.13],
    };
    ModelMaterial {
        name: STEM_MATERIAL.to_owned(),
        base_color: [color[0], color[1], color[2], 1.0],
        roughness: 0.85,
        metalness: 0.0,
        ..ModelMaterial::default()
    }
}

/// The leaves: cut out of the atlas, lit from both sides, glossy, and
/// shivering in the wind without the wall leaning; ivy keeps its leaves
/// all year (a dead plant's dry ones too).
pub fn leaf_material(look: IvyLook) -> ModelMaterial {
    let (translucency, flutter) = match look {
        IvyLook::EnglishIvy => (0.3, 0.035),
        IvyLook::DeadIvy => (0.15, 0.05),
    };
    ModelMaterial {
        name: look.leaf_material().to_owned(),
        alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
        // The scans are a little lighter and yellower than a wall of ivy
        // reads in photos.
        base_color: [0.66, 0.7, 0.66, 1.0],
        roughness: 1.0,
        metalness: 0.0,
        double_sided: true,
        translucency,
        flutter,
        glossy_leaf: look == IvyLook::EnglishIvy,
        evergreen: true,
        ..ModelMaterial::default()
    }
}
