//! Ropes drawn with a model of the developer's own (`LinkMesh`) instead of
//! the round tube: chain links, cable pieces, beads.
//!
//! The model is sized so its width is the rope's `Thickness` and laid
//! along the rope's curve end to end, its longest side along the rope. With
//! `LinkStyle` "Links" each copy is stiff and placed and turned to follow
//! the curve, each `LinkTwist` degrees further round than the last, so a
//! chain's links hook into each other. With "Bend" the copies' corners are
//! moved onto the curve, so one long cable or braid bends smoothly with it.
//! The copies always fit the rope exactly: their spacing is stretched a
//! little to make a whole number of them.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use axcenity_assets::{Assets, Model, Primitive};
use axcenity_core::{Instance, InstanceId, Value};
use axcenity_render::glam::{Mat3, Mat4, Vec3};
use axcenity_render::{DrawItem, Shape};

use crate::draw_list::{ModelPiece, draw_id, item_id};
use crate::mesh_cache::{MeshCache, ModelLookup};
use crate::ropes::{RopeMesh, Tube};

/// The most stiff links drawn for one rope.
const MOST_LINKS: usize = 2000;
/// The most corners of one bent model piece along one rope.
const MOST_BENT_CORNERS: usize = 200_000;
/// The smallest a model side is taken to be, so a flat model still has a
/// width to scale by.
const FLAT: f32 = 1e-4;

/// How a rope's model is laid along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Style {
    /// Stiff copies, each turned to follow the rope.
    Links,
    /// Copies bent with the rope.
    Bend,
}

/// A rope's `LinkMesh` settings.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Links<'a> {
    pub(crate) mesh: &'a str,
    pub(crate) style: Style,
    /// Units from one copy to the next, 0 for the model's own length.
    pub(crate) length: f32,
    /// Radians each link turns about the rope from the last.
    pub(crate) twist: f32,
}

impl<'a> Links<'a> {
    /// `rope`'s link settings, or `None` when it has no `LinkMesh` and is
    /// drawn as a tube.
    pub(crate) fn of(rope: &'a Instance) -> Option<Self> {
        let mesh = rope
            .property("LinkMesh")
            .and_then(Value::as_str)
            .filter(|mesh| !mesh.is_empty())?;
        let style = match rope.property("LinkStyle").and_then(Value::as_str) {
            Some(style) if style.eq_ignore_ascii_case("Bend") => Style::Bend,
            _ => Style::Links,
        };
        let number = |name| {
            rope.property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
        };
        Some(Self {
            mesh,
            style,
            length: number("LinkLength").unwrap_or(0.0).max(0.0),
            twist: number("LinkTwist").unwrap_or(90.0).to_radians(),
        })
    }
}

/// Draws `curve` (the rope's smoothed points) with its model into `items`.
/// False when the model can't be drawn yet (loading, or no such file), so
/// the caller draws the tube instead and the rope never disappears.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    id: InstanceId,
    links: &Links<'_>,
    curve: &[Vec3],
    thickness: f32,
    version: u64,
    assets: &Assets,
    meshes: &mut MeshCache,
    items: &mut Vec<DrawItem>,
) -> bool {
    let (model, pieces) = match meshes.models.get(assets, links.mesh) {
        ModelLookup::Ready(model, pieces) => (model, pieces),
        ModelLookup::Loading | ModelLookup::Failed => return false,
    };
    let path = Path::new(curve);
    let fit = Fit::of(model, thickness, links.length, path.length());
    match links.style {
        Style::Links => draw_links(id, links, &path, &fit, pieces, items),
        Style::Bend => draw_bent(id, &path, &fit, model, pieces, version, items),
    }
    true
}

/// How a model's copies fit along a rope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    /// Which of the model's axes (0 x, 1 y, 2 z) lies along the rope: its
    /// longest.
    pub(crate) along: usize,
    /// A copy's size in units on each of the model's axes, its length along
    /// the rope stretched to `spacing` for a bent one.
    pub(crate) size: Vec3,
    /// How many copies.
    pub(crate) count: usize,
    /// Units from one copy's middle to the next.
    pub(crate) spacing: f32,
}

impl Fit {
    /// The fit of `model` along a rope `length` long and `thickness` wide,
    /// with copies `link_length` apart (0 for the model's own length).
    pub(crate) fn of(model: &Model, thickness: f32, link_length: f32, length: f32) -> Self {
        let file = Vec3::from_array(model.size).max(Vec3::splat(FLAT));
        let along = if file.x >= file.y && file.x >= file.z {
            0
        } else if file.y >= file.z {
            1
        } else {
            2
        };
        // As wide as the rope is thick.
        let width = file[(along + 1) % 3].max(file[(along + 2) % 3]);
        let size = file * (thickness / width);
        let own = if link_length > 0.0 {
            link_length
        } else {
            size[along]
        };
        let count = ((length / own.max(FLAT)).round() as usize).clamp(1, MOST_LINKS);
        Self {
            along,
            size,
            count,
            spacing: length / count as f32,
        }
    }
}

/// Stiff copies of the model's pieces along `path`.
fn draw_links(
    id: InstanceId,
    links: &Links<'_>,
    path: &Path,
    fit: &Fit,
    pieces: &[ModelPiece],
    items: &mut Vec<DrawItem>,
) {
    let scale = Mat4::from_scale(fit.size);
    for link in 0..fit.count {
        let frame = path.at((link as f32 + 0.5) * fit.spacing);
        let turn = links.twist * link as f32;
        let turned = frame.turned(turn);
        let transform =
            Mat4::from_translation(frame.at) * Mat4::from_mat3(turned.basis(fit.along)) * scale;
        // Each link its own, so each keeps its own level of detail.
        let link_id = draw_id(("rope-link", id.to_bits(), link));
        for piece in pieces {
            items.push(piece.item(transform, link_id));
        }
    }
}

/// The model's pieces, each copied `fit.count` times end to end and bent
/// onto `path`: one mesh per piece, rewritten in place each frame.
fn draw_bent(
    id: InstanceId,
    path: &Path,
    fit: &Fit,
    model: &Arc<Model>,
    pieces: &[ModelPiece],
    version: u64,
    items: &mut Vec<DrawItem>,
) {
    let version = {
        let mut hasher = rustc_hash::FxHasher::default();
        (version, model.key()).hash(&mut hasher);
        hasher.finish() | 1
    };
    for (index, (primitive, piece)) in model.primitives.iter().zip(pieces).enumerate() {
        let mesh = bend(primitive, path, fit);
        let source = RopeMesh {
            key: draw_id(("rope-bend", id.to_bits(), index)),
            version,
            mesh,
        };
        let mut item = piece.item(Mat4::IDENTITY, item_id(id));
        item.shape = Shape::Mesh(Arc::new(source));
        items.push(item);
    }
}

/// `primitive` copied end to end along `path` and bent onto it, in world
/// space. Its corners are in the 1×1×1 cube the model is fitted into.
pub(crate) fn bend(primitive: &Primitive, path: &Path, fit: &Fit) -> Tube {
    let corners = primitive.positions.len().max(1);
    let count = fit.count.min((MOST_BENT_CORNERS / corners).max(1));
    // Fewer copies than fit: each is stretched to keep the rope covered.
    let spacing = path.length() / count as f32;
    let (along, a, b) = (fit.along, (fit.along + 1) % 3, (fit.along + 2) % 3);
    let mut size = fit.size;
    size[along] = spacing;
    // Normals are scaled by the inverse of the size (an inverse transpose).
    let inverse = Vec3::ONE / size.max(Vec3::splat(FLAT));
    let mut tube = Tube::default();
    for copy in 0..count {
        let start = copy as f32 * spacing;
        let first = tube.positions.len() as u32;
        for (i, corner) in primitive.positions.iter().enumerate() {
            let corner = Vec3::from_array(*corner);
            let frame = path.at(start + (corner[along] + 0.5) * spacing);
            let (side, up) = (corner[a] * size[a], corner[b] * size[b]);
            tube.positions
                .push((frame.at + frame.side * side + frame.up * up).to_array());
            let normal = primitive
                .normals
                .get(i)
                .map_or(Vec3::Y, |n| Vec3::from_array(*n) * inverse);
            tube.normals.push(
                frame
                    .place(normal, along)
                    .try_normalize()
                    .unwrap_or(frame.up)
                    .to_array(),
            );
            if let Some(tangent) = primitive.tangents.get(i) {
                let turned = frame
                    .place(Vec3::new(tangent[0], tangent[1], tangent[2]) * size, along)
                    .try_normalize()
                    .unwrap_or(frame.side);
                tube.tangents
                    .push([turned.x, turned.y, turned.z, tangent[3]]);
            }
            tube.uvs
                .push(primitive.uvs.get(i).copied().unwrap_or_default());
        }
        tube.indices
            .extend(primitive.indices.iter().map(|&index| first + index));
    }
    if tube.tangents.len() != tube.positions.len() {
        tube.tangents.clear();
    }
    tube
}

/// Where along a curve, and which way it faces there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) at: Vec3,
    /// Along the curve.
    pub(crate) along: Vec3,
    /// Across it, turned as little as it can be from one point to the next.
    pub(crate) side: Vec3,
    /// `along × side`.
    pub(crate) up: Vec3,
}

impl Frame {
    /// The same frame turned `angle` radians about `along`.
    fn turned(self, angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        let side = self.side * cos + self.up * sin;
        Self {
            side,
            up: self.along.cross(side),
            ..self
        }
    }

    /// The rotation taking the model's axis `along` onto the curve and its
    /// next two (in x, y, z order, wrapping) onto `side` and `up`, which
    /// keeps the model right-handed.
    fn basis(self, along: usize) -> Mat3 {
        let mut columns = [Vec3::ZERO; 3];
        columns[along] = self.along;
        columns[(along + 1) % 3] = self.side;
        columns[(along + 2) % 3] = self.up;
        Mat3::from_cols(columns[0], columns[1], columns[2])
    }

    /// `v`, in the model's axes, turned into the world by [`Frame::basis`].
    fn place(self, v: Vec3, along: usize) -> Vec3 {
        self.basis(along) * v
    }
}

/// A curve measured along its length, with a frame at each point.
pub(crate) struct Path {
    points: Vec<Vec3>,
    /// How far along each point is.
    lengths: Vec<f32>,
    sides: Vec<Vec3>,
}

impl Path {
    pub(crate) fn new(curve: &[Vec3]) -> Self {
        let points = if curve.len() >= 2 {
            curve.to_vec()
        } else {
            let at = curve.first().copied().unwrap_or_default();
            vec![at, at - Vec3::Y * FLAT]
        };
        let mut lengths = Vec::with_capacity(points.len());
        let mut sides = Vec::with_capacity(points.len());
        let mut travelled = 0.0;
        let mut side = along_at(&points, 0).any_orthonormal_vector();
        for i in 0..points.len() {
            if i > 0 {
                travelled += (points[i] - points[i - 1]).length();
            }
            lengths.push(travelled);
            let along = along_at(&points, i);
            side = (side - along * side.dot(along))
                .try_normalize()
                .unwrap_or_else(|| along.any_orthonormal_vector());
            sides.push(side);
        }
        Self {
            points,
            lengths,
            sides,
        }
    }

    /// How long the curve is.
    pub(crate) fn length(&self) -> f32 {
        self.lengths.last().copied().unwrap_or(0.0)
    }

    /// The frame `distance` along the curve (clamped to its ends).
    pub(crate) fn at(&self, distance: f32) -> Frame {
        let distance = distance.clamp(0.0, self.length());
        let next = self
            .lengths
            .partition_point(|&length| length < distance)
            .clamp(1, self.points.len() - 1);
        let i = next - 1;
        let span = self.lengths[next] - self.lengths[i];
        let t = if span > 0.0 {
            (distance - self.lengths[i]) / span
        } else {
            0.0
        };
        let at = self.points[i].lerp(self.points[next], t);
        let along = (self.points[next] - self.points[i])
            .try_normalize()
            .unwrap_or_else(|| along_at(&self.points, i));
        let side = self.sides[i].lerp(self.sides[next], t);
        let side = (side - along * side.dot(along))
            .try_normalize()
            .unwrap_or_else(|| along.any_orthonormal_vector());
        Frame {
            at,
            along,
            side,
            up: along.cross(side),
        }
    }
}

/// Which way the curve goes at point `i`.
fn along_at(points: &[Vec3], i: usize) -> Vec3 {
    let last = points.len() - 1;
    let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(last)]);
    (b - a).try_normalize().unwrap_or(Vec3::NEG_Y)
}
