//! Reading glTF, FBX and OBJ models into plain triangles, materials and
//! textures. glTF is read here; FBX in [`fbx`].
//!
//! A model is fitted into the 1×1×1 cube centered on the origin, like the
//! built-in part meshes, so a MeshPart's `Size` stretches it exactly the way
//! it stretches a block. [`Model::size`] remembers how big it was in the
//! file (1 glTF unit, or 1 meter in an FBX file, is 1 unit), which is the
//! `Size` an imported MeshPart starts with.

pub(crate) mod beside;
mod cards;
mod cluster_cache;
pub mod clusters;
mod collision;
pub(crate) mod cooked_images;
pub(crate) mod cooked_model;
mod fbx;
mod gltf_takes;
pub mod groom;
mod hide;
pub(crate) use hide::SkinNear;
mod identity;
mod lod;
mod lod_cache;
mod lod_report;
mod look_report;
mod maps;
mod morph;
mod objects;
mod rig;
mod stamped;
#[cfg(test)]
mod test_rig;
mod vertex_order;

pub use beside::{MapLeftOut, MapsFound};
pub use collision::is_piece as is_collision_piece;
pub use cooked_images::{COOKED_IMAGE_SCHEME, without_cooked_images};
pub use groom::NO_ANCHOR;
pub(crate) use identity::last_tag;
pub use identity::{
    BoneChange, BoneDelta, Identity, IdentityLayer, LiveIdentity, derived_mesh_id, split_derived,
    strip_tags,
};
pub use lod::level_of as lod_level;
pub use lod::simplify_triangles;
pub use lod_report::{LevelReport, LodReport, LodWarning, PrimitiveReport};
pub use look_report::{LookReport, MaterialLook, srgb_to_linear};
pub use maps::{MapSlot, TextureRole, texture_pack_name, texture_roles};
pub use morph::{
    MorphTarget, PrimitiveMorph, apply as apply_morphs, drawn_normals as drawn_morph_normals,
};
pub use objects::{ModelObject, Pick};
pub use rig::{
    Blend, Bone, BoneTransform, Joint, Keys, Pose, Posed, PosedBone, PosedPrimitive, Rig, Take,
    TakeClip, TakeEvent, Track,
};

#[cfg(test)]
pub(crate) use fbx::tests::{TestTexture, checker_png, pyramid_fbx, pyramid_fbx_with_textures};

use axcenity_platform::fs::PathExt as _;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, Weak};

use axcenity_render_types::clusters::ClusterMesh;
use glam::{Mat3, Mat4, Vec3};
use gltf::image::Format;
use gltf::mesh::Mode;
use objects::{Listed, Siblings};

use crate::cooked::{self, CookedTexture, LeftOut};
pub use cooked_model::{MODEL_CACHE_FOLDER, cooked_models};
pub use lod_cache::{MESH_CACHE_FOLDER, cached_meshes};

/// Nodes inside nodes deeper than this, or more node visits than
/// [`MAX_NODE_VISITS`], mean a broken file (nodes in a loop). Real models
/// are a handful of levels deep.
const MAX_NODE_DEPTH: usize = 64;
const MAX_NODE_VISITS: usize = 100_000;

/// Sizes below this count as flat: the model has no thickness on that axis.
const FLAT: f32 = 1e-6;

/// Every model, primitive and texture gets its own key, so the renderer
/// can keep one GPU copy of each.
static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

pub(crate) fn new_key() -> u64 {
    NEXT_KEY.fetch_add(1, Ordering::Relaxed)
}

/// The kinds of model file the engine reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelFormat {
    /// glTF 2.0: a `.gltf` (JSON) or `.glb` (binary) file.
    Gltf,
    /// FBX, binary or ASCII: a `.fbx` file.
    Fbx,
    /// Wavefront OBJ: a `.obj` file, with the `.mtl` material library it
    /// names next to it.
    Obj,
}

/// The extensions of the model files the engine reads, lowercase.
pub const MODEL_EXTENSIONS: [&str; 4] = ["gltf", "glb", "fbx", "obj"];

impl ModelFormat {
    /// The format of the file at `path`, by its extension (in any case), or
    /// `None` if it isn't a model file.
    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "gltf" | "glb" => Some(Self::Gltf),
            "fbx" => Some(Self::Fbx),
            "obj" => Some(Self::Obj),
            _ => None,
        }
    }
}

/// A loaded model: its triangles, fitted into the 1×1×1 cube centered on
/// the origin, with their materials.
pub struct Model {
    key: u64,
    /// The model's size in its file, in units (1 glTF unit = 1 unit). Zero
    /// on an axis where it's flat.
    pub size: [f32; 3],
    /// The middle of its box in the file, in units. Objects imported from
    /// one file keep their places by where their centers are.
    pub center: [f32; 3],
    /// One per glTF primitive (and per time its node is used), each with
    /// one material.
    pub primitives: Vec<Primitive>,
    /// Every distinct corner, for the collision hull.
    pub hull_points: Vec<[f32; 3]>,
    /// The file's collision pieces (its `_COL` objects, see [`collision`]),
    /// each the corners of one convex piece, fitted like the triangles.
    /// Empty when it has none.
    pub collision: Vec<Vec<[f32; 3]>>,
    /// The file's `_PROXY` objects (see [`lod::level_of`]): a few cheap
    /// triangles standing in for the model in far shadows and ray tracing
    /// (a generated tree's bare limbs and coarse crown cards), fitted like
    /// the triangles, never drawn as the model. Empty when it has none.
    pub proxy: Vec<Primitive>,
    /// Problems that didn't stop it loading, such as an FBX texture that
    /// isn't there (the model is drawn without it). They finish the sentence
    /// "The model `…` ".
    pub warnings: Vec<String>,
    /// What its materials were given from the texture maps beside its
    /// file, which the file doesn't name ([`MapsFound`]), for the Import
    /// dialog to say.
    pub maps_found: Vec<MapsFound>,
    /// The skeleton its triangles are weighted to, if it's animated (an
    /// FBX file with a skin or animation, or a glTF file with a skin). See
    /// [`Model::pose`].
    pub rig: Option<Arc<Rig>>,
    /// Its blend shapes, which [`Primitive::morphs`] name by their place
    /// here. Shapes of one name in several meshes are one target, so a
    /// face split into meshes moves as one. Empty when it has none.
    pub morph_targets: Vec<MorphTarget>,
    /// For a derived model ([`Model::bake`]): what its identity adds to
    /// each bone of a pose, after the clips ([`Model::settle`]). Empty for
    /// a model as it was loaded.
    pub(crate) identity_pose: Vec<BoneDelta>,
    /// How far from its middle, in units, a MeshPart showing it is still
    /// drawn (0: at any distance), fading out over the last tenth: a
    /// finish's relief, a square of bricks whose flat textured skin
    /// carries the look from further off (`procedural`'s
    /// `drawn_near_only`). Past it it costs no draw at all, where an empty
    /// simpler copy still costs one.
    pub drawn_within: f32,
}

/// The most triangles a model made at runtime gets simpler copies for
/// ([`Model::from_primitives_with_copies`]). Simplifying takes about 1.5 µs
/// a triangle (release build, the cloud box): a causeway's 192,000
/// triangles of riprap stones took 317 ms against 24 ms without copies,
/// each time the road was made again. At this many, about 50 ms. A bigger
/// one needs copies of its own (riprap: from its stones' simpler copies).
pub const RUNTIME_COPIES_MOST: usize = 32_768;

impl Model {
    /// What fitting into the 1×1×1 cube multiplied its normals by before
    /// making them unit length again: its size, 1 on a flat axis (drawing
    /// turns them back by its inverse; [`drawn_morph_normals`]).
    pub fn normal_scale(&self) -> Vec3 {
        let size = Vec3::from(self.size);
        Vec3::select(size.cmpgt(Vec3::splat(FLAT)), size, Vec3::ONE)
    }

    /// Whether it's a plant with leaves ([`ModelMaterial::is_leaf`]): a
    /// tree's or a bush's crown, which rain and snow fall partly through.
    pub fn has_leaves(&self) -> bool {
        self.primitives
            .iter()
            .any(|primitive| primitive.material.is_leaf())
    }

    /// A model of `primitives` (see [`Primitive::new`]), fitted into the
    /// 1×1×1 cube as a loaded one is, without simpler copies: one being
    /// edited changes too often to simplify.
    pub fn from_primitives(primitives: Vec<Primitive>) -> Result<Model, ModelError> {
        fit_with(primitives, Vec::new(), None, false)
    }

    /// [`Model::from_primitives`] with convex collision `pieces` (each its
    /// corners, in the primitives' units), fitted as the triangles are:
    /// a MeshPart with Default `CollisionFidelity` collides as them.
    pub fn from_primitives_with_collision(
        primitives: Vec<Primitive>,
        pieces: Vec<Vec<[f32; 3]>>,
    ) -> Result<Model, ModelError> {
        fit_with(primitives, pieces, None, false)
    }

    /// [`Model::from_primitives_with_collision`] keeping its triangles in
    /// the order given, for a model made while the game or the editor
    /// runs whose maker laid them in a good order already and gives its own
    /// simpler copies: a causeway's riprap, thousands of small stones each
    /// in the order the simplifier left it, made again as its road is
    /// dragged. Putting them in vertex cache order (`vertex_order`) took
    /// about 70 ms of a 1.3 million triangle causeway's 160.
    pub fn from_primitives_in_order(
        primitives: Vec<Primitive>,
        pieces: Vec<Vec<[f32; 3]>>,
    ) -> Result<Model, ModelError> {
        fit_in_order(primitives, pieces, None, false, false)
    }

    /// [`Model::from_primitives_with_collision`] with simpler copies to
    /// draw far away, simplified as a loaded model's are ([`lod`]): for
    /// models made while the game or the editor runs (a floor plan's trims
    /// and swept pieces, a sketch's solids, road pieces), so a street of
    /// them doesn't draw every triangle far away. No clusters, which take
    /// longer to make than a model rebuilt as it's edited can wait, and
    /// nothing kept on disk. Nor copies for one of more than
    /// [`RUNTIME_COPIES_MOST`] triangles, which would hold up each rebuild.
    pub fn from_primitives_with_copies(
        primitives: Vec<Primitive>,
        pieces: Vec<Vec<[f32; 3]>>,
    ) -> Result<Model, ModelError> {
        let triangles: usize = primitives.iter().map(|p| p.indices.len() / 3).sum();
        let simplify = (triangles <= RUNTIME_COPIES_MOST).then_some(None);
        fit_with(primitives, pieces, simplify, false)
    }

    /// A model made while the game or the editor runs from objects named
    /// as a file's are (`Hedge`, `Hedge_LOD1`, `Hedge_LOD2`): each `_LODn`
    /// object is the simpler copies of the one of its name, as a loaded
    /// file's are ([`lod`]), for a maker that makes its own. A full
    /// primitive with no copies of its own gets simplified ones, as from
    /// [`Model::from_primitives_with_copies`]. No clusters, nothing on disk.
    pub fn from_objects(objects: Vec<(String, Vec<Primitive>)>) -> Result<Model, ModelError> {
        let primitives = objects
            .into_iter()
            .flat_map(|(name, primitives)| {
                let level = lod::level_of(&name);
                let object = lod::object_path(&name);
                primitives.into_iter().map(move |mut primitive| {
                    primitive.level = level;
                    primitive.object = object.clone();
                    primitive
                })
            })
            .collect();
        fit_with(primitives, Vec::new(), Some(None), false)
    }

    /// A new model of the same triangles with each primitive drawn by
    /// `material(index)` (or its own material, for `None`): the Model
    /// Studio's paint shown as it's painted. The primitives keep their
    /// keys, so meshes already drawn are used again; one given a normal map
    /// gets tangents.
    pub fn with_materials(&self, material: impl Fn(usize) -> Option<ModelMaterial>) -> Model {
        let primitives = self
            .primitives
            .iter()
            .enumerate()
            .map(|(index, primitive)| {
                let material = material(index).unwrap_or_else(|| primitive.material.clone());
                let strands = primitive
                    .strands
                    .iter()
                    .map(|strand| {
                        let mut strand = strand.shared();
                        strand.material = material.clone();
                        strand
                    })
                    .collect();
                let tangents = if primitive.tangents.is_empty()
                    && material.has_normal_map()
                    && !primitive.uvs.is_empty()
                {
                    tangents(
                        &primitive.positions,
                        &primitive.normals,
                        &primitive.uvs,
                        &primitive.indices,
                    )
                } else {
                    primitive.tangents.clone()
                };
                Primitive {
                    key: primitive.key,
                    positions: primitive.positions.clone(),
                    normals: primitive.normals.clone(),
                    uvs: primitive.uvs.clone(),
                    tangents,
                    regions: primitive.regions.clone(),
                    skin_uvs: primitive.skin_uvs.clone(),
                    colors: primitive.colors.clone(),
                    indices: primitive.indices.clone(),
                    material,
                    joints: primitive.joints.clone(),
                    weights: primitive.weights.clone(),
                    morphs: primitive.morphs.clone(),
                    anchors: primitive.anchors.clone(),
                    strands,
                    lods: Vec::new(),
                    // The same triangles, so the same clusters.
                    clusters: primitive.clusters.clone(),
                    level: primitive.level,
                    object: primitive.object.clone(),
                }
            })
            .collect();
        Model {
            key: new_key(),
            size: self.size,
            center: self.center,
            primitives,
            hull_points: self.hull_points.clone(),
            collision: self.collision.clone(),
            proxy: self.proxy.iter().map(Primitive::shared).collect(),
            warnings: Vec::new(),
            maps_found: Vec::new(),
            rig: self.rig.clone(),
            morph_targets: self.morph_targets.clone(),
            identity_pose: self.identity_pose.clone(),
            drawn_within: self.drawn_within,
        }
    }

    /// Different for every model loaded, even from the same file.
    pub fn key(&self) -> u64 {
        self.key
    }
}

/// Two models are the same if they're the same load (see [`Model::key`]).
impl PartialEq for Model {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Model #{} ({} primitives, size {:?})",
            self.key,
            self.primitives.len(),
            self.size
        )
    }
}

/// Triangles that share one material.
pub struct Primitive {
    key: u64,
    pub positions: Vec<[f32; 3]>,
    /// One per position, one unit long.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates, one per position, or empty when the file has
    /// none (a glTF file's first set is read when the material has no
    /// texture; an FBX file's only when it has one). (0, 0) is the top
    /// left of the texture.
    pub uvs: Vec<[f32; 2]>,
    /// One per position when the material has a normal map, else empty:
    /// the direction U grows along the surface, and in `w` 1 or -1, the
    /// side of the normal the texture's "up" (V shrinking) is on.
    pub tangents: Vec<[f32; 4]>,
    /// One per position, or empty: the body region each corner belongs to,
    /// for a character's body whose build stores its region map in the
    /// second set of texture coordinates (`TEXCOORD_1`, `u = (index + 0.5)
    /// / 16`, `v = 0.5`, as the retired realistic base's build wrote it;
    /// the human base keeps its regions in an image beside the model
    /// instead). Picking on the character reads it (refinement R2). A
    /// second set that isn't such a map (a lightmap's) leaves it empty.
    pub regions: Vec<u8>,
    /// One per position, or empty: for a garment fitted to a character's
    /// body, the body's own texture coordinates at the point of its skin
    /// each corner lies over ([`SKIN_UV_ATTRIBUTE`], written by the fit:
    /// `axcenity_avatar::fit`). What an outer garment covers is an image
    /// over the body's texture coordinates, so with these the triangles
    /// of a garment that lie under another are left out as the body's
    /// are (`hidden.rs`, `Model::without_covered`).
    pub skin_uvs: Vec<[f32; 2]>,
    /// One per position, or empty: the file's vertex colours (`COLOR_0`,
    /// linear RGBA). A generated tree packs its foliage data here (`R`
    /// occlusion, `G` sway, `B` flutter, `A` weathering or tint; the
    /// `procedural` crate's `tree/paint.rs`).
    pub colors: Vec<[f32; 4]>,
    /// Three per triangle, counter-clockwise seen from outside.
    pub indices: Vec<u32>,
    pub material: ModelMaterial,
    /// For an animated model ([`Model::rig`]), one per position: up to 4
    /// [`Joint`]s (indices into [`Rig::joints`]) it moves with, and how much
    /// each counts (adding up to 1, or all 0 for a corner that never
    /// moves). Empty when the model isn't animated.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    /// The corners each of the model's blend shapes
    /// ([`Model::morph_targets`]) moves here, one entry per shape that moves
    /// any. Empty when none does.
    pub morphs: Vec<PrimitiveMorph>,
    /// One per position, or empty: for a hairstyle's strands
    /// ([`groom`]), the corner of the same primitive whose blend shapes
    /// each corner moves with ([`NO_ANCHOR`] for one that moves with its
    /// own). A strand's corners have no shapes of their own (a hairstyle's
    /// face and body shapes, carried by every corner, would be hundreds of
    /// megabytes): each takes its anchor's move, a corner of the shell it
    /// grew over, which is in the primitive too but drawn by no triangle.
    pub anchors: Vec<u32>,
    /// A hairstyle's strands ([`groom`]), drawn in its place up close: the
    /// whole groom, then thin locks and stray hairs, then fewer, wider
    /// locks (`groom::attach`). Each is a primitive with
    /// [`anchors`](Self::anchors) and no simpler copies; empty for any
    /// other primitive. Only drawing uses them: picking, posing on the CPU
    /// and everything else that reads a model's corners reads the
    /// primitive itself.
    pub strands: Vec<Primitive>,
    /// Simpler copies with the same material, each with fewer triangles
    /// than the one before, to draw far away: the file's own `_LOD1` and
    /// `_LOD2` objects, or simplified when the model was loaded (see
    /// [`lod`]). Their own `lods` are empty.
    pub lods: Vec<Primitive>,
    /// The primitive cut into clusters at every level of detail
    /// (virtualized geometry, [`clusters`]), for a big solid one: over
    /// these same corners, so it's dropped wherever the triangles change.
    pub clusters: Option<Arc<ClusterMesh>>,
    /// While reading: 0 for the full model, or which simpler copy this is.
    level: u8,
    /// While reading: the object it was read from, for finding a copy's
    /// full primitive ([`lod::object_path`]); empty when unknown.
    object: String,
}

impl Primitive {
    /// The bytes its corners, triangles and simpler copies hold (G7); its
    /// material's images aren't counted.
    pub fn heap_bytes(&self) -> usize {
        std::mem::size_of_val(self.positions.as_slice())
            + std::mem::size_of_val(self.normals.as_slice())
            + std::mem::size_of_val(self.uvs.as_slice())
            + std::mem::size_of_val(self.tangents.as_slice())
            + self.regions.len()
            + std::mem::size_of_val(self.skin_uvs.as_slice())
            + std::mem::size_of_val(self.colors.as_slice())
            + std::mem::size_of_val(self.indices.as_slice())
            + std::mem::size_of_val(self.joints.as_slice())
            + std::mem::size_of_val(self.weights.as_slice())
            + self
                .morphs
                .iter()
                .map(PrimitiveMorph::heap_bytes)
                .sum::<usize>()
            + std::mem::size_of_val(self.anchors.as_slice())
            + self.lods.iter().map(Primitive::heap_bytes).sum::<usize>()
            + self
                .strands
                .iter()
                .map(Primitive::heap_bytes)
                .sum::<usize>()
    }

    /// The images its material draws with, its channel textures' too
    /// (one image may fill several slots).
    pub fn images(&self) -> impl Iterator<Item = &Arc<Image>> {
        let material = &self.material;
        let whole = [
            &material.base_color_texture,
            &material.normal_texture,
            &material.emissive_texture,
            &material.specular_texture,
            &material.defined_normal_texture,
            &material.hair_data_texture,
            &material.hair_flow_texture,
        ]
        .into_iter()
        .flatten()
        .chain(&material.skin_masks)
        .chain(material.wrinkles.as_ref().map(|wrinkles| &wrinkles.map));
        let channels = [
            &material.metalness_texture,
            &material.roughness_texture,
            &material.occlusion_texture,
            &material.opacity_texture,
        ]
        .into_iter()
        .flatten()
        .map(|texture| &texture.image);
        whole.chain(channels)
    }

    /// Triangles made by hand (the Model Studio's), in the file's units,
    /// to put together with [`Model::from_primitives`]. `normals` and
    /// `uvs` are one per position (`uvs` may be empty); `indices` three
    /// per triangle.
    pub fn new(
        positions: Vec<[f32; 3]>,
        normals: Vec<[f32; 3]>,
        uvs: Vec<[f32; 2]>,
        indices: Vec<u32>,
        mut material: ModelMaterial,
    ) -> Primitive {
        if uvs.is_empty() {
            material.remove_textures();
        }
        Primitive {
            key: new_key(),
            positions,
            normals,
            uvs,
            tangents: Vec::new(),
            regions: Vec::new(),
            skin_uvs: Vec::new(),
            colors: Vec::new(),
            indices,
            material,
            joints: Vec::new(),
            weights: Vec::new(),
            morphs: Vec::new(),
            anchors: Vec::new(),
            strands: Vec::new(),
            lods: Vec::new(),
            clusters: None,
            level: 0,
            object: String::new(),
        }
    }

    /// Different for every primitive loaded.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// The same triangles under the same key (so whatever was made of them
    /// is used again), for a new model that keeps them unchanged.
    pub(crate) fn shared(&self) -> Primitive {
        Primitive {
            key: self.key,
            positions: self.positions.clone(),
            normals: self.normals.clone(),
            uvs: self.uvs.clone(),
            tangents: self.tangents.clone(),
            regions: self.regions.clone(),
            skin_uvs: self.skin_uvs.clone(),
            colors: self.colors.clone(),
            indices: self.indices.clone(),
            material: self.material.clone(),
            joints: self.joints.clone(),
            weights: self.weights.clone(),
            morphs: self.morphs.clone(),
            anchors: self.anchors.clone(),
            strands: self.strands.iter().map(Primitive::shared).collect(),
            lods: self.lods.iter().map(Primitive::shared).collect(),
            clusters: self.clusters.clone(),
            level: self.level,
            object: self.object.clone(),
        }
    }
}

/// The most a model's material can say its corners shiver, in units. The
/// renderer keeps it in the fraction of a number, so it stays below 1.
pub const MAX_FLUTTER: f32 = 0.95;

/// The farthest a model's `axcenity_draw_distance` keeps it drawn, in
/// units: as far as a painted model is ever drawn.
pub const MAX_DRAW_DISTANCE: f32 = 1500.0;

/// How much light a leaf lets through when the file doesn't say.
pub const LEAF_TRANSLUCENCY: f32 = 0.42;

/// The wind and leaf values in a glTF material's `extras` (`axcenity_sway`,
/// `axcenity_flutter`, `axcenity_translucency`, `axcenity_hang`) on a
/// default material. Anything missing, not a number or below 0 is 0, so a
/// file without them stays still; a material that flutters is a leaf, and
/// lets [`LEAF_TRANSLUCENCY`] through unless it says otherwise.
/// `axcenity_hang` is `true` or a number above 0 for what hangs (drapes,
/// washing on a line): it sways from its top down. `axcenity_glossy_leaf`,
/// likewise, marks a leaf with a sheen of its own (ivy, laurel): lit as a
/// leaf even when it hangs, at its own roughness. `axcenity_foliage` says
/// its `COLOR_0` is a plant's packed data ([`ModelMaterial::foliage_data`]),
/// and `axcenity_evergreen` that it keeps its leaves all year
/// ([`ModelMaterial::evergreen`]); `axcenity_season_shift` (-1 to 1) how
/// much later or earlier its species turns ([`ModelMaterial::season_shift`]).
/// `axcenity_draw_distance` (units) draws what's painted with it on a
/// terrain that far, nearer or farther than its size gives
/// ([`ModelMaterial::draw_distance`]).
/// `axcenity_lowness` says its `COLOR_0` marks where water gathers on it
/// ([`ModelMaterial::lowness_data`]: a road's gutters, wheel paths and the
/// dip round a manhole).
fn wind_of(extras: &gltf::json::Extras) -> ModelMaterial {
    // Each on its own, so one of the wrong kind doesn't lose the others.
    #[derive(serde::Deserialize)]
    struct Wind {
        axcenity_sway: Option<serde_json::Value>,
        axcenity_flutter: Option<serde_json::Value>,
        axcenity_translucency: Option<serde_json::Value>,
        axcenity_hang: Option<serde_json::Value>,
        axcenity_glossy_leaf: Option<serde_json::Value>,
        axcenity_foliage: Option<serde_json::Value>,
        axcenity_evergreen: Option<serde_json::Value>,
        axcenity_season_shift: Option<serde_json::Value>,
        axcenity_draw_distance: Option<serde_json::Value>,
        axcenity_lowness: Option<serde_json::Value>,
    }
    let wind = extras
        .as_ref()
        .and_then(|raw| serde_json::from_str::<Wind>(raw.get()).ok());
    let number = |value: &Option<serde_json::Value>| {
        value
            .as_ref()
            .and_then(serde_json::Value::as_f64)
            .map(|v| v as f32)
    };
    let yes = |value: &Option<serde_json::Value>| match value {
        Some(serde_json::Value::Bool(yes)) => *yes,
        other => number(other).is_some_and(|v| v > 0.0),
    };
    let season_shift = wind
        .as_ref()
        .and_then(|wind| number(&wind.axcenity_season_shift))
        .filter(|v| v.is_finite())
        .map_or(0.0, |v| v.clamp(-1.0, 1.0));
    let draw_distance = wind
        .as_ref()
        .and_then(|wind| number(&wind.axcenity_draw_distance))
        .filter(|v| v.is_finite() && *v > 0.0)
        .map_or(0.0, |v| v.min(MAX_DRAW_DISTANCE));
    let lowness_data = wind
        .as_ref()
        .is_some_and(|wind| yes(&wind.axcenity_lowness));
    let (sway, flutter, translucency, (hangs, glossy_leaf, foliage_data, evergreen)) =
        wind.map_or((None, None, None, (false, false, false, false)), |wind| {
            (
                number(&wind.axcenity_sway),
                number(&wind.axcenity_flutter),
                number(&wind.axcenity_translucency),
                (
                    yes(&wind.axcenity_hang),
                    yes(&wind.axcenity_glossy_leaf),
                    yes(&wind.axcenity_foliage),
                    yes(&wind.axcenity_evergreen),
                ),
            )
        });
    let usable = |value: Option<f32>| value.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0);
    let flutter = usable(flutter).min(MAX_FLUTTER);
    let leaf = if flutter > 0.0 {
        LEAF_TRANSLUCENCY
    } else {
        0.0
    };
    ModelMaterial {
        sway: usable(sway).min(2.0),
        flutter,
        hangs,
        glossy_leaf,
        foliage_data,
        lowness_data: lowness_data && !foliage_data,
        evergreen,
        season_shift,
        draw_distance,
        translucency: translucency
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(leaf)
            .min(1.0),
        ..ModelMaterial::default()
    }
}

/// How a glTF material's `extras` say it's lit (`axcenity_shading`), and
/// the texture index of a skin's defined normal map
/// (`axcenity_defined_normal: {"index": n}`), if it names one.
fn shading_of(extras: &gltf::json::Extras) -> (ModelShading, Option<usize>) {
    #[derive(serde::Deserialize)]
    struct TextureRef {
        index: usize,
    }
    #[derive(serde::Deserialize)]
    struct Shading {
        axcenity_shading: Option<serde_json::Value>,
        axcenity_defined_normal: Option<TextureRef>,
    }
    let Some(shading) = extras
        .as_ref()
        .and_then(|raw| serde_json::from_str::<Shading>(raw.get()).ok())
    else {
        return (ModelShading::Standard, None);
    };
    match shading.axcenity_shading.as_ref().and_then(|v| v.as_str()) {
        Some("skin") => (
            ModelShading::Skin,
            shading.axcenity_defined_normal.map(|texture| texture.index),
        ),
        Some("hair") => (ModelShading::Hair, None),
        Some("cloth") => (ModelShading::Cloth, None),
        _ => (ModelShading::Standard, None),
    }
}

/// The texture indexes of a hair card atlas's data and flow maps
/// (`axcenity_hair_data: {"index": n}`, `axcenity_hair_flow: {"index":
/// n}`; their channels are in `docs/rendering/hair.md`), on a material
/// marked hair; none on any other.
fn hair_maps_of(extras: &gltf::json::Extras) -> (Option<usize>, Option<usize>) {
    #[derive(serde::Deserialize)]
    struct TextureRef {
        index: usize,
    }
    #[derive(serde::Deserialize)]
    struct Maps {
        axcenity_hair_data: Option<TextureRef>,
        axcenity_hair_flow: Option<TextureRef>,
    }
    if shading_of(extras).0 != ModelShading::Hair {
        return (None, None);
    }
    extras
        .as_ref()
        .and_then(|raw| serde_json::from_str::<Maps>(raw.get()).ok())
        .map_or((None, None), |maps| {
            (
                maps.axcenity_hair_data.map(|texture| texture.index),
                maps.axcenity_hair_flow.map(|texture| texture.index),
            )
        })
}

/// Whether a hair material's `extras` mark it a shell over the head
/// (`axcenity_hair_shell: true`; `docs/rendering/hair.md`); never on any
/// other.
fn hair_shell_of(extras: &gltf::json::Extras) -> bool {
    #[derive(serde::Deserialize)]
    struct Shell {
        axcenity_hair_shell: Option<bool>,
    }
    shading_of(extras).0 == ModelShading::Hair
        && extras
            .as_ref()
            .and_then(|raw| serde_json::from_str::<Shell>(raw.get()).ok())
            .and_then(|shell| shell.axcenity_hair_shell)
            .unwrap_or(false)
}

/// How retroreflective a material's `extras` say it is
/// (`axcenity_retroreflection`, 0 to 1); 0 when they don't say, or say
/// something that isn't a number. See [`ModelMaterial::retroreflection`].
fn retroreflection_of(extras: &gltf::json::Extras) -> f32 {
    #[derive(serde::Deserialize)]
    struct Retro {
        axcenity_retroreflection: Option<serde_json::Value>,
    }
    extras
        .as_ref()
        .and_then(|raw| serde_json::from_str::<Retro>(raw.get()).ok())
        .and_then(|retro| retro.axcenity_retroreflection?.as_f64())
        .map(|v| v as f32)
        .filter(|v| v.is_finite())
        .map_or(0.0, |v| v.clamp(0.0, 1.0))
}

/// How a mouth's inside darkens, from a material's `extras`
/// (`axcenity_mouth_shade`), its front still to be measured
/// ([`mouth_fronts`]); none when they don't say, or say something that
/// isn't three finite numbers with `from` before `to`. See
/// [`ModelMaterial::mouth_shade`].
fn mouth_shade_of(extras: &gltf::json::Extras) -> Option<MouthShade> {
    #[derive(serde::Deserialize)]
    struct Mouth {
        axcenity_mouth_shade: Option<Shade>,
    }
    #[derive(serde::Deserialize)]
    struct Shade {
        darkest: f32,
        from: f32,
        to: f32,
    }
    let Shade { darkest, from, to } = serde_json::from_str::<Mouth>(extras.as_ref()?.get())
        .ok()?
        .axcenity_mouth_shade?;
    let finite = darkest.is_finite() && from.is_finite() && to.is_finite();
    (finite && from >= 0.0 && to > from).then(|| MouthShade {
        darkest: darkest.clamp(0.0, 1.0),
        front: 0.0,
        from,
        to,
    })
}

/// Fits the mouth shades of a model's primitives ([`MouthShade`]): their
/// distances along +Z scaled by `scale`, and their front the frontmost
/// fitted corner of any of them, so they all darken from the same front.
fn mouth_fronts(primitives: &mut [Primitive], scale: f32) {
    let shaded = |primitive: &&mut Primitive| primitive.material.mouth_shade.is_some();
    let front = primitives
        .iter_mut()
        .filter(shaded)
        .flat_map(|primitive| primitive.positions.iter().map(|p| p[2]))
        .filter(|z| z.is_finite())
        .fold(f32::MIN, f32::max);
    for primitive in primitives.iter_mut() {
        if let Some(shade) = primitive.material.mouth_shade.as_mut() {
            shade.front = front;
            shade.from *= scale;
            shade.to *= scale;
        }
    }
}

/// A material's built-in look and how its coordinates are scaled, from its
/// `extras` (`axcenity_surface`, `axcenity_uv_scale`; a scale missing or
/// not above 0 is 1). See [`ModelMaterial::surface`].
fn surface_of(extras: &gltf::json::Extras) -> Option<(String, f32)> {
    #[derive(serde::Deserialize)]
    struct Look {
        axcenity_surface: Option<String>,
        axcenity_uv_scale: Option<f32>,
    }
    let look = serde_json::from_str::<Look>(extras.as_ref()?.get()).ok()?;
    let surface = look
        .axcenity_surface
        .filter(|surface| !surface.is_empty())?;
    let scale = look
        .axcenity_uv_scale
        .filter(|scale| scale.is_finite() && *scale > 0.0)
        .unwrap_or(1.0);
    Some((surface, scale))
}

/// What glTF's `KHR_materials_sheen`, `KHR_materials_anisotropy` and
/// `KHR_materials_clearcoat` say of one material (their factors; their
/// textures aren't read).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct MaterialExtensions {
    sheen: Option<Sheen>,
    anisotropy: Option<Anisotropy>,
    clear_coat: Option<ClearCoat>,
}

/// Each material's sheen and anisotropy, by material index, read from the
/// file's JSON: the `gltf` crate keeps no extension it doesn't know.
/// Anything unreadable is left out (the material draws without them).
fn material_extensions(bytes: &[u8]) -> Vec<MaterialExtensions> {
    #[derive(serde::Deserialize)]
    struct Root {
        #[serde(default)]
        materials: Vec<serde_json::Value>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SheenJson {
        #[serde(default)]
        sheen_color_factor: Option<[f32; 3]>,
        #[serde(default)]
        sheen_roughness_factor: Option<f32>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct AnisotropyJson {
        #[serde(default)]
        anisotropy_strength: Option<f32>,
        #[serde(default)]
        anisotropy_rotation: Option<f32>,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ClearCoatJson {
        #[serde(default)]
        clearcoat_factor: Option<f32>,
        #[serde(default)]
        clearcoat_roughness_factor: Option<f32>,
    }
    let json: std::borrow::Cow<[u8]> = if bytes.starts_with(b"glTF") {
        match gltf::Glb::from_slice(bytes) {
            Ok(glb) => glb.json,
            Err(_) => return Vec::new(),
        }
    } else {
        std::borrow::Cow::Borrowed(bytes)
    };
    let Ok(root) = serde_json::from_slice::<Root>(&json) else {
        return Vec::new();
    };
    let finite = |value: f32| value.is_finite().then_some(value);
    root.materials
        .iter()
        .map(|material| {
            let extension = |name: &str| material.get("extensions")?.get(name).cloned();
            let sheen = extension("KHR_materials_sheen")
                .and_then(|value| serde_json::from_value::<SheenJson>(value).ok())
                .map(|sheen| Sheen {
                    colour: sheen
                        .sheen_color_factor
                        .filter(|c| c.iter().all(|v| v.is_finite()))
                        .map_or([0.0; 3], |c| c.map(|v| v.clamp(0.0, 1.0))),
                    roughness: sheen
                        .sheen_roughness_factor
                        .and_then(finite)
                        .map_or(0.0, |r| r.clamp(0.0, 1.0)),
                });
            let anisotropy = extension("KHR_materials_anisotropy")
                .and_then(|value| serde_json::from_value::<AnisotropyJson>(value).ok())
                .map(|anisotropy| Anisotropy {
                    strength: anisotropy
                        .anisotropy_strength
                        .and_then(finite)
                        .map_or(0.0, |v| v.clamp(0.0, 1.0)),
                    rotation: anisotropy
                        .anisotropy_rotation
                        .and_then(finite)
                        .unwrap_or(0.0),
                });
            // glTF's defaults are 0 for both: no coat, and a mirror one.
            let clear_coat = extension("KHR_materials_clearcoat")
                .and_then(|value| serde_json::from_value::<ClearCoatJson>(value).ok())
                .map(|coat| ClearCoat {
                    strength: coat
                        .clearcoat_factor
                        .and_then(finite)
                        .map_or(0.0, |v| v.clamp(0.0, 1.0)),
                    roughness: coat
                        .clearcoat_roughness_factor
                        .and_then(finite)
                        .map_or(0.0, |v| v.clamp(0.0, 1.0)),
                })
                .filter(|coat| coat.strength > 0.0);
            MaterialExtensions {
                sheen,
                anisotropy,
                clear_coat,
            }
        })
        .collect()
}

/// The texture indexes of a skin's makeup and marking masks
/// (`axcenity_skin_masks: [{"index": a}, {"index": b}, {"index": c}]`,
/// ADR-0042): exactly three on a material marked skin, or none.
fn skin_masks_of(extras: &gltf::json::Extras) -> Vec<usize> {
    #[derive(serde::Deserialize)]
    struct TextureRef {
        index: usize,
    }
    #[derive(serde::Deserialize)]
    struct Masks {
        axcenity_skin_masks: Option<Vec<TextureRef>>,
    }
    if shading_of(extras).0 != ModelShading::Skin {
        return Vec::new();
    }
    let masks = extras
        .as_ref()
        .and_then(|raw| serde_json::from_str::<Masks>(raw.get()).ok())
        .and_then(|masks| masks.axcenity_skin_masks)
        .unwrap_or_default();
    if masks.len() == SKIN_MASKS {
        masks.into_iter().map(|texture| texture.index).collect()
    } else {
        Vec::new()
    }
}

/// How many makeup and marking masks a skin has (ADR-0042; their
/// channels are listed in `docs/rendering/skin.md`).
pub const SKIN_MASKS: usize = 3;

/// How deep a model's height map is drawn, in units, unless it says: as
/// a SurfaceAppearance's `ParallaxDepth` default.
pub const PARALLAX_DEPTH: f32 = 0.05;

/// A glTF metallic-roughness material. Colors are linear, as in the file.
/// The textures all use the primitive's one set of texture coordinates.
#[derive(Clone, Debug)]
pub struct ModelMaterial {
    /// Its name in the file, or "" if it has none.
    pub name: String,
    /// Red, green, blue and alpha (opacity).
    pub base_color: [f32; 4],
    pub metalness: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub alpha_mode: AlphaMode,
    /// Multiplies `base_color` (sRGB, and alpha).
    pub base_color_texture: Option<Arc<Image>>,
    /// A tangent-space normal map (glTF's convention: green points up the
    /// texture).
    pub normal_texture: Option<Arc<Image>>,
    /// Scales how far the normal map tips the normals.
    pub normal_scale: f32,
    /// True if the normal map's green points down the texture (DirectX's
    /// convention) instead.
    pub normal_flip_green: bool,
    /// Multiplies `metalness`.
    pub metalness_texture: Option<ChannelTexture>,
    /// Multiplies `roughness`.
    pub roughness_texture: Option<ChannelTexture>,
    /// Ambient occlusion: how much ambient light reaches each point.
    pub occlusion_texture: Option<ChannelTexture>,
    /// How strongly `occlusion_texture` darkens, from 0 to 1.
    pub occlusion_strength: f32,
    /// Multiplies `emissive` (sRGB).
    pub emissive_texture: Option<Arc<Image>>,
    /// The opacity, instead of `base_color_texture`'s alpha.
    pub opacity_texture: Option<ChannelTexture>,
    /// How strongly the non-metal parts reflect, for older (Phong)
    /// materials: 0.5 is the usual amount, 0 none, 1 twice that.
    pub specular_texture: Option<Arc<Image>>,
    /// Light is high: drawn as depth by parallax occlusion mapping near the
    /// camera, [`parallax_depth`](Self::parallax_depth) units deep (a
    /// scanned asset's displacement map beside it, `model/beside.rs`; an
    /// FBX's linked height map). Not drawn with an opacity map, whose place
    /// it takes in the shader.
    pub height_texture: Option<ChannelTexture>,
    /// How deep [`height_texture`](Self::height_texture)'s darkest is below
    /// its lightest, in units, as a SurfaceAppearance's `ParallaxDepth`.
    pub parallax_depth: f32,
    /// Multiplies the texture coordinates: 2 repeats the textures twice
    /// as often.
    pub uv_scale: [f32; 2],
    /// Turns the scaled coordinates, in radians, as glTF's
    /// `KHR_texture_transform` does.
    pub uv_rotation: f32,
    /// Added to the coordinates last, in copies of the texture.
    pub uv_offset: [f32; 2],
    /// Both sides of each triangle are drawn, and lit (leaves, paper).
    pub double_sided: bool,
    /// How much what's drawn with it bends in the wind, 0 for still, as a
    /// material file's `sway` does. From glTF `extras`: `axcenity_sway`.
    pub sway: f32,
    /// How far its corners shiver in the wind, in units, on top of the
    /// bending: leaves do, the branches they grow on don't. From glTF
    /// `extras`: `axcenity_flutter`.
    pub flutter: f32,
    /// Whether what's drawn with it hangs (drapes, washing on a line): it
    /// then sways from the top of its model down, its top staying put.
    /// From glTF `extras`: `axcenity_hang`.
    pub hangs: bool,
    /// A leaf with a sheen of its own (ivy, laurel): lit as a leaf even when
    /// it hangs, and at its own roughness, not raised to a leaf's least
    /// (which keeps a matte leaf seen edge-on from mirroring a white sky).
    /// From glTF `extras`: `axcenity_glossy_leaf`.
    pub glossy_leaf: bool,
    /// Whether its primitives' [`Primitive::colors`] are a plant's packed
    /// data (occlusion, sway, flutter and a shade mask, as a generated tree
    /// writes them), which the renderer bends and shades it by, and not
    /// colours. From glTF `extras`: `axcenity_foliage: true`.
    pub foliage_data: bool,
    /// Whether its primitives' [`Primitive::colors`] mark where water
    /// gathers on it, not colours: red how low a corner lies (1 at a curb's
    /// foot and in the dip round a manhole, about 0.3 in the wheel paths, 0
    /// on the crown) and green how worn it is by wheels. Rain stands in
    /// puddles where it's lowest first. From glTF `extras`:
    /// `axcenity_lowness: true` (a road's surface and curbs). Never with
    /// [`foliage_data`](Self::foliage_data).
    pub lowness_data: bool,
    /// A leaf that stays on its plant all year (needles, holly): the
    /// Season neither turns it nor drops it. From glTF `extras`:
    /// `axcenity_evergreen: true`.
    pub evergreen: bool,
    /// How much earlier (up to 1) or later (down to -1) a deciduous leaf's
    /// species turns in autumn than the Season says: a maple's 0.5 turns
    /// early, an oak's -0.5 late. From glTF `extras`:
    /// `axcenity_season_shift`. Kept to sixteenths in a cooked model.
    pub season_shift: f32,
    /// How far, in units, what's painted with it on a terrain is drawn, in
    /// place of the distance its size gives (0: by its size alone): a
    /// small tuft that should still dot the far dunes, or a wide, flat
    /// litter carpet that stops showing well before its width would cull
    /// it. From glTF `extras`: `axcenity_draw_distance`, up to
    /// [`MAX_DRAW_DISTANCE`].
    pub draw_distance: f32,
    /// For a wire's tube (power and phone lines), its radius in units, 0
    /// for anything else: far away it's drawn a pixel wide and faded, not
    /// broken into dots (the renderer's `Material::wire_radius`). Set by
    /// what makes the model (`procedural`'s street kit); not read from
    /// files or kept in a cooked model yet.
    pub wire_radius: f32,
    /// How much light passes through it from behind, 0 for none: leaves.
    /// From glTF `extras`: `axcenity_translucency`, or a leaf's default.
    pub translucency: f32,
    /// How it's lit. From glTF `extras`: `axcenity_shading` (`"skin"`);
    /// anything else, or nothing, is [`ModelShading::Standard`].
    pub shading: ModelShading,
    /// A [`ModelShading::Skin`] material's second, "defined" normal map
    /// (lean and muscular; `normal_texture` is the smooth one), which the
    /// renderer blends with the first by a material value. From glTF
    /// `extras`: `axcenity_defined_normal: {"index": <texture>}`, placed
    /// like the normal map.
    pub defined_normal_texture: Option<Arc<Image>>,
    /// A [`ModelShading::Skin`] material's makeup and marking masks
    /// (ADR-0042): [`SKIN_MASKS`] images placed like the base colour map,
    /// or none. Each channel is one layer's coverage (foundation, blush,
    /// eyeshadow, eyeliner; lips, brow fill, scar; freckles and their
    /// ranks, moles and theirs). From glTF `extras`:
    /// `axcenity_skin_masks: [{"index": <texture>}, …]`.
    pub skin_masks: Vec<Arc<Image>>,
    /// A [`ModelShading::Hair`] material's card atlas data (root to tip,
    /// a value per strand, the streak mask, the strands' occlusion:
    /// `docs/rendering/hair.md`), placed like the base colour map. From
    /// glTF `extras`: `axcenity_hair_data: {"index": <texture>}`.
    pub hair_data_texture: Option<Arc<Image>>,
    /// A [`ModelShading::Hair`] material's flow map: the strands'
    /// direction in tangent space. From glTF `extras`:
    /// `axcenity_hair_flow: {"index": <texture>}`.
    pub hair_flow_texture: Option<Arc<Image>>,
    /// glTF `KHR_materials_sheen`'s factors, drawn by
    /// [`ModelShading::Cloth`] (a Standard material ignores them).
    pub sheen: Option<Sheen>,
    /// glTF `KHR_materials_anisotropy`'s factors, drawn by
    /// [`ModelShading::Cloth`].
    pub anisotropy: Option<Anisotropy>,
    /// glTF `KHR_materials_clearcoat`'s factors, drawn by
    /// [`ModelShading::Standard`] (car paint, lacquered wood).
    pub clear_coat: Option<ClearCoat>,
    /// A [`ModelShading::Hair`] material that lies over something solid
    /// (a hair cap, the cards lying on the scalp): its light fades out over
    /// the head's terminator, by the mesh's outward normal
    /// (`render::HairShading::shell`). From glTF `extras`:
    /// `axcenity_hair_shell: true`. A single-sided hair material is one
    /// anyway.
    pub hair_shell: bool,
    /// The built-in Part material whose look it has (`"Brick"`, `"Wood"`,
    /// …), drawn with that material's own maps (`scene`'s surfaces) in its
    /// colour; "" for none. A fracture's pieces of a Brick part are (AP3).
    /// From glTF `extras`: `axcenity_surface`, with `axcenity_uv_scale`
    /// multiplying its coordinates.
    pub surface: String,
    /// How brightly it shines straight back at a light near the eye, 0
    /// (not at all, the default) to 1 (high-grade sign sheeting): road
    /// signs, lane studs and reflectors light up in headlights at night
    /// and look ordinary by day (`docs/rendering/retroreflection.md`).
    /// From glTF `extras`: `axcenity_retroreflection`.
    pub retroreflection: f32,
    /// The inside of a mouth (teeth, gums, tongue): darker the deeper it
    /// lies behind the lips, where the lips and cheeks keep the light out
    /// (the renderer's `Material::mouth_shade`). From glTF `extras`:
    /// `axcenity_mouth_shade: {"darkest": d, "from": a, "to": b}`, the
    /// share of light kept from `b` behind the front on (0 to 1), darkening
    /// from `a` behind it, in the file's units along +Z. The front is the
    /// frontmost corner of every mouth-shaded primitive of the model, so
    /// a tongue in one model with its teeth darkens from the teeth's front
    /// ([`MouthShade`]).
    pub mouth_shade: Option<MouthShade>,
    /// A [`ModelShading::Skin`] face's wrinkles (`docs/rendering/skin.md`,
    /// wrinkles): a map placed like the base colour map and how each of
    /// its regions' strength follows the model's blend shapes. From glTF
    /// `extras`: `axcenity_wrinkles: {"index": <texture>, "slope": s,
    /// "regions": [[{"gain": g, "of": [["<shape>", power], …]}, …], …]}`;
    /// see [`ModelWrinkles`].
    pub wrinkles: Option<ModelWrinkles>,
}

/// How a mouth's inside darkens with depth ([`ModelMaterial::mouth_shade`]):
/// behind `front` along the model's forward axis (+Z), as bright as it is
/// to `from` behind it, then darker to `darkest` of the light from `to`
/// behind it on. Read from the file in its units; once fitted, in the
/// fitted model's (the 1×1×1 cube's), `front` measured on its corners.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouthShade {
    pub darkest: f32,
    pub front: f32,
    pub from: f32,
    pub to: f32,
}

/// A face's wrinkles ([`ModelMaterial::wrinkles`]): fine folds that show
/// as its expression moves the skin, region by region.
#[derive(Clone, Debug)]
pub struct ModelWrinkles {
    /// Red and green: each fold's slope at full strength in tangent space
    /// (0.5 flat, 0 and 1 `slope` either way); blue: which region a texel
    /// is in (`15 × (region + 1)`, 0 for none: far enough apart to survive
    /// BC7 compression); alpha: how much of the light its crease takes at
    /// full strength. Placed like the base colour map.
    pub map: Arc<Image>,
    /// The slope red and green 0 and 1 stand for.
    pub slope: f32,
    /// How strongly each region shows (at most [`WRINKLE_REGIONS`]): its
    /// terms added up, at most 1.
    pub regions: Vec<Vec<WrinkleTerm>>,
}

/// How many wrinkle regions a face can have ([`ModelWrinkles::regions`]).
pub const WRINKLE_REGIONS: usize = 16;

/// One term of a wrinkle region's strength: `gain` times each named blend
/// shape's weight (held to 0 to 1) raised to its power, multiplied
/// together. A shape the model doesn't have counts as 0.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct WrinkleTerm {
    pub gain: f32,
    #[serde(rename = "of")]
    pub shapes: Vec<(String, f32)>,
}

impl ModelWrinkles {
    /// Each region's strength, 0 to 1, for blend shape weights `weight`
    /// (by name; 0 for a shape it doesn't know).
    pub fn strengths(&self, weight: impl Fn(&str) -> f32) -> [f32; WRINKLE_REGIONS] {
        let mut strengths = [0.0; WRINKLE_REGIONS];
        for (strength, terms) in strengths.iter_mut().zip(&self.regions) {
            let sum: f32 = terms
                .iter()
                .map(|term| {
                    term.shapes
                        .iter()
                        .fold(term.gain, |product, (shape, power)| {
                            product * weight(shape).clamp(0.0, 1.0).powf(*power)
                        })
                })
                .sum();
            *strength = if sum.is_finite() {
                sum.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        strengths
    }
}

/// A face's wrinkles from a material's `extras` (`axcenity_wrinkles`):
/// its map's texture index, slope and regions; none when they don't say,
/// or say something it can't use (no regions, more than
/// [`WRINKLE_REGIONS`], or a slope that isn't a positive number).
fn wrinkles_of(extras: &gltf::json::Extras) -> Option<(usize, f32, Vec<Vec<WrinkleTerm>>)> {
    #[derive(serde::Deserialize)]
    struct Marked {
        axcenity_wrinkles: Option<Wrinkles>,
    }
    #[derive(serde::Deserialize)]
    struct Wrinkles {
        index: usize,
        slope: f32,
        regions: Vec<Vec<WrinkleTerm>>,
    }
    let Wrinkles {
        index,
        slope,
        regions,
    } = serde_json::from_str::<Marked>(extras.as_ref()?.get())
        .ok()?
        .axcenity_wrinkles?;
    let usable = slope.is_finite()
        && slope > 0.0
        && !regions.is_empty()
        && regions.len() <= WRINKLE_REGIONS
        && regions.iter().flatten().all(|term| {
            term.gain.is_finite()
                && term
                    .shapes
                    .iter()
                    .all(|(_, power)| power.is_finite() && *power > 0.0)
        });
    usable.then_some((index, slope, regions))
}

/// glTF `KHR_materials_sheen`: the sheen's colour (linear) and roughness,
/// each 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sheen {
    pub colour: [f32; 3],
    pub roughness: f32,
}

/// glTF `KHR_materials_clearcoat`: how much of a clear coat lies over the
/// surface and how rough it is, each 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClearCoat {
    pub strength: f32,
    pub roughness: f32,
}

/// glTF `KHR_materials_anisotropy`: how much the highlight stretches (0 to
/// 1) and the direction's turn from the tangent, in radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anisotropy {
    pub strength: f32,
    pub rotation: f32,
}

/// How a [`ModelMaterial`] is lit, as its glTF `extras` say
/// (`axcenity_shading`): characters' shading models (ADR-0036) that the
/// model file itself carries, so it draws the same wherever it is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelShading {
    #[default]
    Standard,
    /// Skin: light spreads under the surface (`render::SkinShading`).
    Skin,
    /// Hair cards: lit along the strands (`render::HairShading`).
    Hair,
    /// Fabric: a sheen and an optional anisotropic highlight
    /// (`render::ClothShading`).
    Cloth,
}

impl Default for ModelMaterial {
    /// Plain white plastic, as drawn for a mesh without a material.
    fn default() -> Self {
        Self {
            name: String::new(),
            base_color: [1.0; 4],
            metalness: 0.0,
            roughness: 1.0,
            emissive: [0.0; 3],
            alpha_mode: AlphaMode::Opaque,
            base_color_texture: None,
            normal_texture: None,
            normal_scale: 1.0,
            normal_flip_green: false,
            metalness_texture: None,
            roughness_texture: None,
            occlusion_texture: None,
            occlusion_strength: 1.0,
            emissive_texture: None,
            opacity_texture: None,
            specular_texture: None,
            height_texture: None,
            parallax_depth: PARALLAX_DEPTH,
            uv_scale: [1.0, 1.0],
            uv_rotation: 0.0,
            uv_offset: [0.0, 0.0],
            double_sided: false,
            sway: 0.0,
            flutter: 0.0,
            hangs: false,
            glossy_leaf: false,
            foliage_data: false,
            lowness_data: false,
            evergreen: false,
            season_shift: 0.0,
            draw_distance: 0.0,
            wire_radius: 0.0,
            translucency: 0.0,
            shading: ModelShading::Standard,
            defined_normal_texture: None,
            skin_masks: Vec::new(),
            hair_data_texture: None,
            hair_flow_texture: None,
            sheen: None,
            anisotropy: None,
            clear_coat: None,
            hair_shell: false,
            surface: String::new(),
            retroreflection: 0.0,
            mouth_shade: None,
            wrinkles: None,
        }
    }
}

impl ModelMaterial {
    /// Whether it's a plant's leaves: it flutters, lets light through or
    /// carries a plant's packed data, as a generated tree's and a marked
    /// file's leaves do, or it's a cut-out named for leaves (`leaf`,
    /// `leaves`, `foliage`, `needle`), as most plant files' are. Rain and
    /// snow fall partly through what's made of them.
    pub fn is_leaf(&self) -> bool {
        if self.flutter > 0.0 || self.translucency > 0.0 || self.foliage_data {
            return true;
        }
        let name = self.name.to_ascii_lowercase();
        matches!(self.alpha_mode, AlphaMode::Mask { .. })
            && ["leaf", "leaves", "foliage", "needle"]
                .iter()
                .any(|word| name.contains(word))
    }

    /// True if it has any texture, or a built-in look's, so it needs
    /// texture coordinates.
    pub fn has_textures(&self) -> bool {
        self.base_color_texture.is_some()
            || self.normal_texture.is_some()
            || self.metalness_texture.is_some()
            || self.roughness_texture.is_some()
            || self.occlusion_texture.is_some()
            || self.emissive_texture.is_some()
            || self.opacity_texture.is_some()
            || self.specular_texture.is_some()
            || self.defined_normal_texture.is_some()
            || !self.skin_masks.is_empty()
            || self.wrinkles.is_some()
            || self.hair_data_texture.is_some()
            || self.hair_flow_texture.is_some()
            || !self.surface.is_empty()
    }

    /// True if it's drawn with a normal map: its own, or its built-in
    /// look's ([`surface`](Self::surface); every look has one), so its
    /// primitives need tangents.
    pub fn has_normal_map(&self) -> bool {
        self.normal_texture.is_some() || !self.surface.is_empty()
    }

    /// Takes every texture off, for a mesh with no texture coordinates.
    fn remove_textures(&mut self) {
        self.base_color_texture = None;
        self.normal_texture = None;
        self.metalness_texture = None;
        self.roughness_texture = None;
        self.occlusion_texture = None;
        self.emissive_texture = None;
        self.opacity_texture = None;
        self.specular_texture = None;
        self.defined_normal_texture = None;
        self.skin_masks.clear();
        self.wrinkles = None;
        self.hair_data_texture = None;
        self.hair_flow_texture = None;
    }
}

/// One channel of an image, used as a number from 0 to 1.
#[derive(Clone, Debug)]
pub struct ChannelTexture {
    pub image: Arc<Image>,
    pub channel: Channel,
    /// Use 1 minus the value: a glossiness or smoothness map as roughness.
    pub invert: bool,
}

impl ChannelTexture {
    pub fn new(image: Arc<Image>, channel: Channel) -> Self {
        Self {
            image,
            channel,
            invert: false,
        }
    }
}

/// A color channel of an image. Saved by its name (`"Red"`) in material
/// files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Channel {
    #[default]
    Red,
    Green,
    Blue,
    Alpha,
}

/// How a material's alpha is used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AlphaMode {
    /// Solid; alpha is ignored.
    Opaque,
    /// Solid where alpha is at least `cutoff`, cut out elsewhere (leaves, fences).
    Mask { cutoff: f32 },
    /// See-through by its alpha.
    Blend,
}

/// A decoded texture, or a cooked one (see [`CookedTexture`]) whose pixels
/// are decoded from its file only when [`rgba`](Self::rgba) is first asked.
pub struct Image {
    key: u64,
    pub width: u32,
    pub height: u32,
    /// 4 bytes per pixel (see [`rgba`](Self::rgba)), once decoded.
    pixels: OnceLock<Vec<u8>>,
    /// Its mip levels in a GPU format, when the file was cooked: those
    /// held in memory, and where the larger ones are (`left_out`).
    cooked: Option<CookedTexture>,
    left_out: Option<LeftOut>,
    /// Where to decode the pixels from, for a cooked image.
    source: Option<PixelSource>,
    /// Its file, relative to the model's folder (with `/` between
    /// folders). For an image embedded in the model, where importing
    /// copies it out to (`textures/…`). `None` if it has no file.
    pub file: Option<String>,
    /// Where it came from in the project, so a cooked model can load it
    /// again ([`cooked_model`]).
    pub(crate) origin: ImageOrigin,
}

/// Where a model's image came from in its project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ImageOrigin {
    /// Made in memory, or decoded from bytes inside the model: a cooked
    /// model can't load it again.
    #[default]
    Unknown,
    /// The project file at this path (decoded, or its cooked copy).
    File(String),
    /// Embedded in the model, and taken from the cooked copy of the
    /// project file at `path` (where importing copied it out to), made
    /// from bytes with this hash.
    CookedEmbedded { path: String, hash: u64 },
    /// Embedded in the model being loaded, and taken from its own cooked
    /// copy (see [`cooked::embedded_cooked_path`]), made from bytes with
    /// this hash.
    InModel { hash: u64 },
}

/// Where a cooked image's pixels are decoded from, if something asks.
#[derive(Clone, Debug)]
pub(crate) enum PixelSource {
    /// An image file.
    File(PathBuf),
    /// The embedded image whose bytes have this hash, in the model file.
    InModel { model: PathBuf, hash: u64 },
}

impl PixelSource {
    /// The image's encoded bytes and a name for its decoder.
    fn bytes(&self) -> Option<(Vec<u8>, String)> {
        match self {
            PixelSource::File(path) => Some((
                axcenity_platform::fs::read(path).ok()?,
                path.to_string_lossy().into_owned(),
            )),
            PixelSource::InModel { model, hash } => {
                let bytes = axcenity_platform::fs::read(model).ok()?;
                let format = ModelFormat::of(model)?;
                embedded_files(&bytes, format)
                    .ok()?
                    .into_iter()
                    .find(|(_, content)| cooked::content_hash(content) == *hash)
                    .map(|(name, content)| (content, name))
            }
        }
    }
}

impl Image {
    /// An image made in memory (the Model Studio's checker), with no file.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Image {
        Image {
            key: new_key(),
            width,
            height,
            pixels: OnceLock::from(rgba),
            cooked: None,
            left_out: None,
            source: None,
            file: None,
            origin: ImageOrigin::Unknown,
        }
    }

    /// A cooked texture, its pixels decoded from `source` if asked for. The
    /// largest levels may be `left_out` in its cooked file: `cooked` then
    /// starts that many levels down.
    pub(crate) fn from_cooked(
        cooked: CookedTexture,
        left_out: Option<LeftOut>,
        source: PixelSource,
    ) -> Image {
        let (width, height) = left_out
            .as_ref()
            .map_or((cooked.width, cooked.height), LeftOut::full_size);
        Image {
            key: new_key(),
            width,
            height,
            pixels: OnceLock::new(),
            cooked: Some(cooked),
            left_out,
            source: Some(source),
            file: None,
            origin: ImageOrigin::Unknown,
        }
    }

    /// The same image, noted as coming from `origin`.
    pub(crate) fn with_origin(self, origin: ImageOrigin) -> Image {
        Image { origin, ..self }
    }

    /// Different for every texture loaded.
    pub fn key(&self) -> u64 {
        self.key
    }

    /// 4 bytes per pixel (red, green, blue, alpha), rows from the top:
    /// sRGB-encoded for colors, plain values for the other maps. A cooked
    /// image decodes its file the first time; when that file isn't there to
    /// decode (a built game that left it out, G12), its cooked top level is
    /// decoded instead (mid-grey if both fail, so the size always matches).
    pub fn rgba(&self) -> &[u8] {
        self.pixels.get_or_init(|| {
            let decoded = self.source.as_ref().and_then(|source| {
                let (bytes, name) = source.bytes()?;
                decode_image(&bytes, &name).ok()
            });
            let size = self.width as usize * self.height as usize * 4;
            match decoded {
                Some(image) if (image.width, image.height) == (self.width, self.height) => {
                    image.pixels.into_inner().unwrap_or_default()
                }
                _ => match &self.left_out {
                    None => self.cooked.as_ref().and_then(cooked::decode_top_level),
                    Some(_) => self
                        .whole_top_level()
                        .as_ref()
                        .and_then(cooked::decode_top_level),
                }
                .filter(|pixels| pixels.len() == size)
                .unwrap_or_else(|| vec![128; size]),
            }
        })
    }

    /// Whether its pixels are decoded already, so [`rgba`](Self::rgba)
    /// returns at once.
    pub fn has_pixels(&self) -> bool {
        self.pixels.get().is_some()
    }

    /// The bytes its decoded pixels and cooked mip levels hold (G7).
    pub fn heap_bytes(&self) -> usize {
        let pixels = self.pixels.get().map_or(0, Vec::len);
        let cooked = self
            .cooked
            .as_ref()
            .map_or(0, |cooked| cooked.levels.iter().map(Vec::len).sum());
        pixels + cooked
    }

    /// Its mip levels in a GPU format, if its file was cooked: those held
    /// in memory, which start [`levels_left_out`](Self::levels_left_out)
    /// levels down from its size.
    pub fn cooked(&self) -> Option<&CookedTexture> {
        self.cooked.as_ref()
    }

    /// How many of its largest cooked levels are left in its cooked file
    /// (those wider or taller than [`HELD_SIZE`](crate::HELD_SIZE)).
    pub fn levels_left_out(&self) -> u32 {
        self.left_out.as_ref().map_or(0, |left| left.count() as u32)
    }

    /// Its left-out levels from `from` on, largest first, read from its
    /// cooked file: `None` if that's gone or was cooked again since. Slow
    /// (an 8K level is 64 MB): call it away from the frame.
    pub fn read_left_out(&self, from: u32) -> Option<Vec<Vec<u8>>> {
        self.left_out.as_ref()?.read(from as usize)
    }

    /// Its cooked top level at its full size, read back from its cooked
    /// file (for one whose top level was left out).
    fn whole_top_level(&self) -> Option<CookedTexture> {
        let cooked = self.cooked.as_ref()?;
        let top = self.read_left_out(0)?.into_iter().next()?;
        Some(CookedTexture {
            format: cooked.format,
            width: self.width,
            height: self.height,
            levels: vec![top],
            has_alpha: cooked.has_alpha,
            average: cooked.average,
        })
    }

    /// Whether any pixel is see-through, without decoding a cooked image.
    pub fn has_alpha(&self) -> bool {
        match (&self.cooked, self.pixels.get()) {
            (Some(cooked), None) => cooked.has_alpha,
            _ => cooked::has_alpha(self.rgba()),
        }
    }

    /// The [`sampled_average`](crate::sampled_average) of its pixels,
    /// without decoding a cooked image.
    pub fn sampled_average(&self) -> [u8; 4] {
        match (&self.cooked, self.pixels.get()) {
            (Some(cooked), None) => cooked.average,
            _ => cooked::sampled_average(self.rgba(), self.width),
        }
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Image #{} ({}×{})", self.key, self.width, self.height)
    }
}

/// Why a model couldn't be loaded. The messages finish the sentence "Could
/// not load the model `…`: ".
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    /// `gltf`'s own explanation is the error's source, so show the whole
    /// chain (`{:#}` on an `anyhow::Error`) to see it.
    #[error("it isn't a valid glTF file")]
    Gltf(#[from] gltf::Error),
    /// `ufbx`'s explanation, such as "Truncated file".
    #[error("it isn't a valid FBX file: {0}")]
    Fbx(String),
    /// `ufbx`'s explanation of a bad OBJ file.
    #[error("it isn't a valid OBJ file: {0}")]
    Obj(String),
    #[error("it uses `{0}`, which isn't inside its folder; keep the files a model uses next to it")]
    OutsideFolder(String),
    #[error("it uses `{0}`, which isn't there; put it next to the model")]
    MissingFile(String),
    #[error("it has no triangles to draw")]
    NoTriangles,
    #[error("it has no object `{0}`")]
    NoObject(String),
    #[error("a mesh in it has no vertex positions")]
    NoPositions,
    #[error("a mesh in it lists a corner that isn't there")]
    BadIndex,
    #[error("its nodes are nested too deeply, or in a loop")]
    TooDeep,
    #[error("its texture `{0}` doesn't match its own size")]
    BadTexture(String),
    #[error("the file is damaged")]
    Damaged,
}

/// Reads a model file's `bytes`, in `format`. Files it uses (`.bin`
/// buffers, textures) are read from `folder`, the folder the model is in,
/// and must be inside it.
pub fn load_model(bytes: &[u8], folder: &Path, format: ModelFormat) -> Result<Model, ModelError> {
    let mut models = load_models(bytes, folder, format, &[Pick::Whole])?;
    Ok(models.remove(0))
}

/// Like [`load_model`], but makes one model for each of `picks`, reading
/// the file once. Textures they share are decoded once. A pick naming an
/// object the file doesn't have is an error ([`ModelError::NoObject`]).
pub fn load_models(
    bytes: &[u8],
    folder: &Path,
    format: ModelFormat,
    picks: &[Pick],
) -> Result<Vec<Model>, ModelError> {
    // The `gltf` crate trusts some indices after checking the file, and
    // panics (`unwrap`) on a few broken files; `ufbx` turns its own internal
    // errors into panics too. `catch_unwind` turns such a panic into an
    // error, so a bad file can never crash the engine.
    load_models_in(bytes, folder, None, format, picks)
}

/// Where a model being loaded is in its project, so cooked copies made
/// ahead of time are used and kept (see [`crate::cooked`] and
/// [`lod_cache`]).
#[derive(Clone, Copy)]
pub(crate) struct InProject<'a> {
    pub project: &'a Path,
    /// The model file, as a project path such as `assets/models/chair.glb`.
    pub relative: &'a str,
    /// The file's bytes, which a cooked mesh is stamped with.
    pub bytes: &'a [u8],
}

/// [`load_models`] for a model inside a project: its textures are taken
/// from their cooked copies where those are current (see
/// [`read_cooked`](crate::read_cooked)), and its simpler copies from the
/// mesh cache ([`lod_cache`]).
pub(crate) fn load_models_in(
    bytes: &[u8],
    folder: &Path,
    in_project: Option<InProject<'_>>,
    format: ModelFormat,
    picks: &[Pick],
) -> Result<Vec<Model>, ModelError> {
    panic::catch_unwind(AssertUnwindSafe(|| match format {
        ModelFormat::Gltf => read(bytes, folder, in_project, picks),
        ModelFormat::Fbx => fbx::load(bytes, fbx::Source::Fbx, folder, in_project, picks),
        ModelFormat::Obj => {
            let library = obj_library(bytes, folder);
            let source = fbx::Source::Obj {
                library: library.found(),
            };
            let mut models = fbx::load(bytes, source, folder, in_project, picks)?;
            if let Some(warning) = library.missing() {
                for model in &mut models {
                    model.warnings.push(warning.clone());
                }
            }
            Ok(models)
        }
    }))
    .unwrap_or(Err(ModelError::Damaged))
}

/// The cooked copy of `file` (relative to `folder`, a model's folder inside
/// `project`), as an image for that model, if it has a current one. For a
/// texture `embedded` in the model, `file` is where importing copied it out
/// to, and the copy must have been made from those bytes.
fn cooked_texture(
    in_project: Option<InProject<'_>>,
    folder: &Path,
    file: &str,
    embedded: Option<&[u8]>,
) -> Option<Arc<Image>> {
    let in_project = in_project?;
    let project = in_project.project;
    let relative = project_path(project, folder, file)?;
    let named = |image: Image| {
        Arc::new(Image {
            file: Some(file.to_owned()),
            ..image
        })
    };
    match embedded {
        // Copied out by importing and cooked as a file, or else cooked
        // from inside the model (a model dropped into `assets/` by hand).
        Some(bytes) => cooked::cooked_embedded_image(project, &relative, bytes)
            .map(named)
            .or_else(|| {
                cooked::cooked_in_model(project, in_project.relative, bytes, Some(file.to_owned()))
            }),
        None => cooked::cooked_image(project, &relative).map(named),
    }
}

/// The project path of `file`, relative to `folder` (a model's folder
/// inside `project`), with `/` between folders.
fn project_path(project: &Path, folder: &Path, file: &str) -> Option<String> {
    let mut relative = folder.strip_prefix(project).ok()?.to_path_buf();
    relative.push(file);
    Some(relative.to_str()?.replace('\\', "/"))
}

/// Where an image decoded from `file` (relative to `folder`, a model's
/// folder inside `project`) came from.
fn file_origin(project: Option<&Path>, folder: &Path, file: Option<&str>) -> ImageOrigin {
    project
        .zip(file)
        .and_then(|(project, file)| project_path(project, folder, file))
        .map_or(ImageOrigin::Unknown, ImageOrigin::File)
}

/// A texture file beside a model (`file`, a path inside `folder`, the
/// model's folder), decoded: from its cooked copy when it has a current
/// one, and shared by every model that uses the same file.
fn file_image(
    in_project: Option<InProject<'_>>,
    folder: &Path,
    file: &str,
) -> Result<Arc<Image>, String> {
    if crate::headless::model_images_left_out() {
        return Ok(crate::headless::shared_stand_in(Some(file.to_owned())));
    }
    let project = in_project.map(|in_project| in_project.project);
    let key = referenced_key(project, folder, file);
    if let Some(shared) = shared_embedded(key) {
        return Ok(shared);
    }
    if let Some(cooked) = cooked_texture(in_project, folder, file, None) {
        return Ok(share_embedded(key, cooked));
    }
    let bytes = axcenity_platform::fs::read(folder.join(file)).map_err(|err| err.to_string())?;
    let image = decode_image(&bytes, file)?;
    let image = Image {
        file: Some(file.to_owned()),
        origin: file_origin(project, folder, Some(file)),
        ..image
    };
    Ok(share_embedded(key, Arc::new(image)))
}

/// Every take (animation timeline) in a model file's `bytes`, baked into
/// keys per bone: an FBX file's animation stacks, or a glTF file's
/// animations (their node channels; see `model/gltf_takes.rs`).
pub fn load_takes(bytes: &[u8], format: ModelFormat) -> Result<Vec<Take>, ModelError> {
    panic::catch_unwind(AssertUnwindSafe(|| match format {
        ModelFormat::Gltf => gltf_takes::load_takes(bytes),
        ModelFormat::Fbx => fbx::load_takes(bytes),
        ModelFormat::Obj => Ok(Vec::new()),
    }))
    .unwrap_or(Err(ModelError::Damaged))
}

/// Whether the object at `path` comes with another when that one loads
/// (it is, or is inside, a `_LOD1`, `_LOD2` or `_PROXY` copy or a `_COL`
/// collision piece), rather than being drawn as a model of its own.
pub(crate) fn comes_with_another(path: &str) -> bool {
    path.match_indices('/')
        .map(|(end, _)| &path[..end])
        .chain([path])
        .any(|outer| lod::full_path(outer).is_some() || collision::owner_path(outer).is_some())
}

/// The objects in a model file, parents first (see [`ModelObject`]), for
/// choosing which to import. Reads only the file itself, not its textures.
pub fn list_objects(bytes: &[u8], format: ModelFormat) -> Result<Vec<ModelObject>, ModelError> {
    panic::catch_unwind(AssertUnwindSafe(|| match format {
        ModelFormat::Gltf => list(bytes),
        ModelFormat::Fbx => fbx::list(bytes, fbx::Source::Fbx),
        // Material names come from its `usemtl` lines, so the library
        // isn't needed to list it.
        ModelFormat::Obj => fbx::list(bytes, fbx::Source::Obj { library: None }),
    }))
    .unwrap_or(Err(ModelError::Damaged))
}

/// Reads a glTF or GLB file's document, checked as `gltf` checks it,
/// except that an accessor may have no buffer view and no sparse values.
/// The glTF spec reads such an accessor as all zeros, and Blender's
/// exporter writes one for each blend shape that doesn't move a primitive
/// (its "Try sparse shape keys" option, on by default), but `gltf` refuses
/// the whole file over it. Its reader gives nothing for such an accessor,
/// which reading blend shapes takes as no moves. And a file may require
/// KHR_mesh_quantization, which `gltf` doesn't know: the engine reads its
/// blend shapes stored in 16 or 8 bits (`shape_deltas`), the only use of
/// it the build makes (`pack_shapes.py`).
fn read_gltf(bytes: &[u8]) -> Result<gltf::Gltf, gltf::Error> {
    use gltf::json::validation::{Error, Validate};
    let file = gltf::Gltf::from_slice_without_validation(bytes)?;
    let root = file.document.as_json();
    let mut errors = Vec::new();
    root.validate(root, gltf::json::Path::new, &mut |path, error| {
        let path = path();
        let zeros = matches!(error, Error::Missing)
            && path.as_str().starts_with("accessors[")
            && path.as_str().ends_with("].bufferView");
        let quantized = matches!(error, Error::Unsupported)
            && path.as_str().starts_with("extensionsRequired[")
            && path.as_str().ends_with("\"KHR_mesh_quantization\"");
        if !zeros && !quantized {
            errors.push((path, error));
        }
    });
    if errors.is_empty() {
        Ok(file)
    } else {
        Err(gltf::Error::Validation(errors))
    }
}

/// The files a model in `folder` uses besides itself, as paths inside
/// `folder`, for copying it with them. A glTF's must all be there; an
/// FBX's textures are left out when they aren't.
pub(crate) fn files_used(
    bytes: &[u8],
    folder: &Path,
    format: ModelFormat,
) -> Result<Vec<PathBuf>, ModelError> {
    panic::catch_unwind(AssertUnwindSafe(|| match format {
        ModelFormat::Gltf => {
            let document = read_gltf(bytes)?;
            let mut files = external_files(&document)
                .into_iter()
                .map(|uri| uri_path(&uri))
                .collect::<Result<Vec<_>, _>>()?;
            let (packs, chosen) = gltf_maps_beside(&document, folder);
            files.extend(
                beside::files_used(&packs, &chosen)
                    .into_iter()
                    .filter_map(|file| crate::safe_path(&file)),
            );
            files.sort();
            files.dedup();
            Ok(files)
        }
        ModelFormat::Fbx => fbx::files_used(bytes, fbx::Source::Fbx, folder),
        ModelFormat::Obj => {
            let library = obj_library(bytes, folder);
            let source = fbx::Source::Obj {
                library: library.found(),
            };
            fbx::files_used(bytes, source, folder)
        }
    }))
    .unwrap_or(Err(ModelError::Damaged))
}

/// The image files embedded in a model, as file names and bytes, for
/// copying out to its `textures` folder on import (see [`Image::file`])
/// and for cooking them in place. Their bytes are as they are.
pub fn embedded_files(
    bytes: &[u8],
    format: ModelFormat,
) -> Result<Vec<(String, Vec<u8>)>, ModelError> {
    panic::catch_unwind(AssertUnwindSafe(|| match format {
        ModelFormat::Gltf => gltf_embedded_files(bytes),
        ModelFormat::Fbx => fbx::embedded_textures(bytes),
        // OBJ files can't embed anything.
        ModelFormat::Obj => Ok(Vec::new()),
    }))
    .unwrap_or(Err(ModelError::Damaged))
}

/// The material library an OBJ file names, read from its folder.
struct ObjLibrary {
    /// The `mtllib` path inside the folder, if the file names one.
    path: Option<PathBuf>,
    /// Its bytes, if it's there.
    bytes: Option<Vec<u8>>,
}

impl ObjLibrary {
    fn found(&self) -> Option<(&Path, &[u8])> {
        Some((self.path.as_deref()?, self.bytes.as_deref()?))
    }

    /// The warning for a library the file names that isn't there.
    fn missing(&self) -> Option<String> {
        match (&self.path, &self.bytes) {
            (Some(path), None) => Some(format!(
                "uses the material library `{}`, which isn't next to it, so it's drawn without its materials",
                path.to_string_lossy().replace('\\', "/")
            )),
            _ => None,
        }
    }
}

/// The material library an OBJ file's `bytes` name (`mtllib`), as a path
/// inside its folder, whether or not it's there.
pub(crate) fn obj_library_name(bytes: &[u8]) -> Option<PathBuf> {
    fbx::obj_library(bytes)
}

/// Reads the `.mtl` file an OBJ file in `folder` names, if it's there.
fn obj_library(bytes: &[u8], folder: &Path) -> ObjLibrary {
    let path = fbx::obj_library(bytes);
    let bytes = path
        .as_ref()
        .and_then(|path| axcenity_platform::fs::read(folder.join(path)).ok());
    ObjLibrary { path, bytes }
}

fn gltf_embedded_files(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, ModelError> {
    let gltf::Gltf { document, blob } = read_gltf(bytes)?;
    let names = embedded_image_names(&document);
    if names.is_empty() {
        return Ok(Vec::new());
    }
    // Only the file's own buffers: the images in them, and data URIs, are
    // what's embedded. Buffers in other files aren't needed.
    let buffers: Vec<gltf::buffer::Data> = document
        .buffers()
        .map(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => blob.clone().unwrap_or_default(),
            gltf::buffer::Source::Uri(uri) => data_uri(uri).unwrap_or_default(),
        })
        .map(gltf::buffer::Data)
        .collect();
    let mut files = Vec::new();
    for image in document.images() {
        let Some(name) = names.get(&image.index()) else {
            continue;
        };
        let content = match image.source() {
            gltf::image::Source::View { view, .. } => buffers
                .get(view.buffer().index())
                .and_then(|data| data.0.get(view.offset()..view.offset() + view.length()))
                .map(<[u8]>::to_vec),
            gltf::image::Source::Uri { uri, .. } => data_uri(uri),
        };
        if let Some(content) = content {
            files.push((name.clone(), content));
        }
    }
    Ok(files)
}

/// The bytes of a base64 `data:` URI, or `None` for any other URI.
fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let (_, data) = uri.strip_prefix("data:")?.split_once(";base64,")?;
    let digit = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    };
    let mut bytes = Vec::with_capacity(data.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for c in data.bytes().filter(|&c| c != b'=') {
        bits = bits << 6 | u32::from(digit(c)?);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}

/// The file names (made safe, and unique) that importing gives a glTF's
/// embedded images, by image index: their names, or `image<N>`, with the
/// extension their type has.
fn embedded_image_names(document: &gltf::Document) -> HashMap<usize, String> {
    let mut names: HashMap<usize, String> = HashMap::new();
    for image in document.images() {
        let extension = match image.source() {
            gltf::image::Source::View { mime_type, .. } => match mime_type {
                "image/jpeg" => "jpg",
                _ => "png",
            },
            gltf::image::Source::Uri { uri, .. } if uri.starts_with("data:image/jpeg") => "jpg",
            gltf::image::Source::Uri { uri, .. } if uri.starts_with("data:") => "png",
            // Left out for its cooked copy: still embedded, as it was.
            gltf::image::Source::Uri { uri, mime_type }
                if cooked_images::cooked_image_hash(uri).is_some() =>
            {
                match mime_type {
                    Some("image/jpeg") => "jpg",
                    _ => "png",
                }
            }
            gltf::image::Source::Uri { .. } => continue,
        };
        let stem = image
            .name()
            .and_then(crate::import::safe_file_name)
            .map(|name| match name.rsplit_once('.') {
                Some((stem, _)) => stem.to_owned(),
                None => name,
            })
            .unwrap_or_else(|| format!("image{}", image.index()));
        let name = crate::import::unique_file_name(&format!("{stem}.{extension}"), |taken| {
            names.values().any(|name| name.eq_ignore_ascii_case(taken))
        });
        names.insert(image.index(), name);
    }
    names
}

fn read(
    bytes: &[u8],
    folder: &Path,
    in_project: Option<InProject<'_>>,
    picks: &[Pick],
) -> Result<Vec<Model>, ModelError> {
    let gltf::Gltf { document, blob } = read_gltf(bytes)?;
    // Checked here, not left to `gltf`, so nothing outside `folder` is read
    // and a missing file is named.
    for uri in external_files(&document) {
        if !folder.join(uri_path(&uri)?).fs_is_file() {
            return Err(ModelError::MissingFile(uri));
        }
    }
    let buffers = gltf::import_buffers(&document, Some(folder), blob)?;

    let mut reader = Reader {
        folder,
        in_project,
        buffers: &buffers,
        images: HashMap::new(),
        primitives: Vec::new(),
        visits: 0,
        embedded: embedded_image_names(&document),
        wanted: None,
        found: HashSet::new(),
        level: 0,
        object: String::new(),
        pieces: collision::Pieces::default(),
        joints: Vec::new(),
        skins: HashMap::new(),
        morph_names: morph::MorphNames::default(),
        texture_images: document
            .textures()
            .map(|texture| texture.source())
            .collect(),
        extensions: material_extensions(bytes),
        beside: Vec::new(),
        chosen: Vec::new(),
        maps_found: Vec::new(),
        warnings: Vec::new(),
    };
    (reader.beside, reader.chosen) = gltf_maps_beside(&document, folder);
    let mut models = Vec::new();
    for pick in picks {
        reader.visits = 0;
        reader.wanted = pick.paths();
        reader.found.clear();
        reader.joints.clear();
        reader.skins.clear();
        reader.morph_names.clear();
        reader.walk(&document)?;
        if let Some(path) = missing(&reader.wanted, &reader.found) {
            return Err(ModelError::NoObject(path));
        }
        let mut model = fit(
            std::mem::take(&mut reader.primitives),
            reader.pieces.take(),
            in_project,
        )?;
        if !reader.joints.is_empty() {
            model.rig = Some(Arc::new(gltf_rig(
                &document,
                &reader.joints,
                fit_matrix(&model),
            )));
        }
        model.morph_targets = std::mem::take(&mut reader.morph_names.targets);
        reader.morph_names.clear();
        model.maps_found = std::mem::take(&mut reader.maps_found);
        model.warnings = std::mem::take(&mut reader.warnings);
        models.push(model);
    }
    Ok(models)
}

/// The packs of maps beside a glTF model in `folder` ([`beside`]), and the
/// one each of its materials takes, by material index.
fn gltf_maps_beside(
    document: &gltf::Document,
    folder: &Path,
) -> (Vec<beside::Pack>, Vec<Option<usize>>) {
    let packs = beside::packs_in(folder);
    if packs.is_empty() {
        return (packs, Vec::new());
    }
    let names: Vec<String> = document
        .materials()
        .map(|material| material.name().unwrap_or_default().to_owned())
        .collect();
    let wanting: Vec<beside::Wanting<'_>> = document
        .materials()
        .zip(&names)
        .map(|(material, name)| {
            let pbr = material.pbr_metallic_roughness();
            beside::Wanting {
                name,
                has_maps: pbr.base_color_texture().is_some()
                    || pbr.metallic_roughness_texture().is_some()
                    || material.normal_texture().is_some()
                    || material.occlusion_texture().is_some()
                    || material.emissive_texture().is_some(),
            }
        })
        .collect();
    let chosen = beside::choose(&packs, &wanting);
    (packs, chosen)
}

/// The skeleton for `joints` (each a node's index and its inverse bind
/// matrix): their nodes and every node above them, parents first, each
/// resting where its node is.
fn gltf_rig(document: &gltf::Document, joints: &[(usize, Mat4)], fit: Mat4) -> Rig {
    let (bones, index_of) = gltf_bones(document, joints.iter().map(|&(node, _)| node));
    let joints = joints
        .iter()
        .map(|&(node, inverse_bind)| Joint {
            bone: index_of.get(&node).copied().unwrap_or(0),
            inverse_bind,
        })
        .collect();
    Rig { bones, joints, fit }
}

/// The nodes `wanted` and every node above them, parents first, each
/// resting at its node's transform, and each node's index among them: the
/// bones of a glTF skin, or of the skeleton a file's animations move.
fn gltf_bones(
    document: &gltf::Document,
    wanted: impl IntoIterator<Item = usize>,
) -> (Vec<Bone>, HashMap<usize, usize>) {
    let mut parent_of: HashMap<usize, usize> = HashMap::new();
    for node in document.nodes() {
        for child in node.children() {
            parent_of.insert(child.index(), node.index());
        }
    }
    let mut keep = HashSet::new();
    for node in wanted {
        let mut at = Some(node);
        while let Some(current) = at {
            if !keep.insert(current) {
                break;
            }
            at = parent_of.get(&current).copied();
        }
    }
    let nodes: Vec<gltf::Node> = document.nodes().collect();
    let mut bones = Vec::new();
    let mut index_of: HashMap<usize, usize> = HashMap::new();
    // Tops first, then down the tree, so parents come before children.
    let mut stack: Vec<(usize, Option<usize>, usize)> = nodes
        .iter()
        .filter(|node| !parent_of.contains_key(&node.index()))
        .map(|node| (node.index(), None, 0))
        .rev()
        .collect();
    while let Some((node, parent, depth)) = stack.pop() {
        if depth > MAX_NODE_DEPTH || index_of.contains_key(&node) {
            continue;
        }
        let mut parent = parent;
        if keep.contains(&node) {
            let (translation, rotation, scale) = nodes[node].transform().decomposed();
            index_of.insert(node, bones.len());
            bones.push(Bone {
                name: node_name(&nodes[node]),
                parent,
                rest: BoneTransform {
                    translation: Vec3::from(translation),
                    rotation: glam::Quat::from_array(rotation).normalize(),
                    scale: Vec3::from(scale),
                },
            });
            parent = Some(bones.len() - 1);
        }
        for child in nodes[node].children().collect::<Vec<_>>().into_iter().rev() {
            stack.push((child.index(), parent, depth + 1));
        }
    }
    (bones, index_of)
}

/// The objects in a glTF file: the default scene's nodes, or every mesh
/// if it has no scenes.
fn list(bytes: &[u8]) -> Result<Vec<ModelObject>, ModelError> {
    let document = read_gltf(bytes)?.document;
    let mut visits = 0;
    let mut siblings = Siblings::default();
    let tree = match default_scene(&document) {
        Some(scene) => scene
            .nodes()
            .map(|node| {
                let path = siblings.path("", &node_name(&node));
                list_node(&node, path, 0, &mut visits)
            })
            .collect::<Result<Vec<_>, _>>()?,
        None => document
            .meshes()
            .map(|mesh| {
                let name = mesh_name(&mesh);
                let (triangles, materials) = mesh_summary(&mesh);
                Listed {
                    object: ModelObject {
                        path: siblings.path("", &name),
                        name,
                        depth: 0,
                        triangles,
                        materials,
                    },
                    children: Vec::new(),
                }
            })
            .collect(),
    };
    Ok(objects::flatten(tree))
}

fn list_node(
    node: &gltf::Node,
    path: String,
    depth: usize,
    visits: &mut usize,
) -> Result<Listed, ModelError> {
    *visits += 1;
    if depth > MAX_NODE_DEPTH || *visits > MAX_NODE_VISITS {
        return Err(ModelError::TooDeep);
    }
    let (triangles, materials) = node
        .mesh()
        .map(|mesh| mesh_summary(&mesh))
        .unwrap_or_default();
    let mut siblings = Siblings::default();
    let children = node
        .children()
        .map(|child| {
            let child_path = siblings.path(&path, &node_name(&child));
            list_node(&child, child_path, depth + 1, visits)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Listed {
        object: ModelObject {
            path,
            name: node_name(node),
            depth,
            triangles,
            materials,
        },
        children,
    })
}

/// How many triangles a mesh has, and its materials' names.
fn mesh_summary(mesh: &gltf::Mesh) -> (usize, Vec<String>) {
    let mut triangles = 0;
    let mut materials: Vec<String> = Vec::new();
    for primitive in mesh.primitives() {
        if primitive.mode() != Mode::Triangles {
            continue;
        }
        let corners = primitive
            .indices()
            .or_else(|| primitive.get(&gltf::Semantic::Positions))
            .map_or(0, |accessor| accessor.count());
        triangles += corners / 3;
        let material = primitive.material();
        let name = match (material.name(), material.index()) {
            (Some(name), _) => name.to_owned(),
            (None, Some(index)) => format!("Material {index}"),
            (None, None) => "Default".to_owned(),
        };
        if !materials.contains(&name) {
            materials.push(name);
        }
    }
    (triangles, materials)
}

fn default_scene(document: &gltf::Document) -> Option<gltf::Scene<'_>> {
    document
        .default_scene()
        .or_else(|| document.scenes().next())
}

/// A node's name, or its mesh's, or its number.
fn node_name(node: &gltf::Node) -> String {
    node.name()
        .or_else(|| node.mesh().and_then(|mesh| mesh.name()))
        .map_or_else(|| format!("Node {}", node.index()), str::to_owned)
}

fn mesh_name(mesh: &gltf::Mesh) -> String {
    mesh.name()
        .map_or_else(|| format!("Mesh {}", mesh.index()), str::to_owned)
}

/// True if the object at `path` is in `wanted` (or everything is wanted),
/// or is a wanted object's `_LOD1` or `_LOD2` copy or `_COL` collision
/// piece, which come with it.
/// A wanted path met is added to `found`.
fn want(wanted: &Option<HashSet<String>>, found: &mut HashSet<String>, path: &str) -> bool {
    match wanted {
        None => true,
        Some(wanted) if wanted.contains(path) => {
            found.insert(path.to_owned());
            true
        }
        Some(wanted) => lod::full_path(path)
            .or_else(|| collision::owner_path(path))
            .is_some_and(|full| wanted.contains(full)),
    }
}

/// The first wanted path, alphabetically, that wasn't found.
fn missing(wanted: &Option<HashSet<String>>, found: &HashSet<String>) -> Option<String> {
    wanted
        .iter()
        .flatten()
        .filter(|path| !found.contains(*path))
        .min()
        .cloned()
}

/// The URIs of the files a model uses (buffers and textures), leaving out
/// data embedded in the file itself (`data:` URIs).
fn external_files(document: &gltf::Document) -> Vec<String> {
    let buffers = document
        .buffers()
        .filter_map(|buffer| match buffer.source() {
            gltf::buffer::Source::Uri(uri) => Some(uri),
            gltf::buffer::Source::Bin => None,
        });
    let images = document.images().filter_map(|image| match image.source() {
        gltf::image::Source::Uri { uri, .. } => Some(uri),
        gltf::image::Source::View { .. } => None,
    });
    buffers
        .chain(images)
        .filter(|uri| !uri.starts_with("data:"))
        .filter(|uri| cooked_images::cooked_image_hash(uri).is_none())
        .map(str::to_owned)
        .collect()
}

/// A model's relative URI (with `%20` and the like decoded) as a path
/// inside the model's folder.
fn uri_path(uri: &str) -> Result<PathBuf, ModelError> {
    percent_decode(uri)
        .as_deref()
        .and_then(crate::safe_path)
        .ok_or_else(|| ModelError::OutsideFolder(uri.to_owned()))
}

/// Decodes `%XX` escapes, or `None` if they're broken or not UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// Walks the node tree, collecting each mesh's triangles in model space.
struct Reader<'a> {
    folder: &'a Path,
    /// Where the model is in its project, for cooked copies.
    in_project: Option<InProject<'a>>,
    buffers: &'a [gltf::buffer::Data],
    /// Textures decoded so far, by image index, so shared ones decode once.
    images: HashMap<usize, Arc<Image>>,
    primitives: Vec<Primitive>,
    visits: usize,
    /// The file names importing gives embedded images (see
    /// [`embedded_image_names`]).
    embedded: HashMap<usize, String>,
    /// The paths of the objects to draw, or `None` for all of them.
    wanted: Option<HashSet<String>>,
    /// The wanted paths seen so far.
    found: HashSet<String>,
    /// The level of detail of the objects being read (see [`lod::level_of`]).
    level: u8,
    /// The object being read, its copies' too ([`lod::object_path`]).
    object: String,
    /// The collision pieces read (see [`collision`]).
    pieces: collision::Pieces,
    /// The skins' joints so far, each a node and its inverse bind matrix,
    /// and where each skin's start in them.
    joints: Vec<(usize, Mat4)>,
    skins: HashMap<usize, u16>,
    /// The blend shapes' names so far (see [`morph`]).
    morph_names: morph::MorphNames,
    /// Each texture's image, by texture index, for textures a material's
    /// `extras` name (a skin's defined normal map).
    texture_images: Vec<gltf::Image<'a>>,
    /// Each material's sheen and anisotropy, by material index.
    extensions: Vec<MaterialExtensions>,
    /// The packs of maps beside the model ([`beside`]).
    beside: Vec<beside::Pack>,
    /// The pack each material takes, by material index.
    chosen: Vec<Option<usize>>,
    /// What this model's materials were given from them, once each.
    maps_found: Vec<MapsFound>,
    /// Problems that didn't stop it loading ([`Model::warnings`]).
    warnings: Vec<String>,
}

impl Reader<'_> {
    /// The project folder, where cooked textures are looked for.
    fn project(&self) -> Option<&Path> {
        self.in_project.map(|in_project| in_project.project)
    }

    /// Collects the wanted meshes in the default scene, or every mesh if
    /// the file has no scenes.
    fn walk(&mut self, document: &gltf::Document) -> Result<(), ModelError> {
        let mut siblings = Siblings::default();
        match default_scene(document) {
            Some(scene) => {
                for node in scene.nodes() {
                    let path = siblings.path("", &node_name(&node));
                    self.node(&node, Mat4::IDENTITY, 0, &path)?;
                }
            }
            // A file with no scenes: draw every mesh where it is.
            None => {
                for mesh in document.meshes() {
                    let path = siblings.path("", &mesh_name(&mesh));
                    if want(&self.wanted, &mut self.found, &path) {
                        let outer = self.pieces.enter(&mesh_name(&mesh));
                        self.mesh(&mesh, Mat4::IDENTITY, None)?;
                        self.pieces.leave(outer);
                    }
                }
            }
        }
        Ok(())
    }

    fn node(
        &mut self,
        node: &gltf::Node,
        parent: Mat4,
        depth: usize,
        path: &str,
    ) -> Result<(), ModelError> {
        self.visits += 1;
        if depth > MAX_NODE_DEPTH || self.visits > MAX_NODE_VISITS {
            return Err(ModelError::TooDeep);
        }
        let transform = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        // Everything inside a `_LOD1` node is part of that copy.
        let outer = self.level;
        self.level = self.level.max(lod::level_of(&node_name(node)));
        // Outside a copy, each object is its own; inside one, the object
        // the copy is of.
        let outer_object =
            (outer == 0).then(|| std::mem::replace(&mut self.object, lod::object_path(path)));
        // And everything inside a `_COL` node is part of that piece.
        let outer_piece = self.pieces.enter(&node_name(node));
        if let Some(mesh) = node.mesh()
            && want(&self.wanted, &mut self.found, path)
        {
            // A skinned mesh is where its joints put it: its node's own
            // transform doesn't count (glTF's rule). A piece isn't skinned.
            let skin = node.skin().filter(|_| !self.pieces.reading());
            match skin.and_then(|skin| self.skin(&skin)) {
                Some(first) => self.mesh(&mesh, Mat4::IDENTITY, Some(first))?,
                None => self.mesh(&mesh, transform, None)?,
            }
        }
        let mut siblings = Siblings::default();
        for child in node.children() {
            let child_path = siblings.path(path, &node_name(&child));
            self.node(&child, transform, depth + 1, &child_path)?;
        }
        self.level = outer;
        if let Some(object) = outer_object {
            self.object = object;
        }
        self.pieces.leave(outer_piece);
        Ok(())
    }

    /// Where `skin`'s joints start in the model's, added the first time.
    /// `None` if there'd be more joints than a vertex can name.
    fn skin(&mut self, skin: &gltf::Skin) -> Option<u16> {
        if let Some(&first) = self.skins.get(&skin.index()) {
            return Some(first);
        }
        let first = u16::try_from(self.joints.len()).ok()?;
        let count = skin.joints().count();
        u16::try_from(self.joints.len() + count).ok()?;
        let buffers = self.buffers;
        let inverse: Vec<Mat4> = skin
            .reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()))
            .read_inverse_bind_matrices()
            .map(|matrices| matrices.map(|m| Mat4::from_cols_array_2d(&m)).collect())
            .unwrap_or_default();
        for (k, joint) in skin.joints().enumerate() {
            let matrix = inverse.get(k).copied().unwrap_or(Mat4::IDENTITY);
            self.joints.push((joint.index(), matrix));
        }
        self.skins.insert(skin.index(), first);
        Some(first)
    }

    fn mesh(
        &mut self,
        mesh: &gltf::Mesh,
        transform: Mat4,
        skin: Option<u16>,
    ) -> Result<(), ModelError> {
        // Normals are turned by the inverse transpose, so they stay
        // perpendicular to stretched surfaces.
        let normal_matrix = Mat3::from_mat4(transform).inverse().transpose();
        // A mirrored node turns triangles inside out: swapping two corners
        // turns them back.
        let mirrored = transform.determinant() < 0.0;
        for primitive in mesh.primitives() {
            // Points and lines have no surface to draw.
            if primitive.mode() != Mode::Triangles {
                continue;
            }
            let buffers = self.buffers;
            let reader = primitive
                .reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()));

            let positions: Vec<[f32; 3]> = reader
                .read_positions()
                .ok_or(ModelError::NoPositions)?
                .map(|p| transform.transform_point3(Vec3::from(p)).to_array())
                .collect();
            // A collision piece is only its corners.
            if self.pieces.reading() {
                self.pieces.add(positions);
                continue;
            }
            let count = positions.len();
            let mut indices: Vec<u32> = match reader.read_indices() {
                Some(indices) => indices.into_u32().collect(),
                None => (0..count as u32).collect(),
            };
            indices.truncate(indices.len() / 3 * 3);
            if indices.iter().any(|&index| index as usize >= count) {
                return Err(ModelError::BadIndex);
            }
            if mirrored {
                for triangle in indices.as_chunks_mut::<3>().0 {
                    triangle.swap(1, 2);
                }
            }

            let normals: Vec<[f32; 3]> = reader
                .read_normals()
                .map(|normals| {
                    normals
                        .map(|n| {
                            (normal_matrix * Vec3::from(n))
                                .normalize_or_zero()
                                .to_array()
                        })
                        .collect()
                })
                .filter(|normals: &Vec<[f32; 3]>| normals.len() == count)
                .unwrap_or_else(|| smooth_normals(&positions, &indices));

            let (mut material, uv_set) = self.material(&primitive.material())?;
            // Without a texture, the first set is kept anyway, so the Model
            // Studio reads back the uvs it unwrapped (Phase 58).
            let uvs: Vec<[f32; 2]> = reader
                .read_tex_coords(uv_set.unwrap_or(0))
                .map(|uvs| uvs.into_f32().collect())
                .filter(|uvs: &Vec<[f32; 2]>| uvs.len() == count)
                .unwrap_or_default();
            // A texture needs coordinates to be placed by.
            if uvs.is_empty() {
                material.remove_textures();
            }
            let regions = reader
                .read_tex_coords(1)
                .map(|uvs| region_map(uvs.into_f32(), count))
                .unwrap_or_default();
            // A fitted garment's place on the body's skin: an attribute
            // of our own (glTF keeps `_NAME` for applications).
            let skin_uvs: Vec<[f32; 2]> = primitive
                .get(&gltf::Semantic::Extras(SKIN_UV_ATTRIBUTE[1..].to_owned()))
                .filter(|accessor| {
                    accessor.dimensions() == gltf::accessor::Dimensions::Vec2
                        && accessor.data_type() == gltf::accessor::DataType::F32
                })
                .and_then(|accessor| {
                    gltf::accessor::Iter::<[f32; 2]>::new(accessor, |buffer| {
                        buffers.get(buffer.index()).map(|data| data.0.as_slice())
                    })
                })
                .map(|uvs| uvs.collect())
                .filter(|uvs: &Vec<[f32; 2]>| uvs.len() == count)
                .unwrap_or_default();
            let colors: Vec<[f32; 4]> = reader
                .read_colors(0)
                .map(|colors| colors.into_rgba_f32().collect())
                .filter(|colors: &Vec<[f32; 4]>| colors.len() == count)
                .unwrap_or_default();

            // Each corner's 4 joints (the skin's numbers after the ones
            // before it) and weights, adding up to 1.
            let (mut joints, mut weights) = (Vec::new(), Vec::new());
            if let Some(first) = skin {
                let total = self.joints.len();
                let read_joints: Vec<[u16; 4]> = reader
                    .read_joints(0)
                    .map(|j| j.into_u16().collect())
                    .unwrap_or_default();
                let read_weights: Vec<[f32; 4]> = reader
                    .read_weights(0)
                    .map(|w| w.into_f32().collect())
                    .unwrap_or_default();
                if read_joints.len() == count && read_weights.len() == count {
                    for (indices, values) in read_joints.into_iter().zip(read_weights) {
                        let mut kept = [0.0; 4];
                        let mut moved = [0u16; 4];
                        for slot in 0..4 {
                            let joint = usize::from(first) + usize::from(indices[slot]);
                            if joint < total && values[slot].is_finite() && values[slot] > 0.0 {
                                moved[slot] = joint as u16;
                                kept[slot] = values[slot];
                            }
                        }
                        let sum: f32 = kept.iter().sum();
                        if sum > 1e-6 {
                            kept = kept.map(|w| w / sum);
                        }
                        joints.push(moved);
                        weights.push(kept);
                    }
                }
            }

            // Each morph target's moves and normal changes, placed as the
            // corners are: read one at a time and kept sparse, since a
            // character's body has hundreds, each as long as its mesh
            // (all of them at once took 350 MB to load one body).
            // A shape may be stored as floats or, smaller, as normalized
            // 16- or 8-bit numbers (KHR_mesh_quantization): `shape_deltas`.
            let get =
                |buffer: gltf::Buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice());
            let targets = primitive.morph_targets().map(move |target| {
                let moved = target
                    .positions()
                    .and_then(|accessor| shape_deltas(accessor, get))
                    .map(|deltas| {
                        deltas
                            .into_iter()
                            .map(|d| transform.transform_vector3(Vec3::from(d)))
                            .collect()
                    })
                    .unwrap_or_default();
                let turned = target
                    .normals()
                    .and_then(|accessor| shape_deltas(accessor, get))
                    .map(|deltas| {
                        deltas
                            .into_iter()
                            .map(|d| normal_matrix * Vec3::from(d))
                            .collect()
                    });
                (moved, turned)
            });
            let morphs = self.morphs(mesh, targets, (&positions, &normals, &indices));

            self.primitives.push(Primitive {
                key: new_key(),
                positions,
                normals,
                uvs,
                tangents: Vec::new(),
                regions,
                skin_uvs,
                colors,
                indices,
                material,
                joints,
                weights,
                morphs,
                anchors: Vec::new(),
                strands: Vec::new(),
                lods: Vec::new(),
                clusters: None,
                level: self.level,
                object: self.object.clone(),
            });
        }
        Ok(())
    }

    /// The blend shapes (glTF morph targets) of one primitive of `mesh`,
    /// each `targets` entry its moves and normal changes per corner, whose
    /// corners are `positions`, `normals` and `indices`, all placed alike.
    /// A shape's name is the mesh's `extras.targetNames` entry (Blender
    /// writes its shape keys' names there), else `<mesh>.<n>`.
    fn morphs(
        &mut self,
        mesh: &gltf::Mesh,
        targets: impl Iterator<Item = (Vec<Vec3>, Option<Vec<Vec3>>)>,
        (positions, normals, indices): (&[[f32; 3]], &[[f32; 3]], &[u32]),
    ) -> Vec<PrimitiveMorph> {
        #[derive(serde::Deserialize)]
        struct Extras {
            #[serde(rename = "targetNames")]
            target_names: Option<Vec<String>>,
        }
        let names = mesh
            .extras()
            .as_ref()
            .and_then(|raw| serde_json::from_str::<Extras>(raw.get()).ok())
            .and_then(|extras| extras.target_names)
            .unwrap_or_default();
        let defaults = mesh.weights().unwrap_or(&[]);
        let count = positions.len();
        let mut morphs = Vec::new();
        for (index, (deltas, normal_deltas)) in targets.enumerate() {
            let name = names
                .get(index)
                .filter(|name| !name.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    let mesh_name = mesh.name().unwrap_or("Mesh");
                    format!("{mesh_name}.{index}")
                });
            let Some(target) = self
                .morph_names
                .target(&name, defaults.get(index).copied().unwrap_or(0.0))
            else {
                break;
            };
            let deltas = if deltas.len() == count {
                deltas
            } else {
                vec![Vec3::ZERO; count]
            };
            let normal_deltas = normal_deltas.filter(|deltas| deltas.len() == count);
            if let Some(morph) = morph::sparse(
                target,
                positions,
                normals,
                indices,
                &deltas,
                normal_deltas.as_deref(),
            ) {
                morphs.push(morph);
            }
        }
        morphs
    }

    /// The material and the texture coordinate set its textures use: the
    /// first texture's. Textures placed by another set are left out, since
    /// a primitive is drawn with one.
    fn material(
        &mut self,
        material: &gltf::Material,
    ) -> Result<(ModelMaterial, Option<u32>), ModelError> {
        let index = material.index();
        let pbr = material.pbr_metallic_roughness();
        let base_color = pbr.base_color_texture();
        let metallic_roughness = pbr.metallic_roughness_texture();
        let normal = material.normal_texture();
        let occlusion = material.occlusion_texture();
        let emissive = material.emissive_texture();
        let uv_set = [
            base_color.as_ref().map(|info| info.tex_coord()),
            metallic_roughness.as_ref().map(|info| info.tex_coord()),
            normal.as_ref().map(|info| info.tex_coord()),
            occlusion.as_ref().map(|info| info.tex_coord()),
            emissive.as_ref().map(|info| info.tex_coord()),
        ]
        .into_iter()
        .flatten()
        .next();
        // One transform places every map: the first texture's that has one
        // (`KHR_texture_transform`), unless it moves that texture to
        // another coordinate set.
        let transform = [
            base_color.as_ref(),
            metallic_roughness.as_ref(),
            emissive.as_ref(),
        ]
        .into_iter()
        .flatten()
        .find_map(|info| info.texture_transform())
        .filter(|transform| transform.tex_coord().is_none_or(|set| Some(set) == uv_set));
        // The image of a texture on `uv_set`, decoded.
        let mut image = |texture: Option<(gltf::Texture, u32)>| match texture {
            Some((texture, set)) if Some(set) == uv_set => self.image(&texture.source()).map(Some),
            _ => Ok(None),
        };
        let base_color_texture = image(base_color.map(|i| (i.texture(), i.tex_coord())))?;
        // glTF keeps roughness in green and metalness in blue.
        let metallic_roughness = image(metallic_roughness.map(|i| (i.texture(), i.tex_coord())))?;
        let normal_scale = normal.as_ref().map_or(1.0, |info| info.scale());
        let normal_texture = image(normal.map(|i| (i.texture(), i.tex_coord())))?;
        let occlusion_strength = occlusion.as_ref().map_or(1.0, |info| info.strength());
        // Occlusion is in red, often in the same image as metalness and
        // roughness (an "ORM" texture).
        let occlusion_texture = image(occlusion.map(|i| (i.texture(), i.tex_coord())))?
            .map(|image| ChannelTexture::new(image, Channel::Red));
        let emissive_texture = image(emissive.map(|i| (i.texture(), i.tex_coord())))?;
        // A skin's defined normal map is placed like its normal map, so it
        // is read only where the normal map is.
        let (shading, defined) = shading_of(material.extras());
        let defined_normal_texture = match defined.and_then(|i| self.texture_images.get(i)) {
            Some(source) if normal_texture.is_some() => Some(self.image(&source.clone())?),
            _ => None,
        };
        // Its makeup and marking masks (ADR-0042): placed like the base
        // colour map, all three or none.
        let mut skin_masks = Vec::new();
        if base_color_texture.is_some() {
            for index in skin_masks_of(material.extras()) {
                match self.texture_images.get(index) {
                    Some(source) => skin_masks.push(self.image(&source.clone())?),
                    None => {
                        skin_masks.clear();
                        break;
                    }
                }
            }
        }
        // A face's wrinkles: placed like the base colour map, on skin.
        let mut wrinkles = None;
        if base_color_texture.is_some()
            && shading == ModelShading::Skin
            && let Some((index, slope, regions)) = wrinkles_of(material.extras())
            && let Some(source) = self.texture_images.get(index)
        {
            wrinkles = Some(ModelWrinkles {
                map: self.image(&source.clone())?,
                slope,
                regions,
            });
        }
        // A hair card atlas's data and flow maps: placed like the base
        // colour map, so read only where it is.
        let (hair_data, hair_flow) = hair_maps_of(material.extras());
        let mut hair_maps = [None, None];
        if base_color_texture.is_some() {
            for (map, index) in hair_maps.iter_mut().zip([hair_data, hair_flow]) {
                if let Some(source) = index.and_then(|i| self.texture_images.get(i)) {
                    *map = Some(self.image(&source.clone())?);
                }
            }
        }
        let [hair_data_texture, hair_flow_texture] = hair_maps;
        let extensions = material
            .index()
            .and_then(|index| self.extensions.get(index))
            .copied()
            .unwrap_or_default();
        let look = surface_of(material.extras());
        let material = ModelMaterial {
            name: material.name().unwrap_or_default().to_owned(),
            base_color: pbr.base_color_factor(),
            metalness: pbr.metallic_factor(),
            roughness: pbr.roughness_factor(),
            emissive: material.emissive_factor(),
            alpha_mode: match material.alpha_mode() {
                gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
                gltf::material::AlphaMode::Mask => AlphaMode::Mask {
                    cutoff: material.alpha_cutoff().unwrap_or(0.5),
                },
                gltf::material::AlphaMode::Blend => AlphaMode::Blend,
            },
            base_color_texture,
            // glTF's normal maps are OpenGL's, but a file named as
            // DirectX's (`_NormalDX.png`, as the Model Studio bakes them)
            // is read as one, as an FBX's is.
            normal_flip_green: normal_texture
                .as_ref()
                .and_then(|image| image.file.as_deref())
                .is_some_and(|file| {
                    maps::role_from_name(file) == Some(maps::Role::Normal { flip_green: true })
                }),
            normal_texture,
            normal_scale,
            metalness_texture: metallic_roughness
                .clone()
                .map(|image| ChannelTexture::new(image, Channel::Blue)),
            roughness_texture: metallic_roughness
                .map(|image| ChannelTexture::new(image, Channel::Green)),
            occlusion_texture,
            occlusion_strength,
            emissive_texture,
            opacity_texture: None,
            specular_texture: None,
            uv_scale: transform.as_ref().map_or([1.0, 1.0], |t| t.scale()),
            uv_rotation: transform.as_ref().map_or(0.0, |t| t.rotation()),
            uv_offset: transform.as_ref().map_or([0.0, 0.0], |t| t.offset()),
            double_sided: material.double_sided(),
            shading,
            defined_normal_texture,
            skin_masks,
            hair_data_texture,
            hair_flow_texture,
            sheen: extensions.sheen,
            anisotropy: extensions.anisotropy,
            clear_coat: extensions.clear_coat,
            hair_shell: hair_shell_of(material.extras()),
            retroreflection: retroreflection_of(material.extras()),
            mouth_shade: mouth_shade_of(material.extras()),
            wrinkles,
            ..wind_of(material.extras())
        };
        let material = match look {
            Some((surface, scale)) if transform.is_none() => ModelMaterial {
                surface,
                uv_scale: [scale; 2],
                ..material
            },
            Some((surface, _)) => ModelMaterial {
                surface,
                ..material
            },
            None => material,
        };
        let mut material = material;
        material.names_win();
        self.beside_maps(index, &mut material);
        Ok((material, uv_set))
    }

    /// Gives material `index` the maps beside the model that are for it
    /// ([`beside`]), where it has none from the file.
    fn beside_maps(&mut self, index: Option<usize>, material: &mut ModelMaterial) {
        let Some(pack) = index
            .and_then(|index| self.chosen.get(index).copied().flatten())
            .map(|pack| self.beside[pack].clone())
        else {
            return;
        };
        let (folder, in_project) = (self.folder, self.in_project);
        let mut unreadable = Vec::new();
        let found = pack.fill(material, |file| {
            match file_image(in_project, folder, file) {
                Ok(image) => Some(image),
                Err(reason) => {
                    unreadable.push(format!(
                        "is drawn without the map `{file}` beside it: {reason}"
                    ));
                    None
                }
            }
        });
        for warning in unreadable {
            if !self.warnings.contains(&warning) {
                self.warnings.push(warning);
            }
        }
        if !self
            .maps_found
            .iter()
            .any(|seen| seen.material == found.material)
        {
            self.maps_found.push(found);
        }
    }

    /// `image` from its cooked copy, if it has a current one: a file it
    /// names, or the file importing copied an embedded image out to.
    fn cooked_image(&self, image: &gltf::Image) -> Option<Arc<Image>> {
        match image.source() {
            // Left out of a built game's model for its cooked copy (P2.3).
            gltf::image::Source::Uri { uri, .. }
                if cooked_images::cooked_image_hash(uri).is_some() =>
            {
                let in_project = self.in_project?;
                let hash = cooked_images::cooked_image_hash(uri)?;
                let file = format!(
                    "{}/{}",
                    crate::import::TEXTURES_FOLDER,
                    self.embedded.get(&image.index())?
                );
                cooked::cooked_in_model_by_hash(
                    in_project.project,
                    in_project.relative,
                    hash,
                    Some(file),
                )
            }
            gltf::image::Source::Uri { uri, .. } if !uri.starts_with("data:") => {
                cooked_texture(self.in_project, self.folder, &percent_decode(uri)?, None)
            }
            gltf::image::Source::Uri { uri, .. } => {
                let bytes = data_uri(uri)?;
                let file = format!(
                    "{}/{}",
                    crate::import::TEXTURES_FOLDER,
                    self.embedded.get(&image.index())?
                );
                cooked_texture(self.in_project, self.folder, &file, Some(&bytes))
            }
            gltf::image::Source::View { view, .. } => {
                let bytes = self
                    .buffers
                    .get(view.buffer().index())?
                    .get(view.offset()..view.offset() + view.length())?;
                let file = format!(
                    "{}/{}",
                    crate::import::TEXTURES_FOLDER,
                    self.embedded.get(&image.index())?
                );
                cooked_texture(self.in_project, self.folder, &file, Some(bytes))
            }
        }
    }

    fn image(&mut self, image: &gltf::Image) -> Result<Arc<Image>, ModelError> {
        if let Some(decoded) = self.images.get(&image.index()) {
            return Ok(decoded.clone());
        }
        if crate::headless::model_images_left_out() {
            let stand_in = crate::headless::shared_stand_in(None);
            self.images.insert(image.index(), stand_in.clone());
            return Ok(stand_in);
        }
        // Packs embed the same texture in many models, and kits exported as
        // `.gltf` files point many models at the same texture files: each is
        // decoded and uploaded once however many models use it.
        let embedded = match image.source() {
            gltf::image::Source::View { view, .. } => self
                .buffers
                .get(view.buffer().index())
                .and_then(|buffer| buffer.get(view.offset()..view.offset() + view.length()))
                .map(|bytes| embedded_key(self.project(), bytes)),
            gltf::image::Source::Uri { uri, .. }
                if cooked_images::cooked_image_hash(uri).is_some() =>
            {
                None
            }
            gltf::image::Source::Uri { uri, .. } if !uri.starts_with("data:") => {
                percent_decode(uri).map(|file| referenced_key(self.project(), self.folder, &file))
            }
            gltf::image::Source::Uri { .. } => None,
        };
        if let Some(shared) = embedded.and_then(shared_embedded) {
            self.images.insert(image.index(), shared.clone());
            return Ok(shared);
        }
        if let Some(cooked) = self.cooked_image(image) {
            let cooked = match embedded {
                Some(key) => share_embedded(key, cooked),
                None => cooked,
            };
            self.images.insert(image.index(), cooked.clone());
            return Ok(cooked);
        }
        let data = gltf::image::Data::from_source(image.source(), Some(self.folder), self.buffers)?;
        let name = match (image.name(), image.source()) {
            (Some(name), _) => name.to_owned(),
            (None, gltf::image::Source::Uri { uri, .. }) if !uri.starts_with("data:") => {
                uri.to_owned()
            }
            _ => format!("image {}", image.index()),
        };
        let rgba = to_rgba8(&data).ok_or(ModelError::BadTexture(name))?;
        let file = match image.source() {
            gltf::image::Source::Uri { uri, .. } if !uri.starts_with("data:") => {
                percent_decode(uri)
            }
            _ => self
                .embedded
                .get(&image.index())
                .map(|name| format!("{}/{name}", crate::import::TEXTURES_FOLDER)),
        };
        let origin = match image.source() {
            gltf::image::Source::Uri { uri, .. } if !uri.starts_with("data:") => {
                file_origin(self.project(), self.folder, file.as_deref())
            }
            _ => ImageOrigin::Unknown,
        };
        let decoded = Arc::new(Image {
            file,
            origin,
            ..Image::new(data.width, data.height, rgba)
        });
        let decoded = match embedded {
            Some(key) => share_embedded(key, decoded),
            None => decoded,
        };
        self.images.insert(image.index(), decoded.clone());
        Ok(decoded)
    }
}

/// Decoded embedded images still in use, by their project and encoded
/// bytes. Weak, so an image goes when the last model using it does. Only
/// shared within a project: a cooked image reads its pixels back from its
/// own project's files, which another project may not have.
static EMBEDDED_IMAGES: LazyLock<Mutex<HashMap<EmbeddedKey, Weak<Image>>>> =
    LazyLock::new(Default::default);

type EmbeddedKey = (usize, u64);

fn embedded_key(project: Option<&Path>, bytes: &[u8]) -> EmbeddedKey {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    project.hash(&mut hasher);
    bytes.hash(&mut hasher);
    (bytes.len(), hasher.finish())
}

/// The key of a texture file a model names (a `.gltf`'s `uri`), shared by
/// every model in the same folder that names it the same way (the image
/// keeps the name it was given), and told apart from embedded bytes by its
/// tag. A file changed on disk since it was read keys anew by its modified
/// time, so a re-exported texture isn't the old one.
fn referenced_key(project: Option<&Path>, folder: &Path, name: &str) -> EmbeddedKey {
    referenced_file_key(project, name, &folder.join(name))
}

/// [`referenced_key`] for the texture file at `file` that a model names
/// `name`: the same key whether the model was imported from its `.gltf`
/// or read back from the import cache (`cooked_model.rs`), so the two
/// share one image too.
fn referenced_file_key(project: Option<&Path>, name: &str, file: &Path) -> EmbeddedKey {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    project.hash(&mut hasher);
    "referenced file".hash(&mut hasher);
    name.hash(&mut hasher);
    let file = axcenity_platform::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    file.hash(&mut hasher);
    axcenity_platform::fs::metadata(&file)
        .and_then(|meta| meta.modified())
        .ok()
        .hash(&mut hasher);
    (0, hasher.finish())
}

fn shared_embedded(key: EmbeddedKey) -> Option<Arc<Image>> {
    EMBEDDED_IMAGES.lock().ok()?.get(&key)?.upgrade()
}

/// Keeps `image` for the next model embedding the same bytes, and returns
/// the image to use: one kept already, if another model loading at the
/// same time decoded those bytes first (packs' models load together on the
/// asset threads, and each copy kept would be uploaded again), else
/// `image`.
fn share_embedded(key: EmbeddedKey, image: Arc<Image>) -> Arc<Image> {
    let Ok(mut images) = EMBEDDED_IMAGES.lock() else {
        return image;
    };
    if let Some(first) = images.get(&key).and_then(Weak::upgrade) {
        return first;
    }
    images.retain(|_, image| image.strong_count() > 0);
    images.insert(key, Arc::downgrade(&image));
    image
}

/// The pixels as 8-bit RGBA, whatever the image's format, or `None` if
/// there are too few or too many of them.
fn to_rgba8(data: &gltf::image::Data) -> Option<Vec<u8>> {
    // How many channels each pixel has, and how many bytes each channel takes.
    let (channels, bytes) = match data.format {
        Format::R8 => (1, 1),
        Format::R8G8 => (2, 1),
        Format::R8G8B8 => (3, 1),
        Format::R8G8B8A8 => (4, 1),
        Format::R16 => (1, 2),
        Format::R16G16 => (2, 2),
        Format::R16G16B16 => (3, 2),
        Format::R16G16B16A16 => (4, 2),
        Format::R32G32B32FLOAT => (3, 4),
        Format::R32G32B32A32FLOAT => (4, 4),
    };
    let pixels = data.width as usize * data.height as usize;
    if pixels == 0 || data.pixels.len() != pixels * channels * bytes {
        return None;
    }
    // One channel as a byte. `image` stores wider channels in the machine's
    // own byte order.
    let channel = |at: usize| -> u8 {
        let raw = &data.pixels[at * bytes..][..bytes];
        match bytes {
            1 => raw[0],
            2 => (u16::from_ne_bytes([raw[0], raw[1]]) >> 8) as u8,
            _ => {
                let value = f32::from_ne_bytes([raw[0], raw[1], raw[2], raw[3]]);
                (value.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        }
    };
    let mut rgba = Vec::with_capacity(pixels * 4);
    for pixel in 0..pixels {
        let at = pixel * channels;
        // Grey images repeat their one channel as red, green and blue.
        let rgba_pixel = match channels {
            1 => [channel(at), channel(at), channel(at), 255],
            2 => [channel(at), channel(at), channel(at), channel(at + 1)],
            3 => [channel(at), channel(at + 1), channel(at + 2), 255],
            _ => [
                channel(at),
                channel(at + 1),
                channel(at + 2),
                channel(at + 3),
            ],
        };
        rgba.extend_from_slice(&rgba_pixel);
    }
    Some(rgba)
}

/// Decodes a PNG, JPEG, TGA or BMP texture. TGA files have no signature to
/// recognize, so the name's extension decides when the content can't.
pub(crate) fn decode_image(bytes: &[u8], name: &str) -> Result<Image, String> {
    let format = image::guess_format(bytes)
        .or_else(|_| image::ImageFormat::from_path(name))
        .map_err(|_| "only PNG, JPEG, TGA and BMP textures can be used".to_owned())?;
    let rgba = image::load_from_memory_with_format(bytes, format)
        .map_err(|err| match err {
            image::ImageError::Unsupported(_) => {
                "only PNG, JPEG, TGA and BMP textures can be used".to_owned()
            }
            err => err.to_string(),
        })?
        .into_rgba8();
    if rgba.width() == 0 || rgba.height() == 0 {
        return Err("it has no pixels".to_owned());
    }
    Ok(Image::new(rgba.width(), rgba.height(), rgba.into_raw()))
}

/// The glTF attribute a fitted garment's [`Primitive::skin_uvs`] are kept
/// in (two floats a corner).
pub const SKIN_UV_ATTRIBUTE: &str = "_AXCENITY_SKIN_UV";

/// A character body's region map read from its second texture coordinates
/// (`Primitive::regions`): each corner's `u` is `(index + 0.5) / 16` and
/// its `v` is 0.5. Anything else (a lightmap's coordinates, a count that
/// doesn't match the corners) is no region map, and gives none.
fn region_map(uvs: impl Iterator<Item = [f32; 2]>, count: usize) -> Vec<u8> {
    let mut regions = Vec::with_capacity(count);
    for [u, v] in uvs {
        let cell = u * 16.0 - 0.5;
        let index = cell.round();
        if (v - 0.5).abs() > 1e-3 || (cell - index).abs() > 1e-2 || !(0.0..16.0).contains(&index) {
            return Vec::new();
        }
        regions.push(index as u8);
    }
    if regions.len() == count {
        regions
    } else {
        Vec::new()
    }
}

/// Normals for a mesh that has none: each corner gets the average of the
/// triangles around it, weighted by their area.
fn smooth_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut sums = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(positions[triangle[i] as usize]));
        // The cross product's length is twice the area, so bigger triangles count more.
        let facing = (b - a).cross(c - a);
        for &index in triangle {
            sums[index as usize] += facing;
        }
    }
    sums.into_iter()
        .map(|sum| sum.normalize_or(Vec3::Y).to_array())
        .collect()
}

/// Tangents for a normal map (see [`Primitive::tangents`]): each corner
/// gets the average U and V directions of the triangles around it,
/// weighted by their area, made perpendicular to its normal. Public so the
/// Model Studio's baker puts its normal maps in the same frames.
pub fn tangents(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
) -> Vec<[f32; 4]> {
    let mut along_u = vec![Vec3::ZERO; positions.len()];
    let mut along_v = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|i| i as usize);
        let (pa, pb, pc) = (
            Vec3::from(positions[a]),
            Vec3::from(positions[b]),
            Vec3::from(positions[c]),
        );
        let (ua, ub, uc) = (uvs[a], uvs[b], uvs[c]);
        let (e1, e2) = (pb - pa, pc - pa);
        let (du1, dv1) = (ub[0] - ua[0], ub[1] - ua[1]);
        let (du2, dv2) = (uc[0] - ua[0], uc[1] - ua[1]);
        // Solving e = du·U + dv·V for the directions U and V. Scaled by
        // the area (not divided by it), so bigger triangles count more.
        let area = du1 * dv2 - du2 * dv1;
        if area.abs() < 1e-12 {
            continue;
        }
        let sign = area.signum();
        let u = (e1 * dv2 - e2 * dv1) * sign;
        let v = (e2 * du1 - e1 * du2) * sign;
        for i in [a, b, c] {
            along_u[i] += u;
            along_v[i] += v;
        }
    }
    (0..positions.len())
        .map(|i| {
            let n = Vec3::from(normals[i]);
            let t = (along_u[i] - n * n.dot(along_u[i])).normalize_or(n.any_orthonormal_vector());
            // V grows down the texture, so "up" is -V.
            let w = if n.cross(t).dot(-along_v[i]) < 0.0 {
                -1.0
            } else {
                1.0
            };
            [t.x, t.y, t.z, w]
        })
        .collect()
}

/// Fits the primitives into the 1×1×1 cube centered on the origin and
/// makes the model. The full model's primitives decide its box and hull;
/// simpler copies (see [`lod`]) are placed the same way and attached to
/// them, and collision `pieces` (see [`collision`]) are placed the same way.
/// The simpler copies are taken from the mesh cache when it has them, and
/// kept there when they're made (for a model `in_project`).
fn fit(
    primitives: Vec<Primitive>,
    pieces: Vec<Vec<[f32; 3]>>,
    in_project: Option<InProject<'_>>,
) -> Result<Model, ModelError> {
    fit_with(primitives, pieces, Some(in_project), clusters::on())
}

/// [`fit`], with simpler copies only if `simplify` (`Some`), and clusters
/// only if `to_clusters` too.
fn fit_with(
    primitives: Vec<Primitive>,
    pieces: Vec<Vec<[f32; 3]>>,
    simplify: Option<Option<InProject<'_>>>,
    to_clusters: bool,
) -> Result<Model, ModelError> {
    fit_in_order(primitives, pieces, simplify, to_clusters, true)
}

/// [`fit_with`], putting the triangles in vertex cache order when
/// `reorder`.
fn fit_in_order(
    mut primitives: Vec<Primitive>,
    pieces: Vec<Vec<[f32; 3]>>,
    simplify: Option<Option<InProject<'_>>>,
    to_clusters: bool,
    reorder: bool,
) -> Result<Model, ModelError> {
    // A file with only `_LOD1` objects has them as its full model.
    if primitives
        .iter()
        .all(|primitive| primitive.level > 0 && primitive.level != lod::PROXY)
    {
        for primitive in &mut primitives {
            primitive.level = 0;
        }
    }
    let full = |primitive: &&Primitive| primitive.level == 0;
    if primitives
        .iter()
        .filter(full)
        .all(|primitive| primitive.indices.is_empty())
    {
        return Err(ModelError::NoTriangles);
    }
    let corners = primitives
        .iter()
        .filter(full)
        .flat_map(|primitive| &primitive.positions)
        .map(|&p| Vec3::from(p))
        .filter(|p| p.is_finite());
    let (min, max) = corners.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(min, max), p| {
        (min.min(p), max.max(p))
    });
    if !min.cmple(max).all() {
        return Err(ModelError::NoTriangles);
    }
    let size = max - min;
    let center = (min + max) / 2.0;
    // A flat axis (a plane, say) stays flat: there's nothing to stretch.
    let thick = size.cmpgt(Vec3::splat(FLAT));
    let scale = Vec3::select(thick, size.recip(), Vec3::ONE);
    // Shrinking along an axis tips normals toward it, by the inverse amount.
    let normal_scale = Vec3::select(thick, size, Vec3::ONE);

    let mut hull = HashSet::new();
    let mut hull_points = Vec::new();
    for primitive in &mut primitives {
        for position in &mut primitive.positions {
            let fitted = (Vec3::from(*position) - center) * scale;
            *position = fitted.to_array();
            // Each distinct finite corner of the full model once. Bit
            // patterns compare exactly.
            if primitive.level == 0
                && fitted.is_finite()
                && hull.insert(fitted.to_array().map(f32::to_bits))
            {
                hull_points.push(fitted.to_array());
            }
        }
        if !primitive.morphs.is_empty() {
            let before = primitive.normals.clone();
            morph::fit(primitive, &before, scale, normal_scale);
        }
        for normal in &mut primitive.normals {
            *normal = (Vec3::from(*normal) * normal_scale)
                .normalize_or_zero()
                .to_array();
        }
        // Worked out after fitting, so they match the fitted triangles.
        if primitive.material.has_normal_map() && !primitive.uvs.is_empty() {
            primitive.tangents = tangents(
                &primitive.positions,
                &primitive.normals,
                &primitive.uvs,
                &primitive.indices,
            );
        }
    }
    // How deep a mouth's corners lie, on the fitted corners too.
    mouth_fronts(&mut primitives, scale.z);
    // The stand-in, placed as the rest, kept apart.
    let (mut proxy, primitives): (Vec<Primitive>, Vec<Primitive>) = primitives
        .into_iter()
        .partition(|primitive| primitive.level == lod::PROXY);
    for primitive in &mut proxy {
        primitive.level = 0;
    }
    vertex_order::order(&mut proxy);
    let collision = pieces
        .into_iter()
        .map(|piece| {
            piece
                .into_iter()
                .map(|corner| (Vec3::from(corner) - center) * scale)
                .filter(|corner| corner.is_finite())
                .map(|corner| corner.to_array())
                .collect::<Vec<_>>()
        })
        .filter(|piece| !piece.is_empty())
        .collect();
    Ok(Model {
        key: new_key(),
        size: Vec3::select(thick, size, Vec3::ZERO).to_array(),
        center: center.to_array(),
        primitives: {
            let mut primitives = match simplify {
                Some(in_project) => lod::attach_leaving(primitives, in_project, to_clusters),
                None => primitives,
            };
            if reorder {
                vertex_order::order(&mut primitives);
            }
            if let Some(in_project) = simplify.filter(|_| to_clusters) {
                clusters::attach(&mut primitives, in_project);
            }
            primitives
        },
        hull_points,
        collision,
        proxy,
        warnings: Vec::new(),
        maps_found: Vec::new(),
        rig: None,
        morph_targets: Vec::new(),
        identity_pose: Vec::new(),
        drawn_within: 0.0,
    })
}

/// The transform [`fit`] applied to `model`: from the file's space into
/// the 1×1×1 cube.
fn fit_matrix(model: &Model) -> Mat4 {
    let size = Vec3::from(model.size);
    let scale = Vec3::select(size.cmpgt(Vec3::splat(FLAT)), size.recip(), Vec3::ONE);
    Mat4::from_scale(scale) * Mat4::from_translation(-Vec3::from(model.center))
}

/// A shape's change of each corner (a morph target's positions or
/// normals): floats, or normalized signed 16- or 8-bit numbers as
/// KHR_mesh_quantization allows (a 16-bit change is a step of 1/32767 m,
/// about 0.03 mm; the build's `pack_shapes.py` stores new hair and
/// eyewear that way, at half the size). Sparse or not. `None` for any
/// other kind, which the file shouldn't hold.
fn shape_deltas<'a, F>(accessor: gltf::Accessor<'a>, get: F) -> Option<Vec<[f32; 3]>>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'a [u8]>,
{
    use gltf::accessor::{DataType, Dimensions, Iter};
    if accessor.dimensions() != Dimensions::Vec3 {
        return None;
    }
    match (accessor.data_type(), accessor.normalized()) {
        (DataType::F32, _) => Iter::<[f32; 3]>::new(accessor, get).map(|deltas| deltas.collect()),
        (DataType::I16, true) => Iter::<[i16; 3]>::new(accessor, get).map(|deltas| {
            deltas
                .map(|d| d.map(|v| (f32::from(v) / 32767.0).max(-1.0)))
                .collect()
        }),
        (DataType::I8, true) => Iter::<[i8; 3]>::new(accessor, get).map(|deltas| {
            deltas
                .map(|d| d.map(|v| (f32::from(v) / 127.0).max(-1.0)))
                .collect()
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
