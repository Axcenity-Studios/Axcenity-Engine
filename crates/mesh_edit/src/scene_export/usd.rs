//! Export as Model's USD: the same objects as the `.glb`, written as a
//! plain-text `.usda` layer (Pixar's USD, read by Omniverse, Houdini,
//! Blender, Maya, Unreal and Apple's Quick Look as `.usdz`), with
//! `UsdPreviewSurface` materials and the texture files it names.
//!
//! The tree is kept: everything sits under one root prim (the file's
//! `defaultPrim`), a part with nothing inside it is a `Mesh`, a part with
//! parts inside it an `Xform` holding its `Mesh` (`Geom`) and them, and a
//! group an `Xform`. A part's looks are `GeomSubset`s of its one mesh,
//! each bound to its material in `Looks`. Prim names are the Explorer's,
//! made into USD identifiers (letters, digits and `_`). The stage says its
//! units (`metersPerUnit`) and that Y is up, so a building opens at its
//! real size whichever way it was written.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use glam::{Quat, Vec3};

use super::{
    ExportNode, ExportOptions, ExportReport, Images, Materials, Scale, look_notes, placed,
    plain_name, used_looks,
};
use crate::Surface;
use crate::glb::{EmbeddedImage, EmbeddedMaps, surface_triangles};
use crate::group::GroupLook;

/// A `.usda` layer and the texture files it names (paths relative to the
/// layer's folder, with `/` between folders), the root layer first when
/// packed into a `.usdz`.
#[derive(Clone, Debug, Default)]
pub struct UsdFiles {
    pub usda: String,
    pub textures: Vec<(String, Vec<u8>)>,
    pub report: ExportReport,
}

/// `name` as a USD prim name: letters, digits and `_`, not starting with
/// a digit (`Wall 3` is `Wall_3`, `2nd Floor` is `_2nd_Floor`).
pub fn prim_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.chars().all(|c| c == '_') {
        out = "Object".to_owned();
    }
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// Names already used under one parent, so siblings never share one.
#[derive(Default)]
struct Siblings(HashSet<String>);

impl Siblings {
    fn unique(&mut self, name: &str) -> String {
        let base = prim_name(name);
        let mut name = base.clone();
        let mut n = 2;
        while !self.0.insert(name.clone()) {
            name = format!("{base}_{n}");
            n += 1;
        }
        name
    }
}

/// A material written in `Looks`: its prim path.
struct Look {
    path: String,
}

/// `nodes` as a `.usda` whose root prim is named after `stem`.
pub fn export_usda(
    nodes: &[ExportNode],
    options: &ExportOptions,
    stem: &str,
    read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> UsdFiles {
    let mut out = UsdFiles::default();
    let mut images = Images {
        read,
        seen: HashMap::new(),
    };
    let root = prim_name(stem);
    let metres = match options.scale {
        Scale::Metres { .. } => 1.0,
        Scale::Units => axcenity_core::units::METRES_PER_UNIT,
    };
    let texture_folder = format!("{}_textures", plain_name(stem));

    // Each node's children, and its frame in the file (to place its
    // children inside it, as the .glb does).
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut roots = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        match node.parent.filter(|&parent| parent < index) {
            Some(parent) => children[parent].push(index),
            None => roots.push(index),
        }
    }

    let mut materials = Materials::new();
    let mut looks: Vec<Look> = Vec::new();
    let mut looks_text = String::new();
    let mut texture_of: HashMap<u64, String> = HashMap::new();
    let mut body = String::new();
    let mut top = Siblings::default();
    top.0.insert("Looks".to_owned());
    let mut writer = Writer {
        nodes,
        options,
        children: &children,
    };
    for &index in &roots {
        let name = top.unique(&nodes[index].name);
        writer.node(
            index,
            &name,
            &format!("/{root}"),
            (Quat::IDENTITY, Vec3::ZERO),
            1,
            &mut body,
            &mut |look: &GroupLook, notes: &mut Vec<String>| match materials.find(look) {
                Ok(index) => looks[index].path.clone(),
                Err(name) => {
                    let prim = prim_name(&name);
                    let path = format!("/{root}/Looks/{prim}");
                    let embedded = images.embedded(look, notes);
                    write_material(
                        &mut looks_text,
                        &prim,
                        &path,
                        look,
                        &embedded,
                        &texture_folder,
                        &mut texture_of,
                        &mut out.textures,
                    );
                    materials.add(look, name);
                    looks.push(Look { path: path.clone() });
                    path
                }
            },
            &mut out.report,
        );
    }

    let u = &mut out.usda;
    let _ = writeln!(u, "#usda 1.0");
    let _ = writeln!(u, "(");
    let _ = writeln!(u, "    defaultPrim = \"{root}\"");
    let _ = writeln!(u, "    doc = \"Exported from Axcenity Engine\"");
    let _ = writeln!(u, "    metersPerUnit = {metres}");
    let _ = writeln!(u, "    upAxis = \"Y\"");
    let _ = writeln!(u, ")\n");
    let _ = writeln!(u, "def Xform \"{root}\" (\n    kind = \"component\"\n)\n{{");
    u.push_str(&body);
    if !looks_text.is_empty() {
        let _ = writeln!(u, "    def Scope \"Looks\"\n    {{");
        u.push_str(&looks_text);
        let _ = writeln!(u, "    }}");
    }
    let _ = writeln!(u, "}}");
    out.report.materials = materials.names.len();
    out.report.textures = out.textures.len();
    out
}

struct Writer<'a> {
    nodes: &'a [ExportNode],
    options: &'a ExportOptions,
    children: &'a [Vec<usize>],
}

impl Writer<'_> {
    /// Writes node `index` as the prim `name` under `parent_path`, inside
    /// the frame `parent` (its rotation and place in the file), and its
    /// children inside it.
    #[allow(clippy::too_many_arguments)]
    fn node(
        &mut self,
        index: usize,
        name: &str,
        parent_path: &str,
        parent: (Quat, Vec3),
        depth: usize,
        out: &mut String,
        material: &mut dyn FnMut(&GroupLook, &mut Vec<String>) -> String,
        report: &mut ExportReport,
    ) {
        let pad = "    ".repeat(depth);
        let node = &self.nodes[index];
        let path = format!("{parent_path}/{name}");
        let part = node
            .part
            .as_ref()
            .and_then(|part| placed(part, self.options));
        let kids = &self.children[index];

        // The part's mesh: its triangles, a subset per look.
        let mut mesh = String::new();
        let mut frame = parent;
        let mut transform = String::new();
        if let Some(part) = &part {
            let (parent_rotation, parent_translation) = parent;
            let to_parent = parent_rotation.inverse();
            let rotation = (to_parent * part.rotation).normalize();
            let translation = to_parent * (part.translation - parent_translation);
            frame = (part.rotation, part.translation);
            let mut ops = Vec::new();
            if translation.length_squared() > 0.0 {
                let _ = writeln!(
                    transform,
                    "{pad}    double3 xformOp:translate = ({}, {}, {})",
                    translation.x, translation.y, translation.z
                );
                ops.push("\"xformOp:translate\"");
            }
            if rotation.angle_between(Quat::IDENTITY) > 1e-6 {
                // USD's quaternions are written real part first.
                let _ = writeln!(
                    transform,
                    "{pad}    quatf xformOp:orient = ({}, {}, {}, {})",
                    rotation.w, rotation.x, rotation.y, rotation.z
                );
                ops.push("\"xformOp:orient\"");
            }
            if !ops.is_empty() {
                let _ = writeln!(
                    transform,
                    "{pad}    uniform token[] xformOpOrder = [{}]",
                    ops.join(", ")
                );
            }
            mesh = self.mesh_body(part, &pad, material, report);
        }
        let has_mesh = !mesh.is_empty();
        if has_mesh && kids.is_empty() {
            // A part with nothing inside: one Mesh prim, placed.
            let _ = writeln!(
                out,
                "{pad}def Mesh \"{name}\" (\n{pad}    prepend apiSchemas = [\"MaterialBindingAPI\"]\n{pad})\n{pad}{{"
            );
            out.push_str(&transform);
            out.push_str(&mesh);
            let _ = writeln!(out, "{pad}}}");
            return;
        }
        let _ = writeln!(out, "{pad}def Xform \"{name}\"\n{pad}{{");
        out.push_str(&transform);
        let mut siblings = Siblings::default();
        if has_mesh {
            siblings.0.insert("Geom".to_owned());
            let inner = format!("{pad}    ");
            let _ = writeln!(
                out,
                "{inner}def Mesh \"Geom\" (\n{inner}    prepend apiSchemas = [\"MaterialBindingAPI\"]\n{inner})\n{inner}{{"
            );
            // The mesh body was written one level in.
            for line in mesh.lines() {
                let _ = writeln!(out, "    {line}");
            }
            let _ = writeln!(out, "{inner}}}");
        }
        for &child in kids {
            let child_name = siblings.unique(&self.nodes[child].name);
            self.node(
                child,
                &child_name,
                &path,
                frame,
                depth + 1,
                out,
                material,
                report,
            );
        }
        let _ = writeln!(out, "{pad}}}");
    }

    /// The attributes (and look subsets) of `part`'s mesh prim, indented
    /// under `pad`; empty when nothing is drawn.
    fn mesh_body(
        &self,
        part: &super::Placed<'_>,
        pad: &str,
        material: &mut dyn FnMut(&GroupLook, &mut Vec<String>) -> String,
        report: &mut ExportReport,
    ) -> String {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        let mut uvs = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut subsets: Vec<(String, Vec<usize>)> = Vec::new();
        let mut has_uvs = true;
        for look_index in used_looks(&part.mesh) {
            let Some(look) = part.source.looks.get(look_index as usize) else {
                continue;
            };
            look_notes(part.source, look, &mut report.notes);
            let vertices = surface_triangles(&part.mesh, Surface::Outer(look_index));
            if vertices.indices.is_empty() {
                continue;
            }
            let bound = material(look, &mut report.notes);
            let first_face = indices.len() / 3;
            let base = points.len() as u32;
            has_uvs &= vertices.uvs.len() == vertices.positions.len();
            points.extend_from_slice(&vertices.positions);
            normals.extend(vertices.normals.iter().map(|n| n.normalize_or(Vec3::Y)));
            uvs.extend_from_slice(&vertices.uvs);
            indices.extend(vertices.indices.iter().map(|i| i + base));
            let faces: Vec<usize> = (first_face..indices.len() / 3).collect();
            report.triangles += faces.len();
            subsets.push((bound, faces));
        }
        if indices.is_empty() {
            return String::new();
        }
        report.parts += 1;
        let mut s = String::new();
        let list = |values: Vec<String>| values.join(", ");
        let _ = writeln!(
            s,
            "{pad}    int[] faceVertexCounts = [{}]",
            list(vec!["3".to_owned(); indices.len() / 3])
        );
        let _ = writeln!(
            s,
            "{pad}    int[] faceVertexIndices = [{}]",
            list(indices.iter().map(u32::to_string).collect())
        );
        let _ = writeln!(
            s,
            "{pad}    point3f[] points = [{}]",
            list(
                points
                    .iter()
                    .map(|p| format!("({}, {}, {})", p.x, p.y, p.z))
                    .collect()
            )
        );
        if normals.len() == points.len() {
            let _ = writeln!(
                s,
                "{pad}    normal3f[] normals = [{}] (\n{pad}        interpolation = \"vertex\"\n{pad}    )",
                list(
                    normals
                        .iter()
                        .map(|n| format!("({}, {}, {})", n.x, n.y, n.z))
                        .collect()
                )
            );
        }
        if has_uvs && uvs.len() == points.len() {
            // USD's t grows up the image; the engine's v grows down.
            let _ = writeln!(
                s,
                "{pad}    texCoord2f[] primvars:st = [{}] (\n{pad}        interpolation = \"vertex\"\n{pad}    )",
                list(
                    uvs.iter()
                        .map(|uv| format!("({}, {})", uv.x, 1.0 - uv.y))
                        .collect()
                )
            );
        }
        let _ = writeln!(s, "{pad}    uniform token subdivisionScheme = \"none\"");
        if subsets.len() == 1 {
            let _ = writeln!(s, "{pad}    rel material:binding = <{}>", subsets[0].0);
        } else {
            let _ = writeln!(
                s,
                "{pad}    uniform token subsetFamily:materialBind:familyType = \"partition\""
            );
            let mut names = Siblings::default();
            for (bound, faces) in &subsets {
                let look = bound.rsplit('/').next().unwrap_or("Look");
                let name = names.unique(look);
                let _ = writeln!(
                    s,
                    "\n{pad}    def GeomSubset \"{name}\" (\n{pad}        prepend apiSchemas = [\"MaterialBindingAPI\"]\n{pad}    )\n{pad}    {{"
                );
                let _ = writeln!(s, "{pad}        uniform token elementType = \"face\"");
                let _ = writeln!(
                    s,
                    "{pad}        uniform token familyName = \"materialBind\""
                );
                let _ = writeln!(
                    s,
                    "{pad}        int[] indices = [{}]",
                    list(faces.iter().map(usize::to_string).collect())
                );
                let _ = writeln!(s, "{pad}        rel material:binding = <{bound}>");
                let _ = writeln!(s, "{pad}    }}");
            }
        }
        s
    }
}

/// Writes `look` as the material prim `name` at `path` (inside `Looks`):
/// a `UsdPreviewSurface` with its colour, roughness, metalness, opacity
/// and glow, each map a `UsdUVTexture` reading the file written for it in
/// `folder` (each image once).
#[allow(clippy::too_many_arguments)]
fn write_material(
    out: &mut String,
    name: &str,
    path: &str,
    look: &GroupLook,
    embedded: &EmbeddedMaps,
    folder: &str,
    texture_of: &mut HashMap<u64, String>,
    textures: &mut Vec<(String, Vec<u8>)>,
) {
    let material = &look.material;
    let [r, g, b, a] = material.base_color;
    let [er, eg, eb] = material.emissive;
    let shader = format!("{path}/Surface");
    let reader = format!("{path}/UV");
    let mut file_of = |image: &EmbeddedImage, role: &str| -> String {
        texture_of
            .entry(image.hash)
            .or_insert_with(|| {
                let extension = if image.png.starts_with(&[0xFF, 0xD8, 0xFF]) {
                    "jpg"
                } else {
                    "png"
                };
                let file = format!("{folder}/{}_{role}.{extension}", plain_name(name));
                textures.push((file.clone(), image.png.to_vec()));
                file
            })
            .clone()
    };
    // Each map: its shader's text, and the input it feeds.
    let mut maps = String::new();
    let mut texture = |role: &str,
                       image: &EmbeddedImage,
                       color_space: &str,
                       scale: [f32; 4],
                       bias: [f32; 4]| {
        let file = file_of(image, role);
        let _ = writeln!(maps, "\n            def Shader \"{role}\"\n            {{");
        let _ = writeln!(
            maps,
            "                uniform token info:id = \"UsdUVTexture\""
        );
        let _ = writeln!(maps, "                asset inputs:file = @{file}@");
        let _ = writeln!(
            maps,
            "                token inputs:sourceColorSpace = \"{color_space}\""
        );
        let _ = writeln!(
            maps,
            "                float2 inputs:st.connect = <{reader}.outputs:result>"
        );
        let _ = writeln!(maps, "                token inputs:wrapS = \"repeat\"");
        let _ = writeln!(maps, "                token inputs:wrapT = \"repeat\"");
        let _ = writeln!(
            maps,
            "                float4 inputs:scale = ({}, {}, {}, {})",
            scale[0], scale[1], scale[2], scale[3]
        );
        if bias != [0.0; 4] {
            let _ = writeln!(
                maps,
                "                float4 inputs:bias = ({}, {}, {}, {})",
                bias[0], bias[1], bias[2], bias[3]
            );
        }
        let _ = writeln!(
            maps,
            "                float3 outputs:rgb\n                float outputs:r\n                float outputs:g\n                float outputs:b\n                float outputs:a"
        );
        let _ = writeln!(maps, "            }}");
        format!("{path}/{role}")
    };
    let mut inputs = Vec::new();
    let transparent = material.alpha_mode != axcenity_assets::AlphaMode::Opaque;
    match &embedded.base_color {
        Some(image) => {
            let map = texture("color", image, "sRGB", [r, g, b, a], [0.0; 4]);
            inputs.push(format!(
                "color3f inputs:diffuseColor.connect = <{map}.outputs:rgb>"
            ));
            if transparent {
                inputs.push(format!("float inputs:opacity.connect = <{map}.outputs:a>"));
            }
        }
        None => {
            inputs.push(format!("color3f inputs:diffuseColor = ({r}, {g}, {b})"));
            if transparent {
                inputs.push(format!("float inputs:opacity = {a}"));
            }
        }
    }
    let roughness = material.roughness.clamp(0.0, 1.0);
    let metalness = material.metalness.clamp(0.0, 1.0);
    match &embedded.metal_rough {
        // glTF's packed map: roughness in green, metalness in blue.
        Some(image) => {
            let map = texture(
                "metal_rough",
                image,
                "raw",
                [1.0, roughness, metalness, 1.0],
                [0.0; 4],
            );
            inputs.push(format!(
                "float inputs:roughness.connect = <{map}.outputs:g>"
            ));
            inputs.push(format!("float inputs:metallic.connect = <{map}.outputs:b>"));
        }
        None => {
            inputs.push(format!("float inputs:roughness = {roughness}"));
            inputs.push(format!("float inputs:metallic = {metalness}"));
        }
    }
    if let Some(image) = &embedded.normal {
        let s = material.normal_scale;
        let map = texture(
            "normal",
            image,
            "raw",
            [2.0 * s, 2.0 * s, 2.0, 1.0],
            [-s, -s, -1.0, 0.0],
        );
        inputs.push(format!(
            "normal3f inputs:normal.connect = <{map}.outputs:rgb>"
        ));
    }
    if let Some(image) = &embedded.occlusion {
        let map = texture("occlusion", image, "raw", [1.0; 4], [0.0; 4]);
        inputs.push(format!(
            "float inputs:occlusion.connect = <{map}.outputs:r>"
        ));
    }
    match &embedded.emissive {
        Some(image) => {
            let map = texture("emissive", image, "sRGB", [er, eg, eb, 1.0], [0.0; 4]);
            inputs.push(format!(
                "color3f inputs:emissiveColor.connect = <{map}.outputs:rgb>"
            ));
        }
        None if [er, eg, eb] != [0.0; 3] => {
            inputs.push(format!("color3f inputs:emissiveColor = ({er}, {eg}, {eb})"));
        }
        None => {}
    }

    let _ = writeln!(out, "        def Material \"{name}\"\n        {{");
    let _ = writeln!(
        out,
        "            token outputs:surface.connect = <{shader}.outputs:surface>"
    );
    let _ = writeln!(out, "\n            def Shader \"Surface\"\n            {{");
    let _ = writeln!(
        out,
        "                uniform token info:id = \"UsdPreviewSurface\""
    );
    for input in inputs {
        let _ = writeln!(out, "                {input}");
    }
    let _ = writeln!(out, "                token outputs:surface\n            }}");
    if !maps.is_empty() {
        let _ = writeln!(out, "\n            def Shader \"UV\"\n            {{");
        let _ = writeln!(
            out,
            "                uniform token info:id = \"UsdPrimvarReader_float2\""
        );
        let _ = writeln!(out, "                string inputs:varname = \"st\"");
        let _ = writeln!(out, "                float2 outputs:result\n            }}");
        out.push_str(&maps);
    }
    let _ = writeln!(out, "        }}");
}
