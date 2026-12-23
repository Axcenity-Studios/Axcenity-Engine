//! Vertex Paint: color, roughness and metalness kept on each vertex of a
//! sculpt, painted with the sculpt brushes (and their stamps), so a dense
//! sculpt can be painted without uvs.
//!
//! A [`VertexPaint`] holds five values per vertex of the object's own
//! mesh: red, green and blue (sRGB, 0 to 1, as painted maps hold them),
//! roughness and metalness, over a `base` (the material's own values, what
//! erasing goes back to). It's kept in the sidecar folder as a small
//! binary file ([`VertexPaint::to_bytes`]), since a `.glb` doesn't draw
//! vertex colors on a MeshPart. **To Texture** puts it onto the object's
//! texture paint as a layer of each painted map ([`VertexPaint::layer`]),
//! and Bake reads a reference's vertex paint as its base color.
//!
//! [`Sculpt`](crate::sculpt::Sculpt) paints it ([`VertexBrush`]); the
//! Model Studio draws it on each chunk through a texture with a cell per
//! triangle ([`Sculpt::painted_chunk`](crate::sculpt::Sculpt::painted_chunk)).

use std::collections::BTreeSet;
use std::sync::Arc;

use axcenity_assets::ModelMaterial;

use crate::half_edge::EditMesh;
use crate::model_doc::ModelDoc;
use crate::paint::texels::surface_weights;
use crate::paint::{Layer, MapKind, PaintSet, TexelMap, to_srgb};
use crate::reference::{Reference, SurfacePoint};

/// Red, green, blue (sRGB), roughness, metalness: each 0 to 1.
pub type VertexValue = [f32; 5];

/// The file's first bytes, then a version.
const MAGIC: &[u8; 4] = b"AXVP";
const VERSION: u32 = 1;

/// The channels a stroke can paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VertexChannel {
    Color,
    Roughness,
    Metalness,
}

impl VertexChannel {
    pub const ALL: [VertexChannel; 3] = [
        VertexChannel::Color,
        VertexChannel::Roughness,
        VertexChannel::Metalness,
    ];

    /// Which of a [`VertexValue`]'s numbers it is.
    pub fn values(self) -> std::ops::Range<usize> {
        match self {
            VertexChannel::Color => 0..3,
            VertexChannel::Roughness => 3..4,
            VertexChannel::Metalness => 4..5,
        }
    }

    fn bit(self) -> u8 {
        match self {
            VertexChannel::Color => 1,
            VertexChannel::Roughness => 2,
            VertexChannel::Metalness => 4,
        }
    }
}

/// An object's vertex paint.
#[derive(Clone, Debug, PartialEq)]
pub struct VertexPaint {
    /// One per vertex of the object's own mesh.
    pub values: Vec<VertexValue>,
    /// What's under the paint: erasing goes back to it.
    pub base: VertexValue,
    /// The channels painted so far (bits of [`VertexChannel`]).
    painted: u8,
}

impl VertexPaint {
    /// `count` vertices of `base`, nothing painted yet.
    pub fn new(count: usize, base: VertexValue) -> VertexPaint {
        VertexPaint {
            values: vec![base; count],
            base,
            painted: 0,
        }
    }

    /// `count` vertices of `material`'s own color, roughness and
    /// metalness.
    pub fn of_material(count: usize, material: &ModelMaterial) -> VertexPaint {
        let [r, g, b, _] = material.base_color;
        let srgb = |v: f32| to_srgb(v) as f32 / 255.0;
        VertexPaint::new(
            count,
            [
                srgb(r),
                srgb(g),
                srgb(b),
                material.roughness.clamp(0.0, 1.0),
                material.metalness.clamp(0.0, 1.0),
            ],
        )
    }

    /// The same base and painted channels with other `values` (another
    /// mesh's, or another detail level's).
    pub fn with_values(&self, values: Vec<VertexValue>) -> VertexPaint {
        VertexPaint {
            values,
            base: self.base,
            painted: self.painted,
        }
    }

    /// True if it has a value for each of `mesh`'s vertices.
    pub fn fits(&self, mesh: &EditMesh) -> bool {
        self.values.len() == mesh.vertex_count()
    }

    /// True if a stroke has painted `channel`.
    pub fn has(&self, channel: VertexChannel) -> bool {
        self.painted & channel.bit() != 0
    }

    /// Notes that `channel` was painted.
    pub fn mark(&mut self, channel: VertexChannel) {
        self.painted |= channel.bit();
    }

    /// Every vertex `value`'s `channel`.
    pub fn fill(&mut self, channel: VertexChannel, value: VertexValue) {
        for v in &mut self.values {
            for k in channel.values() {
                v[k] = value[k];
            }
        }
        self.mark(channel);
    }

    /// Vertex `v`'s color as sRGB bytes, opaque.
    pub fn color_bytes(&self, v: usize) -> [u8; 4] {
        let value = self.values.get(v).copied().unwrap_or(self.base);
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        [byte(value[0]), byte(value[1]), byte(value[2]), 255]
    }

    /// Kept as bytes: the magic, version, count, the painted channels,
    /// the base, then each vertex's five values as bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut bytes = Vec::with_capacity(16 + self.values.len() * 5);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&(self.values.len() as u32).to_le_bytes());
        bytes.push(self.painted);
        bytes.extend(self.base.iter().map(|&x| byte(x)));
        for value in &self.values {
            bytes.extend(value.iter().map(|&x| byte(x)));
        }
        bytes
    }

    /// What [`VertexPaint::to_bytes`] wrote, if it reads.
    pub fn from_bytes(bytes: &[u8]) -> Option<VertexPaint> {
        if bytes.get(..4)? != MAGIC {
            return None;
        }
        let version = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
        if version > VERSION {
            return None;
        }
        let count = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?) as usize;
        let painted = *bytes.get(12)?;
        let value = |at: usize| -> Option<VertexValue> {
            let raw = bytes.get(at..at + 5)?;
            Some(std::array::from_fn(|k| raw[k] as f32 / 255.0))
        };
        let base = value(13)?;
        let values = (0..count)
            .map(|k| value(18 + k * 5))
            .collect::<Option<Vec<_>>>()?;
        Some(VertexPaint {
            values,
            base,
            painted,
        })
    }

    /// The paint at a point of `reference`'s surface (`reference` made
    /// from the mesh this paint is on): its triangle's corners' values
    /// blended.
    pub fn at(&self, reference: &Reference, point: &SurfacePoint) -> VertexValue {
        let corners = reference.triangle(point.triangle);
        let mut value = [0.0; 5];
        for (c, &vertex) in corners.iter().enumerate() {
            let corner = self
                .values
                .get(vertex as usize)
                .copied()
                .unwrap_or(self.base);
            for k in 0..5 {
                value[k] += corner[k] * point.weights[c];
            }
        }
        value
    }

    /// This paint (on `from`) carried onto `to`, a new mesh of the same
    /// surface (Voxel Remesh, Subdivide): each of `to`'s vertices takes
    /// the paint at the nearest point of `from`. None if it doesn't fit
    /// `from`.
    pub fn carried(&self, from: &EditMesh, to: &EditMesh) -> Option<VertexPaint> {
        if !self.fits(from) {
            return None;
        }
        let reference = Reference::new(from);
        let values = to
            .positions()
            .iter()
            .map(|&p| {
                reference
                    .nearest(p)
                    .map_or(self.base, |point| self.at(&reference, &point))
            })
            .collect();
        Some(VertexPaint {
            values,
            base: self.base,
            painted: self.painted,
        })
    }

    /// `channel` of this paint on `mesh`'s faces of `slot`, as a layer's
    /// pixels for a map `size` across (red, green, blue, coverage): each
    /// texel the slot covers gets its triangle's corners' values blended
    /// (the gutter round each island too), the rest nothing. A grey
    /// channel's value is in red, green and blue alike. None if the paint
    /// doesn't fit the mesh.
    pub fn layer(
        &self,
        mesh: &EditMesh,
        slot: u32,
        size: u32,
        channel: VertexChannel,
    ) -> Option<Vec<u8>> {
        if !self.fits(mesh) {
            return None;
        }
        let texels = TexelMap::build(mesh, slot, size);
        let mut pixels = vec![0u8; (size as usize).pow(2) * 4];
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        for t in 0..texels.triangle_count() as u32 {
            let (corners, places) = texels.triangle(t);
            let vertices = corners.map(|e| mesh.half_edge(e).vertex as usize);
            for (texel, place, _) in texels.texels_of(t) {
                let weights = surface_weights(places, place)
                    .map(|w| {
                        // A gutter texel lies past the edge: its nearest
                        // point inside.
                        let w = w.map(|x| x.max(0.0));
                        let total = (w[0] + w[1] + w[2]).max(1e-6);
                        w.map(|x| x / total)
                    })
                    .unwrap_or([1.0 / 3.0; 3]);
                let blend = |k: usize| -> f32 {
                    (0..3)
                        .map(|c| self.values[vertices[c]][k] * weights[c])
                        .sum()
                };
                let rgb = match channel {
                    VertexChannel::Color => [blend(0), blend(1), blend(2)],
                    VertexChannel::Roughness => [blend(3); 3],
                    VertexChannel::Metalness => [blend(4); 3],
                };
                let at = texel as usize * 4;
                if let Some(px) = pixels.get_mut(at..at + 4) {
                    px.copy_from_slice(&[byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), 255]);
                }
            }
        }
        Some(pixels)
    }
}

/// What a sculpt stroke changes: the shape, and which vertex paint
/// channels with what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VertexBrush {
    /// The brush moves the surface (off: it only paints).
    pub shape: bool,
    pub color: Option<[f32; 3]>,
    pub roughness: Option<f32>,
    pub metalness: Option<f32>,
}

impl Default for VertexBrush {
    fn default() -> Self {
        Self {
            shape: true,
            color: None,
            roughness: None,
            metalness: None,
        }
    }
}

impl VertexBrush {
    /// True if it paints any channel.
    pub fn paints(&self) -> bool {
        self.color.is_some() || self.roughness.is_some() || self.metalness.is_some()
    }

    /// The channels it paints.
    pub fn channels(&self) -> Vec<VertexChannel> {
        let mut channels = Vec::new();
        if self.color.is_some() {
            channels.push(VertexChannel::Color);
        }
        if self.roughness.is_some() {
            channels.push(VertexChannel::Roughness);
        }
        if self.metalness.is_some() {
            channels.push(VertexChannel::Metalness);
        }
        channels
    }

    /// `value` with this brush's channels taken toward its values by
    /// `amount` (0 to 1), or toward `base`'s with `erase`.
    pub fn mix(
        &self,
        value: VertexValue,
        base: VertexValue,
        amount: f32,
        erase: bool,
    ) -> VertexValue {
        let mut out = value;
        let amount = amount.clamp(0.0, 1.0);
        let toward = |out: &mut VertexValue, k: usize, target: f32| {
            out[k] = out[k] * (1.0 - amount) + target * amount;
        };
        if let Some(color) = self.color {
            for k in 0..3 {
                toward(&mut out, k, if erase { base[k] } else { color[k] });
            }
        }
        if let Some(roughness) = self.roughness {
            toward(&mut out, 3, if erase { base[3] } else { roughness });
        }
        if let Some(metalness) = self.metalness {
            toward(&mut out, 4, if erase { base[4] } else { metalness });
        }
        out
    }
}

impl ModelDoc {
    /// Object `index`'s Vertex Paint put onto its texture paint, for a
    /// game to draw: each channel it's painted becomes a "Vertex Paint"
    /// layer on top of that map, in each material slot its faces use
    /// (painted at `size` where a slot isn't painted yet). Returns how
    /// many layers it added, or why it couldn't.
    pub fn vertex_paint_to_texture(&mut self, index: usize, size: u32) -> Result<usize, String> {
        let object = self
            .objects
            .get_mut(index)
            .ok_or_else(|| "Pick an object".to_owned())?;
        let (Some(mesh), Some(paint)) = (&object.mesh, object.vertex_paint.clone()) else {
            return Err("It has no Vertex Paint".to_owned());
        };
        if !paint.fits(mesh) {
            return Err("Its Vertex Paint no longer fits its mesh".to_owned());
        }
        if !object.uvs || !has_uvs(mesh) {
            return Err("It has no uvs to paint onto: unwrap it (U) first".to_owned());
        }
        let channels: Vec<(VertexChannel, MapKind)> = [
            (VertexChannel::Color, MapKind::BaseColor),
            (VertexChannel::Roughness, MapKind::Roughness),
            (VertexChannel::Metalness, MapKind::Metalness),
        ]
        .into_iter()
        .filter(|(channel, _)| paint.has(*channel))
        .collect();
        if channels.is_empty() {
            return Err("Nothing is painted yet".to_owned());
        }
        if object.materials.is_empty() {
            object.materials.push(ModelMaterial::default());
        }
        let slots: BTreeSet<u32> = (0..mesh.face_count() as u32)
            .map(|face| {
                mesh.face(face)
                    .material
                    .min(object.materials.len() as u32 - 1)
            })
            .collect();
        let mut added = 0;
        for slot in slots {
            let set_at = match object.paint.iter().position(|set| set.slot == slot) {
                Some(at) => at,
                None => {
                    let material = &object.materials[slot as usize];
                    object.paint.push(PaintSet::new(slot, size, material));
                    object.paint.len() - 1
                }
            };
            let set_size = object.paint[set_at].size;
            for &(channel, kind) in &channels {
                let Some(pixels) = paint.layer(mesh, slot, set_size, channel) else {
                    continue;
                };
                let material = object.materials[slot as usize].clone();
                let set = &mut object.paint[set_at];
                let map = set.ensure_map(kind, &material);
                let at = map.layers.len();
                map.layers.push(Layer {
                    pixels: Arc::new(pixels),
                    ..Layer::new("Vertex Paint", 1)
                });
                map.active = at;
                map.refresh_all();
                added += 1;
            }
            let set = &object.paint[set_at];
            set.apply_to(&mut object.materials[slot as usize]);
        }
        Ok(added)
    }
}

/// True if some face of `mesh` covers part of its uvs (Voxel Remesh
/// leaves every uv at one place).
fn has_uvs(mesh: &EditMesh) -> bool {
    (0..mesh.face_count() as u32).any(|face| {
        mesh.triangles(face).into_iter().any(|corners| {
            let [a, b, c] = corners.map(|e| mesh.half_edge(e).uv);
            (b - a).perp_dot(c - a).abs() > 1e-9
        })
    })
}
