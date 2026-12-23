//! Combining parts into one solid (Phase 50): what the editor's Union,
//! Negate and Intersect, and scripts' `UnionAsync`, `SubtractAsync` and
//! `IntersectAsync`, call.
//!
//! Each part becomes a [`Solid`]: its shape (a Part's at its `Size`, a
//! MeshPart's or UnionOperation's model stretched to its `Size`), its
//! looks and where it is. Its looks are read as Group as Mesh reads them
//! ([`crate::group`]): a MeshPart keeps its model's materials and every
//! texture (linked files wherever they are, embedded ones, normal and
//! other maps), its MaterialVariant or SurfaceAppearances; a Part its
//! color, material and, when the editor supplies them, its built-in
//! material's textures. [`combine`] puts them in the first part's frame,
//! runs the booleans and centers the result, which is written as a `.glb`
//! and stretched back to its `Size` like any MeshPart's model.
//!
//! A model doesn't have to be a closed solid: one with holes, open sheets
//! or overlapping pieces is combined too ([`crate::boolean`]).

use axcenity_platform::fs::PathExt as _;
use std::path::Path;

use axcenity_assets::{Assets, MODELS_FOLDER, Model, safe_file_name, unique_file_name};
use axcenity_core::{ClassName, InstanceId, Material, Vector3, World};
use glam::{EulerRot, Quat, Vec3};

use crate::csg::{Operation, boolean};
use crate::generate::model_materials;
use crate::glb::EmbeddedMaps;
use crate::group::{
    GroupLook, Purpose, make_material_names_unique, model_folder, model_glb, only_used, part_source,
};
use crate::{GlbMaterial, Mesh, Surface, write_glb};

/// The name of a union model's one object.
const OBJECT: &str = "Union";

/// A part ready to combine: its mesh in its own space, the looks its
/// `Surface::Outer` indices name, where it is, and notes about anything
/// of its look that couldn't be carried (each a sentence naming it).
#[derive(Clone, Debug)]
pub struct Solid {
    pub name: String,
    pub mesh: Mesh,
    pub looks: Vec<GroupLook>,
    pub position: Vec3,
    pub rotation: Quat,
    pub notes: Vec<String>,
}

/// The solid parts combine into: its mesh centered on `position` in the
/// frame `rotation`, its looks, the box it fills (a UnionOperation's
/// `Size`), and the parts' notes.
#[derive(Clone, Debug)]
pub struct Combined {
    pub mesh: Mesh,
    pub looks: Vec<GroupLook>,
    pub position: Vec3,
    pub rotation: Quat,
    pub size: Vec3,
    pub notes: Vec<String>,
}

impl Combined {
    /// The project folder the `.glb` goes in: `assets/models`, or the
    /// folder holding both it and every texture file a look links.
    pub fn folder(&self) -> String {
        model_folder(&self.looks)
    }

    /// The result as a `.glb` with one object, at its size in units, to be
    /// written into the project folder `folder` (its textures are linked
    /// relative to it).
    pub fn glb(&self, folder: &str) -> Vec<u8> {
        model_glb(OBJECT, &self.mesh, &self.looks, &[], folder)
    }

    /// `rotation` as an `Orientation` in degrees (Z, then X, then Y), each
    /// rounded to 3 decimals as the editor shows them.
    pub fn orientation(&self) -> Vector3 {
        let (y, x, z) = self.rotation.to_euler(EulerRot::YXZ);
        let tidy = |radians: f32| (radians.to_degrees() * 1000.0).round() / 1000.0 + 0.0;
        Vector3::new(tidy(x), tidy(y), tidy(z))
    }
}

/// The Part, NegateOperation, MeshPart or UnionOperation `part` as a
/// solid. An error names it when it can't be: a model that can't be
/// loaded, or one with no triangles.
pub fn solid_of(world: &World, assets: &Assets, part: InstanceId) -> Result<Solid, String> {
    solid_of_with(world, assets, part, |_| None)
}

/// [`solid_of`], with `built_in_maps` supplying the textures of Parts'
/// built-in materials (`Wood`, `Brick`, …) so their faces keep them.
pub fn solid_of_with(
    world: &World,
    assets: &Assets,
    part: InstanceId,
    built_in_maps: impl FnMut(Material) -> Option<EmbeddedMaps>,
) -> Result<Solid, String> {
    let (source, notes) = part_source(world, assets, part, built_in_maps, Purpose::Combine)?;
    let mut mesh = source.mesh;
    mesh.tidy_for_combining();
    if mesh.is_empty() {
        return Err(format!("`{}` has no triangles to combine", source.name));
    }
    Ok(Solid {
        name: source.name,
        mesh,
        looks: source.looks,
        position: source.position,
        rotation: source.rotation,
        notes,
    })
}

/// `keep` put together by `operation` (`Union`, or `Intersect` to keep
/// only where they all overlap; `Subtract` cuts the rest of `keep` out of
/// the first), then everything in `cut` cut out. The result is in the
/// first of `keep`'s frame. An error says why when nothing is left.
pub fn combine(keep: &[Solid], cut: &[Solid], operation: Operation) -> Result<Combined, String> {
    let first = keep
        .first()
        .ok_or_else(|| "Pick at least one part that isn't negated".to_owned())?;
    let to_frame = first.rotation.inverse();
    let mut looks: Vec<GroupLook> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut place = |solid: &Solid| {
        // Parts that look the same share one surface, so where their
        // faces meet in a plane they become one face.
        let mut index_of: Vec<u32> = solid
            .looks
            .iter()
            .map(|look| {
                let key = look.key();
                let found = keys.iter().position(|seen| *seen == key);
                found.unwrap_or_else(|| {
                    keys.push(key);
                    looks.push(look.clone());
                    looks.len() - 1
                }) as u32
            })
            .collect();
        if index_of.is_empty() {
            looks.push(GroupLook::plain_plastic());
            keys.push(String::new());
            index_of.push(looks.len() as u32 - 1);
        }
        // A part turned as the first is isn't turned at all, so its
        // corners land exactly.
        let turn = if solid.rotation == first.rotation {
            Quat::IDENTITY
        } else {
            to_frame * solid.rotation
        };
        let shift = to_frame * (solid.position - first.position);
        let mut mesh = solid.mesh.clone();
        for position in &mut mesh.positions {
            *position = turn * *position + shift;
        }
        for normal in &mut mesh.normals {
            *normal = turn * *normal;
        }
        for triangle in &mut mesh.triangles {
            let index = match triangle.surface {
                Surface::Outer(index) => index as usize,
                Surface::Interior => 0,
            };
            triangle.surface = Surface::Outer(index_of[index.min(index_of.len() - 1)]);
        }
        mesh
    };
    let mut result = place(first);
    for solid in &keep[1..] {
        let mesh = place(solid);
        result = boolean(&result, &mesh, operation);
    }
    for solid in cut {
        let mesh = place(solid);
        result = boolean(&result, &mesh, Operation::Subtract);
    }
    let closed = result.open_edges() == 0;
    if result.is_empty() || (closed && result.volume() <= 0.0) {
        return Err(match operation {
            Operation::Intersect => "The parts don't overlap, so their intersection is empty",
            _ => "Nothing is left once the negated parts are cut out",
        }
        .to_owned());
    }
    // Pieces of one face with a plain look (no texture) join even where
    // their uvs don't meet, such as two blocks' tops side by side.
    let plain = |surface: Surface| match surface {
        Surface::Outer(index) => looks
            .get(index as usize)
            .is_some_and(|look| !look.has_textures()),
        Surface::Interior => false,
    };
    let merged = crate::merge::merge_flat_faces(&result, &plain);
    if merged.open_edges() <= result.open_edges() {
        result = merged;
    }
    let mut looks = only_used(&mut result, looks);
    make_material_names_unique(&mut looks);
    let (min, max) = result.bounds();
    let middle = (min + max) / 2.0;
    for position in &mut result.positions {
        *position -= middle;
    }
    let notes = keep
        .iter()
        .chain(cut)
        .flat_map(|solid| solid.notes.clone())
        .collect();
    Ok(Combined {
        mesh: result,
        looks,
        position: first.position + first.rotation * middle,
        rotation: first.rotation,
        size: (max - min).max(Vec3::splat(1e-3)),
        notes,
    })
}

/// The parts `parts` combined as the editor's Union (`Operation::Union`)
/// or Intersect does: the NegateOperations are cut out of the rest.
pub fn combine_parts(
    world: &World,
    assets: &Assets,
    parts: &[InstanceId],
    operation: Operation,
) -> Result<Combined, String> {
    combine_parts_with(world, assets, parts, operation, |_| None)
}

/// [`combine_parts`], with `built_in_maps` supplying the textures of
/// Parts' built-in materials (see [`solid_of_with`]).
pub fn combine_parts_with(
    world: &World,
    assets: &Assets,
    parts: &[InstanceId],
    operation: Operation,
    mut built_in_maps: impl FnMut(Material) -> Option<EmbeddedMaps>,
) -> Result<Combined, String> {
    let (mut keep, mut cut) = (Vec::new(), Vec::new());
    for &part in parts {
        let solid = solid_of_with(world, assets, part, &mut built_in_maps)?;
        let negated = world
            .get(part)
            .is_some_and(|instance| instance.class() == ClassName::NegateOperation);
        if negated {
            cut.push(solid);
        } else {
            keep.push(solid);
        }
    }
    combine(&keep, &cut, operation)
}

/// Writes a combined solid's `.glb` as `<folder>/<name>.union.glb` (see
/// [`Combined::folder`]; `assets/models` unless its textures are
/// elsewhere; numbered if that's taken) and returns its project-relative
/// path.
pub fn save_union(
    project: &Path,
    assets: &Assets,
    name: &str,
    combined: &Combined,
) -> Result<String, String> {
    let folder = combined.folder();
    let full = if folder.is_empty() {
        project.to_path_buf()
    } else {
        project.join(&folder)
    };
    axcenity_platform::fs::create_dir_all(&full)
        .map_err(|err| format!("Could not make the folder `{folder}`: {err}"))?;
    let stem = safe_file_name(name).unwrap_or_else(|| "Union".to_owned());
    let file = unique_file_name(&format!("{stem}.union.glb"), |file| {
        full.join(file).fs_exists()
    });
    let path = if folder.is_empty() {
        file
    } else {
        format!("{folder}/{file}")
    };
    axcenity_platform::fs::write(project.join(&path), combined.glb(&folder))
        .map_err(|err| format!("Could not write `{path}`: {err}"))?;
    assets.forget(&path);
    Ok(path)
}

/// Writes `models` (each fitted as a loaded model is) as one `.glb` in
/// `assets/models/<name>.<kind>.glb` (numbered if that's taken), one
/// object each named `Piece1`, `Piece2`, … at its own size in units, so
/// `<path>#PieceN` loads model N again as it was. Returns the path. Bake
/// (Phase 74) keeps a SplineMesh's bent pieces this way.
pub fn save_pieces(
    project: &Path,
    assets: &Assets,
    name: &str,
    kind: &str,
    models: &[&Model],
) -> Result<String, String> {
    let folder = project.join(MODELS_FOLDER);
    axcenity_platform::fs::create_dir_all(&folder)
        .map_err(|err| format!("Could not make the folder `{MODELS_FOLDER}`: {err}"))?;
    // The pieces share one list of looks: equal ones once.
    let mut materials: Vec<GlbMaterial> = Vec::new();
    let meshes: Vec<Mesh> = models
        .iter()
        .map(|model| {
            let index_of: Vec<u32> = model_materials(model, &folder)
                .into_iter()
                .map(|material| {
                    let found = materials.iter().position(|seen| *seen == material);
                    found.unwrap_or_else(|| {
                        materials.push(material);
                        materials.len() - 1
                    }) as u32
                })
                .collect();
            let mut mesh = Mesh::from_model(model);
            for triangle in &mut mesh.triangles {
                if let Surface::Outer(index) = triangle.surface {
                    triangle.surface = Surface::Outer(index_of[index as usize]);
                }
            }
            mesh
        })
        .collect();
    let stem = safe_file_name(name).unwrap_or_else(|| "Pieces".to_owned());
    let file = unique_file_name(&format!("{stem}.{kind}.glb"), |file| {
        folder.join(file).fs_exists()
    });
    let path = format!("{MODELS_FOLDER}/{file}");
    let bytes = write_glb(&meshes, &materials, &crate::glb::plain_material());
    axcenity_platform::fs::write(project.join(&path), bytes)
        .map_err(|err| format!("Could not write `{path}`: {err}"))?;
    assets.forget(&path);
    Ok(path)
}

/// Writes `model` (fitted as a loaded model is) as one object, `Body`,
/// with its collision pieces as `Body_COL1`, `Body_COL2`, …, in
/// `assets/models/<name>.<kind>.glb` (numbered if that's taken), and
/// returns that path: Bake's file for a Sketch's solid, so a MeshPart of
/// it collides as the solid did and the Model Studio can open it.
pub fn save_model(
    project: &Path,
    assets: &Assets,
    name: &str,
    kind: &str,
    model: &Model,
) -> Result<String, String> {
    let folder = project.join(MODELS_FOLDER);
    axcenity_platform::fs::create_dir_all(&folder)
        .map_err(|err| format!("Could not make the folder `{MODELS_FOLDER}`: {err}"))?;
    let mesh = Mesh::from_model(model);
    let looks: Vec<GroupLook> = model
        .primitives
        .iter()
        .map(|primitive| GroupLook::new(&primitive.material, crate::MaterialMaps::default()))
        .collect();
    let size = Vec3::from(model.size);
    let scale = Vec3::select(size.cmpgt(Vec3::ZERO), size, Vec3::ONE);
    let center = Vec3::from(model.center);
    let collision: Vec<Vec<Vec3>> = model
        .collision
        .iter()
        .map(|piece| {
            piece
                .iter()
                .map(|&p| Vec3::from(p) * scale + center)
                .collect()
        })
        .collect();
    let stem = safe_file_name(name).unwrap_or_else(|| "Body".to_owned());
    let file = unique_file_name(&format!("{stem}.{kind}.glb"), |file| {
        folder.join(file).fs_exists()
    });
    let path = format!("{MODELS_FOLDER}/{file}");
    let bytes = model_glb("Body", &mesh, &looks, &collision, MODELS_FOLDER);
    axcenity_platform::fs::write(project.join(&path), bytes)
        .map_err(|err| format!("Could not write `{path}`: {err}"))?;
    assets.forget(&path);
    Ok(path)
}
