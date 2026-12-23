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

use super::{
    FIELD_CELLS_REACH, OPEN_SKY_Y, SurfaceMaskKind, Surfaces, cast_columns, field_cells,
    field_cells_within, prints,
};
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
/// Blocks cast an update when no more are unknown than a move brings in
/// (a strip along one side or two): they're at the field's far edge, in
/// its fade, so they come in over a few updates rather than all in the
/// one after the move (8 blocks were 3 ms in the cloud, three updates
/// running, each time the field moved). Moving faster than that keeps up
/// with, more are unknown and they're cast 8 at a time again. So too
/// while the weather eases in from none (the field is made only once it
/// falls or lies): all 576 blocks 8 at a time were 72 updates of 3 to 5
/// ms in the cloud as a storm began (the showcase's B1 shot, 2026-12-20,
/// a hitch about 1.2 s long), and while it's faint the far drifts can come
/// over 5 seconds, nearest first.
pub(super) const BLOCKS_CATCHING_UP: usize = 2;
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
    /// What changed since then, as rectangles of cells (`[x0, z0, x1, z1]`)
    /// to pack again: a block whose cast found something new, or the
    /// strips a move brought in. Packing all 36,864 cells took 12 ms in
    /// the cloud (about 4 on the PC), and it was done for every change: on
    /// each move of the field (every 16 units the camera went) and for
    /// each block cast after it, so a fly through Midnight Avenue spiked
    /// every second or so (the showcase's session D shoot, 2026-12-20).
    dirty: Vec<[usize; 4]>,
    key: u64,
    version: u64,
    /// The cells as last packed (empty before the first time), and the
    /// same shared with the renderer.
    packed: Vec<[f32; 4]>,
    cells: Arc<Vec<[f32; 4]>>,
    /// Whether `packed` holds only the roofs (packed for the sky's light
    /// in clear weather, [`field`](Self::field)'s `roofs_only`), so weather
    /// that starts packs it whole again.
    roofs_only: bool,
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
            dirty: Vec::new(),
            key: NEXT_KEY.fetch_add(1, Ordering::Relaxed),
            version: 0,
            packed: Vec::new(),
            cells: Arc::new(Vec::new()),
            roofs_only: false,
        }
    }

    /// How many blocks haven't been cast at their place yet.
    pub(super) fn unknown_blocks(&self) -> usize {
        self.sampled.iter().filter(|&&done| !done).count()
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
        // The packed cells move with the rest; what came in, and the cells
        // its new neighbours reach, are packed again.
        if !self.packed.is_empty() {
            let mut packed = vec![[OPEN_SKY_Y, 0.0, 0.0, 0.0]; FAR_SIZE * FAR_SIZE];
            shifted(FAR_SIZE, shift, |new, old| packed[new] = self.packed[old]);
            self.packed = packed;
            let reach = FIELD_CELLS_REACH as i32;
            let side = FAR_SIZE as i32;
            // The side it moved toward (what came in and what it reaches),
            // and the far side, whose cells now stand at the field's edge.
            let bands = |moved: i32| -> Vec<(usize, usize)> {
                let edge = reach.min(side) as usize;
                match moved {
                    0 => Vec::new(),
                    m if m > 0 => vec![((side - m - reach).max(0) as usize, FAR_SIZE), (0, edge)],
                    m => vec![
                        (0, (-m + reach).min(side) as usize),
                        (FAR_SIZE - edge, FAR_SIZE),
                    ],
                }
            };
            for (x0, x1) in bands(shift[0]) {
                self.dirty.push([x0, 0, x1, FAR_SIZE]);
            }
            for (z0, z1) in bands(shift[1]) {
                self.dirty.push([0, z0, FAR_SIZE, z1]);
            }
        }
    }

    /// Casts the next blocks: the unknown ones nearest `camera` first, or,
    /// with all known, the next one in turn. While the weather is still
    /// `easing_in` the unknown ones come [`BLOCKS_CATCHING_UP`] at a time.
    pub(super) fn update(
        &mut self,
        surfaces: &mut Surfaces,
        camera: Vec3,
        passers: &[prints::Passer],
        easing_in: bool,
    ) {
        let unknown = self.unknown_blocks();
        let most = if easing_in || (unknown > 0 && unknown <= 2 * BLOCKS) {
            BLOCKS_CATCHING_UP
        } else {
            BLOCKS_FILLING
        };
        self.update_blocks(surfaces, camera, passers, most);
    }

    /// [`update`](Self::update) casting at most `most` unknown blocks.
    pub(super) fn update_blocks(
        &mut self,
        surfaces: &mut Surfaces,
        camera: Vec3,
        passers: &[prints::Passer],
        most: usize,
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
                .take(most)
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
            let mut block_changed = false;
            for (&cell, column) in cells.iter().zip(columns) {
                // A roof that moved less than a few hundredths is the same.
                if (self.roof_y[cell] - column.roof).abs() > 0.02
                    || (self.canopy[cell] - column.canopy).abs() > 0.01
                    || self.trunk[cell] != column.trunk
                {
                    self.changed = true;
                    block_changed = true;
                }
                self.roof_y[cell] = column.roof;
                self.canopy[cell] = column.canopy;
                self.trunk[cell] = column.trunk;
            }
            if block_changed {
                // Packed again as far out as its cells reach.
                let reach = FIELD_CELLS_REACH;
                let (x, z) = (bx * BLOCK, bz * BLOCK);
                self.dirty.push([
                    x.saturating_sub(reach),
                    z.saturating_sub(reach),
                    x + BLOCK + reach,
                    z + BLOCK + reach,
                ]);
            }
            self.sampled[block] = true;
        }
    }

    /// The far field as the shaders read it, packed again only when it
    /// changed (or `mask_changed`: the cells painted Interior or Exterior
    /// by hand, `mask`, count in it too). `roofs_only` packs only the
    /// roofs, which is all the sky's light reads in clear weather: a copy,
    /// where packing the snow's banks and hollows too takes milliseconds.
    pub(super) fn field(
        &mut self,
        mask: &BTreeMap<(i32, i32), SurfaceMaskKind>,
        mask_changed: bool,
        roofs_only: bool,
    ) -> WeatherFar {
        let unpacked = self.roofs_only != roofs_only;
        if self.changed || mask_changed || unpacked || self.cells.is_empty() {
            // All of it the first time and when the hand-painted cells
            // change; otherwise only what changed.
            let whole = [0, 0, FAR_SIZE, FAR_SIZE];
            let rects = if mask_changed || unpacked || self.packed.is_empty() {
                vec![whole]
            } else {
                std::mem::take(&mut self.dirty)
            };
            self.dirty.clear();
            self.roofs_only = roofs_only;
            if roofs_only {
                self.packed = self
                    .roof_y
                    .iter()
                    .map(|&roof| [roof, 0.0, 0.0, 0.0])
                    .collect();
            } else if rects == [whole] {
                self.packed = field_cells(
                    &self.roof_y,
                    &self.canopy,
                    &self.trunk,
                    (FAR_SIZE, FAR_SIZE),
                );
            } else {
                for &rect in &rects {
                    field_cells_within(
                        (&self.roof_y, &self.canopy, &self.trunk),
                        FAR_SIZE,
                        rect,
                        &mut self.packed,
                    );
                }
            }
            for (&(wx, wz), &kind) in mask {
                let gx = (wx - self.origin[0]).div_euclid(FAR_CELL as i32);
                let gz = (wz - self.origin[1]).div_euclid(FAR_CELL as i32);
                if (0..FAR_SIZE as i32).contains(&gx) && (0..FAR_SIZE as i32).contains(&gz) {
                    self.packed[gz as usize * FAR_SIZE + gx as usize][1] = kind.as_shader_value();
                }
            }
            self.cells = Arc::new(self.packed.clone());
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

    /// The cells packed whole from what's known now, to check the packing
    /// of only what changed against.
    #[cfg(test)]
    pub(super) fn packed_whole(&self) -> Vec<[f32; 4]> {
        field_cells(
            &self.roof_y,
            &self.canopy,
            &self.trunk,
            (FAR_SIZE, FAR_SIZE),
        )
    }

    /// Whether every block is known.
    #[cfg(test)]
    pub(super) fn is_filled(&self) -> bool {
        self.sampled.iter().all(|&done| done)
    }

    /// How many blocks are known.
    #[cfg(test)]
    pub(super) fn known_blocks(&self) -> usize {
        self.sampled.iter().filter(|&&done| done).count()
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
