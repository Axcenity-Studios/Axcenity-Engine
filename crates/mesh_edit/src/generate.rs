//! What the editor's Generate button on a Fracture calls: breaks the part
//! the Fracture is in and saves the pieces next to the project's models.
//!
//! The pieces stay in the part's own space. For a Part that's its shape at
//! its `Size`, centered on the origin; for a MeshPart, its model's file
//! units. Loading the whole file then gives a model whose size is the
//! source's, which the runtime uses to scale each piece to the part's
//! current `Size`.

use axcenity_platform::fs::PathExt as _;
use std::path::Path;

use axcenity_assets::{
    AlphaMode, Assets, MODELS_FOLDER, Model, fracture_graph_path, safe_file_name, unique_file_name,
};
use axcenity_core::{ClassName, Color3, Instance, InstanceId, Material, PartType, Value, World};
use glam::Vec3;

use crate::fracture_graph::graph_for_part;
use crate::{GlbMaterial, Mesh, Pattern, fracture_cells_near, write_glb};

/// What a Fracture asks for, read from its properties.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// How many pieces (`Pieces`), 1 to 256.
    pub pieces: usize,
    /// Which pieces (`Seed`): the same seed always breaks the same way.
    pub seed: u64,
    pub pattern: Pattern,
    /// How the inside of the cuts looks (`InteriorMaterial`), in the
    /// part's color.
    pub interior: Material,
    /// The file made last time (`PiecesId`), overwritten when generating
    /// again; empty for none.
    pub pieces_id: String,
    /// Weak spots (the Fracture's Attachments, destruction D2) in the
    /// part's own space: more, smaller pieces are cut there.
    pub focus: Vec<Vec3>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pieces: 12,
            seed: 0,
            pattern: Pattern::Uniform,
            interior: Material::Plastic,
            pieces_id: String::new(),
            focus: Vec::new(),
        }
    }
}

impl Settings {
    /// The settings of `fracture`, with defaults for any it doesn't have.
    pub fn of(fracture: &Instance) -> Self {
        let defaults = Self::default();
        let number = |name| fracture.property(name).and_then(Value::as_number);
        let pattern = match fracture.property("Pattern") {
            Some(Value::EnumItem(item))
                if item.enum_name == "FracturePattern" && item.item == "Impact" =>
            {
                Pattern::Impact
            }
            _ => Pattern::Uniform,
        };
        Self {
            pieces: number("Pieces").map_or(defaults.pieces, |n| n.round().max(1.0) as usize),
            // `as` turns NaN into 0 and stops at the largest u64.
            seed: number("Seed").map_or(defaults.seed, |n| n.max(0.0) as u64),
            pattern,
            interior: fracture
                .property("InteriorMaterial")
                .and_then(Value::as_material)
                .unwrap_or(defaults.interior),
            pieces_id: fracture
                .property("PiecesId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            focus: Vec::new(),
        }
    }
}

/// Cuts the part that the Fracture `fracture` is parented to into pieces by
/// the Fracture's `Pieces`, `Seed`, `Pattern` and `InteriorMaterial`, writes
/// `<name>.fracture.glb` and its connections, `<name>.fracture.json`
/// ([`FractureGraph`](axcenity_assets::FractureGraph)), and returns its project-relative path (to be
/// stored in the Fracture's `PiecesId`).
pub fn generate(
    world: &World,
    assets: &Assets,
    project: &Path,
    fracture: InstanceId,
) -> Result<String, String> {
    let instance = world
        .get(fracture)
        .ok_or_else(|| "The Fracture isn't in the game any more".to_owned())?;
    let part = instance.parent().ok_or_else(not_in_a_part)?;
    let mut settings = Settings::of(instance);
    settings.focus = weak_spots(world, fracture);
    let path = generate_for(world, assets, project, part, &settings)?;
    // What it was made for, so the editor can tell when the part or the
    // Fracture has changed since and make its pieces again.
    if let (Some(made_for), Some(connections)) =
        (signature(world, fracture), fracture_graph_path(&path))
    {
        let full = project.join(&connections);
        if let Some(mut graph) = axcenity_platform::fs::read_to_string(&full)
            .ok()
            .and_then(|text| axcenity_assets::FractureGraph::from_json(&text).ok())
        {
            graph.made_for = made_for;
            axcenity_platform::fs::write(&full, graph.to_json())
                .map_err(|err| format!("Could not write `{connections}`: {err}"))?;
            assets.forget(&connections);
        }
    }
    Ok(path)
}

/// The positions of the Attachments directly in `fracture`: its weak
/// spots, in its part's own space.
pub fn weak_spots(world: &World, fracture: InstanceId) -> Vec<Vec3> {
    let Some(instance) = world.get(fracture) else {
        return Vec::new();
    };
    instance
        .children()
        .iter()
        .filter_map(|&child| {
            let attachment = world.get(child)?;
            (attachment.class() == ClassName::Attachment).then_some(())?;
            let p = attachment.property("Position")?.as_vector3()?;
            Some(Vec3::new(p.x, p.y, p.z)).filter(|p| p.is_finite())
        })
        .collect()
}

/// A fingerprint of everything `fracture`'s pieces depend on (16 hex
/// digits of an FNV-1a hash): its part's shape, size, look and where it
/// stands (for the supports), and the Fracture's cutting settings and weak
/// spots. Two that differ mean the pieces are out of date. `None` if it
/// isn't in a part.
pub fn signature(world: &World, fracture: InstanceId) -> Option<String> {
    let instance = world.get(fracture)?;
    let part = world.get(instance.parent()?)?;
    if !part.class().is_base_part() {
        return None;
    }
    let mut text = format!("{:?}", part.class());
    for name in [
        "Size",
        "Shape",
        "MeshId",
        "Material",
        "Color",
        "Transparency",
        "Metalness",
        "Roughness",
        "TileSize",
        "Position",
        "Orientation",
        "Anchored",
    ] {
        if let Some(value) = part.property(name) {
            text.push_str(&format!(";{name}={value:?}"));
        }
    }
    for name in ["Pieces", "Seed", "Pattern", "InteriorMaterial"] {
        if let Some(value) = instance.property(name) {
            text.push_str(&format!(";{name}={value:?}"));
        }
    }
    for spot in weak_spots(world, fracture) {
        text.push_str(&format!(";spot={spot:?}"));
    }
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    Some(format!("{hash:016x}"))
}

/// Cuts `part` (a Part or MeshPart) by `settings`, writes the pieces, and
/// returns the file's project-relative path. See [`generate`].
pub fn generate_for(
    world: &World,
    assets: &Assets,
    project: &Path,
    part: InstanceId,
    settings: &Settings,
) -> Result<String, String> {
    let instance = world.get(part).ok_or_else(not_in_a_part)?;
    let source = if instance.class() == ClassName::MeshPart {
        mesh_part(instance, assets, project)?
    } else if instance.class().is_base_part() {
        part_source(instance)?
    } else {
        return Err(not_in_a_part());
    };

    // Weak spots in the mesh's space: a MeshPart's model is in its file's
    // units, stretched to the part's Size.
    let focus: Vec<Vec3> = settings
        .focus
        .iter()
        .map(|spot| source.in_mesh(instance, *spot))
        .collect();
    let (pieces, seeds) = fracture_cells_near(
        &source.mesh,
        settings.pieces,
        settings.seed,
        settings.pattern,
        &focus,
    );
    if pieces.is_empty() {
        return Err(format!(
            "`{}` has nothing to break: its mesh has no volume",
            instance.name()
        ));
    }
    let mut interior = interior_material(settings.interior, &source.materials);
    // An inside with a built-in look of its own repeats it every
    // `TileSize` units, as the part's outside does.
    if interior.surface.is_some() {
        interior.uv_scale = 1.0 / source.tile;
    }
    let bytes = write_glb(&pieces, &source.materials, &interior);

    let path = file_path(instance, &source.folder, project, &settings.pieces_id);
    let full = project.join(&path);
    if let Some(folder) = full.parent() {
        axcenity_platform::fs::create_dir_all(folder)
            .map_err(|err| format!("Could not make the folder for `{path}`: {err}"))?;
    }
    axcenity_platform::fs::write(&full, bytes)
        .map_err(|err| format!("Could not write `{path}`: {err}"))?;
    // Which pieces touch and which rest on something, beside them (AP3a).
    if let Some(connections) = fracture_graph_path(&path) {
        let graph = graph_for_part(world, part, &pieces, &seeds);
        axcenity_platform::fs::write(project.join(&connections), graph.to_json())
            .map_err(|err| format!("Could not write `{connections}`: {err}"))?;
        assets.forget(&connections);
    }
    // A file written again must be read again, not taken from the cache.
    assets.forget(&path);
    Ok(path)
}

/// Cuts the Part `part` (not a MeshPart) by `settings` as
/// [`generate_for`] does, and gives the pieces' `.glb` file as bytes,
/// writing nothing: for parts made while running, such as a floor plan's
/// panes and railings, whose pieces are kept in memory
/// ([`Assets::insert_model_file`]). The same part and settings always give
/// the same bytes. No connections are worked out: such pieces shatter.
pub fn pieces_of_part(part: &Instance, settings: &Settings) -> Result<Vec<u8>, String> {
    if !part.class().is_base_part() || part.class() == ClassName::MeshPart {
        return Err(not_in_a_part());
    }
    pieces_of_source(part, part_source(part)?, settings)
}

/// Cuts the MeshPart `part`, whose model `assets` already holds (such as a
/// floor plan's swept handrail, made while running), as
/// [`pieces_of_part`] cuts a Part. Its model's colours are kept; texture
/// files aren't, as such a model has none.
pub fn pieces_of_mesh_part(
    part: &Instance,
    assets: &Assets,
    settings: &Settings,
) -> Result<Vec<u8>, String> {
    if part.class() != ClassName::MeshPart {
        return Err(not_in_a_part());
    }
    let mut source = mesh_part(part, assets, Path::new(""))?;
    for material in &mut source.materials {
        material.base_color_texture = None;
    }
    pieces_of_source(part, source, settings)
}

/// `source` (`part`'s mesh and looks) cut by `settings`, as a `.glb` file.
fn pieces_of_source(
    part: &Instance,
    source: Source,
    settings: &Settings,
) -> Result<Vec<u8>, String> {
    let focus: Vec<Vec3> = settings
        .focus
        .iter()
        .map(|spot| source.in_mesh(part, *spot))
        .collect();
    let (pieces, _) = fracture_cells_near(
        &source.mesh,
        settings.pieces,
        settings.seed,
        settings.pattern,
        &focus,
    );
    if pieces.is_empty() {
        return Err(format!(
            "`{}` has nothing to break: its mesh has no volume",
            part.name()
        ));
    }
    let mut interior = interior_material(settings.interior, &source.materials);
    if interior.surface.is_some() {
        interior.uv_scale = 1.0 / source.tile;
    }
    Ok(write_glb(&pieces, &source.materials, &interior))
}

fn not_in_a_part() -> String {
    "A Fracture breaks the Part or MeshPart it's in".to_owned()
}

/// The mesh to break, its looks, and the folder its pieces go in.
struct Source {
    mesh: Mesh,
    materials: Vec<GlbMaterial>,
    /// Project-relative, with `/` between folders.
    folder: String,
    /// Units one copy of a built-in look's textures covers (`TileSize`).
    tile: f32,
}

impl Source {
    /// A point in `part`'s own space in the mesh's: the same for a Part,
    /// whose mesh is its shape at its size; a MeshPart's model is its
    /// file's units stretched to the part's `Size`.
    fn in_mesh(&self, part: &Instance, local: Vec3) -> Vec3 {
        if part.class() != ClassName::MeshPart {
            return local;
        }
        let (min, max) = self.mesh.bounds();
        let size = part
            .property("Size")
            .and_then(Value::as_vector3)
            .map_or(Vec3::ONE, |s| Vec3::new(s.x, s.y, s.z));
        let scale = (max - min) / size.abs().max(Vec3::splat(1e-6));
        (min + max) / 2.0 + local * scale
    }
}

/// A Part's shape at its size, in its one look. A Part whose Material has
/// a look of its own (Brick, Wood, …) gets coordinates that repeat it every
/// `TileSize` units, as the part is drawn, so its pieces look as it did.
fn part_source(part: &Instance) -> Result<Source, String> {
    let mut mesh = part_mesh(part);
    let look = part_look(part);
    let tile = part_tile(part);
    if look.surface.is_some() {
        crate::group::tile_part_uvs(&mut mesh, tile);
    }
    Ok(Source {
        mesh,
        materials: vec![look],
        folder: MODELS_FOLDER.to_owned(),
        tile,
    })
}

/// A part's `TileSize`, 8 when it has none or it isn't above 0.
fn part_tile(part: &Instance) -> f32 {
    part.property("TileSize")
        .and_then(Value::as_number)
        .map(|tile| tile as f32)
        .filter(|tile| tile.is_finite() && *tile > 0.0)
        .unwrap_or(8.0)
}

/// A Part's shape at its `Size`, centered on the origin.
pub(crate) fn part_mesh(part: &Instance) -> Mesh {
    let size = part
        .property("Size")
        .and_then(Value::as_vector3)
        .map_or(Vec3::new(4.0, 1.0, 2.0), |s| Vec3::new(s.x, s.y, s.z))
        .abs();
    let shape = part
        .property("Shape")
        .and_then(Value::as_part_type)
        .unwrap_or(PartType::Block);
    match shape {
        PartType::Block => Mesh::block(size),
        PartType::Wedge => Mesh::wedge(size),
        PartType::CornerWedge => Mesh::corner_wedge(size),
        PartType::Ball => Mesh::ball(size),
        PartType::Cylinder => Mesh::cylinder(size),
        PartType::Capsule => Mesh::capsule(size),
    }
}

/// A Part's one look: its `Color`, `Metalness`, `Roughness`, and its
/// Material's opacity and glow.
pub(crate) fn part_look(part: &Instance) -> GlbMaterial {
    let color = part
        .property("Color")
        .and_then(Value::as_color3)
        .unwrap_or(Color3::new(0.64, 0.64, 0.64));
    let material = part
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(Material::Plastic);
    let preset = material.preset();
    let number = |name, default: f64| {
        part.property(name)
            .and_then(Value::as_number)
            .unwrap_or(default) as f32
    };
    let linear = [color.r, color.g, color.b].map(srgb_to_linear);
    GlbMaterial {
        name: material.as_str().to_owned(),
        base_color: [linear[0], linear[1], linear[2], preset.opacity],
        metallic: number("Metalness", preset.metalness),
        roughness: number("Roughness", preset.roughness),
        emissive: if preset.glows { linear } else { [0.0; 3] },
        blend: preset.opacity < 1.0,
        base_color_texture: None,
        surface: crate::group::has_built_in_texture(material).then(|| material.as_str().to_owned()),
        uv_scale: 1.0,
    }
}

/// A MeshPart's model in its file's units, with the model's materials. The
/// pieces go next to the model, so its textures' paths still work.
fn mesh_part(part: &Instance, assets: &Assets, project: &Path) -> Result<Source, String> {
    let mesh_id = part
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if mesh_id.is_empty() {
        return Err(format!("`{}` has no model to break", part.name()));
    }
    let model = assets
        .model_blocking(mesh_id)
        .ok_or_else(|| format!("Could not load the model `{mesh_id}`"))?;
    let file = mesh_id.split('#').next().unwrap_or(mesh_id);
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mesh = Mesh::from_model(&model);
    Ok(Source {
        mesh,
        materials: model_materials(&model, &project.join(folder)),
        folder: folder.to_owned(),
        tile: part_tile(part),
    })
}

/// A material for each of `model`'s primitives. A texture is kept only if
/// its file is in `folder`, where the pieces' file will look for it.
pub(crate) fn model_materials(model: &Model, folder: &Path) -> Vec<GlbMaterial> {
    model
        .primitives
        .iter()
        .map(|primitive| {
            let material = &primitive.material;
            let texture = material
                .base_color_texture
                .as_ref()
                .and_then(|image| image.file.clone())
                .filter(|file| {
                    axcenity_assets::safe_path(file)
                        .is_some_and(|file| folder.join(file).fs_is_file())
                });
            GlbMaterial {
                name: material.name.clone(),
                base_color: material.base_color,
                metallic: material.metalness,
                roughness: material.roughness,
                emissive: material.emissive,
                blend: material.alpha_mode == AlphaMode::Blend,
                base_color_texture: texture,
                // A model made from a Part's pieces keeps its look, and
                // only a look's scale is written.
                surface: (!material.surface.is_empty()).then(|| material.surface.clone()),
                uv_scale: if material.surface.is_empty() {
                    1.0
                } else {
                    material.uv_scale[0]
                },
            }
        })
        .collect()
}

/// The inside of the cuts: `material`'s preset in the color of the first
/// look (the part's color), as a fresh break shows it (Paul's showcase
/// review, 2026-12-20: fresher fracture interiors). Until then the inside
/// was the outside's colour exactly, so a broken wall's insides read as
/// more of its face.
pub(crate) fn interior_material(material: Material, looks: &[GlbMaterial]) -> GlbMaterial {
    let preset = material.preset();
    let [r, g, b, _] = looks.first().map_or([1.0; 4], |look| look.base_color);
    let (color, roughness) = fresh_break(material, [r, g, b], preset.roughness as f32);
    let [r, g, b] = color;
    GlbMaterial {
        name: format!("Interior {}", material.as_str()),
        base_color: [r, g, b, preset.opacity],
        metallic: preset.metalness as f32,
        roughness,
        emissive: if preset.glows { [r, g, b] } else { [0.0; 3] },
        blend: preset.opacity < 1.0,
        base_color_texture: None,
        surface: crate::group::has_built_in_texture(material).then(|| material.as_str().to_owned()),
        uv_scale: 1.0,
    }
}

/// How a fresh break of `material` looks against its face of `color`
/// (linear) and `roughness`: stone and concrete break paler and drier (the
/// face is weathered and dirty, the inside isn't), brick a little brighter,
/// wood pale and raw across the grain, metal brighter and shinier (bare
/// metal under paint or rust). Glass, ice, neon and the rest break as they
/// are.
fn fresh_break(material: Material, color: [f32; 3], roughness: f32) -> ([f32; 3], f32) {
    // Toward this colour (as people pick it, sRGB) by this much, and the
    // roughness that far toward this.
    let (toward, by, rough) = match material {
        Material::Concrete | Material::Slate | Material::Granite => {
            ([0.78, 0.77, 0.74], 0.35, 0.95)
        }
        Material::Marble => ([0.92, 0.91, 0.88], 0.3, 0.7),
        Material::Brick => ([0.74, 0.42, 0.3], 0.3, 0.95),
        Material::Wood | Material::WoodPlanks => ([0.86, 0.72, 0.5], 0.45, 0.85),
        Material::Metal => ([0.78, 0.78, 0.8], 0.4, 0.3),
        _ => return (color, roughness),
    };
    let toward = toward.map(srgb_to_linear);
    let mixed = [0, 1, 2].map(|i| color[i] + (toward[i] - color[i]) * by);
    (mixed, roughness + (rough - roughness) * by)
}

/// Where the pieces go: `pieces_id` again if it's a `.glb` in the project,
/// so generating again replaces the old file; otherwise
/// `<folder>/<part name>.fracture.glb`, numbered if that's taken.
fn file_path(part: &Instance, folder: &str, project: &Path, pieces_id: &str) -> String {
    let file = pieces_id.split('#').next().unwrap_or_default();
    if file.to_ascii_lowercase().ends_with(".glb") && axcenity_assets::safe_path(file).is_some() {
        return file.to_owned();
    }
    let stem = safe_file_name(part.name()).unwrap_or_else(|| "Part".to_owned());
    let name = unique_file_name(&format!("{stem}.fracture.glb"), |name| {
        project.join(folder).join(name).fs_exists()
    });
    if folder.is_empty() {
        name
    } else {
        format!("{folder}/{name}")
    }
}

/// A color channel as people pick it (sRGB) to the linear value glTF wants.
pub(crate) fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
