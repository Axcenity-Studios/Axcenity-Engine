//! The far weather field (2026-12-06, Paul: "Snow also loads in drifts when
//! the player is within viewing distance and not realistically").
//!
//! The field round the camera ([`super::SkyGrid`], 64 units a side) is all
//! the shaders knew of roofs, crowns and what stands in the snow, so past
//! it the snow lay as an even sheet: no drift against a wall or a trunk, no
//! bare ground under a porch or thinner snow under a tree. Walking up to a
//! house, its drifts heaped up as the field reached it. The far field keeps
//! the same things for [`FAR_SIZE`] cells of [`FAR_CELL`] units a side (384
//! units) round the camera, anchored to the world in steps of a block, and
//! the shaders read it wherever the near field doesn't reach, blending one
//! into the other over the near field's edge (lighting.wgsl's
//! `weather_far_sample`). Its cells are found a block at a time (each
//! block's rays in one query, so physics looks only at what's near them),
//! the blocks nearest the camera first, and kept while the camera moves;
//! once all are known, one block an update is looked at again.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_render::WeatherFar;
use axcenity_render::glam::Vec3;

use super::{OPEN_SKY_Y, SurfaceMaskKind, Surfaces, cast_columns, field_cells, prints};
use std::collections::BTreeMap;

/// Cells along each side of the far field, and units a cell.
pub(super) const FAR_SIZE: usize = 192;
pub(super) const FAR_CELL: f32 = 2.0;
/// Cells along each side of a block (cast together), and blocks a side.
const BLOCK: usize = 8;
const BLOCKS: usize = FAR_SIZE / BLOCK;
/// The far field moves in whole blocks (units).
const SNAP: i32 = BLOCK as i32 * FAR_CELL as i32;
/// Blocks cast an update while some aren't known yet, and once they all are.
const BLOCKS_FILLING: usize = 8;
const BLOCKS_REFRESHED: usize = 1;
/// How far above and below the camera the far rays start and end (units):
/// further than the near field's, for the hills and roofs further off.
const RAY_HEIGHT: f32 = 256.0;
const RAY_DEPTH: f32 = 192.0;

/// Tells one far field from another for the renderer's uploads.
static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub(super) struct FarGrid {
    /// World X and Z of cell (0, 0)'s corner: a multiple of [`SNAP`].
    origin: [i32; 2],
    roof_y: Vec<f32>,
    canopy: Vec<f32>,
    trunk: Vec<bool>,
    /// Whether each block has been cast at its current place.
    sampled: Vec<bool>,
    /// The next block looked at again once all are known.
    cursor: usize,
    /// Whether anything changed since the cells were last packed.
    changed: bool,
    key: u64,
    version: u64,
    cells: Arc<Vec<[f32; 4]>>,
}

/// The far field's corner for a camera at `camera`: the camera in its
/// middle, snapped to whole blocks.
pub(super) fn far_origin(camera: Vec3) -> [i32; 2] {
    let half = FAR_SIZE as f32 * FAR_CELL / 2.0;
    let snap = |v: f32| ((v - half) / SNAP as f32).floor() as i32 * SNAP;
    [snap(camera.x), snap(camera.z)]
}

impl FarGrid {
    pub(super) fn new(origin: [i32; 2]) -> Self {
        let count = FAR_SIZE * FAR_SIZE;
        Self {
            origin,
            roof_y: vec![OPEN_SKY_Y; count],
            canopy: vec![0.0; count],
            trunk: vec![false; count],
            sampled: vec![false; BLOCKS * BLOCKS],
            cursor: 0,
            changed: true,
            key: NEXT_KEY.fetch_add(1, Ordering::Relaxed),
            version: 0,
            cells: Arc::new(Vec::new()),
        }
    }

    /// Moves the field to `origin`, keeping the cells it still covers.
    pub(super) fn recenter(&mut self, origin: [i32; 2]) {
        if origin == self.origin {
            return;
        }
        let shift = [
            (origin[0] - self.origin[0]) / FAR_CELL as i32,
            (origin[1] - self.origin[1]) / FAR_CELL as i32,
        ];
        let moved = |old: &[f32], empty: f32| -> Vec<f32> {
            let mut next = vec![empty; FAR_SIZE * FAR_SIZE];
            shifted(FAR_SIZE, shift, |new, old_index| next[new] = old[old_index]);
            next
        };
        self.roof_y = moved(&self.roof_y, OPEN_SKY_Y);
        self.canopy = moved(&self.canopy, 0.0);
        let mut trunk = vec![false; FAR_SIZE * FAR_SIZE];
        shifted(FAR_SIZE, shift, |new, old| trunk[new] = self.trunk[old]);
        self.trunk = trunk;
        let block_shift = [shift[0] / BLOCK as i32, shift[1] / BLOCK as i32];
        let mut sampled = vec![false; BLOCKS * BLOCKS];
        shifted(BLOCKS, block_shift, |new, old| {
            sampled[new] = self.sampled[old]
        });
        self.sampled = sampled;
        self.origin = origin;
        self.changed = true;
    }

    /// Casts the next blocks: the unknown ones nearest `camera` first, or,
    /// with all known, the next one in turn.
    pub(super) fn update(
        &mut self,
        surfaces: &mut Surfaces,
        camera: Vec3,
        passers: &[prints::Passer],
    ) {
        let block_units = SNAP as f32;
        let middle = |block: usize| {
            let (bx, bz) = (block % BLOCKS, block / BLOCKS);
            (
                self.origin[0] as f32 + (bx as f32 + 0.5) * block_units,
                self.origin[1] as f32 + (bz as f32 + 0.5) * block_units,
            )
        };
        let mut unknown: Vec<(f32, usize)> = (0..BLOCKS * BLOCKS)
            .filter(|&block| !self.sampled[block])
            .map(|block| {
                let (x, z) = middle(block);
                ((x - camera.x).powi(2) + (z - camera.z).powi(2), block)
            })
            .collect();
        let blocks: Vec<usize> = if unknown.is_empty() {
            (0..BLOCKS_REFRESHED)
                .map(|_| {
                    let block = self.cursor % (BLOCKS * BLOCKS);
                    self.cursor = (self.cursor + 1) % (BLOCKS * BLOCKS);
                    block
                })
                .collect()
        } else {
            unknown.sort_by(|a, b| a.0.total_cmp(&b.0));
            unknown
                .into_iter()
                .take(BLOCKS_FILLING)
                .map(|(_, block)| block)
                .collect()
        };
        let heights = (camera.y + RAY_HEIGHT, camera.y - RAY_DEPTH);
        for block in blocks {
            let (bx, bz) = (block % BLOCKS, block / BLOCKS);
            let cells: Vec<usize> = (0..BLOCK * BLOCK)
                .map(|k| (bz * BLOCK + k / BLOCK) * FAR_SIZE + bx * BLOCK + k % BLOCK)
                .collect();
            let places: Vec<(f32, f32)> = cells
                .iter()
                .map(|&cell| {
                    let (x, z) = (cell % FAR_SIZE, cell / FAR_SIZE);
                    (
                        self.origin[0] as f32 + (x as f32 + 0.5) * FAR_CELL,
                        self.origin[1] as f32 + (z as f32 + 0.5) * FAR_CELL,
                    )
                })
                .collect();
            let columns = cast_columns(surfaces, &places, FAR_CELL, heights, passers);
            for (&cell, column) in cells.iter().zip(columns) {
                // A roof that moved less than a few hundredths is the same.
                if (self.roof_y[cell] - column.roof).abs() > 0.02
                    || (self.canopy[cell] - column.canopy).abs() > 0.01
                    || self.trunk[cell] != column.trunk
                {
                    self.changed = true;
                }
                self.roof_y[cell] = column.roof;
                self.canopy[cell] = column.canopy;
                self.trunk[cell] = column.trunk;
            }
            self.sampled[block] = true;
        }
    }

    /// The far field as the shaders read it, packed again only when it
    /// changed (or `mask_changed`: the cells painted Interior or Exterior
    /// by hand, `mask`, count in it too).
    pub(super) fn field(
        &mut self,
        mask: &BTreeMap<(i32, i32), SurfaceMaskKind>,
        mask_changed: bool,
    ) -> WeatherFar {
        if self.changed || mask_changed || self.cells.is_empty() {
            let mut cells = field_cells(&self.roof_y, &self.canopy, &self.trunk, FAR_SIZE);
            for (&(wx, wz), &kind) in mask {
                let gx = (wx - self.origin[0]).div_euclid(FAR_CELL as i32);
                let gz = (wz - self.origin[1]).div_euclid(FAR_CELL as i32);
                if (0..FAR_SIZE as i32).contains(&gx) && (0..FAR_SIZE as i32).contains(&gz) {
                    cells[gz as usize * FAR_SIZE + gx as usize][1] = kind.as_shader_value();
                }
            }
            self.cells = Arc::new(cells);
            self.version += 1;
            self.changed = false;
        }
        WeatherFar {
            origin: [self.origin[0] as f32, self.origin[1] as f32],
            cell_size: FAR_CELL,
            size: FAR_SIZE as u32,
            cells: self.cells.clone(),
            key: self.key,
            version: self.version,
        }
    }

    /// Whether every block is known.
    #[cfg(test)]
    pub(super) fn is_filled(&self) -> bool {
        self.sampled.iter().all(|&done| done)
    }
}

/// Calls `copy(new, old)` for each cell of a grid `side` a side that's
/// still covered after moving it by `shift` cells.
fn shifted(side: usize, shift: [i32; 2], mut copy: impl FnMut(usize, usize)) {
    let side = side as i32;
    for z in 0..side {
        let old_z = z + shift[1];
        if !(0..side).contains(&old_z) {
            continue;
        }
        for x in 0..side {
            let old_x = x + shift[0];
            if !(0..side).contains(&old_x) {
                continue;
            }
            copy((z * side + x) as usize, (old_z * side + old_x) as usize);
        }
    }
}
