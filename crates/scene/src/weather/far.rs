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
//! the blocks nearest the camera first, and kept while the camera moves.
//! A block an edit touched (a part added, moved, changed or taken away) is
//! cast again within an update or two ([`FarGrid::refresh`]); with none
//! waiting, one block in [`REFRESH_EVERY`] updates is looked at again, for
//! what changed without an edit.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_core::{InstanceId, World};
use axcenity_render::WeatherFar;
use axcenity_render::glam::Vec3;

use super::roof_drift::{SKY_CODES, side_code, sky_code};
use super::{
    Edits, FIELD_CELLS_REACH, OPEN_SKY_Y, SHELTER_LOW, SKY_STEP, SurfaceMaskKind, Surfaces,
    cast_columns, field_cells, field_cells_within, prints, roof_cells,
};
use std::collections::{BTreeMap, HashMap, HashSet};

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
/// With every block known and none an edit touched waiting, a block is
/// looked at again on one update in this many (a whole sweep of the 576
/// in about 77 seconds at 60 updates a second). Until 2026-12-30 it was
/// every update: with leaves falling in a 512-unit forest the weather's
/// update at rest took 4.2 ms a frame, 2.8 with this (release, cloud), as
/// that block's 64 rays went through the crowns. What an edit touches is cast
/// again within an update or two ([`FarGrid::refresh`]), so the sweep only
/// catches what changed without one.
pub(super) const REFRESH_EVERY: u32 = 8;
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

/// The sky's share a far cell under a roof is taken to see toward a side
/// where the next cell is open ground, and straight up for each such side,
/// until the near field has looked under it ([`FarGrid::learn_sky`]): about
/// an eave's (the small house's eaves read 44 to 75% toward the open side,
/// 2026-12-25). A cell with roofs all round, a room's, sees none.
const EDGE_SIDE_SKY: f32 = 0.5;
const EDGE_UP_SKY: f32 = 0.08;
/// The near field's looks under roofs are carried into the far field once
/// in this many updates: each change packs the far field and sends it up.
const LEARN_EVERY: u32 = 30;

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
    /// Known blocks an edit touched since they were cast, cast again
    /// before any other is looked at again ([`refresh`](Self::refresh)).
    stale: Vec<bool>,
    /// The part each cell's roof is (when the host says), to find where a
    /// part that moved or went stood.
    roof_part: Vec<Option<InstanceId>>,
    /// Updates since a known block was last looked at again
    /// ([`REFRESH_EVERY`]).
    refresh_turn: u32,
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
    /// The sky's share under each cell's roof, coded as the near field's
    /// (`RoofDrift::sky_codes`), where the near field has looked under it
    /// ([`learn_sky`](Self::learn_sky)); elsewhere it's guessed from the
    /// roofs round it (`edge_sky`). Until 2026-12-25 the far field took
    /// none under any roof, and a house's shaded walls went from grey to
    /// dark 32 units off, where the near field ends (Paul: "The lighting in
    /// this shot magically changes when I get close to it").
    sky: Vec<Option<u16>>,
    /// Updates since the near field's looks were last carried in.
    learn_turn: u32,
    /// The block whose first half [`update_half_block`](Self::update_half_block)
    /// cast, its second half cast on its next call.
    half: Option<usize>,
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
            stale: vec![false; BLOCKS * BLOCKS],
            roof_part: vec![None; count],
            refresh_turn: 0,
            cursor: 0,
            changed: true,
            dirty: Vec::new(),
            key: NEXT_KEY.fetch_add(1, Ordering::Relaxed),
            version: 0,
            packed: Vec::new(),
            cells: Arc::new(Vec::new()),
            roofs_only: false,
            sky: vec![None; count],
            learn_turn: 0,
            half: None,
        }
    }

    /// Carries in what the near field (`side` cells a side of 1 unit, its
    /// corner at `origin`) found of the sky under its roofs: each far cell
    /// takes the most each part of its code has in its near cells that were
    /// looked under (`known`), once in [`LEARN_EVERY`] calls.
    pub(super) fn learn_sky(
        &mut self,
        origin: [i32; 2],
        side: usize,
        codes: impl FnOnce() -> Vec<u16>,
        known: &dyn Fn(usize) -> bool,
    ) {
        self.learn_turn += 1;
        if self.learn_turn < LEARN_EVERY {
            return;
        }
        self.learn_turn = 0;
        let codes = codes();
        let mut learned: BTreeMap<usize, u16> = BTreeMap::new();
        for (index, &code) in codes.iter().enumerate() {
            if !known(index) {
                continue;
            }
            let wx = origin[0] + (index % side) as i32;
            let wz = origin[1] + (index / side) as i32;
            let fx = (wx - self.origin[0]).div_euclid(FAR_CELL as i32);
            let fz = (wz - self.origin[1]).div_euclid(FAR_CELL as i32);
            if !(0..FAR_SIZE as i32).contains(&fx) || !(0..FAR_SIZE as i32).contains(&fz) {
                continue;
            }
            let cell = fz as usize * FAR_SIZE + fx as usize;
            let most = learned.entry(cell).or_insert(0);
            *most = most_of_each(*most, code);
        }
        for (cell, code) in learned {
            if self.sky[cell] != Some(code) {
                self.sky[cell] = Some(code);
                self.changed = true;
            }
        }
    }

    /// The sky code under cell `cell`'s roof: as the near field found it,
    /// or guessed from which of the cells beside it are open ground.
    fn sky_code_of(&self, cell: usize) -> u16 {
        if let Some(code) = self.sky[cell] {
            return code;
        }
        let roof = self.roof_y[cell];
        if roof <= OPEN_SKY_Y * 0.5 {
            return 0;
        }
        let (x, z) = ((cell % FAR_SIZE) as i32, (cell / FAR_SIZE) as i32);
        // East (+x), west, south (+z), north: `roof_drift::SIDES`.
        let mut sides = 0u16;
        let mut open = 0;
        for (k, (dx, dz)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
            let (nx, nz) = (x + dx, z + dz);
            if !(0..FAR_SIZE as i32).contains(&nx) || !(0..FAR_SIZE as i32).contains(&nz) {
                continue;
            }
            if self.roof_y[nz as usize * FAR_SIZE + nx as usize] < roof - SHELTER_LOW.0 {
                sides |= u16::from(side_code(EDGE_SIDE_SKY)) << (3 * k);
                open += 1;
            }
        }
        u16::from(sky_code(EDGE_UP_SKY * open as f32)) + SKY_CODES * sides
    }

    /// How many blocks haven't been cast at their place yet.
    pub(super) fn unknown_blocks(&self) -> usize {
        self.sampled.iter().filter(|&&done| !done).count()
    }

    /// Whether any block waits to be cast: one not yet cast at its place,
    /// one an edit touched, or the second half of one.
    pub(super) fn waiting(&self) -> bool {
        self.half.is_some()
            || self
                .sampled
                .iter()
                .zip(&self.stale)
                .any(|(&done, &stale)| !done || stale)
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
        let mut sky = vec![None; FAR_SIZE * FAR_SIZE];
        shifted(FAR_SIZE, shift, |new, old| sky[new] = self.sky[old]);
        self.sky = sky;
        let mut trunk = vec![false; FAR_SIZE * FAR_SIZE];
        shifted(FAR_SIZE, shift, |new, old| trunk[new] = self.trunk[old]);
        self.trunk = trunk;
        let mut roof_part = vec![None; FAR_SIZE * FAR_SIZE];
        shifted(FAR_SIZE, shift, |new, old| {
            roof_part[new] = self.roof_part[old]
        });
        self.roof_part = roof_part;
        let block_shift = [shift[0] / BLOCK as i32, shift[1] / BLOCK as i32];
        let mut sampled = vec![false; BLOCKS * BLOCKS];
        let mut stale = vec![false; BLOCKS * BLOCKS];
        shifted(BLOCKS, block_shift, |new, old| {
            sampled[new] = self.sampled[old];
            stale[new] = self.stale[old];
        });
        self.sampled = sampled;
        self.stale = stale;
        // Its block is somewhere else now: it's cast whole in its turn.
        self.half = None;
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

    /// Marks the known blocks `edits` touched to be cast again: those the
    /// changed parts stand over now (and the cells round them), and those
    /// whose roofs were parts that changed or left the Workspace.
    pub(super) fn refresh(&mut self, world: &World, edits: &Edits) {
        let side = BLOCKS as i32;
        let block_units = SNAP as f32;
        for &[x0, z0, x1, z1] in &edits.boxes {
            // A cell round it too, as the near field marks.
            let block = |v: f32, origin: i32| ((v - origin as f32) / block_units).floor() as i32;
            let from = (
                block(x0 - FAR_CELL, self.origin[0]),
                block(z0 - FAR_CELL, self.origin[1]),
            );
            let to = (
                block(x1 + FAR_CELL, self.origin[0]),
                block(z1 + FAR_CELL, self.origin[1]),
            );
            if to.0 < 0 || to.1 < 0 || from.0 >= side || from.1 >= side {
                continue;
            }
            for bz in from.1.max(0)..=to.1.min(side - 1) {
                for bx in from.0.max(0)..=to.0.min(side - 1) {
                    self.stale[(bz * side + bx) as usize] = true;
                }
            }
        }
        if !edits.removed && edits.parts.is_empty() {
            return;
        }
        let changed: HashSet<InstanceId> = edits.parts.iter().copied().collect();
        let workspace = world.workspace();
        let mut left: HashMap<InstanceId, bool> = HashMap::new();
        for cell in 0..self.roof_part.len() {
            let Some(part) = self.roof_part[cell] else {
                continue;
            };
            // Where a part that changed or left stood before.
            let gone = changed.contains(&part)
                || (edits.removed
                    && *left
                        .entry(part)
                        .or_insert_with(|| !world.is_descendant_of(part, workspace)));
            if gone {
                self.roof_part[cell] = None;
                let (x, z) = (cell % FAR_SIZE, cell / FAR_SIZE);
                self.stale[(z / BLOCK) * BLOCKS + x / BLOCK] = true;
            }
        }
    }

    /// Casts the next blocks: the unknown ones nearest `camera` first, then
    /// those an edit touched, or, with none of either, the next one in turn
    /// once in [`REFRESH_EVERY`] updates. While the weather is still
    /// `easing_in` the unknown ones come [`BLOCKS_CATCHING_UP`] at a time.
    pub(super) fn update(
        &mut self,
        surfaces: &mut Surfaces,
        camera: Vec3,
        passers: &[prints::Passer],
        easing_in: bool,
    ) {
        let unknown = self.unknown_blocks();
        if unknown == 0 && !self.stale.contains(&true) {
            self.refresh_turn = (self.refresh_turn + 1) % REFRESH_EVERY;
            if self.refresh_turn != 0 {
                return;
            }
        }
        let most = if easing_in || (unknown > 0 && unknown <= 2 * BLOCKS) {
            BLOCKS_CATCHING_UP
        } else {
            BLOCKS_FILLING
        };
        self.update_blocks(surfaces, camera, passers, most);
    }

    /// [`update`](Self::update) casting at most `most` unknown blocks, or
    /// at most `most` and [`BLOCKS_CATCHING_UP`] an edit touched, or else
    /// the next one in turn.
    pub(super) fn update_blocks(
        &mut self,
        surfaces: &mut Surfaces,
        camera: Vec3,
        passers: &[prints::Passer],
        most: usize,
    ) {
        for block in self.next_blocks(camera, most) {
            self.cast_block(surfaces, camera, passers, block, 0..BLOCK);
            self.sampled[block] = true;
            self.stale[block] = false;
            if self.half == Some(block) {
                self.half = None;
            }
        }
    }

    /// [`update_blocks`](Self::update_blocks) with `most` 1, the block cast
    /// in two halves of 32 rays on two calls: with only the roofs kept, a
    /// forest's block of 64 rays (each cast on through the crowns it meets)
    /// took 2 to 4 ms in the cloud as the camera walked, the slowest of the
    /// weather's updates (2026-12-31).
    pub(super) fn update_half_block(
        &mut self,
        surfaces: &mut Surfaces,
        camera: Vec3,
        passers: &[prints::Passer],
    ) {
        if let Some(block) = self.half.take() {
            self.cast_block(surfaces, camera, passers, block, BLOCK / 2..BLOCK);
            self.sampled[block] = true;
            self.stale[block] = false;
        } else if let Some(&block) = self.next_blocks(camera, 1).first() {
            self.cast_block(surfaces, camera, passers, block, 0..BLOCK / 2);
            self.half = Some(block);
        }
    }

    /// The blocks to cast next: up to `most` unknown ones nearest
    /// `camera`, or up to `most` and [`BLOCKS_CATCHING_UP`] an edit
    /// touched, or else the next one in turn.
    fn next_blocks(&mut self, camera: Vec3, most: usize) -> Vec<usize> {
        let block_units = SNAP as f32;
        let middle = |block: usize| {
            let (bx, bz) = (block % BLOCKS, block / BLOCKS);
            (
                self.origin[0] as f32 + (bx as f32 + 0.5) * block_units,
                self.origin[1] as f32 + (bz as f32 + 0.5) * block_units,
            )
        };
        let unknown: Vec<(f32, usize)> = (0..BLOCKS * BLOCKS)
            .filter(|&block| !self.sampled[block])
            .map(|block| {
                let (x, z) = middle(block);
                ((x - camera.x).powi(2) + (z - camera.z).powi(2), block)
            })
            .collect();
        let stale: Vec<(f32, usize)> = (0..BLOCKS * BLOCKS)
            .filter(|&block| unknown.is_empty() && self.stale[block])
            .map(|block| {
                let (x, z) = middle(block);
                ((x - camera.x).powi(2) + (z - camera.z).powi(2), block)
            })
            .collect();
        let nearest = |mut blocks: Vec<(f32, usize)>, most: usize| -> Vec<usize> {
            blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
            blocks
                .into_iter()
                .take(most)
                .map(|(_, block)| block)
                .collect()
        };
        if !unknown.is_empty() {
            nearest(unknown, most)
        } else if !stale.is_empty() {
            nearest(stale, most.min(BLOCKS_CATCHING_UP))
        } else {
            (0..BLOCKS_REFRESHED)
                .map(|_| {
                    let block = self.cursor % (BLOCKS * BLOCKS);
                    self.cursor = (self.cursor + 1) % (BLOCKS * BLOCKS);
                    block
                })
                .collect()
        }
    }

    /// Casts rows `rows` (of [`BLOCK`]) of block `block` and keeps what
    /// they found.
    fn cast_block(
        &mut self,
        surfaces: &mut Surfaces,
        camera: Vec3,
        passers: &[prints::Passer],
        block: usize,
        rows: std::ops::Range<usize>,
    ) {
        let heights = (camera.y + RAY_HEIGHT, camera.y - RAY_DEPTH);
        let (bx, bz) = (block % BLOCKS, block / BLOCKS);
        let cells: Vec<usize> = (rows.start * BLOCK..rows.end * BLOCK)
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
            if (self.roof_y[cell] - column.roof).abs() > 0.02 {
                // A new roof: what was learned under the old one goes.
                self.sky[cell] = None;
            }
            self.roof_y[cell] = column.roof;
            self.canopy[cell] = column.canopy;
            self.trunk[cell] = column.trunk;
            self.roof_part[cell] = column.part;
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
                self.packed = roof_cells(&self.roof_y, &self.canopy, (FAR_SIZE, FAR_SIZE));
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
            // The sky's share under each roof rides in channel 2, as in the
            // near field (the far field has no prints).
            for cell in 0..self.packed.len() {
                self.packed[cell][2] = SKY_STEP * f32::from(self.sky_code_of(cell));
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
        let mut cells = field_cells(
            &self.roof_y,
            &self.canopy,
            &self.trunk,
            (FAR_SIZE, FAR_SIZE),
        );
        for (index, cell) in cells.iter_mut().enumerate() {
            cell[2] = SKY_STEP * f32::from(self.sky_code_of(index));
        }
        cells
    }

    /// Whether every block is known.
    /// The roof's Y over world X and Z `at`, as last cast.
    #[cfg(test)]
    pub(super) fn roof_at(&self, at: (f32, f32)) -> f32 {
        let x = ((at.0 - self.origin[0] as f32) / FAR_CELL).floor() as usize;
        let z = ((at.1 - self.origin[1] as f32) / FAR_CELL).floor() as usize;
        self.roof_y[z * FAR_SIZE + x]
    }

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

/// Each of the up share's and the four sides' parts of two sky codes, the
/// larger.
fn most_of_each(a: u16, b: u16) -> u16 {
    let up = (a % SKY_CODES).max(b % SKY_CODES);
    let (a, b) = (a / SKY_CODES, b / SKY_CODES);
    let sides = (0..4).fold(0, |packed, k| {
        packed | ((a >> (3 * k)) & 7).max((b >> (3 * k)) & 7) << (3 * k)
    });
    up + SKY_CODES * sides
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::roof_drift::sky_share;

    /// The far field's guess and what it learns: a 6 by 6 roof of far
    /// cells 8 units up on open ground.
    #[test]
    fn a_far_roofs_edge_sees_the_sky_beside_it_and_learns_the_near_fields() {
        let mut far = FarGrid::new([0, 0]);
        far.roof_y.iter_mut().for_each(|roof| *roof = 0.0);
        let at = |x: usize, z: usize| z * FAR_SIZE + x;
        for z in 10..16 {
            for x in 10..16 {
                far.roof_y[at(x, z)] = 8.0;
            }
        }
        let side = |code: u16, k: u16| ((code / SKY_CODES) >> (3 * k)) & 7;
        // At the west edge: open toward -x (side 1) only.
        let edge = far.sky_code_of(at(10, 12));
        assert!(side(edge, 1) > 0 && side(edge, 0) == 0, "{edge}");
        assert!(sky_share((edge % SKY_CODES) as u8) > 0.0);
        // In the middle, roofs all round: none.
        assert_eq!(far.sky_code_of(at(12, 12)), 0);
        // Open ground has no roof to be under.
        assert_eq!(
            far.sky_code_of(at(2, 2)),
            0,
            "nothing over the ground's own"
        );
        // The near field's look under the middle is learned, the most of
        // its near cells (a 1-unit field 4 cells a side over far cell
        // (12, 12) and the next).
        let codes = vec![
            3 + SKY_CODES * 0o7000,
            5,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];
        for _ in 0..LEARN_EVERY {
            far.learn_sky([24, 24], 4, || codes.clone(), &|cell| cell < 2);
        }
        assert_eq!(far.sky_code_of(at(12, 12)), 5 + SKY_CODES * 0o7000);
        // A cast that finds a new roof there forgets it.
        far.sky[at(12, 12)] = None;
        assert_eq!(far.sky_code_of(at(12, 12)), 0);
    }
}
