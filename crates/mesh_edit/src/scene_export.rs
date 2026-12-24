//! Export as Model: parts (a selection, a whole building) written as one
//! file other programs open, a `.glb` or an `.obj` with its `.mtl` and
//! textures.
//!
//! Each part is its own object named as it is in the Explorer, under the
//! Models, Folders and floor plan pieces holding it, so the file reads as
//! the game's tree does. Each part keeps its looks (colours, metalness,
//! roughness, see-through, and the texture maps the engine draws it with,
//! built-in materials' included), and parts that look the same share one
//! material. Lengths are written in metres by default (`Scale::Metres`),
//! the unit glTF, SketchUp and Blender expect, so a 2.1 m door is 2.1 in
//! the file; `Scale::Units` keeps the engine's own units.
//!
//! Textures are put inside a `.glb` (PNG and JPEG files as they are,
//! anything else as PNG), so it's one file to send; an `.obj` gets them
//! as files beside it ([`ObjFiles::textures`]). A `.usda` (and the `.usdz`
//! the editor packs it into) keeps the tree as the `.glb` does (`usd.rs`).

use std::collections::HashMap;
use std::fmt::Write as _;

use glam::{Mat3, Quat, Vec3};
use serde_json::{Value, json};

use crate::glb::{EmbeddedImage, EmbeddedMaps, File, MaterialMaps, surface_triangles};
use crate::group::{GroupLook, GroupSource};
use crate::{Mesh, Surface};

mod usd;
pub use usd::{UsdFiles, export_usda, prim_name};

/// What one length of the engine is in the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    /// Real-world metres: each unit is `metres_per_unit` metres (0.35).
    Metres { metres_per_unit: f32 },
    /// The engine's own units, unchanged.
    Units,
}

impl Scale {
    /// How many file lengths one unit is.
    pub fn factor(self) -> f32 {
        match self {
            Scale::Metres { metres_per_unit } => metres_per_unit,
            Scale::Units => 1.0,
        }
    }
}

/// One object of the file: a part with triangles, or a group (a Model,
/// Folder or floor plan piece) of the objects whose `parent` it is.
#[derive(Clone, Debug)]
pub struct ExportNode {
    pub name: String,
    /// Its place in the list of the group holding it, or `None` at the top.
    /// A parent always comes before its children.
    pub parent: Option<usize>,
    /// The part's triangles, looks and place; `None` for a group.
    pub part: Option<GroupSource>,
}

/// How a file is written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExportOptions {
    pub scale: Scale,
    /// The world point that becomes the file's origin, in units (the
    /// bottom middle of what's exported, so it stands on the ground where
    /// another program puts it, or zero to keep world places).
    pub origin: Vec3,
}

/// What was written, for the Output line and the tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportReport {
    /// Parts written with triangles.
    pub parts: usize,
    pub triangles: usize,
    /// Distinct materials.
    pub materials: usize,
    /// Distinct texture images.
    pub textures: usize,
    /// Things that couldn't be carried, each a sentence.
    pub notes: Vec<String>,
}

/// An `.obj`, its `.mtl` and the texture files the `.mtl` names (file
/// names relative to the `.obj`'s folder, with `/` between folders).
#[derive(Clone, Debug, Default)]
pub struct ObjFiles {
    pub obj: String,
    pub mtl: String,
    pub textures: Vec<(String, Vec<u8>)>,
    pub report: ExportReport,
}

/// A part's triangles in its own space scaled into the file, and its
/// place in the file (rotation, then translation).
struct Placed<'a> {
    source: &'a GroupSource,
    mesh: Mesh,
    rotation: Quat,
    translation: Vec3,
}

/// `source`'s triangles (inside faces drawn in its first look) scaled
/// into the file, and its place there, or `None` when nothing of it is
/// drawn.
fn placed<'a>(source: &'a GroupSource, options: &ExportOptions) -> Option<Placed<'a>> {
    if !source.drawn || source.mesh.is_empty() {
        return None;
    }
    let factor = options.scale.factor();
    let mut mesh = source.mesh.clone();
    for position in &mut mesh.positions {
        *position *= factor;
    }
    for triangle in &mut mesh.triangles {
        if triangle.surface == Surface::Interior {
            triangle.surface = Surface::Outer(0);
        }
    }
    Some(Placed {
        source,
        mesh,
        rotation: source.rotation.normalize(),
        translation: (source.position - options.origin) * factor,
    })
}

/// The look indices `mesh` draws, each once, in order.
fn used_looks(mesh: &Mesh) -> Vec<u32> {
    let mut used: Vec<u32> = mesh
        .triangles
        .iter()
        .filter_map(|triangle| match triangle.surface {
            Surface::Outer(index) => Some(index),
            Surface::Interior => None,
        })
        .collect();
    used.sort_unstable();
    used.dedup();
    used
}

/// Reads the project texture files looks link (`read` takes a project
/// path and gives its bytes), each once.
struct Images<R> {
    read: R,
    seen: HashMap<String, Option<EmbeddedImage>>,
}

impl<R: FnMut(&str) -> Option<Vec<u8>>> Images<R> {
    fn get(&mut self, path: &str, notes: &mut Vec<String>) -> Option<EmbeddedImage> {
        if let Some(found) = self.seen.get(path) {
            return found.clone();
        }
        let image = (self.read)(path).and_then(|bytes| EmbeddedImage::from_file_bytes(&bytes));
        if image.is_none() {
            notes.push(format!(
                "The texture `{path}` couldn't be read, so it was left out."
            ));
        }
        self.seen.insert(path.to_owned(), image.clone());
        image
    }

    /// `look`'s textures as images to embed: its own embedded ones, and
    /// each file it links read in.
    fn embedded(&mut self, look: &GroupLook, notes: &mut Vec<String>) -> EmbeddedMaps {
        let mut embedded = look.embedded.clone();
        let MaterialMaps {
            base_color,
            metal_rough,
            normal,
            occlusion,
            emissive,
        } = &look.maps;
        for (path, slot) in [
            (base_color, &mut embedded.base_color),
            (metal_rough, &mut embedded.metal_rough),
            (normal, &mut embedded.normal),
            (occlusion, &mut embedded.occlusion),
            (emissive, &mut embedded.emissive),
        ] {
            if let Some(path) = path {
                *slot = self.get(path, notes).or(slot.take());
            }
        }
        embedded
    }
}

/// Unique, readable names for materials: each look's own name, numbered
/// when two different looks share one.
struct Materials {
    index_of: HashMap<String, usize>,
    names: Vec<String>,
    /// How a name is spelled in the file (`plain_name` in an `.mtl`,
    /// `prim_name` in USD), so names are unique as written.
    spell: fn(&str) -> String,
}

impl Materials {
    /// Names as they are, spaces and all (glTF).
    fn new() -> Self {
        Self::spelled(str::to_owned)
    }

    fn spelled(spell: fn(&str) -> String) -> Self {
        Self {
            index_of: HashMap::new(),
            names: Vec::new(),
            spell,
        }
    }

    /// The material for `look`, and whether it's new (`Err` names it,
    /// spelled for the file and unlike every name before it).
    fn find(&mut self, look: &GroupLook) -> Result<usize, String> {
        if let Some(&index) = self.index_of.get(&look.key()) {
            return Ok(index);
        }
        let base = export_name(look);
        let mut name = (self.spell)(&base);
        let mut n = 2;
        while self.names.contains(&name) {
            name = (self.spell)(&format!("{base} {n}"));
            n += 1;
        }
        Err(name)
    }

    fn add(&mut self, look: &GroupLook, name: String) -> usize {
        self.names.push(name);
        let index = self.names.len() - 1;
        self.index_of.insert(look.key(), index);
        index
    }
}

/// A look's material name for another program: a built-in material
/// (`:built-in/Wood`, as baked plans and sketches name it) by its own
/// name (`Wood`).
fn export_name(look: &GroupLook) -> String {
    let name = look.display_name();
    match axcenity_core::Material::of_model_material(&name) {
        Some(material) => material.as_str().to_owned(),
        None => name,
    }
}

/// Notes on a look's parts that a file can't carry.
fn look_notes(source: &GroupSource, look: &GroupLook, notes: &mut Vec<String>) {
    if look.surface_properties.is_some() {
        let note = format!(
            "`{}` uses texture settings glTF can't hold (separate or flipped maps); it's written with the maps alone.",
            source.name
        );
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
}

/// `nodes` as a `.glb`: one node per entry with its name, parts with their
/// triangles (a primitive per look) placed by `translation` and `rotation`
/// in their group, groups with none, and textures inside the file.
/// `read` gives a project texture file's bytes.
pub fn export_glb(
    nodes: &[ExportNode],
    options: &ExportOptions,
    read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> (Vec<u8>, ExportReport) {
    let mut file = File::default();
    let mut report = ExportReport::default();
    let mut images = Images {
        read,
        seen: HashMap::new(),
    };
    let mut materials = Materials::new();
    let mut material_slot: Vec<usize> = Vec::new();
    let mut json_nodes: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    // Each node's place in the file, to place its children inside it.
    let mut frames: Vec<(Quat, Vec3)> = Vec::new();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut roots = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let (parent_rotation, parent_translation) = node
            .parent
            .and_then(|parent| frames.get(parent).copied())
            .unwrap_or((Quat::IDENTITY, Vec3::ZERO));
        let mut json = json!({ "name": node.name });
        let mut frame = (parent_rotation, parent_translation);
        if let Some(part) = node.part.as_ref().and_then(|part| placed(part, options)) {
            // Its place inside its parent's frame.
            let to_parent = parent_rotation.inverse();
            let rotation = (to_parent * part.rotation).normalize();
            let translation = to_parent * (part.translation - parent_translation);
            frame = (part.rotation, part.translation);
            if rotation.angle_between(Quat::IDENTITY) > 1e-6 {
                json["rotation"] = json!(rotation.to_array());
            }
            if translation.length_squared() > 0.0 {
                json["translation"] = json!(translation.to_array());
            }
            let mut primitives = Vec::new();
            for look_index in used_looks(&part.mesh) {
                let Some(look) = part.source.looks.get(look_index as usize) else {
                    continue;
                };
                look_notes(part.source, look, &mut report.notes);
                let material = match materials.find(look) {
                    Ok(index) => material_slot[index],
                    Err(name) => {
                        let embedded = images.embedded(look, &mut report.notes);
                        let mut material = look.material.clone();
                        material.name = name.clone();
                        let slot = file.add_material_with_embedded(
                            &material,
                            &MaterialMaps::default(),
                            &embedded,
                        );
                        materials.add(look, name);
                        material_slot.push(slot);
                        slot
                    }
                };
                let vertices = surface_triangles(&part.mesh, Surface::Outer(look_index));
                report.triangles += vertices.indices.len() / 3;
                primitives.push(file.add_primitive(&vertices, material));
            }
            if !primitives.is_empty() {
                report.parts += 1;
                json["mesh"] = json!(meshes.len());
                meshes.push(json!({ "name": node.name, "primitives": primitives }));
            }
        }
        frames.push(frame);
        json_nodes.push(json);
        match node.parent.filter(|&parent| parent < index) {
            Some(parent) => children[parent].push(index),
            None => roots.push(index),
        }
    }
    for (node, children) in json_nodes.iter_mut().zip(children) {
        if !children.is_empty() {
            node["children"] = json!(children);
        }
    }
    report.materials = materials.names.len();
    report.textures = file.texture_count();
    (file.finish(json_nodes, meshes, roots), report)
}

/// The path of names from the top down to `index`, joined by `/`: an
/// `.obj` has no tree, so each object's name says where it was.
fn path_name(nodes: &[ExportNode], index: usize) -> String {
    let mut names = vec![nodes[index].name.as_str()];
    let mut at = nodes[index].parent;
    let mut steps = 0;
    while let Some(parent) = at.filter(|&p| p < nodes.len() && steps < nodes.len()) {
        names.push(nodes[parent].name.as_str());
        at = nodes[parent].parent;
        steps += 1;
    }
    names.reverse();
    names
        .into_iter()
        .map(|name| name.replace(['\n', '\r'], " "))
        .collect::<Vec<_>>()
        .join("/")
}

/// A name safe in an `.mtl` (no spaces, which end a name there) and as a
/// file name.
pub fn plain_name(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if plain.is_empty() {
        "Material".to_owned()
    } else {
        plain
    }
}

/// `nodes` as an `.obj` named `stem` (its `mtllib` is `<stem>.mtl`), with
/// world places baked into the vertices: each part an object named by its
/// path (`House/Level 1/Wall 3/Wall`), a material per look, and the
/// texture files beside it in `<stem>_textures/`. glTF's packed metalness
/// and roughness map has no place in an `.mtl` and is left out (its
/// numbers stay as `Pm` and `Pr`).
pub fn export_obj(
    nodes: &[ExportNode],
    options: &ExportOptions,
    stem: &str,
    read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> ObjFiles {
    let mut out = ObjFiles::default();
    let mut images = Images {
        read,
        seen: HashMap::new(),
    };
    let mut materials = Materials::spelled(plain_name);
    // Texture file written for each image, by its hash.
    let mut texture_of: HashMap<u64, String> = HashMap::new();
    let texture_folder = format!("{}_textures", plain_name(stem));
    let _ = writeln!(out.obj, "# Exported from Axcenity Engine");
    let _ = writeln!(out.obj, "mtllib {}.mtl", plain_name(stem));
    let _ = writeln!(out.mtl, "# Exported from Axcenity Engine");
    // OBJ counts vertices from 1, across the whole file.
    let (mut v, mut vt, mut vn) = (1usize, 1usize, 1usize);
    for (index, node) in nodes.iter().enumerate() {
        let Some(part) = node.part.as_ref().and_then(|part| placed(part, options)) else {
            continue;
        };
        let looks = used_looks(&part.mesh);
        if looks.is_empty() {
            continue;
        }
        out.report.parts += 1;
        let _ = writeln!(out.obj, "o {}", path_name(nodes, index));
        let turn = Mat3::from_quat(part.rotation);
        for look_index in looks {
            let Some(look) = part.source.looks.get(look_index as usize) else {
                continue;
            };
            look_notes(part.source, look, &mut out.report.notes);
            let name = match materials.find(look) {
                Ok(index) => materials.names[index].clone(),
                Err(name) => {
                    let embedded = images.embedded(look, &mut out.report.notes);
                    write_mtl(
                        &mut out,
                        &name,
                        look,
                        &embedded,
                        &texture_folder,
                        &mut texture_of,
                    );
                    materials.add(look, name.clone());
                    name
                }
            };
            let vertices = surface_triangles(&part.mesh, Surface::Outer(look_index));
            let _ = writeln!(out.obj, "usemtl {name}");
            for &p in &vertices.positions {
                let p = turn * p + part.translation;
                let _ = writeln!(out.obj, "v {} {} {}", p.x, p.y, p.z);
            }
            let has_uvs = vertices.uvs.len() == vertices.positions.len();
            if has_uvs {
                for &uv in &vertices.uvs {
                    // OBJ's v grows up the image; the engine's grows down.
                    let _ = writeln!(out.obj, "vt {} {}", uv.x, 1.0 - uv.y);
                }
            }
            for &n in &vertices.normals {
                let n = (turn * n).normalize_or(Vec3::Y);
                let _ = writeln!(out.obj, "vn {} {} {}", n.x, n.y, n.z);
            }
            for corners in vertices.indices.chunks_exact(3) {
                out.obj.push('f');
                for &corner in corners {
                    let c = corner as usize;
                    if has_uvs {
                        let _ = write!(out.obj, " {}/{}/{}", v + c, vt + c, vn + c);
                    } else {
                        let _ = write!(out.obj, " {}//{}", v + c, vn + c);
                    }
                }
                out.obj.push('\n');
                out.report.triangles += 1;
            }
            v += vertices.positions.len();
            if has_uvs {
                vt += vertices.uvs.len();
            }
            vn += vertices.normals.len();
        }
    }
    out.report.materials = materials.names.len();
    out.report.textures = out.textures.len();
    out
}

/// Writes `look` as the `.mtl` material `name`, its textures as files in
/// `folder` (each image once).
fn write_mtl(
    out: &mut ObjFiles,
    name: &str,
    look: &GroupLook,
    embedded: &EmbeddedMaps,
    folder: &str,
    texture_of: &mut HashMap<u64, String>,
) {
    let material = &look.material;
    let [r, g, b, a] = material.base_color;
    let [er, eg, eb] = material.emissive;
    // Blender and SketchUp show `map_Kd` as it is and leave `Kd` out, so a
    // tinted texture (a wood a frame colour darkens) is written tinted,
    // with `Kd` white so a program that multiplies the two doesn't tint it
    // twice.
    let tinted = embedded
        .base_color
        .as_ref()
        .filter(|_| [r, g, b].iter().any(|c| (c - 1.0).abs() > 1e-3))
        .and_then(|image| tinted(image, [r, g, b]));
    let [r, g, b] = if tinted.is_some() {
        [1.0; 3]
    } else {
        [r, g, b]
    };
    let mtl = &mut out.mtl;
    let _ = writeln!(mtl, "\nnewmtl {name}");
    let _ = writeln!(mtl, "Kd {r} {g} {b}");
    let _ = writeln!(mtl, "Ks 0.5 0.5 0.5");
    let _ = writeln!(mtl, "Ke {er} {eg} {eb}");
    // Roughness 0 is a mirror (Ns 1000), 1 is matte (Ns 0).
    let shine = (1.0 - material.roughness.clamp(0.0, 1.0)).powi(2) * 1000.0;
    let _ = writeln!(mtl, "Ns {shine}");
    let _ = writeln!(mtl, "Pr {}", material.roughness.clamp(0.0, 1.0));
    let _ = writeln!(mtl, "Pm {}", material.metalness.clamp(0.0, 1.0));
    let _ = writeln!(mtl, "d {}", a.clamp(0.0, 1.0));
    let _ = writeln!(mtl, "illum 2");
    let mut file_of = |image: &EmbeddedImage, role: &str| -> String {
        texture_of
            .entry(image.hash)
            .or_insert_with(|| {
                let extension = if image.png.starts_with(&[0xFF, 0xD8, 0xFF]) {
                    "jpg"
                } else {
                    "png"
                };
                let file = format!("{folder}/{name}_{role}.{extension}");
                out.textures.push((file.clone(), image.png.to_vec()));
                file
            })
            .clone()
    };
    let mut lines = Vec::new();
    if let Some(image) = tinted.as_ref().or(embedded.base_color.as_ref()) {
        lines.push(format!("map_Kd {}", file_of(image, "color")));
        if material.alpha_mode != axcenity_assets::AlphaMode::Opaque {
            lines.push(format!("map_d {}", file_of(image, "color")));
        }
    }
    if let Some(image) = &embedded.normal {
        let file = file_of(image, "normal");
        lines.push(format!("norm {file}"));
        lines.push(format!("map_Bump -bm {} {file}", material.normal_scale));
    }
    if let Some(image) = &embedded.emissive {
        lines.push(format!("map_Ke {}", file_of(image, "emissive")));
    }
    for line in lines {
        let _ = writeln!(out.mtl, "{line}");
    }
}

/// `image` with its colour multiplied by `tint`, in linear light as glTF
/// multiplies a base colour texture by its factor; alpha is kept.
fn tinted(image: &EmbeddedImage, tint: [f32; 3]) -> Option<EmbeddedImage> {
    let mut pixels = image::load_from_memory(&image.png).ok()?.into_rgba8();
    let to_linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let to_srgb = |c: f32| {
        if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    };
    // One table per channel: every pixel's byte looked up, not worked out.
    let tables: Vec<[u8; 256]> = tint
        .iter()
        .map(|&t| {
            std::array::from_fn(|v| {
                let linear = to_linear(v as f32 / 255.0) * t.clamp(0.0, 1.0);
                (to_srgb(linear) * 255.0).round() as u8
            })
        })
        .collect();
    for pixel in pixels.pixels_mut() {
        for (channel, table) in tables.iter().enumerate() {
            pixel[channel] = table[pixel[channel] as usize];
        }
    }
    EmbeddedImage::from_rgba(pixels.width(), pixels.height(), pixels.as_raw())
}

/// The box (in units) every drawn part of `nodes` fills, or `None`.
pub fn export_bounds(nodes: &[ExportNode]) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::INFINITY;
    let mut max = Vec3::NEG_INFINITY;
    for source in nodes.iter().filter_map(|node| node.part.as_ref()) {
        if !source.drawn {
            continue;
        }
        for &p in &source.mesh.positions {
            let world = source.rotation * p + source.position;
            min = min.min(world);
            max = max.max(world);
        }
    }
    (min.x <= max.x).then_some((min, max))
}

/// The bottom middle of `bounds`: where an exported thing stands.
pub fn ground_middle((min, max): (Vec3, Vec3)) -> Vec3 {
    let middle = (min + max) / 2.0;
    Vec3::new(middle.x, min.y, middle.z)
}
