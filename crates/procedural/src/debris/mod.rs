//! Ground debris grown from a recipe, as trees are (`.axdebris` files,
//! [`recipe`]): rocks (boulders, rocks, stones, pebbles, slabs and
//! outcrops: [`rock`]) and wood (sticks, branches, logs and stumps:
//! [`wood`], with [`fungi`] on logs and stumps),
//! each in one of six environments ([`looks`]) that pick its stone or
//! bark and what settles on it.
//!
//! [`generate`] makes the model (the full copy and two simpler ones, which
//! share one texture, so nobody has to make levels of detail) and [`bake`]
//! its own colour, normal and ORM maps from photographed CC0 scans. A rock
//! with enough triangles is drawn as virtualized geometry by the renderer
//! like any model, so even the Cinematic detail costs little far away.
//!
//! Deterministic: the same recipe gives the same model and maps on every
//! machine ([`DEBRIS_GENERATOR_VERSION`] changes when the output does).

pub mod bake;
mod dress;
mod fungi;
pub mod looks;
mod noise;
pub mod recipe;
mod rock;
#[cfg(test)]
mod tests;
mod wood;

use axcenity_assets::{Model, ModelError, ModelMaterial, Primitive};
use glam::Vec3;

pub use bake::{Baked, Photo, Picture, bake};
pub use dress::{Dressing, ScanMaps, ScanSurface, dress, fungi_for_scan, mossed_scan};
pub use looks::{Cover, Look, MapSet, Packing};
pub use recipe::{DEBRIS_FORMAT, DebrisRecipe, Detail, Environment, Kind, Shape, made_with};

/// Bump when the same recipe would give a different model or maps, so
/// anything kept from an older one is made again.
pub const DEBRIS_GENERATOR_VERSION: u32 = 9;

/// One copy's mesh, in units.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebrisMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl DebrisMesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

/// What the maps are baked from.
#[derive(Clone, Debug)]
enum Form {
    Rock {
        shape: rock::RockShape,
        grid: rock::Grid,
        charts: rock::Charts,
    },
    Wood {
        tubes: Vec<wood::Tube>,
        fungi: Vec<fungi::Fungus>,
        layout: wood::Layout,
    },
}

/// A grown piece of debris.
#[derive(Clone, Debug)]
pub struct Debris {
    /// The full copy, then each simpler one (half, then a quarter as fine).
    pub levels: Vec<DebrisMesh>,
    form: Form,
}

/// The piece `recipe` describes.
pub fn generate(recipe: &DebrisRecipe) -> Debris {
    let recipe = recipe.clone().clamped();
    if recipe.kind.is_wood() {
        let tubes = wood::tubes(&recipe);
        let fungi = fungi::grow(&recipe, &tubes);
        let layout = wood::layout(&recipe, &tubes, &fungi);
        let density = wood::density(&recipe);
        let levels = [1.0, 0.45, 0.2]
            .iter()
            .map(|share| {
                let density = (density * share).max(0.35);
                let mut mesh = wood::mesh(&tubes, &layout, density);
                fungi::mesh_into(&fungi, &layout, density, &mut mesh);
                mesh
            })
            .collect();
        return Debris {
            levels,
            form: Form::Wood {
                tubes,
                fungi,
                layout,
            },
        };
    }
    let look = recipe.environment.look();
    let cells = rock::cells(&recipe);
    let shape = rock::RockShape::new(&recipe, &look, cells);
    let charts = rock::charts(&recipe);
    let grid = rock::grid(&shape, cells, charts.margin(cells));
    let levels = [1, 2, 4]
        .iter()
        .map(|&step| rock::mesh(&grid, &charts, step))
        .collect();
    Debris {
        levels,
        form: Form::Rock {
            shape,
            grid,
            charts,
        },
    }
}

impl Debris {
    /// The maps' size in texels: width, height.
    pub fn texture_size(&self) -> (u32, u32) {
        match &self.form {
            Form::Rock { charts, .. } => charts.size(),
            Form::Wood { layout, .. } => (layout.size, layout.size),
        }
    }

    /// Triangles of each copy, the full one first.
    pub fn triangles(&self) -> Vec<usize> {
        self.levels.iter().map(DebrisMesh::triangles).collect()
    }

    /// Its size in units: length, height, width.
    pub fn size(&self) -> Vec3 {
        let (low, high) = bounds(&self.levels[0]);
        high - low
    }

    /// The lowest point of the full copy.
    pub(crate) fn lowest(&self) -> f32 {
        bounds(&self.levels[0]).0.y
    }

    /// The model's one material: "Stone" or "Wood", plain white under its
    /// own maps.
    fn material(recipe: &DebrisRecipe) -> ModelMaterial {
        ModelMaterial {
            name: material_name(recipe).to_owned(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            roughness: 1.0,
            metalness: 0.0,
            ..ModelMaterial::default()
        }
    }

    fn primitive(mesh: &DebrisMesh, recipe: &DebrisRecipe) -> Primitive {
        Primitive::new(
            mesh.positions.clone(),
            mesh.normals.clone(),
            mesh.uvs.clone(),
            mesh.indices.clone(),
            Self::material(recipe),
        )
    }

    /// The piece as a file's objects, in units: `Debris`, `Debris_LOD1` and
    /// `Debris_LOD2`, for writing as a `.glb` that loads with its levels of
    /// detail.
    ///
    /// Wood also gets `Debris_COL1`, `_COL2` … ([`Debris::collision`]): a
    /// branch's or stump's hull would be a solid wedge between its limbs.
    pub fn objects(&self, recipe: &DebrisRecipe) -> Vec<(String, Vec<Primitive>)> {
        let mut objects: Vec<(String, Vec<Primitive>)> = self
            .levels
            .iter()
            .enumerate()
            .map(|(index, mesh)| {
                let name = match index {
                    0 => "Debris".to_owned(),
                    _ => format!("Debris_LOD{index}"),
                };
                (name, vec![Self::primitive(mesh, recipe)])
            })
            .collect();
        for (index, piece) in self.collision().iter().enumerate() {
            objects.push((
                format!("Debris_COL{}", index + 1),
                vec![Self::primitive(piece, recipe)],
            ));
        }
        objects
    }

    /// What wood collides as: each limb in a few straight pieces, each the
    /// convex hull of two rings round it (in units, as the levels). None
    /// for rocks, which collide as their hull.
    pub fn collision(&self) -> Vec<DebrisMesh> {
        match &self.form {
            Form::Wood { tubes, .. } => tubes.iter().flat_map(wood::collision).collect(),
            Form::Rock { .. } => Vec::new(),
        }
    }

    /// The piece as a model, fitted as a loaded file is, with its simpler
    /// copies as levels of detail.
    pub fn to_model(&self, recipe: &DebrisRecipe) -> Result<Model, ModelError> {
        let mut model = Model::from_primitives(vec![Self::primitive(&self.levels[0], recipe)])?;
        let size = Vec3::from(model.size);
        let center = Vec3::from(model.center);
        let flat = size.cmple(Vec3::splat(1e-6));
        let scale = Vec3::select(flat, Vec3::ONE, size.recip());
        let normal_scale = Vec3::select(flat, Vec3::ONE, size);
        for mesh in &self.levels[1..] {
            let mut copy = Self::primitive(mesh, recipe);
            for position in &mut copy.positions {
                *position = ((Vec3::from(*position) - center) * scale).to_array();
            }
            for normal in &mut copy.normals {
                *normal = (Vec3::from(*normal) * normal_scale)
                    .normalize_or_zero()
                    .to_array();
            }
            if let Some(primitive) = model.primitives.first_mut() {
                primitive.lods.push(copy);
            }
        }
        // Fitted as the file's `_COL` pieces are.
        model.collision = self
            .collision()
            .iter()
            .map(|piece| {
                piece
                    .positions
                    .iter()
                    .map(|p| ((Vec3::from(*p) - center) * scale).to_array())
                    .collect()
            })
            .collect();
        Ok(model)
    }
}

/// The material's name: "Stone" for rocks, "Wood" for wood.
pub fn material_name(recipe: &DebrisRecipe) -> &'static str {
    if recipe.kind.is_wood() {
        "Wood"
    } else {
        "Stone"
    }
}

/// The maps a piece's model links, beside it: `<stem>_color.jpg`,
/// `<stem>_normal.jpg` and `<stem>_orm.jpg`.
pub fn map_files(stem: &str) -> [String; 3] {
    [
        format!("{stem}_color.jpg"),
        format!("{stem}_normal.jpg"),
        format!("{stem}_orm.jpg"),
    ]
}

fn bounds(mesh: &DebrisMesh) -> (Vec3, Vec3) {
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    for p in &mesh.positions {
        low = low.min(Vec3::from(*p));
        high = high.max(Vec3::from(*p));
    }
    if low.x > high.x {
        (Vec3::ZERO, Vec3::ZERO)
    } else {
        (low, high)
    }
}
