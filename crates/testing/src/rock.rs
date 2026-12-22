//! The `rocks` stress scene's rock: a lumpy sphere of about 250,000
//! triangles, written as a `.glb` with positions, normals and indices and
//! no material (so it's opaque). Dense enough that the importer gives it
//! clusters (virtualized geometry), and the same every time.

use std::f32::consts::PI;

/// Rings from pole to pole and corners around each ring.
const RINGS: usize = 251;
const SEGMENTS: usize = 500;

/// The rock's corners and triangles (counter-clockwise from outside).
pub fn mesh() -> (Vec<[f32; 3]>, Vec<u32>) {
    let radius = |theta: f32, phi: f32| {
        1.0 + 0.12 * (3.0 * theta).sin() * (4.0 * phi).cos()
            + 0.05 * (9.0 * theta + 2.0 * phi).sin()
            + 0.02 * (23.0 * theta).cos() * (17.0 * phi).sin()
    };
    let mut positions = vec![[0.0, radius(0.0, 0.0), 0.0]];
    for ring in 1..RINGS {
        let theta = PI * ring as f32 / RINGS as f32;
        for segment in 0..SEGMENTS {
            let phi = 2.0 * PI * segment as f32 / SEGMENTS as f32;
            let r = radius(theta, phi);
            positions.push([
                r * theta.sin() * phi.cos(),
                r * theta.cos(),
                r * theta.sin() * phi.sin(),
            ]);
        }
    }
    positions.push([0.0, -radius(PI, 0.0), 0.0]);
    let bottom = (positions.len() - 1) as u32;
    let at = |ring: usize, segment: usize| (1 + (ring - 1) * SEGMENTS + segment % SEGMENTS) as u32;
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
    (positions, indices)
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
    let (positions, indices) = mesh();
    let normals = normals(&positions, &indices);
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
    for index in &indices {
        bin.extend(index.to_le_bytes());
    }
    let corners_bytes = positions.len() * 12;
    let json = serde_json::json!({
        "asset": { "version": "2.0", "generator": "Axcenity stress scenes" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0, "name": "Rock" }],
        "meshes": [{ "name": "Rock", "primitives": [{
            "attributes": { "POSITION": 0, "NORMAL": 1 },
            "indices": 2,
        }]}],
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": corners_bytes, "target": 34962 },
            { "buffer": 0, "byteOffset": corners_bytes, "byteLength": corners_bytes, "target": 34962 },
            { "buffer": 0, "byteOffset": corners_bytes * 2, "byteLength": indices.len() * 4, "target": 34963 },
        ],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": positions.len(), "type": "VEC3",
              "min": low, "max": high },
            { "bufferView": 1, "componentType": 5126, "count": normals.len(), "type": "VEC3" },
            { "bufferView": 2, "componentType": 5125, "count": indices.len(), "type": "SCALAR" },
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
