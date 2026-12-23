//! Vertex Paint on a sculpt: the brushes painting color, roughness and
//! metalness onto the vertices ([`VertexBrush`]), and each chunk made
//! ready to draw with its paint ([`Sculpt::painted_chunk`]).
//!
//! The renderer draws no colors per vertex on a mesh, so a painted chunk
//! is drawn with a small texture of its own: each triangle gets its own
//! corners and a cell of 2×2 texels, its three corners' values at three
//! texel centers and the fourth texel set so the GPU's bilinear filter
//! gives exactly the blend across the triangle that vertex colors would.

use super::{CHUNK_TRIANGLES, Chunk, Sculpt, SculptDab, SculptTool};
use crate::paint::BrushFalloff;
use crate::vertex_paint::{VertexBrush, VertexPaint, VertexValue};

/// A chunk's triangles with their own corners, and its paint as two
/// textures `size` across: what the Studio draws while painting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PaintedChunk {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Its shown triangles not masked and masked, as indices into the
    /// corners above.
    pub clay: Vec<u32>,
    pub masked: Vec<u32>,
    pub size: u32,
    /// sRGB color, opaque.
    pub color: Vec<u8>,
    /// Roughness in red, metalness in green.
    pub surface: Vec<u8>,
}

impl Sculpt {
    /// The vertex paint the brushes paint from now on (none: the object
    /// has none; ignored if it doesn't fit the vertices).
    pub fn set_vertex_paint(&mut self, paint: Option<VertexPaint>) {
        let fits = paint
            .as_ref()
            .is_none_or(|paint| paint.values.len() == self.positions.len());
        if fits && self.paint != paint {
            self.paint = paint;
            self.dirty.fill(true);
        }
    }

    pub fn vertex_paint(&self) -> Option<&VertexPaint> {
        self.paint.as_ref()
    }

    /// What each dab changes from now on: the shape, and the paint (if
    /// there's vertex paint to paint).
    pub fn set_vertex_brush(&mut self, brush: &VertexBrush) {
        self.vertex_brush = *brush;
    }

    /// True if a dab or fill painted since the last call.
    pub fn take_painted(&mut self) -> bool {
        std::mem::take(&mut self.painted)
    }

    /// Paints every vertex with the vertex brush's channels, as far as
    /// the mask lets it (a masked vertex keeps its paint). False if
    /// that changed nothing.
    pub fn fill_vertex_paint(&mut self) -> bool {
        let brush = self.vertex_brush;
        let Some(paint) = &mut self.paint else {
            return false;
        };
        if !brush.paints() {
            return false;
        }
        let base = paint.base;
        let mut changed = false;
        for (v, value) in paint.values.iter_mut().enumerate() {
            let next = brush.mix(*value, base, 1.0 - self.mask[v], false);
            changed |= next != *value;
            *value = next;
        }
        if !changed {
            return false;
        }
        for channel in brush.channels() {
            paint.mark(channel);
        }
        self.painted = true;
        self.dirty.fill(true);
        true
    }

    /// True if `tool`'s dabs paint now: there's paint, the brush paints,
    /// and the tool isn't one that drags or masks.
    pub(super) fn paints_with(&self, tool: SculptTool) -> bool {
        self.paint.is_some()
            && self.vertex_brush.paints()
            && !tool.drags()
            && tool != SculptTool::Mask
            && tool != SculptTool::Restore
    }

    /// True if `tool`'s dabs move the surface now.
    pub fn shapes_with(&self, tool: SculptTool) -> bool {
        self.vertex_brush.shape
            || tool.drags()
            || tool == SculptTool::Restore
            || self.paint.is_none()
    }

    /// One dab's paint, for each mirrored copy: toward the brush's values
    /// by the falloff, strength, stamp and what the mask leaves free.
    /// With the shape off, Ctrl takes the paint back toward the base and
    /// Smooth blurs it; with the shape on, Smooth leaves the paint be.
    /// True if it painted anything.
    pub(super) fn paint_vertices(
        &mut self,
        tool: SculptTool,
        falloff: BrushFalloff,
        copies: &[(SculptDab, [bool; 3])],
    ) -> bool {
        let brush = self.vertex_brush;
        if tool == SculptTool::Smooth && brush.shape {
            return false;
        }
        let mut changes: Vec<(u32, VertexValue)> = Vec::new();
        for (dab, _) in copies {
            let radius = dab.radius.max(1e-6);
            let center = dab.center;
            for (v, t) in self.gather(center, radius, |p| p.distance(center) / radius) {
                let shape = if tool.takes_stamp() {
                    self.stamp
                        .on_surface(
                            self.positions[v as usize] - center,
                            dab.normal,
                            dab.up,
                            radius,
                        )
                        .max(0.0)
                } else {
                    1.0
                };
                let amount =
                    falloff.weight(t) * dab.strength * shape * (1.0 - self.mask[v as usize]);
                // The projector's color, by its alpha, in place of the
                // brush's (Smooth and Ctrl keep their own way).
                let (color, amount) = match self.projected_color(self.positions[v as usize]) {
                    Some((color, alpha)) if tool != SculptTool::Smooth => (color, amount * alpha),
                    _ => ([-1.0; 3], amount),
                };
                if amount > 0.0 {
                    changes.push((v, [amount, color[0], color[1], color[2], 0.0]));
                }
            }
        }
        let Some(paint) = &self.paint else {
            return false;
        };
        // Copies over the same vertex: the strongest.
        changes.sort_by(|a, b| a.0.cmp(&b.0).then(b.1[0].total_cmp(&a.1[0])));
        changes.dedup_by_key(|change| change.0);
        let base = paint.base;
        let erase = dab_erases(copies) && !brush.shape;
        let values: Vec<(u32, VertexValue)> = changes
            .iter()
            .map(|&(v, [amount, r, g, b, _])| {
                let value = paint.values[v as usize];
                // A projected color (none is below 0) in place of the brush's.
                let brush = match brush.color {
                    Some(_) if r >= 0.0 => VertexBrush {
                        color: Some([r, g, b]),
                        ..brush
                    },
                    _ => brush,
                };
                let next = if tool == SculptTool::Smooth {
                    let around = self.neighbors.of(v);
                    if around.is_empty() {
                        value
                    } else {
                        let mut mean = [0.0; 5];
                        for &n in around {
                            for (k, m) in mean.iter_mut().enumerate() {
                                *m += paint.values[n as usize][k];
                            }
                        }
                        let mean = mean.map(|m| m / around.len() as f32);
                        let mut smoothed = value;
                        for channel in brush.channels() {
                            for k in channel.values() {
                                smoothed[k] += (mean[k] - value[k]) * amount;
                            }
                        }
                        smoothed
                    }
                } else {
                    brush.mix(value, base, amount, erase)
                };
                (v, next)
            })
            .collect();
        let Some(paint) = &mut self.paint else {
            return false;
        };
        let mut changed = Vec::with_capacity(values.len());
        for (v, next) in values {
            if paint.values[v as usize] != next {
                paint.values[v as usize] = next;
                changed.push(v);
            }
        }
        if changed.is_empty() {
            return false;
        }
        for channel in brush.channels() {
            paint.mark(channel);
        }
        self.painted = true;
        for &v in &changed {
            for &t in self.vertex_triangles.of(v) {
                self.dirty[self.chunk_of[t as usize] as usize] = true;
            }
        }
        true
    }

    /// Chunk `chunk` to draw with its paint, or None without paint.
    pub fn painted_chunk(&self, chunk: usize) -> Option<PaintedChunk> {
        if self.show_regions {
            return Some(self.region_chunk(chunk));
        }
        let paint = self.paint.as_ref()?;
        let Chunk {
            vertices,
            clay,
            masked,
            ..
        } = &self.chunks[chunk];
        let count = (clay.len() + masked.len()) / 3;
        let across = (count.max(1) as f32).sqrt().ceil() as usize;
        let size = (across * 2) as u32;
        let texels = (size as usize).pow(2);
        let mut out = PaintedChunk {
            positions: Vec::with_capacity(count * 3),
            normals: Vec::with_capacity(count * 3),
            uvs: Vec::with_capacity(count * 3),
            size,
            color: vec![0; texels * 4],
            surface: vec![0; texels * 4],
            ..PaintedChunk::default()
        };
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let scale = 1.0 / size as f32;
        for (cell, corners) in clay
            .chunks_exact(3)
            .chain(masked.chunks_exact(3))
            .enumerate()
        {
            let (x, y) = ((cell % across) * 2, (cell / across) * 2);
            let corners = [0, 1, 2].map(|k| vertices[corners[k] as usize]);
            // The fourth texel continues the blend past the triangle, so
            // filtering gives a plane across it. It's clamped to 0 to 1,
            // which bends the blend, so the corner in the cell's first
            // texel is the one that needs it least (a value between the
            // other two keeps the fourth between them too).
            let first = (0..3)
                .min_by(|&a, &b| {
                    overshoot(paint, corners, a).total_cmp(&overshoot(paint, corners, b))
                })
                .unwrap_or(0);
            let place = |k: usize| (k + 3 - first) % 3;
            let mut values = [[0.0; 5]; 3];
            for k in 0..3 {
                values[place(k)] = paint.values[corners[k] as usize];
            }
            let fourth: VertexValue =
                std::array::from_fn(|k| values[1][k] + values[2][k] - values[0][k]);
            for (texel, value) in [(0, 0), (1, 0), (0, 1), (1, 1)]
                .into_iter()
                .zip([values[0], values[1], values[2], fourth])
            {
                let at = ((y + texel.1) * size as usize + x + texel.0) * 4;
                out.color[at..at + 4].copy_from_slice(&[
                    byte(value[0]),
                    byte(value[1]),
                    byte(value[2]),
                    255,
                ]);
                out.surface[at..at + 4].copy_from_slice(&[byte(value[3]), byte(value[4]), 0, 255]);
            }
            for (k, &v) in corners.iter().enumerate() {
                let (dx, dy) = [(0.5, 0.5), (1.5, 0.5), (0.5, 1.5)][place(k)];
                out.positions.push(self.positions[v as usize].to_array());
                out.normals.push(self.normals[v as usize].to_array());
                out.uvs
                    .push([(x as f32 + dx) * scale, (y as f32 + dy) * scale]);
            }
        }
        let shown = clay.len() as u32;
        out.clay = (0..shown).collect();
        out.masked = (shown..(clay.len() + masked.len()) as u32).collect();
        debug_assert!(count <= CHUNK_TRIANGLES);
        Some(out)
    }
}

/// True if the dab is the brush's other way (Ctrl).
fn dab_erases(copies: &[(SculptDab, [bool; 3])]) -> bool {
    copies.first().is_some_and(|(dab, _)| dab.invert)
}

/// How far past 0 to 1 a cell's fourth texel would go with corner `first`
/// of `corners` in its first texel.
fn overshoot(paint: &VertexPaint, corners: [u32; 3], first: usize) -> f32 {
    let value = |k: usize| paint.values[corners[(first + k) % 3] as usize];
    (0..5)
        .map(|k| {
            let fourth = value(1)[k] + value(2)[k] - value(0)[k];
            (fourth - fourth.clamp(0.0, 1.0)).abs()
        })
        .sum()
}
