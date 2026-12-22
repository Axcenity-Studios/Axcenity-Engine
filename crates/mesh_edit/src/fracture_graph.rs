//! A fracture's connections (AP3a), worked out when Generate cuts the
//! pieces: each piece's volume and middle, the pairs of pieces that share
//! a cut face (the plane halfway between their seeds) with its area, and
//! the pieces that rest on something anchored.

use axcenity_assets::{FRACTURE_GRAPH_VERSION, FractureGraph, GraphLink, GraphPiece};
use axcenity_core::{InstanceId, PartType, Value, World};
use glam::{DVec3, EulerRot, Quat, Vec3};

use crate::{Mesh, Surface};

/// How far (in units, in the world) a piece may be from an anchored part
/// and still rest on it.
pub const SUPPORT_REACH: f32 = 0.05;

/// The graph of `pieces`, cut from the cells of `seeds` (one seed per
/// piece, in order), without supports.
pub fn fracture_graph(pieces: &[Mesh], seeds: &[Vec3]) -> FractureGraph {
    let (min, max) = bounds_of(pieces);
    // Faces on the same plane to within this, at the mesh's scale.
    let near = 1e-4 * (max - min).max_element().max(1e-6);
    let mut links = Vec::new();
    for a in 0..pieces.len() {
        for b in a + 1..pieces.len() {
            let (normal, offset) = bisector(seeds[a], seeds[b]);
            let from_a = face_area(&pieces[a], normal, offset, near);
            let from_b = face_area(&pieces[b], -normal, -offset, near);
            // Both sides should agree; the larger is kept, in case one
            // side's faces were merged a hair off the plane.
            let area = from_a.max(from_b);
            if area > near * near {
                links.push(GraphLink {
                    a: a as u32,
                    b: b as u32,
                    area,
                    normal: normal.to_array(),
                });
            }
        }
    }
    FractureGraph {
        version: FRACTURE_GRAPH_VERSION,
        pieces: pieces
            .iter()
            .enumerate()
            .map(|(index, piece)| {
                let (volume, center) = volume_and_center(piece);
                GraphPiece {
                    name: format!("Piece{}", index + 1),
                    volume,
                    center: center.to_array(),
                }
            })
            .collect(),
        links,
        supports: Vec::new(),
        made_for: String::new(),
    }
}

/// The plane halfway between two seeds, facing from `a` to `b`.
fn bisector(a: Vec3, b: Vec3) -> (Vec3, f32) {
    let normal = (b - a).normalize_or_zero();
    (normal, normal.dot((a + b) / 2.0))
}

/// The area of `mesh`'s cut faces lying on the plane `normal · p = offset`
/// and facing along `normal`.
fn face_area(mesh: &Mesh, normal: Vec3, offset: f32, near: f32) -> f32 {
    mesh.triangles
        .iter()
        .filter(|triangle| triangle.surface == Surface::Interior)
        .map(|triangle| {
            let [a, b, c] = triangle
                .corners
                .map(|corner| mesh.positions[corner as usize]);
            let cross = (b - a).cross(c - a);
            let double = cross.length();
            if double <= 0.0 {
                return 0.0;
            }
            let facing = cross / double;
            let middle = (a + b + c) / 3.0;
            if facing.dot(normal) > 0.999 && (normal.dot(middle) - offset).abs() <= near {
                double / 2.0
            } else {
                0.0
            }
        })
        .sum()
}

/// A closed mesh's volume and the middle of that volume: the tetrahedra
/// each triangle makes with the origin, weighted by their signed volumes.
fn volume_and_center(mesh: &Mesh) -> (f32, Vec3) {
    let (mut volume, mut moment) = (0.0f64, DVec3::ZERO);
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle
            .corners
            .map(|corner| mesh.positions[corner as usize].as_dvec3());
        let tetra = a.dot(b.cross(c)) / 6.0;
        volume += tetra;
        moment += tetra * (a + b + c) / 4.0;
    }
    if volume.abs() < 1e-12 {
        let (min, max) = mesh.bounds();
        return (0.0, (min + max) / 2.0);
    }
    (volume as f32, (moment / volume).as_vec3())
}

fn bounds_of(pieces: &[Mesh]) -> (Vec3, Vec3) {
    pieces
        .iter()
        .filter(|piece| !piece.is_empty())
        .map(Mesh::bounds)
        .reduce(|(min, max), (a, b)| (min.min(a), max.max(b)))
        .unwrap_or((Vec3::ZERO, Vec3::ZERO))
}

/// Where the pieces file's units are in the world for `part`: the pieces
/// are stretched to the box its shape fills at its `Size`, as physics
/// places them, then turned and moved as the part is.
pub(crate) struct Placement {
    position: Vec3,
    rotation: Quat,
    middle: Vec3,
    scale: Vec3,
}

impl Placement {
    /// `None` if `part` has broken numbers.
    pub(crate) fn of(world: &World, part: InstanceId, pieces: &[Mesh]) -> Option<Self> {
        let instance = world.get(part)?;
        let vector = |name| {
            instance
                .property(name)
                .and_then(Value::as_vector3)
                .map(|v| Vec3::new(v.x, v.y, v.z))
        };
        let (position, orientation, size) =
            (vector("Position")?, vector("Orientation")?, vector("Size")?);
        if !(position.is_finite() && orientation.is_finite() && size.is_finite()) {
            return None;
        }
        let [x, y, z] = orientation.to_array().map(f32::to_radians);
        let (min, max) = bounds_of(pieces);
        let extent = (max - min)
            .to_array()
            .map(|axis| if axis > 0.0 { axis } else { 1.0 });
        let shape = instance.property("Shape").and_then(Value::as_part_type);
        Some(Self {
            position,
            rotation: Quat::from_euler(EulerRot::YXZ, y, x, z),
            middle: (min + max) / 2.0,
            scale: shape_bounds(shape, size.abs()) / Vec3::from(extent),
        })
    }

    fn to_world(&self, point: Vec3) -> Vec3 {
        self.position + self.rotation * ((point - self.middle) * self.scale)
    }
}

/// The box a part's shape fills at `size` (as `physics`' fracture code
/// stretches its pieces).
fn shape_bounds(shape: Option<PartType>, size: Vec3) -> Vec3 {
    let round = size.y.min(size.z);
    match shape {
        Some(PartType::Ball) => Vec3::splat(size.min_element()),
        Some(PartType::Cylinder | PartType::Capsule) => Vec3::new(size.x, round, round),
        _ => size,
    }
}

/// The pieces of `part` that rest on something: those within
/// [`SUPPORT_REACH`] of another anchored part that collides, by any of
/// their faces. Until 2026-12-22 only a piece's corners were looked at,
/// so a big piece lying over a small post (none of its corners on the
/// post's top) didn't rest on it, and a roof on two posts rested on one
/// (the showcase's destruction; the engine also checks pieces' boxes when
/// a part starts breaking, for pieces cut before). An anchored
/// part touching none (standing on Terrain, or in the air) rests on its
/// lowest pieces. A part that isn't anchored has none: it falls whole.
pub(crate) fn supports(
    world: &World,
    part: InstanceId,
    pieces: &[Mesh],
    placement: &Placement,
) -> Vec<u32> {
    let flag = |id: InstanceId, name| {
        world
            .get(id)
            .and_then(|instance| instance.property(name))
            .and_then(Value::as_bool)
    };
    if flag(part, "Anchored") != Some(true) {
        return Vec::new();
    }
    let corners: Vec<Vec<Vec3>> = pieces
        .iter()
        .map(|piece| {
            piece
                .triangles
                .iter()
                .flat_map(|triangle| triangle.corners)
                .map(|corner| placement.to_world(piece.positions[corner as usize]))
                .collect()
        })
        .collect();
    let (low, high) = corners.iter().flatten().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(min, max), &p| (min.min(p), max.max(p)),
    );
    let holders: Vec<Holder> = world
        .descendants_iter(world.workspace())
        .filter(|&id| id != part && !world.is_descendant_of(id, part))
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class().is_base_part())
        })
        .filter(|&id| flag(id, "Anchored") == Some(true) && flag(id, "CanCollide") != Some(false))
        .filter_map(|id| Holder::of(world, id))
        .filter(|holder| holder.near_box(low, high))
        .collect();
    let mut resting: Vec<u32> = corners
        .iter()
        .enumerate()
        .filter(|(_, points)| {
            holders.iter().any(|holder| {
                points
                    .chunks_exact(3)
                    .any(|corners| holder.holds_triangle([corners[0], corners[1], corners[2]]))
            })
        })
        .map(|(index, _)| index as u32)
        .collect();
    if resting.is_empty() {
        resting = corners
            .iter()
            .enumerate()
            .filter(|(_, points)| points.iter().any(|point| point.y <= low.y + SUPPORT_REACH))
            .map(|(index, _)| index as u32)
            .collect();
    }
    resting
}

/// An anchored part's box, which pieces may rest on.
struct Holder {
    position: Vec3,
    /// The world to its own space.
    inverse: Quat,
    half: Vec3,
    /// Its box in the world, for a quick first check.
    low: Vec3,
    high: Vec3,
}

impl Holder {
    fn of(world: &World, id: InstanceId) -> Option<Self> {
        let instance = world.get(id)?;
        let vector = |name| {
            instance
                .property(name)
                .and_then(Value::as_vector3)
                .map(|v| Vec3::new(v.x, v.y, v.z))
        };
        let (position, orientation, size) =
            (vector("Position")?, vector("Orientation")?, vector("Size")?);
        if !(position.is_finite() && orientation.is_finite() && size.is_finite()) {
            return None;
        }
        let [x, y, z] = orientation.to_array().map(f32::to_radians);
        let rotation = Quat::from_euler(EulerRot::YXZ, y, x, z);
        let half = size.abs() / 2.0 + Vec3::splat(SUPPORT_REACH);
        let reach = (rotation * Vec3::X * half.x).abs()
            + (rotation * Vec3::Y * half.y).abs()
            + (rotation * Vec3::Z * half.z).abs();
        Some(Self {
            position,
            inverse: rotation.inverse(),
            half,
            low: position - reach,
            high: position + reach,
        })
    }

    fn near_box(&self, low: Vec3, high: Vec3) -> bool {
        self.low.cmple(high).all() && low.cmple(self.high).all()
    }

    /// Whether the triangle `corners` (in the world) reaches into the box:
    /// the separating axis test (the box's three axes, the triangle's
    /// face, and each pair of an edge and a box axis).
    fn holds_triangle(&self, corners: [Vec3; 3]) -> bool {
        let [a, b, c] = corners.map(|corner| self.inverse * (corner - self.position));
        let edges = [b - a, c - b, a - c];
        let separates = |axis: Vec3| {
            if axis.length_squared() < 1e-12 {
                return false;
            }
            let (pa, pb, pc) = (a.dot(axis), b.dot(axis), c.dot(axis));
            let reach = self.half.dot(axis.abs());
            pa.min(pb).min(pc) > reach || pa.max(pb).max(pc) < -reach
        };
        let mut axes = vec![Vec3::X, Vec3::Y, Vec3::Z, edges[0].cross(edges[1])];
        for edge in edges {
            for along in [Vec3::X, Vec3::Y, Vec3::Z] {
                axes.push(along.cross(edge));
            }
        }
        !axes.into_iter().any(separates)
    }
}

/// [`fracture_graph`] for pieces Generate cut from `part`, with the pieces
/// resting on something anchored.
pub(crate) fn graph_for_part(
    world: &World,
    part: InstanceId,
    pieces: &[Mesh],
    seeds: &[Vec3],
) -> FractureGraph {
    let mut graph = fracture_graph(pieces, seeds);
    if let Some(placement) = Placement::of(world, part, pieces) {
        graph.supports = supports(world, part, pieces, &placement);
    }
    graph
}
