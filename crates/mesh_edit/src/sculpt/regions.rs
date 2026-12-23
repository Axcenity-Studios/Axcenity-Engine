//! Regions and areas: parts of a sculpt picked out to hide, show alone or
//! mask, and masks made from the shape.
//!
//! A region is a number on each face of the object (0 unless it was given
//! another), kept per face on the object and per triangle here. Masked
//! faces make a new region, or each material slot one; a region can be
//! hidden, shown alone or masked. An area is a part of the view (a box or
//! a lasso the Studio draws): the vertices inside are masked or unmasked,
//! the triangles inside hidden or shown alone. The mask grows or shrinks
//! by one ring of neighbours, and **Mask Cavities** masks the creases and
//! hollows (where a vertex's neighbours stand above it).

use glam::Vec3;

use super::paint::PaintedChunk;
use super::{CHUNK_TRIANGLES, Chunk, MASKED, Sculpt};
use crate::half_edge::EditMesh;

impl Sculpt {
    /// Each triangle's region (from [`triangle_regions`]); ignored if the
    /// count is wrong.
    pub fn set_regions(&mut self, regions: &[u32]) {
        if regions.len() == self.triangles.len() && regions != self.regions.as_slice() {
            self.regions.copy_from_slice(regions);
            if self.show_regions {
                self.dirty.fill(true);
            }
        }
    }

    /// Each triangle's region.
    pub fn regions(&self) -> &[u32] {
        &self.regions
    }

    /// Whether [`Sculpt::painted_chunk`] draws each region in a color of
    /// its own.
    pub fn set_show_regions(&mut self, show: bool) {
        if self.show_regions != show {
            self.show_regions = show;
            self.dirty.fill(true);
        }
    }

    pub fn shows_regions(&self) -> bool {
        self.show_regions
    }

    /// Hides `region`'s triangles. False if none was shown.
    pub fn hide_region(&mut self, region: u32) -> bool {
        self.hide_triangles(|sculpt, t| sculpt.regions[t] == region)
    }

    /// Hides every shown triangle of another region. False if none was.
    pub fn isolate_region(&mut self, region: u32) -> bool {
        self.hide_triangles(|sculpt, t| sculpt.regions[t] != region)
    }

    /// Sets the mask of every vertex of `region`'s shown triangles to
    /// `value`. False if it changed nothing.
    pub fn mask_region(&mut self, region: u32, value: f32) -> bool {
        let mut changed = false;
        for t in 0..self.triangles.len() {
            if self.hidden[t] || self.regions[t] != region {
                continue;
            }
            for v in self.triangles[t] {
                changed |= self.mask[v as usize] != value;
                self.mask[v as usize] = value;
            }
        }
        if changed {
            self.reindex_all();
        }
        changed
    }

    /// The regions with the shown masked triangles (each drawn masked:
    /// its corners' mask at least half on average) in a new one, numbered
    /// one past the highest, and that number. `None` if none is masked.
    pub fn region_from_mask(&self) -> Option<(Vec<u32>, u32)> {
        let next = self.regions.iter().max().map_or(0, |&r| r + 1);
        let mut regions = self.regions.clone();
        let mut any = false;
        for (t, region) in regions.iter_mut().enumerate() {
            let mask: f32 = self.triangles[t]
                .iter()
                .map(|&v| self.mask[v as usize])
                .sum::<f32>()
                / 3.0;
            if !self.hidden[t] && mask >= MASKED {
                *region = next;
                any = true;
            }
        }
        any.then_some((regions, next))
    }

    /// Masks each vertex as much as its most masked neighbour.
    pub fn grow_mask(&mut self) -> bool {
        self.spread_mask(f32::max)
    }

    /// Masks each vertex as little as its least masked neighbour.
    pub fn shrink_mask(&mut self) -> bool {
        self.spread_mask(f32::min)
    }

    fn spread_mask(&mut self, pick: fn(f32, f32) -> f32) -> bool {
        let spread: Vec<f32> = (0..self.positions.len() as u32)
            .map(|v| {
                self.neighbors
                    .of(v)
                    .iter()
                    .fold(self.mask[v as usize], |m, &u| {
                        pick(m, self.mask[u as usize])
                    })
            })
            .collect();
        let changed = spread != self.mask;
        if changed {
            self.mask = spread;
            self.reindex_all();
        }
        changed
    }

    /// Masks the creases and hollows: a vertex whose neighbours' middle
    /// stands above it (along its normal) is masked by how far, the
    /// deepest tenth fully. Adds to the mask there is. False if nothing is
    /// hollow.
    pub fn mask_cavities(&mut self) -> bool {
        let depth: Vec<f32> = (0..self.positions.len() as u32)
            .map(|v| {
                let around = self.neighbors.of(v);
                if around.is_empty() {
                    return 0.0;
                }
                let p = self.positions[v as usize];
                let (sum, reach) = around.iter().fold((Vec3::ZERO, 0.0), |(sum, reach), &u| {
                    let q = self.positions[u as usize];
                    (sum + q, reach + q.distance(p))
                });
                let n = around.len() as f32;
                let mean = sum / n;
                let reach = (reach / n).max(1e-9);
                (mean - p).dot(self.normals[v as usize]) / reach
            })
            .collect();
        let mut hollow: Vec<f32> = depth.iter().copied().filter(|&d| d > 1e-4).collect();
        if hollow.is_empty() {
            return false;
        }
        hollow.sort_by(f32::total_cmp);
        let deep = hollow[(hollow.len() * 9 / 10).min(hollow.len() - 1)].max(1e-6);
        let mut changed = false;
        for (v, d) in depth.into_iter().enumerate() {
            let value = (d / deep).clamp(0.0, 1.0);
            if value > self.mask[v] {
                self.mask[v] = value;
                changed = true;
            }
        }
        if changed {
            self.reindex_all();
        }
        changed
    }

    /// Sets the mask of each vertex of a shown triangle that `inside`
    /// takes to `value`. False if it changed nothing.
    pub fn mask_where(&mut self, inside: impl Fn(Vec3) -> bool, value: f32) -> bool {
        let mut shown = vec![false; self.positions.len()];
        for (t, corners) in self.triangles.iter().enumerate() {
            if !self.hidden[t] {
                for &v in corners {
                    shown[v as usize] = true;
                }
            }
        }
        let mut changed = false;
        for ((&shown, mask), &p) in shown.iter().zip(&mut self.mask).zip(&self.positions) {
            if shown && *mask != value && inside(p) {
                *mask = value;
                changed = true;
            }
        }
        if changed {
            self.reindex_all();
        }
        changed
    }

    /// Hides the shown triangles whose middle `inside` takes, or (with
    /// `keep_inside`) those whose middle it doesn't. False if none was.
    pub fn hide_where(&mut self, inside: impl Fn(Vec3) -> bool, keep_inside: bool) -> bool {
        self.hide_triangles(|sculpt, t| {
            let middle = sculpt.triangles[t]
                .iter()
                .map(|&v| sculpt.positions[v as usize])
                .sum::<Vec3>()
                / 3.0;
            inside(middle) != keep_inside
        })
    }

    /// Hides each shown triangle `hide` picks. False if none was.
    fn hide_triangles(&mut self, hide: impl Fn(&Sculpt, usize) -> bool) -> bool {
        let picked: Vec<usize> = (0..self.triangles.len())
            .filter(|&t| !self.hidden[t] && hide(self, t))
            .collect();
        for &t in &picked {
            self.hidden[t] = true;
        }
        if !picked.is_empty() {
            self.reindex_all();
        }
        !picked.is_empty()
    }

    /// Chunk `chunk` drawn with each triangle in its region's color, like
    /// [`Sculpt::painted_chunk`] (one flat cell per triangle).
    pub(super) fn region_chunk(&self, chunk: usize) -> PaintedChunk {
        let Chunk {
            vertices,
            clay,
            masked,
            shown,
            ..
        } = &self.chunks[chunk];
        let count = shown.len();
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
        let scale = 1.0 / size as f32;
        for (cell, (corners, &t)) in clay
            .chunks_exact(3)
            .chain(masked.chunks_exact(3))
            .zip(shown)
            .enumerate()
        {
            let (x, y) = ((cell % across) * 2, (cell / across) * 2);
            let [r, g, b] = region_color(self.regions[t as usize]);
            for texel in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = ((y + texel.1) * size as usize + x + texel.0) * 4;
                out.color[at..at + 4].copy_from_slice(&[r, g, b, 255]);
                // Rough, not metal.
                out.surface[at..at + 4].copy_from_slice(&[230, 0, 0, 255]);
            }
            for (k, &corner) in corners.iter().enumerate() {
                let v = vertices[corner as usize] as usize;
                let (dx, dy) = [(0.5, 0.5), (1.5, 0.5), (0.5, 1.5)][k];
                out.positions.push(self.positions[v].to_array());
                out.normals.push(self.normals[v].to_array());
                out.uvs
                    .push([(x as f32 + dx) * scale, (y as f32 + dy) * scale]);
            }
        }
        let first_masked = clay.len() as u32;
        out.clay = (0..first_masked).collect();
        out.masked = (first_masked..(clay.len() + masked.len()) as u32).collect();
        debug_assert!(count <= CHUNK_TRIANGLES);
        out
    }
}

/// The color region `region` is drawn in: hues a golden turn apart, soft
/// enough that the clay's shading still reads.
pub fn region_color(region: u32) -> [u8; 3] {
    let hue = (region as f32 * 0.618_034 + 0.08).fract() * 6.0;
    let (saturation, value) = (0.45, 0.85);
    let chroma = value * saturation;
    let x = chroma * (1.0 - (hue % 2.0 - 1.0).abs());
    let (r, g, b) = match hue as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let low = value - chroma;
    [r, g, b].map(|c| ((c + low) * 255.0).round() as u8)
}

/// Each of `mesh`'s sculpt triangles' region, from each face's (`None`:
/// all 0).
pub fn triangle_regions(mesh: &EditMesh, faces: Option<&[u32]>) -> Vec<u32> {
    (0..mesh.face_count() as u32)
        .flat_map(|face| {
            let region = faces.and_then(|faces| faces.get(face as usize).copied());
            std::iter::repeat_n(region.unwrap_or(0), mesh.triangles(face).len())
        })
        .collect()
}

/// Each face's region, from its first triangle's.
pub fn face_regions(mesh: &EditMesh, triangles: &[u32]) -> Vec<u32> {
    let mut at = 0;
    (0..mesh.face_count() as u32)
        .map(|face| {
            let region = triangles.get(at).copied().unwrap_or(0);
            at += mesh.triangles(face).len();
            region
        })
        .collect()
}

/// One region per material slot: each face's slot.
pub fn regions_by_material(mesh: &EditMesh) -> Vec<u32> {
    (0..mesh.face_count() as u32)
        .map(|face| mesh.face(face).material)
        .collect()
}

/// The regions of `base`'s faces (`regions`, per face of detail level
/// `from`) at level `to`: Catmull-Clark puts each face's quads one after
/// another (an n-sided face makes n, a quad four), so a level's faces come
/// in runs, one run per face of `base`. `None` if `regions` doesn't fit
/// level `from`.
pub fn regions_at_level(
    base: &EditMesh,
    regions: &[u32],
    from: usize,
    to: usize,
) -> Option<Vec<u32>> {
    let run = |face: u32, level: usize| match level {
        0 => 1,
        _ => base.face_vertices(face).len() * 4usize.pow(level as u32 - 1),
    };
    let faces = 0..base.face_count() as u32;
    let total: usize = faces.clone().map(|face| run(face, from)).sum();
    if total != regions.len() {
        return None;
    }
    let mut at = 0;
    let mut out = Vec::new();
    for face in faces {
        let region = regions[at];
        at += run(face, from);
        out.extend(std::iter::repeat_n(region, run(face, to)));
    }
    Some(out)
}
