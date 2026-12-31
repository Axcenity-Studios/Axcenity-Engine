//! Trees generated from a recipe (foliage plan T1,
//! `docs/research/foliage-grass-seasons.md`): `.axtree` files hold a
//! hierarchy of generators (trunk, branch levels or a grown crown, mesh
//! detail, bark) that [`generate`] grows into limbs ([`skeleton`]: level
//! by level, or `grow.rs`: by space colonization, as every species is) and meshes as continuous tubes ([`mesher`]), giving an ordinary
//! [`Model`] every other system takes as it takes an imported one.
//!
//! Written from published ideas only (stacked growth functions, space
//! colonization, the pipe model of limb radii, rotation-minimizing tube
//! frames): no code of any other generator (Mtree is GPL-3.0; SpeedTree is
//! proprietary).
//!
//! Deterministic: the same recipe and variant give the same mesh on every
//! machine ([`TREE_GENERATOR_VERSION`] changes when the output does).

mod fronds;
mod grow;
pub mod leaves;
pub mod looks;
pub mod mesher;
mod outlines;
mod paint;
pub mod recipe;
pub mod skeleton;

#[cfg(test)]
mod tests;

use axcenity_assets::{AlphaMode, Model, ModelError, ModelMaterial, Primitive};
use glam::Vec3;

pub use leaves::Crown;
pub use looks::{BARK_LOOKS, BarkLook, HEIGHT_RANGE, LEAF_LOOKS, LeafLook};
pub use mesher::{TreeLevel, TreeMesh};
pub use recipe::{
    Bark, BlossomKind, Blossoms, BranchLevel, Curve, FrondKind, Fronds, Growth, GrowthMethod,
    Leaves, LodDetail, MeshDetail, Preset, TreeRecipe, Trunk, UpperBark, textures,
};
pub use skeleton::{Skeleton, Stem};

/// Bump when the same recipe and variant would give a different mesh, so
/// anything kept from an older one (a cooked model) is made again.
pub const TREE_GENERATOR_VERSION: u32 = 51;

/// The sway a generated tree's bark is given ([`ModelMaterial::sway`]): a
/// built-in tree's (`scene/src/foliage.rs`).
pub const TREE_SWAY: f32 = 0.2;

/// The texture files of one of a tree's materials, relative to the
/// recipe's folder.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialTextures {
    pub material: String,
    pub color: Option<String>,
    /// OpenGL-style (green up).
    pub normal: Option<String>,
    /// Occlusion in red, roughness in green, metalness in blue (glTF's
    /// packing), linked as both the model's occlusion and its
    /// metal-roughness map.
    pub orm: Option<String>,
}

/// A grown and meshed tree.
#[derive(Clone, Debug)]
pub struct Tree {
    pub skeleton: Skeleton,
    /// The tree most detailed first, then each simpler copy
    /// ([`MeshDetail::lods`]), each within its triangle budget.
    pub levels: Vec<TreeLevel>,
    /// Where leaves grow: the outer parts of every living limb of the last
    /// level and of the level before ([`Leaves::twig_start`],
    /// [`Leaves::limb_start`]), one place per ring.
    pub leaf_anchors: Vec<LeafAnchor>,
    /// The crown's box, around every place leaves grow.
    pub crown: Crown,
    /// How many leaf clusters the most detailed copy has. Each has the
    /// same triangles, in an order spread evenly over the crown, so the
    /// first `n` clusters' triangles are a thinner crown (a season's
    /// leaf drop).
    pub leaf_clusters: usize,
    /// The stand-in for far shadows and ray tracing
    /// ([`MeshDetail::proxy`]): the thick limbs and a few big crossed cards
    /// on the crown's shell. `None` when the recipe makes none.
    pub proxy: Option<TreeLevel>,
}

/// A place on a limb for leaves: where, which way the limb runs, and how
/// thick it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafAnchor {
    pub position: Vec3,
    pub direction: Vec3,
    pub radius: f32,
    /// How far its limb carries it in the wind (the `G` of its leaves'
    /// colour, `paint.rs`).
    pub sway: f32,
    /// The end of its limb: it always keeps a cluster, so no twig sticks
    /// out of the crown bare.
    pub tip: bool,
}

/// The most of a leafy copy's triangle budget its bark may take (thinner
/// limbs, hidden in the crown anyway, are left out first): the rest is
/// its leaves'.
pub const BARK_SHARE: f32 = 0.5;

/// Tree number `variant` of `recipe`.
pub fn generate(recipe: &TreeRecipe, variant: u32) -> Tree {
    // This seed's own build of the recipe ([`Growth::variety`]).
    let recipe = &*grow::varied(recipe, variant);
    let skeleton = skeleton::grow(recipe, variant);
    let sway = paint::Sway::new(&skeleton);
    // A palm's leaves are its fronds, at the trunk's top.
    let leaf_anchors = if recipe.fronds.is_some() {
        Vec::new()
    } else {
        leaf_anchors(&skeleton, &recipe.leaves, &sway)
    };
    let (clusters, crown) = leaves::clusters(recipe, &leaf_anchors);
    // A leafy tree's bark keeps room for its leaves: a big tree's many
    // limbs would otherwise take the whole budget and leave it bare.
    let bark_share = if clusters.is_empty() { 1.0 } else { BARK_SHARE };
    let mut levels = mesher::bark_levels(recipe, &skeleton, bark_share);
    // The stand-in: its bark, and a few big cards on the crown's shell.
    let mut proxy = mesher::proxy_level(recipe, &skeleton);
    if let Some(level) = &mut proxy {
        level.fronds = fronds::mesh(recipe, variant, &skeleton, &sway, 0.15);
    }
    // Wood inside a leafy crown is shaded by it.
    let shading = (!clusters.is_empty()).then_some(&crown);
    for level in levels.iter_mut().chain(&mut proxy) {
        paint::bark(&skeleton, &sway, shading, &mut level.base);
        paint::bark(&skeleton, &sway, shading, &mut level.bark);
    }
    // The bark higher up, when it has another look (the stand-in, seen
    // only far off, keeps one).
    let height = skeleton
        .stems
        .iter()
        .flat_map(|stem| stem.points.iter().map(|p| p.y))
        .fold(0.0, f32::max);
    for level in &mut levels {
        mesher::split_upper(recipe, height, level);
    }
    // How low the most detailed copy's leaves hang, which the stand-in's
    // grown cards keep above.
    let mut floor = None;
    for (index, level) in levels.iter_mut().enumerate() {
        let (budget, keep, shell, growth) = match index {
            0 => (recipe.mesh.triangles, 1.0, 0.0, 0.0),
            _ => recipe
                .mesh
                .lods
                .get(index - 1)
                .map_or((0, 0.0, 0.0, 0.0), |lod| {
                    (lod.triangles, lod.leaves, lod.shell, lod.growth)
                }),
        };
        // A palm's fronds, simpler on each copy (as many leaflets as its
        // leaves' share).
        let detail = if index == 0 { 1.0 } else { keep };
        level.fronds = fronds::mesh(recipe, variant, &skeleton, &sway, detail);
        let room = (budget as usize).saturating_sub(level.triangles());
        // Flowers or berries first, at most a tenth of the room: few, but
        // what the plant is known by.
        level.blossoms = leaves::blossoms(recipe, &clusters, &crown, keep, room / 10);
        let room = room.saturating_sub(level.blossoms.triangles());
        let copy = if index == 0 {
            leaves::CopyLeaves::full(room)
        } else {
            leaves::CopyLeaves::copy(keep, shell, false, room).growing(growth)
        };
        level.leaves = leaves::mesh(recipe, &clusters, &crown, copy);
        if index == 0 {
            floor = lowest(&level.leaves);
        }
    }
    // The stand-in's few big cards, on the crown's shell.
    if let (Some(level), Some(detail)) = (&mut proxy, &recipe.mesh.proxy) {
        let room = (detail.triangles as usize).saturating_sub(level.triangles());
        let copy = leaves::CopyLeaves::proxy(detail.leaves, detail.shell, room).above(floor);
        level.leaves = leaves::mesh(recipe, &clusters, &crown, copy);
    }
    let leaf_clusters = levels[0].leaves.triangles()
        / (recipe.leaves.per_cluster.max(1) as usize
            * leaves::leaf_triangles(leaves::bends(&recipe.leaves)));
    Tree {
        skeleton,
        levels,
        leaf_anchors,
        crown,
        leaf_clusters,
        proxy,
    }
}

/// From how far along its trunk (0 to 1) a tree of limbs and twigs has
/// leaves on its leader's tip.
const TRUNK_TIP_LEAVES: f32 = 0.9;

/// Over this range of the tree's height (shares of its trunk's top), its
/// limbs' leaves start ever nearer their base, from where they start
/// lower down to right at it.
const TOP_FULL: (f32, f32) = (0.7, 0.92);

/// The lowest any of `leaves` reaches, if there are any.
fn lowest(leaves: &TreeMesh) -> Option<f32> {
    leaves.positions.iter().map(|p| p[1]).reduce(f32::min)
}

fn leaf_anchors(skeleton: &Skeleton, leaves: &Leaves, sway: &paint::Sway) -> Vec<LeafAnchor> {
    let deepest = skeleton.stems.iter().map(|s| s.level).max().unwrap_or(0);
    let mut anchors = Vec::new();
    // The finest limbs from `twig_start` out, and the outer parts of the
    // limbs they grow on (from `limb_start`), so the crown fills in
    // between the twigs.
    let from = |level: usize| {
        if level == deepest {
            Some(leaves.twig_start)
        } else if level + 1 == deepest && level > 0 {
            Some(leaves.limb_start)
        } else {
            None
        }
    };
    if let Some(below) = skeleton.leafy_below {
        // A grown tree: on every living limb's thin outer parts.
        for (index, stem) in skeleton.stems.iter().enumerate() {
            if stem.broken {
                continue;
            }
            let length = stem.length().max(1e-6);
            for k in 0..stem.points.len() {
                // Not on the first point, which is inside its parent.
                // Nor where its leaves would reach into the ground (a
                // shrub's lowest shoots).
                if stem.radii[k] <= below
                    && (k > 0 || stem.parent.is_none())
                    && stem.points[k].y > leaves.size
                {
                    anchors.push(LeafAnchor {
                        position: stem.points[k],
                        direction: stem.direction(k),
                        radius: stem.radii[k],
                        sway: sway.at(&skeleton.stems, index, stem.along[k] / length),
                        tip: k + 1 == stem.points.len(),
                    });
                }
            }
        }
        return anchors;
    }
    // The trunk's own tip, on a tree of limbs and twigs, ends inside a
    // tuft, so its leader never pokes out of the crown bare.
    let trunk_tip = |level: usize| (level == 0 && deepest >= 2).then_some(TRUNK_TIP_LEAVES);
    let top = skeleton
        .stems
        .first()
        .and_then(|trunk| trunk.points.last())
        .map_or(1.0, |tip| tip.y.max(1e-3));
    for (index, stem) in skeleton.stems.iter().enumerate() {
        let Some(from) = from(stem.level).or_else(|| trunk_tip(stem.level)) else {
            continue;
        };
        // Up the top, where the limbs are short, leaves from nearer their
        // base, so the crown is full to its tip instead of a few loose
        // cards (2026-12-25 review: the pines' tops looked bald).
        let from = if stem.level > 0 {
            let up = stem.points[0].y / top;
            from * (1.0 - leaves::smoothstep(TOP_FULL.0, TOP_FULL.1, up))
        } else {
            from
        };
        // A dead limb has no leaves.
        if stem.broken {
            continue;
        }
        let length = stem.length().max(1e-6);
        for k in 0..stem.points.len() {
            if stem.along[k] / length >= from {
                anchors.push(LeafAnchor {
                    position: stem.points[k],
                    direction: stem.direction(k),
                    radius: stem.radii[k],
                    sway: sway.at(&skeleton.stems, index, stem.along[k] / length),
                    tip: k + 1 == stem.points.len(),
                });
            }
        }
    }
    anchors
}

impl Tree {
    /// The most detailed bark.
    pub fn full(&self) -> &TreeLevel {
        &self.levels[0]
    }

    /// The tree as a model: the trunk's base (named "TrunkBase", when the
    /// recipe gives it one), the rest of its bark ("Bark") and its leaves
    /// ("Leaves", two-sided, letting light through and fluttering), each
    /// with the simpler copies as its levels of detail. All sway alike, as
    /// a tree does, so where the base meets the trunk never opens.
    /// Its units are the model's: a MeshPart sized to [`Model::size`]
    /// draws it at the size it was grown.
    pub fn to_model(&self, recipe: &TreeRecipe) -> Result<Model, ModelError> {
        let mut levels = self.level_primitives(recipe).into_iter();
        // The model's box is the full tree's, as a file's own copies don't
        // count toward it either; the copies are fitted the same way.
        let mut model = Model::from_primitives(levels.next().unwrap_or_default())?;
        let size = Vec3::from(model.size);
        let center = Vec3::from(model.center);
        let flat = size.cmple(Vec3::splat(1e-6));
        let scale = Vec3::select(flat, Vec3::ONE, size.recip());
        let normal_scale = Vec3::select(flat, Vec3::ONE, size);
        let fit = |mut copy: Primitive| {
            for position in &mut copy.positions {
                *position = ((Vec3::from(*position) - center) * scale).to_array();
            }
            for normal in &mut copy.normals {
                *normal = (Vec3::from(*normal) * normal_scale)
                    .normalize_or_zero()
                    .to_array();
            }
            copy
        };
        for copies in levels {
            for (part, copy) in copies.into_iter().enumerate() {
                if let Some(primitive) = model.primitives.get_mut(part) {
                    primitive.lods.push(fit(copy));
                }
            }
        }
        model.proxy = self.proxy_primitives(recipe).into_iter().map(fit).collect();
        Ok(model)
    }

    /// The tree as a file's objects, in units: `Tree` and its first two
    /// simpler copies, `Tree_LOD1` and `Tree_LOD2` (as many as a model
    /// file's loader takes), each with the primitives [`Tree::to_model`]
    /// has, for writing as a `.glb` that loads as that model does.
    pub fn objects(&self, recipe: &TreeRecipe) -> Vec<(String, Vec<Primitive>)> {
        self.level_primitives(recipe)
            .into_iter()
            .take(3)
            .enumerate()
            .map(|(index, primitives)| {
                let name = match index {
                    0 => "Tree".to_owned(),
                    _ => format!("Tree_LOD{index}"),
                };
                (name, primitives)
            })
            .chain(
                // The stand-in, kept apart by the loader (`Model::proxy`).
                Some(self.proxy_primitives(recipe))
                    .filter(|primitives| !primitives.is_empty())
                    .map(|primitives| ("Tree_PROXY".to_owned(), primitives)),
            )
            .collect()
    }

    /// Each copy's primitives, most detailed first: the trunk's base (when
    /// it has one), the bark and the leaves (when it has any; a copy whose
    /// leaves were all left out keeps the copy before's, as a primitive's
    /// copies only ever get simpler).
    fn level_primitives(&self, recipe: &TreeRecipe) -> Vec<Vec<Primitive>> {
        let full = self.full();
        let has_base = !full.base.indices.is_empty();
        let has_upper = !full.upper.indices.is_empty();
        let has_leaves = !full.leaves.indices.is_empty();
        let has_blossoms = !full.blossoms.indices.is_empty();
        let has_fronds = !full.fronds.indices.is_empty();
        let mut upper = &full.upper;
        let mut leaves = &full.leaves;
        let mut blossoms = &full.blossoms;
        self.levels
            .iter()
            .map(|level| {
                if !level.upper.indices.is_empty() {
                    upper = &level.upper;
                }
                if !level.leaves.indices.is_empty() {
                    leaves = &level.leaves;
                }
                if !level.blossoms.indices.is_empty() {
                    blossoms = &level.blossoms;
                }
                let fronds =
                    (has_fronds && !level.fronds.indices.is_empty()).then_some(&level.fronds);
                parts(
                    recipe,
                    level,
                    has_base,
                    has_upper.then_some(upper),
                    has_leaves.then_some(leaves),
                    has_blossoms.then_some(blossoms),
                    fronds,
                )
            })
            .collect()
    }

    /// The stand-in's primitives ([`Tree::proxy`]): its bark (`Bark`, the
    /// base's few rings joined to it) and its cards (`Leaves`, cut out as
    /// the leaves are), in units; empty when it has none.
    pub fn proxy_primitives(&self, recipe: &TreeRecipe) -> Vec<Primitive> {
        let Some(proxy) = &self.proxy else {
            return Vec::new();
        };
        let mut bark = proxy.bark.clone();
        bark.append(&proxy.base);
        let joined = TreeLevel {
            bark,
            ..TreeLevel::default()
        };
        let leaves = (!proxy.leaves.indices.is_empty()).then_some(&proxy.leaves);
        let fronds = (!proxy.fronds.indices.is_empty()).then_some(&proxy.fronds);
        parts(recipe, &joined, false, None, leaves, None, fronds)
    }
}

/// One copy's primitives: its trunk's base (`has_base`), its bark, the
/// bark higher up (`upper`), `leaves` and `blossoms` (when it has any).
fn parts(
    recipe: &TreeRecipe,
    level: &TreeLevel,
    has_base: bool,
    upper: Option<&TreeMesh>,
    leaves: Option<&TreeMesh>,
    blossoms: Option<&TreeMesh>,
    fronds: Option<&TreeMesh>,
) -> Vec<Primitive> {
    let bark = &recipe.bark;
    let material = |name: &str| ModelMaterial {
        name: name.to_owned(),
        base_color: [bark.color[0], bark.color[1], bark.color[2], 1.0],
        roughness: bark.roughness.clamp(0.0, 1.0),
        metalness: 0.0,
        sway: TREE_SWAY,
        foliage_data: true,
        ..ModelMaterial::default()
    };
    let leaf = &recipe.leaves;
    let leaf_material = ModelMaterial {
        name: "Leaves".to_owned(),
        // A leaf texture's clear parts are cut out.
        alpha_mode: if leaf.textured() {
            AlphaMode::Mask { cutoff: 0.5 }
        } else {
            AlphaMode::Opaque
        },
        base_color: [leaf.color[0], leaf.color[1], leaf.color[2], 1.0],
        roughness: leaf.roughness.clamp(0.0, 1.0),
        metalness: 0.0,
        double_sided: true,
        translucency: leaf.translucency.max(0.0),
        // Below 1, the most a material may flutter (assets' MAX_FLUTTER).
        flutter: leaf.flutter.clamp(0.0, 0.95),
        sway: TREE_SWAY,
        foliage_data: true,
        // The Season leaves needles be.
        evergreen: leaf.keeps_leaves(),
        season_shift: leaf.season_shift(),
        ..ModelMaterial::default()
    };
    let primitive = |mesh: &TreeMesh, material: ModelMaterial| {
        let mut primitive = Primitive::new(
            mesh.positions.clone(),
            mesh.normals.clone(),
            mesh.uvs.clone(),
            mesh.indices.clone(),
            material,
        );
        // Each corner's packed foliage colour (`paint.rs`).
        primitive.colors = mesh.colors.clone();
        primitive
    };
    let mut primitives = Vec::new();
    if has_base {
        primitives.push(primitive(&level.base, material("TrunkBase")));
    }
    primitives.push(primitive(&level.bark, material("Bark")));
    if let (Some(mesh), Some(look)) = (upper, &bark.upper) {
        let material = ModelMaterial {
            name: "UpperBark".to_owned(),
            base_color: [look.color[0], look.color[1], look.color[2], 1.0],
            roughness: look.roughness.clamp(0.0, 1.0),
            ..material("UpperBark")
        };
        primitives.push(primitive(mesh, material));
    }
    if let Some(leaves) = leaves {
        primitives.push(primitive(leaves, leaf_material.clone()));
    }
    if let (Some(mesh), Some(look)) = (blossoms, &leaf.blossoms) {
        // Solid little shapes, seen from either side, swaying with the
        // leaves (whose season they keep).
        let material = ModelMaterial {
            name: "Blossoms".to_owned(),
            alpha_mode: AlphaMode::Opaque,
            base_color: [look.color[0], look.color[1], look.color[2], 1.0],
            roughness: look.roughness.clamp(0.0, 1.0),
            translucency: 0.2,
            ..leaf_material.clone()
        };
        primitives.push(primitive(mesh, material));
    }
    if let Some(mesh) = fronds {
        // Leaves of real triangles in the leaves' colour, seen from either
        // side; evergreen, as palms are. Shaded as cut-out leaf cards are
        // (nothing is cut: they have no picture), which an opaque leaf
        // isn't: on the PC's first pictures opaque fronds came out grey.
        let material = ModelMaterial {
            name: "Fronds".to_owned(),
            alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
            evergreen: true,
            season_shift: 0.0,
            ..leaf_material
        };
        primitives.push(primitive(mesh, material));
    }
    primitives
}

impl Tree {
    /// The texture files each of the model's materials uses, relative to
    /// the recipe's folder (where the model is written beside it), for the
    /// materials that have any.
    pub fn textures(recipe: &TreeRecipe) -> Vec<MaterialTextures> {
        let file = |path: &str| (!path.is_empty()).then(|| path.to_owned());
        let bark = |material: &str| MaterialTextures {
            material: material.to_owned(),
            color: file(&recipe.bark.texture),
            normal: file(&recipe.bark.normal_map),
            orm: file(&recipe.bark.orm_map),
        };
        let leaves = MaterialTextures {
            material: "Leaves".to_owned(),
            color: file(&recipe.leaves.texture),
            normal: file(&recipe.leaves.normal_map),
            orm: file(&recipe.leaves.orm_map),
        };
        let upper = recipe.bark.upper.as_ref().map(|upper| MaterialTextures {
            material: "UpperBark".to_owned(),
            color: file(&upper.texture),
            normal: file(&upper.normal_map),
            orm: file(&upper.orm_map),
        });
        [bark("TrunkBase"), bark("Bark")]
            .into_iter()
            .chain(upper)
            .chain([leaves])
            .filter(|textures| {
                textures.color.is_some() || textures.normal.is_some() || textures.orm.is_some()
            })
            .collect()
    }

    /// The most detailed copy's triangles.
    pub fn triangles(&self) -> usize {
        self.full().triangles()
    }
}
