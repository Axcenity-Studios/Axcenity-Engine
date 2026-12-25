//! Trim sheets on a floor plan's trims: with the FloorPlan's `TrimSheet`
//! set to a `.trim.json` (the Hub's Trim Sheet Maker writes them beside
//! their texture), its baseboards, crowns, door and window frames and
//! window ledges are drawn with a strip of the sheet each instead of a
//! plain colour.
//!
//! Parts take their textures in world space, so a strip can't be picked
//! out on one: each trim becomes a MeshPart with a box model of its own,
//! whose texture coordinates run along the box (`u` one copy of the sheet
//! per `units_across` units) and across the strip's band of the sheet
//! (`v0` to `v1`).
//!
//! The file (format 1): `{ "format": 1, "width", "height", "units_across",
//! "texture"?, "strips": [{ "name", "role", "v0", "v1", "height_units",
//! "profile"? }] }`, `v0`/`v1` in pixels from the image's top. The texture
//! is `texture` beside the file, or the file's name with `.png` for
//! `.trim.json`.

use std::sync::Arc;

use axcenity_assets::{Assets, Model, ModelMaterial, Primitive};
use serde::Deserialize;

use super::*;

/// The only layout this reads; the Trim Sheet Maker bumps it on a
/// breaking change.
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, Deserialize)]
struct File {
    format: u32,
    width: f32,
    height: f32,
    units_across: f32,
    #[serde(default)]
    texture: Option<String>,
    strips: Vec<FileStrip>,
}

#[derive(Clone, Debug, Deserialize)]
struct FileStrip {
    role: String,
    v0: f32,
    v1: f32,
}

/// A trim sheet read: its texture and where each role's strip is on it.
#[derive(Clone)]
pub struct TrimSheet {
    texture: Arc<axcenity_assets::Image>,
    units_across: f32,
    /// Each role's band, as texture coordinates from the top (0 to 1).
    strips: Vec<(String, f32, f32)>,
}

impl TrimSheet {
    /// The sheet at `path` in `assets`, or why it can't be read.
    pub fn load(assets: &Assets, path: &str) -> Result<TrimSheet, String> {
        let bytes = assets.read_file(path)?;
        let file: File = serde_json::from_slice(&bytes)
            .map_err(|err| format!("the trim sheet `{path}` isn't a trim layout: {err}"))?;
        if file.format != FORMAT {
            return Err(format!(
                "the trim sheet `{path}` is format {}; this version reads format {FORMAT}",
                file.format
            ));
        }
        if file.width <= 0.0 || file.height <= 0.0 || file.units_across <= 0.0 {
            return Err(format!("the trim sheet `{path}` has no size"));
        }
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let texture = match &file.texture {
            Some(name) if folder.is_empty() => name.clone(),
            Some(name) => format!("{folder}/{name}"),
            None => format!(
                "{}.png",
                path.trim_end_matches(".json").trim_end_matches(".trim")
            ),
        };
        let image = assets
            .texture_blocking(&texture)
            .ok_or_else(|| format!("the trim sheet `{path}` can't load its texture `{texture}`"))?;
        let strips = file
            .strips
            .iter()
            .map(|strip| {
                (
                    strip.role.to_ascii_lowercase(),
                    (strip.v0 / file.height).clamp(0.0, 1.0),
                    (strip.v1 / file.height).clamp(0.0, 1.0),
                )
            })
            .collect();
        Ok(TrimSheet {
            texture: image,
            units_across: file.units_across,
            strips,
        })
    }

    /// The band of the first strip for `role`.
    fn band(&self, role: &str) -> Option<(f32, f32)> {
        self.strips
            .iter()
            .find(|(r, ..)| r == role)
            .map(|&(_, v0, v1)| (v0, v1))
    }
}

/// The trim sheet role a floor plan part of this name takes, if any.
pub fn role_of(name: &str) -> Option<&'static str> {
    match name {
        "Baseboard" => Some("baseboard"),
        "Crown" => Some("crown"),
        "Frame" => Some("casing"),
        "Ledge" => Some("sill"),
        _ => None,
    }
}

/// A box `size` big drawn with `sheet`'s strip for `role` running along
/// its longest side, or `None` if the sheet has no such strip.
pub fn trim_model(sheet: &TrimSheet, role: &str, size: Vec3) -> Option<Model> {
    let (v0, v1) = sheet.band(role)?;
    let half = size / 2.0;
    let long = if size.x >= size.y && size.x >= size.z {
        0
    } else if size.y >= size.z {
        1
    } else {
        2
    };
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    // Each face: its outward axis and sign; its two in-face axes.
    for axis in 0..3 {
        for sign in [1.0f32, -1.0] {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            // `u` along the box's long side (or the face's longer side), `v`
            // across the band, the top of the band at the top or outside.
            let (along, across) = if a == long || (b != long && size[a] >= size[b]) {
                (a, b)
            } else {
                (b, a)
            };
            let base = positions.len() as u32;
            for (s, t) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut p = Vec3::ZERO;
                p[axis] = sign * half[axis];
                p[along] = s * half[along];
                p[across] = t * half[across];
                let mut n = Vec3::ZERO;
                n[axis] = sign;
                positions.push(p.to_array());
                normals.push(n.to_array());
                let u = (p[along] + half[along]) / sheet.units_across;
                let from_top = (half[across] - p[across]) / size[across].max(1e-3);
                uvs.push([u, v0 + (v1 - v0) * from_top]);
            }
            // Anticlockwise seen from outside.
            let mut corners = [Vec3::ZERO; 4];
            for (k, c) in corners.iter_mut().enumerate() {
                *c = Vec3::from(positions[base as usize + k]);
            }
            let facing = (corners[1] - corners[0])
                .cross(corners[2] - corners[0])
                .dot(Vec3::from(normals[base as usize]));
            if facing > 0.0 {
                indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            } else {
                indices.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            }
        }
    }
    let material = ModelMaterial {
        name: format!("Trim {role}"),
        base_color_texture: Some(sheet.texture.clone()),
        roughness: 0.7,
        ..ModelMaterial::default()
    };
    let primitive = Primitive::new(positions, normals, uvs, indices, material);
    // With simpler copies: a street of houses' trims, far away.
    Model::from_primitives_with_copies(vec![primitive], Vec::new()).ok()
}
