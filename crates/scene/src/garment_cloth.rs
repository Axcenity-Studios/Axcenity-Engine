//! A worn garment simulated as cloth (`ClothSimulation`, `anim`'s
//! `garment_cloth`) drawn from where the simulation left its corners: one
//! point per corner of each primitive in turn, in the world
//! (`World::soft_shape`). Each primitive becomes a mesh of those corners
//! with normals worked out again from its triangles (shared across its
//! seams, so they don't show) and its tangents turned as the body turns
//! them. It keeps its key from frame to frame and only its corners change.

use std::collections::HashMap;

use axcenity_assets::{Posed, Primitive};
use axcenity_core::Vector3;
use axcenity_render::glam::{Mat4, Vec3};

use crate::ropes::Tube;

/// `primitive`'s corners at `points` (as many as it has, in the world), as
/// a mesh: `posed` and `transform` (its pose and placement) turn its
/// tangents.
pub(crate) fn mesh(
    primitive: &Primitive,
    points: &[Vector3],
    posed_tangents: Option<&[[f32; 4]]>,
    transform: Mat4,
) -> Tube {
    let positions: Vec<[f32; 3]> = points.iter().map(|p| [p.x, p.y, p.z]).collect();
    // Corners at one place in the file share a normal.
    let mut place_of = HashMap::new();
    let shared: Vec<usize> = primitive
        .positions
        .iter()
        .enumerate()
        .map(|(corner, at)| *place_of.entry(at.map(f32::to_bits)).or_insert(corner))
        .collect();
    let mut sums = vec![Vec3::ZERO; positions.len()];
    for triangle in primitive.indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| triangle[k] as usize);
        if a.max(b).max(c) >= positions.len() {
            continue;
        }
        let [pa, pb, pc] = [a, b, c].map(|k| Vec3::from(positions[k]));
        // Longer for a bigger triangle: area-weighted.
        let face = (pb - pa).cross(pc - pa);
        for k in [a, b, c] {
            sums[shared[k]] += face;
        }
    }
    let normals: Vec<[f32; 3]> = (0..positions.len())
        .map(|k| {
            sums[shared[k]]
                .try_normalize()
                .unwrap_or(Vec3::Y)
                .to_array()
        })
        .collect();
    let tangents = posed_tangents
        .filter(|tangents| tangents.len() == positions.len())
        .or_else(|| {
            (primitive.tangents.len() == positions.len()).then_some(&primitive.tangents[..])
        })
        .map(|tangents| {
            tangents
                .iter()
                .zip(&normals)
                .map(|(t, n)| {
                    let n = Vec3::from(*n);
                    let turned = transform.transform_vector3(Vec3::new(t[0], t[1], t[2]));
                    let along = (turned - n * n.dot(turned))
                        .try_normalize()
                        .unwrap_or_else(|| n.any_orthonormal_vector());
                    [along.x, along.y, along.z, t[3]]
                })
                .collect()
        })
        .unwrap_or_default();
    Tube {
        positions,
        normals,
        uvs: if primitive.uvs.len() == points.len() {
            primitive.uvs.clone()
        } else {
            Vec::new()
        },
        tangents,
        indices: primitive.indices.clone(),
    }
}

/// The tangents `posed` gives `primitive` (`index` of `model`), if any.
pub(crate) fn posed_tangents<'a>(
    posed: Option<&'a Posed>,
    model: &axcenity_assets::Model,
    index: usize,
) -> Option<&'a [[f32; 4]]> {
    let posed = posed.filter(|posed| posed.model_key == model.key())?;
    let tangents = &posed.primitive(model, index, 0).tangents;
    (!tangents.is_empty()).then_some(&tangents[..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_square_faces_its_new_way_and_shares_normals_across_a_seam() {
        // Two triangles that don't share corners (a seam), flat in z.
        let primitive = Primitive::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            vec![[0.0, 0.0, 1.0]; 6],
            vec![[0.0, 0.0]; 6],
            vec![0, 1, 2, 3, 4, 5],
            Default::default(),
        );
        // Moved to lie flat in x = 2, facing +X.
        let points: Vec<Vector3> = [
            [0.0, 0.0],
            [0.0, -1.0],
            [1.0, -1.0],
            [0.0, 0.0],
            [1.0, -1.0],
            [1.0, 0.0],
        ]
        .iter()
        .map(|[y, z]| Vector3::new(2.0, *y, *z))
        .collect();
        let mesh = mesh(&primitive, &points, None, Mat4::IDENTITY);
        assert_eq!(mesh.positions[2], [2.0, 1.0, -1.0]);
        for normal in &mesh.normals {
            assert!(
                (Vec3::from(*normal) - Vec3::X).length() < 1e-5,
                "{normal:?}"
            );
        }
        // Corners 0 and 3 are one place: one normal.
        assert_eq!(mesh.normals[0], mesh.normals[3]);
        assert_eq!(mesh.indices, primitive.indices);
    }
}
