//! Rays against a MeshPart's drawn triangles rather than its collider
//! ([`raycast_faces`]): which of the model's materials a ray meets, so the
//! rain can tell a house model's window glass from its walls and roof, and
//! the gaps a hull or its collision pieces fill (a broken pane, an open
//! doorway) are seen through.
//!
//! Each model's triangles are built once into a parry `TriMesh` (with its
//! own bounding tree) per size, and kept, like the hulls.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use axcenity_assets::Model;
use axcenity_core::{Vector3, World};
use rapier3d::glamx::Vec3;
use rapier3d::parry::query::RayCast;
use rapier3d::parry::shape::TriMesh;
use rapier3d::prelude::Ray;

use crate::query::{Filter, Reach, candidates_at, finite, leafy};
use crate::shapes::{Form, MIN_SIZE};
use crate::{QueryParams, RayHit, to_vec3, to_vector3};
use axcenity_assets::Assets;

/// Where a ray met a part, and, for a MeshPart, the model and which of
/// its primitives (so which material) the triangle belongs to.
#[derive(Clone)]
pub struct FaceHit {
    pub hit: RayHit,
    /// The MeshPart's model and the primitive met; `None` for anything
    /// else (a plain part, Terrain, a plant's crown).
    pub face: Option<(Arc<Model>, usize)>,
}

/// A model's triangles at one size, and each triangle's primitive.
struct Faces {
    mesh: TriMesh,
    primitive_of: Vec<u32>,
}

/// How many are kept, as [`crate::shapes`] keeps hulls: a large scene's
/// models, and a limit on a script that keeps resizing one.
const KEPT_FACES: usize = 256;

type FacesKey = (u64, [u32; 3]);

/// `model`'s triangles stretched to a part `half` its size each way.
fn faces(model: &Model, half: Vec3) -> Option<Arc<Faces>> {
    let key = (model.key(), half.to_array().map(f32::to_bits));
    static KEPT: LazyLock<Mutex<HashMap<FacesKey, Option<Arc<Faces>>>>> =
        LazyLock::new(Mutex::default);
    if let Some(kept) = KEPT.lock().ok().and_then(|kept| kept.get(&key).cloned()) {
        return kept;
    }
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut primitive_of = Vec::new();
    for (index, primitive) in model.primitives.iter().enumerate() {
        let first = vertices.len() as u32;
        // The model fills the 1×1×1 cube: doubling the half size stretches
        // it to the part, as its hull is.
        vertices.extend(
            primitive
                .positions
                .iter()
                .map(|&p| Vec3::from(p) * half * 2.0),
        );
        for corners in primitive.indices.chunks_exact(3) {
            triangles.push([corners[0] + first, corners[1] + first, corners[2] + first]);
            primitive_of.push(index as u32);
        }
    }
    let built = (!triangles.is_empty())
        .then(|| TriMesh::new(vertices, triangles).ok())
        .flatten()
        .map(|mesh| Arc::new(Faces { mesh, primitive_of }));
    if let Ok(mut kept) = KEPT.lock() {
        if kept.len() >= KEPT_FACES {
            kept.clear();
        }
        kept.insert(key, built.clone());
    }
    built
}

/// [`crate::raycast`], but a MeshPart (not a plant's crown) is met where
/// its drawn triangles are, not its collider, and the hit says which
/// primitive of its model it met. A ray that passes through a gap the
/// collider fills goes on to whatever is beyond.
pub fn raycast_faces(
    world: &World,
    assets: &Assets,
    origin: Vector3,
    direction: Vector3,
    params: &QueryParams,
) -> Option<FaceHit> {
    let dir = to_vec3(direction);
    let max_toi = dir.length();
    if !finite(origin) || !max_toi.is_finite() || max_toi <= f32::EPSILON {
        return None;
    }
    let ray = Ray::new(to_vec3(origin), dir / max_toi);
    let filter = Filter::new(world, params);
    let reach = Reach::ray(ray.origin, dir);
    let mut best: Option<FaceHit> = None;
    candidates_at(
        world,
        assets,
        &filter,
        reach,
        None,
        |id, state, collider, solid| {
            let plant = leafy(state, collider);
            let (toi, normal, face) = match (&state.shape, plant) {
                (Form::Mesh(Some(model), _), None) => {
                    let half = to_vec3(state.size).abs().max(Vec3::splat(MIN_SIZE)) / 2.0;
                    let Some(faces) = faces(model, half) else {
                        return;
                    };
                    let Some(hit) = faces.mesh.cast_ray_and_get_normal(
                        collider.position(),
                        &ray,
                        max_toi,
                        false,
                    ) else {
                        return;
                    };
                    // The triangle met (its own feature is only which side).
                    let triangle = hit.subshape as usize;
                    let primitive = faces.primitive_of.get(triangle).copied();
                    let face = primitive.map(|primitive| (Arc::clone(model), primitive as usize));
                    (hit.time_of_impact, hit.normal, face)
                }
                _ => {
                    let Some(hit) = collider.shape().cast_ray_and_get_normal(
                        collider.position(),
                        &ray,
                        max_toi,
                        true,
                    ) else {
                        return;
                    };
                    (hit.time_of_impact, hit.normal, None)
                }
            };
            if best.as_ref().is_some_and(|best| toi >= best.hit.distance) {
                return;
            }
            let point = ray.origin + ray.dir * toi;
            best = Some(FaceHit {
                hit: RayHit {
                    instance: id,
                    position: to_vector3(point),
                    normal: to_vector3(normal),
                    distance: toi,
                    can_collide: solid,
                    plant,
                },
                face,
            });
        },
    );
    best
}
