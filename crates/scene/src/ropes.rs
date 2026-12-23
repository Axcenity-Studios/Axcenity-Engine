//! Ropes (`Rope`, advanced physics AP6) drawn as a smooth round tube
//! through their points, in their `Color` and `Material`.
//!
//! The points are where physics last left them (`World::soft_shape`) or,
//! while nothing simulates the rope (editing), the curve it hangs in at
//! rest between its attachments (`core::rope::rest_points`), so it looks
//! the same just before and just after Play starts. Between the points the
//! tube follows a Catmull-Rom curve, so a rope of few points still bends
//! smoothly. The mesh keeps its key from frame to frame and only its
//! corners change, which the renderer rewrites in place.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use axcenity_core::rope::{RopeSettings, rest_points};
use axcenity_core::{Instance, InstanceId, Value, Vector3, World};
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{DrawItem, Material, MeshSource, Shape};

use crate::constraints::attachment_pose;

/// Corners around the tube.
const SIDES: usize = 8;
/// Curve points drawn between two simulated points.
const BETWEEN: usize = 3;
/// The most points along the drawn tube.
const MOST_DRAWN: usize = 800;
/// Units one copy of the material's textures covers along and around.
const TEXTURE_UNITS: f32 = 2.0;

/// The draw item of the Rope `rope`, or nothing if it's off or has no
/// `Attachment0` on a part.
pub(crate) fn draw_items(world: &World, id: InstanceId, rope: &Instance) -> Option<DrawItem> {
    let settings = RopeSettings::of(rope);
    if !settings.enabled {
        return None;
    }
    let (points, version) = match world.soft_shape(id) {
        Some(shape) if shape.points.len() >= 2 => (
            shape.points.iter().map(|&p| vec3(p)).collect::<Vec<_>>(),
            shape.version,
        ),
        _ => {
            let points = at_rest(world, rope, &settings)?;
            let version = hash_points(&points);
            (points, version)
        }
    };
    let mesh = tube(&smooth(&points), settings.thickness / 2.0);
    let source = RopeMesh {
        key: crate::draw_list::draw_id(("rope", id.to_bits())),
        version,
        mesh,
    };
    Some(DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(source)),
        transform: Mat4::IDENTITY,
        material: material(rope),
        uv_tile: 0.0,
        casts_shadow: true,
        id: crate::draw_list::item_id(id),
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    })
}

/// The curve `rope` hangs in at rest, from `Attachment0` to `Attachment1`
/// or straight down from `Attachment0`.
pub(crate) fn at_rest(
    world: &World,
    rope: &Instance,
    settings: &RopeSettings,
) -> Option<Vec<Vec3>> {
    let (start, _) = attachment_pose(world, rope, "Attachment0")?;
    let end = attachment_pose(world, rope, "Attachment1").map(|(at, _)| at);
    let points = rest_points(
        vector3(start),
        end.map(vector3),
        settings.length,
        settings.points,
    );
    Some(points.into_iter().map(vec3).collect())
}

/// `rope`'s look: its Color in its Material, as a part's would be.
fn material(rope: &Instance) -> Material {
    let color = rope
        .property("Color")
        .and_then(Value::as_color3)
        .map_or([0.6, 0.48, 0.32], |c| [c.r, c.g, c.b]);
    let kind = rope
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(axcenity_core::Material::Fabric);
    let preset = kind.preset();
    let mut material = Material {
        base_color: color,
        metalness: preset.metalness as f32,
        roughness: preset.roughness as f32,
        ..Material::default()
    };
    if let Some(surface) = crate::surfaces::of(kind) {
        surface.apply(&mut material);
    }
    material
}

/// The Catmull-Rom curve through `points`, with [`BETWEEN`] more points
/// between each two (fewer for a long rope, to stay under [`MOST_DRAWN`]).
pub(crate) fn smooth(points: &[Vec3]) -> Vec<Vec3> {
    let spans = points.len().saturating_sub(1);
    if spans == 0 {
        return points.to_vec();
    }
    let between = BETWEEN.min((MOST_DRAWN / spans).saturating_sub(1));
    let mut curve = Vec::with_capacity(spans * (between + 1) + 1);
    for i in 0..spans {
        let p0 = points[i.saturating_sub(1)];
        let (p1, p2) = (points[i], points[i + 1]);
        let p3 = points[(i + 2).min(points.len() - 1)];
        curve.push(p1);
        for step in 1..=between {
            let t = step as f32 / (between + 1) as f32;
            let (t2, t3) = (t * t, t * t * t);
            curve.push(
                0.5 * ((2.0 * p1)
                    + (p2 - p0) * t
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3),
            );
        }
    }
    curve.push(points[spans]);
    curve
}

/// A rope's tube, in world space.
#[derive(Default)]
pub(crate) struct Tube {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) normals: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 2]>,
    pub(crate) tangents: Vec<[f32; 4]>,
    pub(crate) indices: Vec<u32>,
}

/// A round tube `radius` thick along `curve`, closed at both ends. Each
/// ring is turned as little as it can be from the last (parallel
/// transport), so the tube doesn't twist where the rope curls.
pub(crate) fn tube(curve: &[Vec3], radius: f32) -> Tube {
    let mut tube = Tube::default();
    let rings = curve.len();
    if rings < 2 {
        return tube;
    }
    let along_at = |i: usize| {
        let (a, b) = (curve[i.saturating_sub(1)], curve[(i + 1).min(rings - 1)]);
        (b - a).try_normalize().unwrap_or(Vec3::Y)
    };
    let first = along_at(0);
    let mut side = first.any_orthonormal_vector();
    let mut travelled = 0.0;
    let around = std::f32::consts::TAU * radius / TEXTURE_UNITS;
    for (i, &at) in curve.iter().enumerate() {
        let along = along_at(i);
        side = (side - along * side.dot(along))
            .try_normalize()
            .unwrap_or_else(|| along.any_orthonormal_vector());
        let up = along.cross(side);
        if i > 0 {
            travelled += (at - curve[i - 1]).length();
        }
        for j in 0..=SIDES {
            let angle = j as f32 / SIDES as f32 * std::f32::consts::TAU;
            let (sin, cos) = angle.sin_cos();
            let normal = side * cos + up * sin;
            let turning = up * cos - side * sin;
            tube.positions.push((at + normal * radius).to_array());
            tube.normals.push(normal.to_array());
            tube.uvs
                .push([j as f32 / SIDES as f32 * around, travelled / TEXTURE_UNITS]);
            tube.tangents.push([turning.x, turning.y, turning.z, 1.0]);
        }
    }
    let ring = SIDES as u32 + 1;
    for i in 0..rings as u32 - 1 {
        for j in 0..SIDES as u32 {
            let (a, b) = (i * ring + j, i * ring + j + 1);
            let (c, d) = (a + ring, b + ring);
            tube.indices.extend([a, b, c, b, d, c]);
        }
    }
    // A flat cap on each end.
    for (end, facing, flip) in [(0, -first, true), (rings - 1, along_at(rings - 1), false)] {
        let centre = tube.positions.len() as u32;
        tube.positions.push(curve[end].to_array());
        tube.normals.push(facing.to_array());
        tube.uvs.push([0.0, 0.0]);
        let flat = facing.any_orthonormal_vector();
        tube.tangents.push([flat.x, flat.y, flat.z, 1.0]);
        let rim = (end * (SIDES + 1)) as u32;
        for j in 0..SIDES as u32 {
            let position = tube.positions[(rim + j) as usize];
            tube.positions.push(position);
            tube.normals.push(facing.to_array());
            tube.uvs.push([0.0, 0.0]);
            tube.tangents.push([flat.x, flat.y, flat.z, 1.0]);
        }
        for j in 0..SIDES as u32 {
            let (p, q) = (centre + 1 + j, centre + 1 + (j + 1) % SIDES as u32);
            if flip {
                tube.indices.extend([centre, q, p]);
            } else {
                tube.indices.extend([centre, p, q]);
            }
        }
    }
    tube
}

/// The mesh the renderer draws for one rope.
struct RopeMesh {
    key: u64,
    version: u64,
    mesh: Tube,
}

impl MeshSource for RopeMesh {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.mesh.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.mesh.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.mesh.uvs
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &self.mesh.tangents
    }
    fn indices(&self) -> &[u32] {
        &self.mesh.indices
    }
    fn version(&self) -> u64 {
        self.version
    }
}

/// A version for a rope at rest: the same for the same points.
fn hash_points(points: &[Vec3]) -> u64 {
    let mut hasher = rustc_hash::FxHasher::default();
    for point in points {
        point.to_array().map(f32::to_bits).hash(&mut hasher);
    }
    // Never 0, which the renderer takes for a mesh that never changes.
    hasher.finish() | 1
}

fn vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn vector3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::ClassName;

    fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
        world.set_property(id, name, value).unwrap();
    }

    fn post(world: &mut World, x: f32) -> InstanceId {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        set(
            world,
            part,
            "Position",
            Value::Vector3(Vector3::new(x, 10.0, 0.0)),
        );
        set(world, part, "Anchored", Value::Bool(true));
        let attachment = world.create(ClassName::Attachment).unwrap();
        world.set_parent(attachment, Some(part)).unwrap();
        attachment
    }

    fn rope_between_posts(world: &mut World) -> InstanceId {
        let (a0, a1) = (post(world, -4.0), post(world, 4.0));
        let rope = world.create(ClassName::Rope).unwrap();
        world.set_parent(rope, Some(world.workspace())).unwrap();
        set(world, rope, "Attachment0", Value::Instance(Some(a0)));
        set(world, rope, "Attachment1", Value::Instance(Some(a1)));
        rope
    }

    #[test]
    fn an_unsimulated_rope_draws_its_resting_curve_and_a_simulated_one_its_points() {
        let mut world = World::new();
        let id = rope_between_posts(&mut world);
        let item = draw_items(&world, id, world.get(id).unwrap()).expect("drawn");
        let Shape::Mesh(mesh) = &item.shape else {
            panic!("a mesh");
        };
        // 21 points, 3 more between each two, a ring of 9 corners each,
        // and two caps of 9.
        assert_eq!(mesh.positions().len(), 81 * 9 + 18);
        let lowest = mesh
            .positions()
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        assert!(lowest < 8.0, "{lowest}");
        // Physics' points win once there are some.
        let points = vec![Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.0, 5.0, 0.0)];
        let shape = axcenity_core::rope::SoftShape {
            points,
            version: 42,
        };
        world.set_soft_shape(id, Some(Arc::new(shape)));
        let item = draw_items(&world, id, world.get(id).unwrap()).expect("drawn");
        let Shape::Mesh(simulated) = &item.shape else {
            panic!("a mesh");
        };
        assert_eq!(simulated.version(), 42);
        assert_eq!(simulated.key(), mesh.key());
        assert!(
            simulated
                .positions()
                .iter()
                .all(|p| p[1] >= -1e-4 && p[1] <= 5.0001)
        );
    }

    #[test]
    fn a_disabled_rope_or_one_without_attachment0_draws_nothing() {
        let mut world = World::new();
        let id = rope_between_posts(&mut world);
        set(&mut world, id, "Enabled", Value::Bool(false));
        assert!(draw_items(&world, id, world.get(id).unwrap()).is_none());
        set(&mut world, id, "Enabled", Value::Bool(true));
        set(&mut world, id, "Attachment0", Value::Instance(None));
        assert!(draw_items(&world, id, world.get(id).unwrap()).is_none());
    }

    #[test]
    fn the_tube_faces_outward_and_keeps_its_thickness() {
        let curve = smooth(&[
            Vec3::ZERO,
            Vec3::new(2.0, -1.0, 0.0),
            Vec3::new(4.0, 0.0, 1.0),
        ]);
        let tube = tube(&curve, 0.1);
        for triangle in tube.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(tube.positions[triangle[k] as usize]));
            let face = (b - a).cross(c - a);
            let normal: Vec3 = [0, 1, 2]
                .map(|k| Vec3::from(tube.normals[triangle[k] as usize]))
                .into_iter()
                .sum();
            assert!(face.dot(normal) >= -1e-6, "a triangle faces inward");
        }
        for (i, &at) in curve.iter().enumerate() {
            let corner = Vec3::from(tube.positions[i * (SIDES + 1)]);
            assert!(((corner - at).length() - 0.1).abs() < 1e-4);
        }
    }
}
