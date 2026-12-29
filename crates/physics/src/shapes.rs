//! Collision shapes for each `PartType`, for MeshParts and UnionOperations
//! (by their `CollisionFidelity`), and for Terrains.
//! They match the meshes the renderer draws (`render/src/mesh.rs`),
//! including how balls and cylinders stay round, and how terrain cells are
//! split into triangles (`terrain/src/mesh.rs`).

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::{Arc, LazyLock, Mutex};

use axcenity_assets::{Assets, Model};
use axcenity_core::{
    FoliageSource, InstanceId, PartType, PhysicalProperties, TerrainData, Vector3, World,
};
use rapier3d::geometry::Array2;
use rapier3d::glamx::{Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::parry::shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags};
use rapier3d::parry::transformation::vhacd::VHACDParameters;
use rapier3d::parry::transformation::voxelization::FillMode;
use rapier3d::prelude::{Collider, ColliderBuilder, SharedShape};

/// Parts thinner than this collide as if they were this thick. A shape with
/// no volume has no mass, which rapier can't simulate.
pub(crate) const MIN_SIZE: f32 = 0.01;

/// How much terrains and foliage grip (0 is ice) and bounce (0 is no
/// bounce): what every part had before materials had their own. Parts get
/// theirs afterwards (`material::apply`).
const FRICTION: f32 = PhysicalProperties::CLASSIC.friction;
const RESTITUTION: f32 = PhysicalProperties::CLASSIC.elasticity;

/// What a part collides as.
#[derive(Clone, PartialEq)]
pub enum Form {
    /// A Part, by its `Shape`.
    Primitive(PartType),
    /// A MeshPart or UnionOperation, by its model as `Fidelity` says, or
    /// by its box while it has none (no `MeshId`, or a model that can't be
    /// loaded). Models compare by which load they are, so a model loaded
    /// later counts as a change.
    Mesh(Option<Arc<Model>>, Fidelity),
    /// A Terrain's heightfield, stretched to its `Size`.
    Terrain(TerrainShape),
}

impl Form {
    /// True if the Instance `id` this was read from may collide differently
    /// now without having changed itself: a model loaded again
    /// (`assets_changed`) or a Terrain's data edited.
    pub(crate) fn outdated(&self, world: &World, id: InstanceId, assets_changed: bool) -> bool {
        match self {
            Form::Primitive(_) => false,
            Form::Mesh(..) => assets_changed,
            Form::Terrain(terrain) => {
                assets_changed
                    || world.terrain(id).is_none_or(|data| {
                        data.uid() != terrain.data.uid()
                            || data.revision() != terrain.data.revision()
                    })
            }
        }
    }
}

/// How closely a model's collider follows it: a MeshPart's or
/// UnionOperation's `CollisionFidelity` (Phase 50, R15.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fidelity {
    /// The model's own collision pieces (its `_COL` objects, see
    /// `assets::Model::collision`) when it has any, else its hull.
    #[default]
    Default,
    /// Its box.
    Box,
    /// The convex hull of its corners, hollows filled in.
    Hull,
    /// Convex pieces that follow its hollows (parry's convex
    /// decomposition), so a doorway can be walked through.
    Precise,
}

impl Fidelity {
    /// The fidelity a `CollisionFidelity` item names; Default for anything
    /// else.
    pub fn named(item: &str) -> Self {
        match item {
            "Box" => Fidelity::Box,
            "Hull" => Fidelity::Hull,
            "PreciseConvexDecomposition" => Fidelity::Precise,
            _ => Fidelity::Default,
        }
    }
}

/// A Terrain's landscape. Two compare equal while they're the same data,
/// unchanged, so the collider is only rebuilt after an edit. Colliding
/// foliage models are listed by load key so a model that arrives later
/// rebuilds those colliders.
#[derive(Clone)]
pub struct TerrainShape {
    pub data: Arc<TerrainData>,
    pub foliage_models: Vec<(String, Option<u64>)>,
}

impl PartialEq for TerrainShape {
    fn eq(&self, other: &Self) -> bool {
        self.data.uid() == other.data.uid()
            && self.data.revision() == other.data.revision()
            && self.data.generated_collide_version() == other.data.generated_collide_version()
            && self.foliage_models == other.foliage_models
    }
}

/// Unique colliding model paths on this terrain, with the loaded model's
/// key (or none while it can't be read).
pub fn colliding_model_keys(data: &TerrainData, assets: &Assets) -> Vec<(String, Option<u64>)> {
    model_keys(data, assets, true)
}

/// Every model path among this terrain's foliage, colliding or not (a
/// tree that doesn't collide still has a crown for the weather,
/// [`foliage_pieces`]), with its loaded model's key.
pub fn foliage_model_keys(data: &TerrainData, assets: &Assets) -> Vec<(String, Option<u64>)> {
    model_keys(data, assets, false)
}

fn model_keys(
    data: &TerrainData,
    assets: &Assets,
    colliding_only: bool,
) -> Vec<(String, Option<u64>)> {
    let mut paths: Vec<String> = data
        .all_foliage()
        .filter(|instance| instance.collide || !colliding_only)
        .filter_map(|instance| match &instance.source {
            FoliageSource::Model(path) => Some(path.clone()),
            _ => None,
        })
        .collect();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| {
            let key = assets.model_blocking(&path).map(|model| model.key());
            (path, key)
        })
        .collect()
}

/// The collider for a part of this form and size, centered on the part.
pub fn collider(form: &Form, size: Vec3) -> Collider {
    let half = size.abs().max(Vec3::splat(MIN_SIZE)) / 2.0;
    let builder = match form {
        Form::Primitive(PartType::Block) | Form::Mesh(None, _) | Form::Mesh(_, Fidelity::Box) => {
            cuboid(half)
        }
        // Balls use the smallest side, like the drawn mesh.
        Form::Primitive(PartType::Ball) => ColliderBuilder::ball(half.min_element()),
        // rapier's cylinders run along Y, ours along X: turn it 90° around Z.
        Form::Primitive(PartType::Cylinder) => {
            ColliderBuilder::cylinder(half.x, half.y.min(half.z))
                .rotation(Vec3::new(0.0, 0.0, FRAC_PI_2))
        }
        Form::Primitive(PartType::Wedge) => wedge(half),
        Form::Primitive(PartType::CornerWedge) => corner_wedge(half),
        // rapier's capsule along X: its round ends' middles, and its radius.
        Form::Primitive(PartType::Capsule) => {
            let (reach, radius) = capsule(half);
            ColliderBuilder::capsule_x(reach, radius)
        }
        Form::Mesh(Some(model), Fidelity::Hull) => hull(model, half),
        Form::Mesh(Some(model), Fidelity::Default) => own_pieces(model, half),
        Form::Mesh(Some(model), Fidelity::Precise) => decomposed(model, half),
        Form::Terrain(terrain) => heightfield(&terrain.data, size),
    };
    builder.friction(FRICTION).restitution(RESTITUTION).build()
}

fn cuboid(half: Vec3) -> ColliderBuilder {
    ColliderBuilder::cuboid(half.x, half.y, half.z)
}

/// Local-space edges of the collider for `form` at `size`, matching
/// [`collider`]. Terrain is drawn per chunk by [`terrain_chunks`].
pub fn wireframe(form: &Form, size: Vec3) -> Vec<(Vec3, Vec3)> {
    let half = size.abs().max(Vec3::splat(MIN_SIZE)) / 2.0;
    match form {
        Form::Primitive(PartType::Block) | Form::Mesh(None, _) | Form::Mesh(_, Fidelity::Box) => {
            cuboid_edges(half)
        }
        Form::Primitive(PartType::Ball) => ball_edges(half.min_element()),
        Form::Primitive(PartType::Cylinder) => cylinder_edges(half),
        Form::Primitive(PartType::Wedge) => wedge_edges(half),
        Form::Primitive(PartType::CornerWedge) => corner_wedge_edges(half),
        Form::Primitive(PartType::Capsule) => capsule_edges(half),
        Form::Mesh(Some(model), Fidelity::Hull) => hull_edges(model, half),
        Form::Mesh(Some(model), Fidelity::Default) if model.collision.is_empty() => {
            hull_edges(model, half)
        }
        Form::Mesh(Some(model), Fidelity::Default) => {
            compound_edges(&own_pieces(model, half).build(), half)
        }
        Form::Mesh(Some(model), Fidelity::Precise) => {
            compound_edges(&decomposed(model, half).build(), half)
        }
        Form::Terrain(_) => Vec::new(),
    }
}

/// One chunk of a Terrain's heightfield, as the collider really is.
pub struct TerrainChunkWire {
    pub center: Vec3,
    pub edges: Vec<(Vec3, Vec3)>,
}

/// Heightfield edges for each terrain chunk, in the Terrain's local space
/// (centered on its Position, Y up from the bottom). Interior lines are
/// strided so a large terrain stays drawable; chunk borders stay at every
/// sample, so the collider of a chunk is still visible.
pub fn terrain_chunks(data: &TerrainData, size: Vec3) -> Vec<TerrainChunkWire> {
    let (size_x, size_z) = data.size();
    let chunks_x = (size_x - 1).div_ceil(axcenity_core::CHUNK_CELLS).max(1);
    let chunks_z = (size_z - 1).div_ceil(axcenity_core::CHUNK_CELLS).max(1);
    let scale = size.abs().max(Vec3::splat(MIN_SIZE));
    let mut chunks = Vec::with_capacity(chunks_x * chunks_z);
    for cz in 0..chunks_z {
        for cx in 0..chunks_x {
            let x0 = cx * axcenity_core::CHUNK_CELLS;
            let z0 = cz * axcenity_core::CHUNK_CELLS;
            let x1 = (x0 + axcenity_core::CHUNK_CELLS).min(size_x - 1);
            let z1 = (z0 + axcenity_core::CHUNK_CELLS).min(size_z - 1);
            if x0 >= x1 || z0 >= z1 {
                continue;
            }
            let sample = |x: usize, z: usize| -> Vec3 {
                let sx = x as f32 / (size_x - 1) as f32 - 0.5;
                let sz = z as f32 / (size_z - 1) as f32 - 0.5;
                Vec3::new(
                    sx * scale.x,
                    data.height(x as isize, z as isize) * scale.y,
                    sz * scale.z,
                )
            };
            let mut edges = Vec::new();
            let stride = ((x1 - x0).max(z1 - z0) / 8).max(1);
            for z in z0..=z1 {
                let step = if z == z0 || z == z1 { 1 } else { stride };
                let mut x = x0;
                while x < x1 {
                    let next = (x + step).min(x1);
                    edges.push((sample(x, z), sample(next, z)));
                    x = next;
                }
            }
            for x in x0..=x1 {
                let step = if x == x0 || x == x1 { 1 } else { stride };
                let mut z = z0;
                while z < z1 {
                    let next = (z + step).min(z1);
                    edges.push((sample(x, z), sample(x, next)));
                    z = next;
                }
            }
            let center = (sample(x0, z0) + sample(x1, z1)) * 0.5;
            chunks.push(TerrainChunkWire { center, edges });
        }
    }
    chunks
}

fn cuboid_edges(half: Vec3) -> Vec<(Vec3, Vec3)> {
    let corners = [
        Vec3::new(-half.x, -half.y, -half.z),
        Vec3::new(half.x, -half.y, -half.z),
        Vec3::new(half.x, -half.y, half.z),
        Vec3::new(-half.x, -half.y, half.z),
        Vec3::new(-half.x, half.y, -half.z),
        Vec3::new(half.x, half.y, -half.z),
        Vec3::new(half.x, half.y, half.z),
        Vec3::new(-half.x, half.y, half.z),
    ];
    let pairs = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    pairs
        .into_iter()
        .map(|(a, b)| (corners[a], corners[b]))
        .collect()
}

fn ball_edges(radius: f32) -> Vec<(Vec3, Vec3)> {
    let mut edges = Vec::new();
    edges.extend(circle(Vec3::ZERO, Vec3::X, Vec3::Y, radius));
    edges.extend(circle(Vec3::ZERO, Vec3::X, Vec3::Z, radius));
    edges.extend(circle(Vec3::ZERO, Vec3::Y, Vec3::Z, radius));
    edges
}

fn cylinder_edges(half: Vec3) -> Vec<(Vec3, Vec3)> {
    let radius = half.y.min(half.z);
    let mut edges = circle(Vec3::new(-half.x, 0.0, 0.0), Vec3::Y, Vec3::Z, radius);
    edges.extend(circle(
        Vec3::new(half.x, 0.0, 0.0),
        Vec3::Y,
        Vec3::Z,
        radius,
    ));
    for turn in 0..4 {
        let around = turn as f32 / 4.0 * TAU;
        let rim = Vec3::Y * around.cos() * radius + Vec3::Z * around.sin() * radius;
        edges.push((
            Vec3::new(-half.x, 0.0, 0.0) + rim,
            Vec3::new(half.x, 0.0, 0.0) + rim,
        ));
    }
    edges
}

/// A capsule of half-size `half` (along X): how far from its middle the
/// centers of its round ends are, and its radius. A capsule shorter than
/// it is wide is a ball.
pub fn capsule(half: Vec3) -> (f32, f32) {
    let radius = half.y.min(half.z);
    ((half.x - radius).max(0.0), radius)
}

fn capsule_edges(half: Vec3) -> Vec<(Vec3, Vec3)> {
    let (reach, radius) = capsule(half);
    let mut edges = cylinder_edges(Vec3::new(reach, radius, radius));
    for end in [-reach, reach] {
        let middle = Vec3::new(end, 0.0, 0.0);
        // Only the half of each circle beyond the cylinder's end.
        let outside = |p: Vec3| (p.x - end) * end.signum() >= -1e-4;
        for b in [Vec3::Y, Vec3::Z] {
            edges.extend(
                circle(middle, Vec3::X, b, radius)
                    .into_iter()
                    .filter(|(p, q)| outside(*p) && outside(*q)),
            );
        }
    }
    edges
}

/// The bottom rectangle and the four edges up to the point.
fn corner_wedge_edges(half: Vec3) -> Vec<(Vec3, Vec3)> {
    let corners = corner_wedge_corners(half);
    [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (0, 4),
        (1, 4),
        (2, 4),
        (3, 4),
    ]
    .into_iter()
    .map(|(a, b)| (corners[a], corners[b]))
    .collect()
}

fn wedge_edges(half: Vec3) -> Vec<(Vec3, Vec3)> {
    let corners = [
        Vec3::new(-half.x, -half.y, -half.z),
        Vec3::new(half.x, -half.y, -half.z),
        Vec3::new(-half.x, -half.y, half.z),
        Vec3::new(half.x, -half.y, half.z),
        Vec3::new(-half.x, half.y, half.z),
        Vec3::new(half.x, half.y, half.z),
    ];
    // Bottom rectangle, back top edge, the two sloping sides, and the two
    // upright back corners: the hull of the same six points the collider uses.
    [
        (0, 1),
        (1, 3),
        (3, 2),
        (2, 0),
        (4, 5),
        (0, 4),
        (1, 5),
        (2, 4),
        (3, 5),
    ]
    .into_iter()
    .map(|(a, b)| (corners[a], corners[b]))
    .collect()
}

fn hull_edges(model: &Model, half: Vec3) -> Vec<(Vec3, Vec3)> {
    let collider = hull(model, half).build();
    let Some(poly) = collider.shape().as_convex_polyhedron() else {
        return cuboid_edges(half);
    };
    poly.edges()
        .iter()
        .map(|edge| {
            let a = poly.points()[edge.vertices[0] as usize];
            let b = poly.points()[edge.vertices[1] as usize];
            (a, b)
        })
        .collect()
}

const CIRCLE_SEGMENTS: usize = 24;

fn circle(center: Vec3, a: Vec3, b: Vec3, radius: f32) -> Vec<(Vec3, Vec3)> {
    let point = |i: usize| {
        let turn = i as f32 / CIRCLE_SEGMENTS as f32 * TAU;
        center + (a * turn.cos() + b * turn.sin()) * radius
    };
    (0..CIRCLE_SEGMENTS)
        .map(|i| (point(i), point(i + 1)))
        .collect()
}

/// A ramp: flat bottom, upright back (+Z), sloping down to the front (-Z).
fn wedge(half: Vec3) -> ColliderBuilder {
    let corners: Vec<Vec3> = [
        (-1.0, -1.0, -1.0),
        (1.0, -1.0, -1.0),
        (-1.0, -1.0, 1.0),
        (1.0, -1.0, 1.0),
        (-1.0, 1.0, 1.0),
        (1.0, 1.0, 1.0),
    ]
    .into_iter()
    .map(|(x, y, z)| Vec3::new(x, y, z) * half)
    .collect();
    // Six distinct corners always make a hull, but fall back to a box rather than panic.
    ColliderBuilder::convex_hull(&corners).unwrap_or_else(|| cuboid(half))
}

/// The corners of a corner wedge: the bottom rectangle, then the point
/// above its back right corner (+X, +Z).
fn corner_wedge_corners(half: Vec3) -> [Vec3; 5] {
    [
        Vec3::new(-half.x, -half.y, -half.z),
        Vec3::new(half.x, -half.y, -half.z),
        Vec3::new(half.x, -half.y, half.z),
        Vec3::new(-half.x, -half.y, half.z),
        Vec3::new(half.x, half.y, half.z),
    ]
}

/// A corner wedge: flat bottom, rising to a point over the back right corner.
fn corner_wedge(half: Vec3) -> ColliderBuilder {
    // Five corners that aren't flat always make a hull, but fall back to a
    // box rather than panic.
    ColliderBuilder::convex_hull(&corner_wedge_corners(half)).unwrap_or_else(|| cuboid(half))
}

/// The smallest convex shape around a model's corners, like shrink-wrap:
/// hollows (under a table, inside a cup) are filled in. A model with no
/// volume, such as a flat plane, can't make one and collides as its box.
///
/// A hull takes a pass over every corner of the model, millions in a scanned
/// tree, and colliders are built again for each query, so the shapes are kept
/// by model and size. A collider only shares the shape, which rapier copies
/// before changing.
fn hull(model: &Model, half: Vec3) -> ColliderBuilder {
    let key = (model.key(), half.to_array().map(f32::to_bits));
    static HULLS: LazyLock<Mutex<HashMap<ShapeKey, SharedShape>>> = LazyLock::new(Mutex::default);
    if let Some(shape) = HULLS.lock().ok().and_then(|hulls| hulls.get(&key).cloned()) {
        return ColliderBuilder::new(shape);
    }
    let shape = build_hull(model, half).shape;
    if let Ok(mut hulls) = HULLS.lock() {
        // Old sizes of parts being scaled aren't needed again.
        if hulls.len() >= KEPT_HULLS {
            hulls.clear();
        }
        hulls.insert(key, shape.clone());
    }
    ColliderBuilder::new(shape)
}

/// How many hulls are kept: enough for the models and sizes of a large
/// scene, and a limit on what a script that keeps resizing a part can hold.
const KEPT_HULLS: usize = 4096;

/// Makes [`hull`]'s shape.
fn build_hull(model: &Model, half: Vec3) -> ColliderBuilder {
    let flat = model.size.contains(&0.0) || model.hull_points.len() < 4;
    if flat {
        return cuboid(half);
    }
    if let Some(own) = own_convex_mesh(model, half) {
        return own;
    }
    // The model fills the 1×1×1 cube, so doubling the half size stretches it to the part.
    let corners: Vec<Vec3> = model
        .hull_points
        .iter()
        .map(|&corner| Vec3::from(corner) * half * 2.0)
        .collect();
    let Some(whole) = ColliderBuilder::convex_hull(&corners) else {
        return cuboid(half);
    };
    match whole.shape.as_convex_polyhedron() {
        Some(hull) if hull.points().len() > HULL_CORNERS => {
            ColliderBuilder::convex_hull(&fewer_corners(hull.points(), HULL_CORNERS))
                .unwrap_or(whole)
        }
        _ => whole,
    }
}

/// The most corners a model's hull keeps. Every contact and ray against a
/// hull walks all its corners, again and again: a scanned rock of 250,000
/// triangles has a hull of 1,842, and the weather's sky-visibility rays
/// against 16 of them took about 55 ms every 8th frame (2026-12-23). Other
/// engines cap a convex collider likewise (at 255 triangles, about as many
/// as 128 corners make).
pub(crate) const HULL_CORNERS: usize = 128;

/// At most `count` of a hull's `corners`: the farthest out along each of
/// `count` directions spread evenly round a ball (a Fibonacci spiral). Their
/// hull lies inside the whole one, within a few hundredths of its size
/// for a rounded shape, and keeps its farthest points each way.
pub(crate) fn fewer_corners(corners: &[Vec3], count: usize) -> Vec<Vec3> {
    let middle = corners.iter().copied().sum::<Vec3>() / corners.len().max(1) as f32;
    let mut kept: Vec<usize> = (0..count)
        .map(|index| {
            // Heights evenly spaced, each turned by the golden angle.
            let height = 1.0 - (2.0 * index as f32 + 1.0) / count as f32;
            let around = (1.0 - height * height).max(0.0).sqrt();
            let turn = index as f32 * TAU * 0.381_966;
            let toward = Vec3::new(around * turn.cos(), height, around * turn.sin());
            (0..corners.len())
                .max_by(|&a, &b| {
                    let reach = |i: usize| (corners[i] - middle).dot(toward);
                    reach(a).total_cmp(&reach(b))
                })
                .unwrap_or(0)
        })
        .collect();
    kept.sort_unstable();
    kept.dedup();
    kept.into_iter().map(|index| corners[index]).collect()
}

/// parry's convex decomposition, tighter than its defaults: with them, a
/// doorway's corner was bridged by a slanted piece a character couldn't
/// pass. Full-resolution cutting planes and exact hulls of the model's own
/// triangles follow straight edges exactly.
const PRECISE: VHACDParameters = VHACDParameters {
    resolution: 64,
    concavity: 0.001,
    plane_downsampling: 1,
    convex_hull_downsampling: 1,
    alpha: 0.05,
    beta: 0.05,
    convex_hull_approximation: false,
    max_convex_hulls: 1024,
    fill_mode: FillMode::FloodFill {
        detect_cavities: false,
    },
};

/// A model's load key and the half size its shape was made for.
type ShapeKey = (u64, [u32; 3]);

/// Convex pieces following a model's hollows, stretched like the hull.
/// Decomposing takes a while, and colliders are built again for queries
/// and masses, so the pieces are kept by model and size.
fn decomposed(model: &Model, half: Vec3) -> ColliderBuilder {
    if model.size.contains(&0.0) {
        return cuboid(half);
    }
    let key = (model.key(), half.to_array().map(f32::to_bits));
    static PIECES: LazyLock<Mutex<HashMap<ShapeKey, SharedShape>>> = LazyLock::new(Mutex::default);
    if let Some(shape) = PIECES
        .lock()
        .ok()
        .and_then(|pieces| pieces.get(&key).cloned())
    {
        return ColliderBuilder::new(shape);
    }
    let (points, triangles) = welded_triangles(model, half);
    if triangles.is_empty() {
        return cuboid(half);
    }
    let shape = SharedShape::convex_decomposition_with_params(&points, &triangles, &PRECISE);
    if let Ok(mut pieces) = PIECES.lock() {
        // Old sizes of a part being scaled aren't needed again.
        if pieces.len() >= 256 {
            pieces.clear();
        }
        pieces.insert(key, shape.clone());
    }
    ColliderBuilder::new(shape)
}

/// Builds the convex pieces a part with `model` at `size` collides as with
/// `PreciseConvexDecomposition`, ahead of time, so the physics step that
/// first needs them (which would otherwise wait for them) finds them made.
/// Safe to call from any thread.
pub fn prepare_precise(model: &Model, size: Vector3) {
    let half = to_vec3(size).abs().max(Vec3::splat(MIN_SIZE)) / 2.0;
    let _ = decomposed(model, half);
}

/// The corners of each convex piece a part with `model` at `size` collides
/// as with `PreciseConvexDecomposition`, in the part's own space (its
/// middle at the origin). Group as Mesh keeps a precise union's pieces as
/// the grouped model's own collision pieces. One box when it has none.
pub fn precise_pieces(model: &Model, size: Vector3) -> Vec<Vec<[f32; 3]>> {
    let half = to_vec3(size).abs().max(Vec3::splat(MIN_SIZE)) / 2.0;
    let collider = decomposed(model, half).build();
    let Some(compound) = collider.shape().as_compound() else {
        let corners = (0..8).map(|k| {
            let sign = |bit: usize| if k & bit == 0 { -1.0 } else { 1.0 };
            [half.x * sign(1), half.y * sign(2), half.z * sign(4)]
        });
        return vec![corners.collect()];
    };
    compound
        .shapes()
        .iter()
        .filter_map(|(pose, shape)| {
            let poly = shape.as_convex_polyhedron()?;
            Some(
                poly.points()
                    .iter()
                    .map(|&point| (*pose * point).to_array())
                    .collect(),
            )
        })
        .collect()
}

/// The edges of each convex piece of a collider made of them
/// ([`decomposed`], [`own_pieces`]): its box's if it isn't.
fn compound_edges(collider: &Collider, half: Vec3) -> Vec<(Vec3, Vec3)> {
    let Some(compound) = collider.shape().as_compound() else {
        return cuboid_edges(half);
    };
    let mut edges = Vec::new();
    for (pose, shape) in compound.shapes() {
        if let Some(poly) = shape.as_convex_polyhedron() {
            for edge in poly.edges() {
                let [a, b] = edge.vertices.map(|v| *pose * poly.points()[v as usize]);
                edges.push((a, b));
            }
        }
    }
    edges
}

/// A model's own collision pieces (R15.2: its `_COL` objects), each the
/// convex hull of its corners, stretched like the hull. A model without
/// any, or whose pieces are all too flat to make one, collides as its hull.
/// Kept by model and size, like the hull.
fn own_pieces(model: &Model, half: Vec3) -> ColliderBuilder {
    if model.collision.is_empty() {
        return hull(model, half);
    }
    let key = (model.key(), half.to_array().map(f32::to_bits));
    static PIECES: LazyLock<Mutex<HashMap<ShapeKey, Option<SharedShape>>>> =
        LazyLock::new(Mutex::default);
    let kept = PIECES
        .lock()
        .ok()
        .and_then(|pieces| pieces.get(&key).cloned());
    let shape = match kept {
        Some(shape) => shape,
        None => {
            let shapes: Vec<(Pose, SharedShape)> = model
                .collision
                .iter()
                .filter_map(|piece| {
                    let corners: Vec<Vec3> = piece
                        .iter()
                        .map(|&corner| Vec3::from(corner) * half * 2.0)
                        .collect();
                    SharedShape::convex_hull(&corners)
                })
                .map(|shape| (Pose::IDENTITY, shape))
                .collect();
            let shape = (!shapes.is_empty()).then(|| SharedShape::compound(shapes));
            if let Ok(mut pieces) = PIECES.lock() {
                if pieces.len() >= KEPT_HULLS {
                    pieces.clear();
                }
                pieces.insert(key, shape.clone());
            }
            shape
        }
    };
    match shape {
        Some(shape) => ColliderBuilder::new(shape),
        None => hull(model, half),
    }
}

/// A model's triangles stretched to `half` (it fills the 1×1×1 cube), with
/// corners at the same place made one vertex.
fn welded_triangles(model: &Model, half: Vec3) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mut index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut points: Vec<Vec3> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for primitive in &model.primitives {
        let mut corner = |i: u32| {
            let at = *primitive.positions.get(i as usize)?;
            let next = points.len() as u32;
            let id = *index.entry(at.map(f32::to_bits)).or_insert(next);
            if id == next {
                points.push(Vec3::from(at) * half * 2.0);
            }
            Some(id)
        };
        for &triangle in primitive.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(&mut corner);
            if let (Some(a), Some(b), Some(c)) = (a, b, c) {
                triangles.push([a, b, c]);
            }
        }
    }
    (points, triangles)
}

/// The most triangles a model may have to be checked for being convex.
const OWN_MESH_TRIANGLES: usize = 512;

/// A small model that's already convex (a Fracture's piece, Phase 42)
/// collides as its own triangles, stretched like the hull. parry's hull of
/// the corners can come out with faces that sink through the floor when an
/// outline has nearly straight corners; the model's own faces don't.
/// `None` for a bigger model, or one that isn't convex.
fn own_convex_mesh(model: &Model, half: Vec3) -> Option<ColliderBuilder> {
    let count: usize = model.primitives.iter().map(|p| p.indices.len() / 3).sum();
    if count > OWN_MESH_TRIANGLES || model.rig.is_some() {
        return None;
    }
    // Corners shared between primitives (a piece's outside and inside) are
    // the same bits, so they become one vertex.
    let mut index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut points: Vec<Vec3> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    for primitive in &model.primitives {
        let mut corner = |i: u32| {
            let at = *primitive.positions.get(i as usize)?;
            let next = points.len() as u32;
            let id = *index.entry(at.map(f32::to_bits)).or_insert(next);
            if id == next {
                points.push(Vec3::from(at) * half * 2.0);
            }
            Some(id)
        };
        for &triangle in primitive.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(&mut corner);
            triangles.push([a?, b?, c?]);
        }
    }
    // Convex: every corner is on or behind every face.
    let reach = (half * 2.0).max_element() * 1e-4;
    for &[a, b, c] in &triangles {
        let (a, b, c) = (points[a as usize], points[b as usize], points[c as usize]);
        let normal = (b - a).cross(c - a);
        if normal.length_squared() == 0.0 {
            continue;
        }
        let normal = normal.normalize();
        if points.iter().any(|&p| (p - a).dot(normal) > reach) {
            return None;
        }
    }
    ColliderBuilder::convex_mesh(points, &triangles)
}

/// A Terrain's heights as a heightfield `size` units across, centered on
/// its position in X and Z, rising from it in Y. parry wants the heights
/// with a row per Z sample, stored column by column (X), and splits each
/// cell from (x, z+1) to (x+1, z), as the drawn chunks do.
fn heightfield(data: &TerrainData, size: Vec3) -> ColliderBuilder {
    let (size_x, size_z) = data.size();
    let mut heights = Vec::with_capacity(size_x * size_z);
    for x in 0..size_x {
        for z in 0..size_z {
            heights.push(data.height(x as isize, z as isize));
        }
    }
    let scale = size.abs().max(Vec3::splat(MIN_SIZE));
    // Contacts against a triangle's inside edges take the triangle's own
    // normal: without it, a thin part landing corner first could be pushed
    // down along an edge and end up rested half inside the ground.
    let flags = HeightFieldFlags::FIX_INTERNAL_EDGES;
    if !data.has_holes() {
        return ColliderBuilder::heightfield_with_flags(
            Array2::new(size_z, size_x, heights),
            scale,
            flags,
        );
    }
    // Holes (procedural worlds PW7): their cells are taken out, so things
    // fall and walk through them.
    let mut field = HeightField::with_flags(Array2::new(size_z, size_x, heights), scale, flags);
    for z in 0..size_z.saturating_sub(1) {
        for x in 0..size_x.saturating_sub(1) {
            if data.is_hole(x, z) {
                field.set_cell_status(z, x, HeightFieldCellStatus::CELL_REMOVED);
            }
        }
    }
    ColliderBuilder::new(SharedShape::new(field))
}

/// Solid colliders for colliding foliage, in the terrain body's local space.
pub fn foliage_colliders(data: &TerrainData, size: Vec3, assets: &Assets) -> Vec<Collider> {
    foliage_forms(data, size, assets)
        .into_iter()
        .map(|(pose, form, form_size)| {
            let mut collider = collider(&form, form_size);
            collider.set_position(pose * *collider.position());
            collider
        })
        .collect()
}

/// Local pose, form, and size of each colliding foliage instance: a tree
/// with a bare trunk ([`trunk_of`]) collides as its trunk alone, so
/// characters walk under its crown and a follow camera isn't stopped by
/// the air round its leaves; anything else as its convex hull.
pub fn foliage_forms(data: &TerrainData, size: Vec3, assets: &Assets) -> Vec<(Pose, Form, Vec3)> {
    foliage_pieces(data, size, assets, false)
        .into_iter()
        .map(|(pose, form, form_size, _)| (pose, form, form_size))
        .collect()
}

/// Which part of a colliding plant a [`foliage_pieces`] form is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoliagePiece {
    /// The whole plant (a bush, a prop, a tree with no bare trunk).
    Whole,
    /// A tree's trunk, up to where its leaves start; whether the tree keeps
    /// its leaves all year (`Model::keeps_leaves`).
    Trunk { keeps_leaves: bool },
    /// A tree's crown: its whole hull, for queries only (rain and snow
    /// partly sheltered under it), never simulated; whether it keeps its
    /// leaves all year.
    Crown { keeps_leaves: bool },
}

/// [`foliage_forms`], each marked with what it is; with `crowns`, each
/// tree's whole hull too ([`FoliagePiece::Crown`]), and a crown for each
/// tree that doesn't collide (`crown_only`): rain, snow and the sky's
/// light are kept off what's under a tree whether or not it stops anyone
/// walking into it.
pub fn foliage_pieces(
    data: &TerrainData,
    size: Vec3,
    assets: &Assets,
    crowns: bool,
) -> Vec<(Pose, Form, Vec3, FoliagePiece)> {
    let mut forms = Vec::new();
    for instance in data.all_foliage() {
        let tree_only = !instance.collide;
        if tree_only && !(crowns && matches!(instance.source, FoliageSource::Model(_))) {
            continue;
        }
        let Some(ground) = foliage_ground(data, size, instance.x, instance.z) else {
            continue;
        };
        let ground = ground - Vec3::new(0.0, instance.sink, 0.0);
        let (size_x, size_z) = data.size();
        let cell = (size.x / (size_x - 1) as f32, size.z / (size_z - 1) as f32);
        let up = to_vec3(instance.up(data, cell, size.y));
        // Turned round its up, then leaned with the ground.
        let yaw = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(instance.yaw);
        let scale = instance.scale.max(0.01);
        let (form, form_size, center) = match &instance.source {
            FoliageSource::Model(path) => {
                let model = assets.model_blocking(path);
                let native = model
                    .as_ref()
                    .map(|model| Vec3::from(model.size))
                    .unwrap_or(Vec3::ONE);
                let form_size = (native * scale).abs().max(Vec3::splat(MIN_SIZE));
                let center = Vec3::new(0.0, form_size.y * 0.5, 0.0);
                let trunk = model.as_deref().and_then(trunk_of);
                let keeps_leaves = model.as_deref().is_none_or(Model::keeps_leaves);
                if tree_only {
                    if let Some(trunk) = trunk {
                        let (pose, form, form_size) =
                            crown_only(ground, yaw, &trunk, scale, form_size);
                        forms.push((pose, form, form_size, FoliagePiece::Crown { keeps_leaves }));
                    }
                    continue;
                }
                if let Some(trunk) = trunk {
                    // A cylinder runs along X: stood up along the tree's up.
                    let stand = Quat::from_rotation_z(FRAC_PI_2);
                    let height = (trunk.height * scale).max(MIN_SIZE);
                    let across = (trunk.radius * 2.0 * scale).max(MIN_SIZE);
                    let middle = Vec3::new(
                        trunk.center[0] * scale,
                        height * 0.5,
                        trunk.center[1] * scale,
                    );
                    forms.push((
                        Pose::from_parts(ground + yaw * middle, yaw * stand),
                        Form::Primitive(PartType::Cylinder),
                        Vec3::new(height, across, across),
                        FoliagePiece::Trunk { keeps_leaves },
                    ));
                    if crowns {
                        forms.push((
                            Pose::from_parts(ground + yaw * center, yaw),
                            Form::Mesh(model, Fidelity::Hull),
                            form_size,
                            FoliagePiece::Crown { keeps_leaves },
                        ));
                    }
                    continue;
                }
                (Form::Mesh(model, Fidelity::Hull), form_size, center)
            }
            other => {
                let Some((bounds, center)) = other.bounds() else {
                    continue;
                };
                let form_size = (to_vec3(bounds) * scale).abs().max(Vec3::splat(MIN_SIZE));
                (
                    Form::Primitive(PartType::Block),
                    form_size,
                    to_vec3(center) * scale,
                )
            }
        };
        let pose = Pose::from_parts(ground + yaw * center, yaw);
        forms.push((pose, form, form_size, FoliagePiece::Whole));
    }
    forms
}

/// The crown of a tree that doesn't collide, for [`foliage_pieces`]: an
/// upright cylinder from where its leaves start (its bare trunk's top) to
/// its top, `CROWN_ONLY_ACROSS` of its box across. A hull of the model per
/// size would be built for every tree, thousands in a forest each scaled its
/// own way (Overgrown Street's Forest terrain has 14,581, none colliding,
/// 2026-12-25), where a cylinder costs nothing to make.
fn crown_only(
    ground: Vec3,
    yaw: Quat,
    trunk: &Trunk,
    scale: f32,
    form_size: Vec3,
) -> (Pose, Form, Vec3) {
    let bottom = (trunk.height * scale).min(form_size.y * 0.9);
    let height = (form_size.y - bottom).max(MIN_SIZE);
    let across = (CROWN_ONLY_ACROSS * 0.5 * (form_size.x + form_size.z)).max(MIN_SIZE);
    let middle = Vec3::new(
        trunk.center[0] * scale,
        bottom + height * 0.5,
        trunk.center[1] * scale,
    );
    // A cylinder runs along X: stood up along the tree's up.
    let stand = Quat::from_rotation_z(FRAC_PI_2);
    (
        Pose::from_parts(ground + yaw * middle, yaw * stand),
        Form::Primitive(PartType::Cylinder),
        Vec3::new(height, across, across),
    )
}

/// How much of the width of its box a [`crown_only`] crown is across: the
/// leaves thin out toward the box's corners.
const CROWN_ONLY_ACROSS: f32 = 0.8;

/// A tree's bare trunk, in its model's own units: the middle of the trunk
/// across (X, Z from the middle of the model's box), its radius and how
/// high it stands from the bottom of the box before the leaves start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trunk {
    pub center: [f32; 2],
    pub radius: f32,
    pub height: f32,
}

/// Leaves starting lower than this (units) make a bush, which collides
/// whole: there's no trunk to walk round.
const BARE_TRUNK: f32 = 2.5;

/// How far up a trunk its thickness is measured (units): above a root
/// flare.
const TRUNK_LEVEL: f32 = 2.5;

/// The bare trunk of `model`, if it has leaves starting at least
/// [`BARE_TRUNK`] above its bottom: its bark's outline [`TRUNK_LEVEL`] up
/// (or half way to the leaves), the radius holding nine tenths of it.
/// Worked out once a model ([`Model::key`]).
pub fn trunk_of(model: &Model) -> Option<Trunk> {
    static TRUNKS: LazyLock<Mutex<HashMap<u64, Option<Trunk>>>> = LazyLock::new(Mutex::default);
    if !model.has_leaves() {
        return None;
    }
    let key = model.key();
    if let Some(found) = TRUNKS.lock().ok().and_then(|kept| kept.get(&key).copied()) {
        return found;
    }
    let found = measure_trunk(model);
    if let Ok(mut kept) = TRUNKS.lock() {
        if kept.len() >= KEPT_HULLS {
            kept.clear();
        }
        kept.insert(key, found);
    }
    found
}

fn measure_trunk(model: &Model) -> Option<Trunk> {
    let size = Vec3::from(model.size);
    // The model's corners are fitted into the 1×1×1 cube round its middle.
    let native = |p: &[f32; 3]| Vec3::new(p[0] * size.x, (p[1] + 0.5) * size.y, p[2] * size.z);
    // Leaf cards are cut out or let light through; bark sways in the wind
    // as leaves do ([`ModelMaterial::is_leaf`]) but is neither.
    let (leaves, bark): (Vec<_>, Vec<_>) = model.primitives.iter().partition(|primitive| {
        let material = &primitive.material;
        material.is_leaf()
            && (material.translucency > 0.0
                || matches!(material.alpha_mode, axcenity_assets::AlphaMode::Mask { .. }))
    });
    let crown_starts = leaves
        .iter()
        .flat_map(|primitive| &primitive.positions)
        .map(|p| native(p).y)
        .fold(f32::INFINITY, f32::min);
    if !crown_starts.is_finite() || crown_starts < BARE_TRUNK {
        return None;
    }
    // Where the bark's edges cross a level a little up the trunk: its
    // outline there.
    let level = (crown_starts * 0.5).min(TRUNK_LEVEL);
    let mut band: Vec<Vec3> = Vec::new();
    for primitive in &bark {
        for triangle in primitive.indices.as_chunks::<3>().0 {
            let corners = triangle.map(|i| primitive.positions.get(i as usize).map(native));
            let [Some(a), Some(b), Some(c)] = corners else {
                continue;
            };
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if (from.y - level) * (to.y - level) <= 0.0 && from.y != to.y {
                    band.push(from.lerp(to, (level - from.y) / (to.y - from.y)));
                }
            }
        }
    }
    if band.len() < 3 {
        return None;
    }
    let (low, high) = band
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
            (low.min(*p), high.max(*p))
        });
    let middle = (low + high) / 2.0;
    let mut out: Vec<f32> = band
        .iter()
        .map(|p| Vec3::new(p.x - middle.x, 0.0, p.z - middle.z).length())
        .collect();
    out.sort_by(f32::total_cmp);
    let radius = out[(out.len() * 9 / 10).min(out.len() - 1)];
    (radius > 0.0).then_some(Trunk {
        center: [middle.x, middle.z],
        radius,
        height: crown_starts,
    })
}

fn foliage_ground(data: &TerrainData, size: Vec3, x: f32, z: f32) -> Option<Vec3> {
    let (size_x, size_z) = data.size();
    if size_x < 2 || size_z < 2 {
        return None;
    }
    let max_x = (size_x - 1) as f32;
    let max_z = (size_z - 1) as f32;
    if !(0.0..=max_x).contains(&x) || !(0.0..=max_z).contains(&z) {
        return None;
    }
    Some(Vec3::new(
        -size.x * 0.5 + x / max_x * size.x,
        data.height_at(x, z) * size.y,
        -size.z * 0.5 + z / max_z * size.z,
    ))
}

fn to_vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// A triangle mesh collider from flat vertex and index lists, such as a
/// terrain volume chunk's surface (the PW8 spike). `None` for an empty or
/// broken mesh.
pub fn triangle_mesh(positions: &[[f32; 3]], indices: &[u32]) -> Option<ColliderBuilder> {
    if indices.len() < 3 {
        return None;
    }
    let vertices = positions.iter().map(|&p| Vec3::from_array(p)).collect();
    let triangles = indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    ColliderBuilder::trimesh(vertices, triangles).ok()
}

#[cfg(test)]
mod hull_corner_tests {
    use rapier3d::glamx::Vec3;
    use rapier3d::math::Pose;
    use rapier3d::prelude::{ColliderBuilder, Ray};

    use super::{HULL_CORNERS, fewer_corners};

    /// A number from 0 to 1, the same each run.
    fn next(seed: &mut u64) -> f32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A lumpy ball of 4,000 corners, 4 wide and 3.2 tall, like a scanned rock.
    fn rock() -> Vec<Vec3> {
        let mut seed = 7;
        (0..4000)
            .map(|_| {
                let way = (Vec3::new(next(&mut seed), next(&mut seed), next(&mut seed)) * 2.0
                    - Vec3::ONE)
                    .normalize_or(Vec3::X);
                let lumps = 1.0 + 0.15 * (way.x * 5.0).sin() * (way.z * 3.0).cos();
                way * lumps * Vec3::new(2.0, 1.6, 2.0)
            })
            .collect()
    }

    #[test]
    fn a_scanned_rocks_hull_keeps_128_corners_and_its_shape_within_a_few_hundredths() {
        let whole = ColliderBuilder::convex_hull(&rock()).unwrap().shape;
        let corners = whole.as_convex_polyhedron().unwrap().points().to_vec();
        assert!(corners.len() > 4 * HULL_CORNERS, "{}", corners.len());
        let fewer = fewer_corners(&corners, HULL_CORNERS);
        assert!(
            fewer.len() <= HULL_CORNERS && fewer.len() > HULL_CORNERS / 2,
            "{}",
            fewer.len()
        );
        let kept = ColliderBuilder::convex_hull(&fewer).unwrap().shape;
        // Every corner of the whole hull is within 4% of the rock's width
        // (4 units) of the kept one, which lies inside it.
        let worst = corners
            .iter()
            .map(|&corner| kept.distance_to_point(&Pose::IDENTITY, corner, true))
            .fold(0.0f32, f32::max);
        assert!(worst < 0.16, "{worst}");
        for &corner in &fewer {
            assert!(whole.distance_to_point(&Pose::IDENTITY, corner * 0.999, true) == 0.0);
        }
        // And a ray costs a fraction of what it did.
        let time = |shape: &rapier3d::prelude::SharedShape| {
            let start = std::time::Instant::now();
            for index in 0..768 {
                let x = (index % 32) as f32 / 8.0 - 2.0;
                let z = (index / 32) as f32 / 6.0 - 2.0;
                let ray = Ray::new(Vec3::new(x, 128.0, z), Vec3::NEG_Y);
                std::hint::black_box(shape.cast_ray_and_get_normal(
                    &Pose::IDENTITY,
                    &ray,
                    192.0,
                    true,
                ));
            }
            start.elapsed()
        };
        println!(
            "768 rays: {:?} whole ({} corners), {:?} kept ({}), farthest corner left out {worst}",
            time(&whole),
            corners.len(),
            time(&kept),
            fewer.len()
        );
    }
}
