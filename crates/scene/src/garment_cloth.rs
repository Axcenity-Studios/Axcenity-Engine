//! A worn garment simulated as cloth (`ClothSimulation`, `anim`'s
//! `garment_cloth`) drawn from where the simulation left its corners: one
//! point per corner of each primitive in turn, in the world
//! (`World::soft_shape`). Each primitive becomes a mesh of those corners
//! with each corner's normal and tangent from the skinned garment, turned
//! as far as the simulation turned the cloth round it. It keeps its key
//! from frame to frame and only its corners change.

use std::collections::HashMap;

use axcenity_assets::{Posed, PosedPrimitive, Primitive};
use axcenity_core::Vector3;
use axcenity_render::glam::{Mat3, Mat4, Quat, Vec3};

use crate::ropes::Tube;

/// `primitive`'s corners at `points` (as many as it has, in the world), as
/// a mesh. `posed` (the primitive skinned to the body's pose, in the
/// model's fitted space) and `transform` (its placement) give its normals
/// and tangents: each corner's own, turned as far as the simulation turned
/// the cloth round it from where skinning put it. So a garment keeps the
/// shading its file gives it (a soft hem, a crisp seam) wherever it swings.
/// Without `posed`, the normals are worked out from the triangles alone.
pub(crate) fn mesh(
    primitive: &Primitive,
    points: &[Vector3],
    posed: Option<&PosedPrimitive>,
    transform: Mat4,
) -> Tube {
    let positions: Vec<[f32; 3]> = points.iter().map(|p| [p.x, p.y, p.z]).collect();
    let posed = posed.filter(|posed| {
        posed.positions.len() == positions.len() && posed.normals.len() == positions.len()
    });
    // Corners at one place in the file share a normal.
    let mut place_of = HashMap::new();
    let shared: Vec<usize> = primitive
        .positions
        .iter()
        .enumerate()
        .map(|(corner, at)| *place_of.entry(at.map(f32::to_bits)).or_insert(corner))
        .collect();
    let simulated = face_normals(primitive, &positions, &shared);
    let normal_turn = Mat3::from_mat4(transform).inverse().transpose();
    let normals: Vec<[f32; 3]> = match posed {
        Some(posed) => {
            let skinned: Vec<[f32; 3]> = posed
                .positions
                .iter()
                .map(|p| transform.transform_point3(Vec3::from(*p)).to_array())
                .collect();
            let skinned = face_normals(primitive, &skinned, &shared);
            posed
                .normals
                .iter()
                .enumerate()
                .map(|(k, n)| {
                    let own = (normal_turn * Vec3::from(*n)).normalize_or(simulated[shared[k]]);
                    let turn = Quat::from_rotation_arc(skinned[shared[k]], simulated[shared[k]]);
                    (turn * own).to_array()
                })
                .collect()
        }
        None => (0..positions.len())
            .map(|k| simulated[shared[k]].to_array())
            .collect(),
    };
    let tangents = posed
        .map(|posed| &posed.tangents[..])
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

/// Each place's normal from the triangles round it at `positions`
/// (area-weighted; indexed by the place's first corner, `shared`).
fn face_normals(primitive: &Primitive, positions: &[[f32; 3]], shared: &[usize]) -> Vec<Vec3> {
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
    sums.into_iter()
        .map(|sum| sum.normalize_or(Vec3::Y))
        .collect()
}

/// `primitive` (`index` of `model`) as `posed` skins it, if `posed` is a
/// pose of `model`.
pub(crate) fn posed_primitive<'a>(
    posed: Option<&'a Posed>,
    model: &axcenity_assets::Model,
    index: usize,
) -> Option<&'a PosedPrimitive> {
    let posed = posed.filter(|posed| posed.model_key == model.key())?;
    Some(posed.primitive(model, index, 0))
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

    #[test]
    fn a_simulated_corner_keeps_its_own_normal_turned_with_the_cloth() {
        // A square flat in z whose file tilts one corner's normal (a
        // softened edge), skinned where it is.
        let flat = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let tilted = Vec3::new(0.0, 0.6, 0.8);
        let mut normals = vec![[0.0, 0.0, 1.0]; 4];
        normals[2] = tilted.to_array();
        let primitive = Primitive::new(
            flat.clone(),
            normals.clone(),
            vec![[0.0, 0.0]; 4],
            vec![0, 1, 2, 0, 2, 3],
            Default::default(),
        );
        let posed = PosedPrimitive {
            positions: flat,
            normals,
            tangents: Vec::new(),
        };
        // The simulation turned it a quarter turn about Y: it faces +X.
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let points: Vec<Vector3> = primitive
            .positions
            .iter()
            .map(|p| {
                let p = turn * Vec3::from(*p);
                Vector3::new(p.x, p.y, p.z)
            })
            .collect();
        let mesh = mesh(&primitive, &points, Some(&posed), Mat4::IDENTITY);
        assert!((Vec3::from(mesh.normals[0]) - Vec3::X).length() < 1e-5);
        // The tilted corner is still tilted, the same way round.
        let kept = Vec3::from(mesh.normals[2]);
        assert!((kept - turn * tilted).length() < 1e-5, "{kept:?}");
    }
}
