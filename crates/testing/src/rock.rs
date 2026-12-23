//! The `rocks` stress scene's rock: a lumpy sphere of about 250,000
//! triangles, written as a `.glb` with positions, normals, texture
//! coordinates (around and down, once over its surface) and indices and
//! no material (so it's opaque). Dense enough that the importer gives it
//! clusters (virtualized geometry), and the same every time. Its textures
//! for the `textured` scene are [`texture`]'s.

use std::f32::consts::PI;

/// Rings from pole to pole and corners around each ring.
const RINGS: usize = 251;
const SEGMENTS: usize = 500;

/// The rock's corners and triangles (counter-clockwise from outside).
pub fn mesh() -> (Vec<[f32; 3]>, Vec<u32>) {
    let (positions, _, indices) = mesh_with_uvs();
    (positions, indices)
}

/// The rock's corners, their texture coordinates and its triangles. A
/// ring's first corner is there twice, at U 0 and U 1, so the seam is
/// split.
pub fn mesh_with_uvs() -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let radius = |theta: f32, phi: f32| {
        1.0 + 0.12 * (3.0 * theta).sin() * (4.0 * phi).cos()
            + 0.05 * (9.0 * theta + 2.0 * phi).sin()
            + 0.02 * (23.0 * theta).cos() * (17.0 * phi).sin()
    };
    let mut positions = vec![[0.0, radius(0.0, 0.0), 0.0]];
    let mut uvs = vec![[0.5, 0.0]];
    for ring in 1..RINGS {
        let theta = PI * ring as f32 / RINGS as f32;
        for segment in 0..=SEGMENTS {
            let phi = 2.0 * PI * (segment % SEGMENTS) as f32 / SEGMENTS as f32;
            let r = radius(theta, phi);
            positions.push([
                r * theta.sin() * phi.cos(),
                r * theta.cos(),
                r * theta.sin() * phi.sin(),
            ]);
            uvs.push([segment as f32 / SEGMENTS as f32, ring as f32 / RINGS as f32]);
        }
    }
    positions.push([0.0, -radius(PI, 0.0), 0.0]);
    uvs.push([0.5, 1.0]);
    let bottom = (positions.len() - 1) as u32;
    let at = |ring: usize, segment: usize| (1 + (ring - 1) * (SEGMENTS + 1) + segment) as u32;
    let mut indices = Vec::new();
    for segment in 0..SEGMENTS {
        indices.extend([0, at(1, segment + 1), at(1, segment)]);
        indices.extend([bottom, at(RINGS - 1, segment), at(RINGS - 1, segment + 1)]);
    }
    for ring in 1..RINGS - 1 {
        for segment in 0..SEGMENTS {
            let (a, b) = (at(ring, segment), at(ring, segment + 1));
            let (c, d) = (at(ring + 1, segment), at(ring + 1, segment + 1));
            indices.extend([a, b, c, b, d, c]);
        }
    }
    (positions, uvs, indices)
}

/// Each corner's normal: the sum of its triangles' (area-weighted).
fn normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut sums = vec![[0.0f32; 3]; positions.len()];
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| positions[triangle[k] as usize]);
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for &corner in triangle {
            let sum = &mut sums[corner as usize];
            for k in 0..3 {
                sum[k] += n[k];
            }
        }
    }
    for sum in &mut sums {
        let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
        if length > 0.0 {
            *sum = sum.map(|k| k / length);
        }
    }
    sums
}

/// The rock as a `.glb` file.
pub fn glb() -> Vec<u8> {
    let (positions, uvs, indices) = mesh_with_uvs();
    let mut normals = normals(&positions, &indices);
    // The seam's two copies of each corner share one normal.
    for ring in 1..RINGS {
        let (first, last) = (
            1 + (ring - 1) * (SEGMENTS + 1),
            1 + (ring - 1) * (SEGMENTS + 1) + SEGMENTS,
        );
        let sum = [0, 1, 2].map(|k| normals[first][k] + normals[last][k]);
        let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
        if length > 0.0 {
            let shared = sum.map(|k| k / length);
            normals[first] = shared;
            normals[last] = shared;
        }
    }
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for corner in &positions {
        for k in 0..3 {
            low[k] = low[k].min(corner[k]);
            high[k] = high[k].max(corner[k]);
        }
    }
    let mut bin = Vec::new();
    for corner in positions.iter().chain(&normals) {
        for k in corner {
            bin.extend(k.to_le_bytes());
        }
    }
    for uv in &uvs {
        for k in uv {
            bin.extend(k.to_le_bytes());
        }
    }
    for index in &indices {
        bin.extend(index.to_le_bytes());
    }
    let corners_bytes = positions.len() * 12;
    let uv_bytes = positions.len() * 8;
    let json = serde_json::json!({
        "asset": { "version": "2.0", "generator": "Axcenity stress scenes" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": "Rock" }],
        "meshes": [{ "name": "Rock", "primitives": [{
            "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
            "indices": 3,
        }]}],
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": corners_bytes, "target": 34962 },
            { "buffer": 0, "byteOffset": corners_bytes, "byteLength": corners_bytes, "target": 34962 },
            { "buffer": 0, "byteOffset": corners_bytes * 2, "byteLength": uv_bytes, "target": 34962 },
            { "buffer": 0, "byteOffset": corners_bytes * 2 + uv_bytes, "byteLength": indices.len() * 4, "target": 34963 },
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": positions.len(), "type": "VEC3",
              "min": low, "max": high },
            { "bufferView": 1, "componentType": 5126, "count": normals.len(), "type": "VEC3" },
            { "bufferView": 2, "componentType": 5126, "count": uvs.len(), "type": "VEC2" },
            { "bufferView": 3, "componentType": 5125, "count": indices.len(), "type": "SCALAR" },
        ],
    });
    let mut json = serde_json::to_vec(&json).expect("plain JSON");
    // Chunks are padded to four bytes: JSON with spaces, binary with zeros.
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

/// Which of a texture set's maps [`texture`] makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Map {
    Color,
    Normal,
    Roughness,
}

impl Map {
    pub const ALL: [Map; 3] = [Map::Color, Map::Normal, Map::Roughness];

    /// The map's name in its file's name (`Rock0_BaseColor.jpg`), as
    /// scanned assets name theirs.
    pub fn name(self) -> &'static str {
        match self {
            Map::Color => "BaseColor",
            Map::Normal => "Normal",
            Map::Roughness => "Roughness",
        }
    }
}

/// Texture set `set`'s `map`, `size` pixels square, as a JPEG: bumpy stone
/// made of a few waves (each wave is a product of one along U and one
/// along V, so they're worked out once a row and a column and 8K takes
/// seconds), the same every time, each set its own.
pub fn texture(set: usize, map: Map, size: u32) -> Vec<u8> {
    const OCTAVES: [(f32, f32); 4] = [(3.0, 0.5), (11.0, 0.25), (37.0, 0.15), (113.0, 0.1)];
    let phase = set as f32 * 1.7;
    let tau = 2.0 * PI;
    // At each pixel along one side, each octave's sine and cosine.
    let along = |shift: f32| -> Vec<[(f32, f32); 4]> {
        (0..size)
            .map(|i| {
                OCTAVES.map(|(octave, _)| {
                    (tau * octave * i as f32 / size as f32 + shift * octave).sin_cos()
                })
            })
            .collect()
    };
    let (across_u, across_v) = (along(phase), along(phase * 0.37));
    let tint = [
        [0.52, 0.49, 0.45],
        [0.45, 0.42, 0.36],
        [0.58, 0.55, 0.52],
        [0.40, 0.38, 0.37],
    ][set % 4];
    let channels = if map == Map::Roughness { 1 } else { 3 };
    let mut pixels = Vec::with_capacity((size * size) as usize * channels);
    for v in &across_v {
        for u in &across_u {
            // The height and its slopes along U and V.
            let (mut height, mut slope_u, mut slope_v) = (0.0, 0.0, 0.0);
            for (k, &(octave, amount)) in OCTAVES.iter().enumerate() {
                let ((sin_u, cos_u), (sin_v, cos_v)) = (u[k], v[k]);
                height += amount * sin_u * cos_v;
                slope_u += amount * octave * cos_u * cos_v;
                slope_v -= amount * octave * sin_u * sin_v;
            }
            match map {
                Map::Color => {
                    let light = 0.8 + 0.4 * height;
                    pixels.extend(tint.map(|c| ((c * light).clamp(0.0, 1.0) * 255.0) as u8));
                }
                Map::Normal => {
                    // A tangent-space normal from the slopes (OpenGL's
                    // green, up the texture).
                    let n = [-slope_u * 0.02, -slope_v * 0.02, 1.0];
                    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    pixels.extend(n.map(|k| ((k / length * 0.5 + 0.5) * 255.0) as u8));
                }
                Map::Roughness => {
                    pixels.push(((0.7 - 0.2 * height).clamp(0.0, 1.0) * 255.0) as u8);
                }
            }
        }
    }
    let color = if channels == 1 {
        image::ExtendedColorType::L8
    } else {
        image::ExtendedColorType::Rgb8
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode(&pixels, size, size, color)
        .expect("an image in memory");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rock_is_a_quarter_million_opaque_triangles_that_load() {
        let (positions, indices) = mesh();
        assert_eq!(indices.len() / 3, 2 * SEGMENTS * (RINGS - 1));
        assert!(indices.len() / 3 >= 250_000);
        assert!(
            indices
                .iter()
                .all(|&index| (index as usize) < positions.len())
        );
        let model = axcenity_assets::load_model(
            &glb(),
            std::path::Path::new("."),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        assert_eq!(model.primitives.len(), 1);
        let primitive = &model.primitives[0];
        assert_eq!(primitive.indices.len(), indices.len());
        assert!(matches!(
            primitive.material.alpha_mode,
            axcenity_assets::AlphaMode::Opaque
        ));
    }

    #[test]
    fn a_texture_set_is_three_jpegs_of_their_size() {
        for map in Map::ALL {
            let bytes = texture(2, map, 64);
            let image = image::load_from_memory(&bytes).unwrap();
            assert_eq!((image.width(), image.height()), (64, 64), "{map:?}");
        }
        assert_ne!(texture(0, Map::Color, 32), texture(1, Map::Color, 32));
    }

    #[test]
    fn the_rocks_triangles_face_outward() {
        let (positions, indices) = mesh();
        for triangle in indices.chunks_exact(3).step_by(997) {
            let [a, b, c] = [0, 1, 2].map(|k| positions[triangle[k] as usize]);
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let middle = [0, 1, 2].map(|k| a[k] + b[k] + c[k]);
            let outward = n[0] * middle[0] + n[1] * middle[1] + n[2] * middle[2];
            assert!(outward > 0.0, "a triangle faces in");
        }
    }
}
