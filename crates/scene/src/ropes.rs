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

use axcenity_assets::Assets;

use crate::constraints::attachment_pose;
use crate::mesh_cache::MeshCache;
use crate::rope_links::Links;

/// Corners around the tube.
const SIDES: usize = 8;
/// Curve points drawn between two simulated points.
const BETWEEN: usize = 3;
/// The most points along the drawn tube.
const MOST_DRAWN: usize = 800;
/// Units one copy of the material's textures covers along and around.
const TEXTURE_UNITS: f32 = 2.0;

/// Draws the Rope `rope` into `items`: nothing if it's off or has no
/// `Attachment0` on a part, its `LinkMesh` along it if it has one that's
/// loaded, else a round tube.
pub(crate) fn draw_items(
    world: &World,
    id: InstanceId,
    rope: &Instance,
    assets: &Assets,
    meshes: &mut MeshCache,
    items: &mut Vec<DrawItem>,
) {
    let settings = RopeSettings::of(rope);
    if !settings.enabled {
        return;
    }
    let (points, version) = match world.soft_shape(id) {
        Some(shape) if shape.points.len() >= 2 => (
            shape.points.iter().map(|&p| vec3(p)).collect::<Vec<_>>(),
            shape.version,
        ),
        _ => {
            let Some(points) = at_rest(world, rope, &settings) else {
                return;
            };
            let version = hash_points(&points);
            (points, version)
        }
    };
    let curve = smooth(&points);
    if let Some(links) = Links::of(rope)
        && crate::rope_links::draw(
            id,
            &links,
            &curve,
            settings.thickness,
            version,
            assets,
            meshes,
            items,
        )
    {
        return;
    }
    let mesh = tube(&curve, settings.thickness / 2.0);
    let source = RopeMesh {
        key: crate::draw_list::draw_id(("rope", id.to_bits())),
        version,
        mesh,
    };
    items.push(DrawItem {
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
    });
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

/// `rope`'s (or a cloth's) look: its Color in its Material, as a part's would be.
pub(crate) fn material(rope: &Instance) -> Material {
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

/// The mesh the renderer draws for one rope (or one piece of its bent
/// `LinkMesh`), the same key each frame with new corners.
pub(crate) struct RopeMesh {
    pub(crate) key: u64,
    pub(crate) version: u64,
    pub(crate) mesh: Tube,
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
pub(crate) fn hash_points(points: &[Vec3]) -> u64 {
    let mut hasher = rustc_hash::FxHasher::default();
    for point in points {
        point.to_array().map(f32::to_bits).hash(&mut hasher);
    }
    // Never 0, which the renderer takes for a mesh that never changes.
    hasher.finish() | 1
}

pub(crate) fn vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub(crate) fn vector3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::ClassName;

    fn drawn(world: &World, id: InstanceId) -> Vec<DrawItem> {
        drawn_with(world, id, &Assets::default())
    }

    fn drawn_with(world: &World, id: InstanceId, assets: &Assets) -> Vec<DrawItem> {
        let mut items = Vec::new();
        let mut meshes = MeshCache::default();
        meshes.start_frame();
        draw_items(
            world,
            id,
            world.get(id).unwrap(),
            assets,
            &mut meshes,
            &mut items,
        );
        items
    }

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
        let item = drawn(&world, id).pop().expect("drawn");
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
            columns: 0,
        };
        world.set_soft_shape(id, Some(Arc::new(shape)));
        let item = drawn(&world, id).pop().expect("drawn");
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
        assert!(drawn(&world, id).is_empty());
        set(&mut world, id, "Enabled", Value::Bool(true));
        set(&mut world, id, "Attachment0", Value::Instance(None));
        assert!(drawn(&world, id).is_empty());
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

    /// A project folder with a 1 × 1 × 3 box model, `assets/models/link.obj`.
    fn project_with_link() -> (std::path::PathBuf, Assets) {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-scene-rope-links-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("assets/models")).unwrap();
        let mut obj = String::new();
        for x in [-0.5, 0.5] {
            for y in [-0.5, 0.5] {
                for z in [-1.5, 1.5] {
                    obj += &format!("v {x} {y} {z}\n");
                }
            }
        }
        // Corners 1-8: x, then y, then z, slowest first.
        for face in [
            [1, 2, 4, 3],
            [5, 7, 8, 6],
            [1, 5, 6, 2],
            [3, 4, 8, 7],
            [1, 3, 7, 5],
            [2, 6, 8, 4],
        ] {
            obj += &format!(
                "f {} {} {}\nf {} {} {}\n",
                face[0], face[1], face[2], face[0], face[2], face[3]
            );
        }
        std::fs::write(folder.join("assets/models/link.obj"), obj).unwrap();
        let assets = Assets::new(&folder);
        assets
            .model_blocking("assets/models/link.obj")
            .expect("the link loads");
        (folder, assets)
    }

    /// How long the drawn curve of the rope `id` is.
    fn drawn_length(world: &World, id: InstanceId) -> f32 {
        let rope = world.get(id).unwrap();
        let points = at_rest(world, rope, &RopeSettings::of(rope)).unwrap();
        crate::rope_links::Path::new(&smooth(&points)).length()
    }

    #[test]
    fn a_rope_with_a_link_mesh_draws_turned_links_end_to_end_along_its_curve() {
        let (folder, assets) = project_with_link();
        let mut world = World::new();
        let id = rope_between_posts(&mut world);
        set(
            &mut world,
            id,
            "LinkMesh",
            Value::String("assets/models/link.obj".into()),
        );
        let items = drawn_with(&world, id, &assets);
        // 0.2 thick, so each 1 × 1 × 3 link is 0.2 × 0.2 × 0.6.
        let count = (drawn_length(&world, id) / 0.6).round() as usize;
        assert!(count > 10, "{count}");
        assert_eq!(items.len(), count, "one box per link");
        let mut last: Option<(Vec3, Vec3)> = None;
        for item in &items {
            let (scale, turn, at) = item.transform.to_scale_rotation_translation();
            assert!(
                (scale - Vec3::new(0.2, 0.2, 0.6)).length() < 1e-3,
                "{scale}"
            );
            let (long, wide) = (turn * Vec3::Z, turn * Vec3::X);
            if let Some((before, before_wide)) = last {
                let step = at - before;
                // About a link apart, the next along the rope's way.
                assert!((step.length() - 0.6).abs() < 0.08, "{}", step.length());
                assert!(step.normalize().dot(long) > 0.95);
                // Each turned a quarter turn from the last, like a chain's.
                assert!(
                    wide.dot(before_wide).abs() < 0.2,
                    "{}",
                    wide.dot(before_wide)
                );
            }
            last = Some((at, wide));
        }
        // LinkLength spaces them.
        set(&mut world, id, "LinkLength", Value::Number(1.0));
        let spaced = drawn_with(&world, id, &assets);
        assert_eq!(spaced.len(), drawn_length(&world, id).round() as usize);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_bent_link_mesh_follows_the_curve_in_one_mesh_rewritten_in_place() {
        let (folder, assets) = project_with_link();
        let mut world = World::new();
        let id = rope_between_posts(&mut world);
        set(
            &mut world,
            id,
            "LinkMesh",
            Value::String("assets/models/link.obj".into()),
        );
        set(&mut world, id, "LinkStyle", Value::String("Bend".into()));
        let items = drawn_with(&world, id, &assets);
        assert_eq!(items.len(), 1, "one mesh for the box's one piece");
        let Shape::Mesh(mesh) = &items[0].shape else {
            panic!("a mesh");
        };
        let count = (drawn_length(&world, id) / 0.6).round() as usize;
        let corners = mesh.positions().len();
        assert_eq!(corners % count, 0, "{corners} corners for {count} copies");
        // Every corner is on the rope's surface: within the box's half
        // diagonal of the curve.
        let rope = world.get(id).unwrap();
        let curve = smooth(&at_rest(&world, rope, &RopeSettings::of(rope)).unwrap());
        for corner in mesh.positions() {
            let corner = Vec3::from(*corner);
            let nearest = curve
                .windows(2)
                .map(|span| {
                    let (a, b) = (span[0], span[1]);
                    let t = ((corner - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                    (a + (b - a) * t - corner).length()
                })
                .fold(f32::INFINITY, f32::min);
            assert!(nearest < 0.1 * 2f32.sqrt() + 0.01, "{nearest}");
        }
        // Simulated points rewrite the same mesh.
        let shape = axcenity_core::rope::SoftShape {
            points: vec![Vector3::new(0.0, 0.0, 0.0), Vector3::new(0.0, 5.0, 0.0)],
            version: 7,
            columns: 0,
        };
        world.set_soft_shape(id, Some(Arc::new(shape)));
        let moved = drawn_with(&world, id, &assets);
        let Shape::Mesh(moved) = &moved[0].shape else {
            panic!("a mesh");
        };
        assert_eq!(moved.key(), mesh.key());
        assert_ne!(moved.version(), mesh.version());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_link_mesh_that_isnt_there_draws_the_tube() {
        let mut world = World::new();
        let id = rope_between_posts(&mut world);
        set(
            &mut world,
            id,
            "LinkMesh",
            Value::String("assets/models/gone.glb".into()),
        );
        let items = drawn(&world, id);
        assert_eq!(items.len(), 1);
        let Shape::Mesh(mesh) = &items[0].shape else {
            panic!("a mesh");
        };
        assert_eq!(mesh.positions().len(), 81 * 9 + 18, "the tube");
    }
}
