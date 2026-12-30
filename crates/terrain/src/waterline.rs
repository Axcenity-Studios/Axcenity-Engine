//! A new lake's or river's waterline made a little uneven (2026-12-30:
//! "a straight waterline"). Painted water and a dug river meet the ground
//! along one smooth curve, the same all round: real banks have small
//! bays and spits. After water is painted or a river dug,
//! [`roughen_new_waterline`] moves the ground near the waterline of the
//! water the step added up or down a little, by a smooth noise, so the
//! water's edge wanders across the bank. Only there: the ground by water
//! that was there before, the ground a road laid and the ground under or
//! beside a part stay exactly as they were (the caller says which spots
//! are a part's).

use axcenity_core::{SampleRect, TerrainData};
use glam::Vec2;

use crate::Placement;
use crate::brush::EditRecorder;
use crate::noise::{Noise, smoothstep};

/// Units the ground moves at most, up or down. On a bank of 1 in 3 the
/// waterline moves across the ground by three times this.
pub const RAGGED_HEIGHT: f32 = 0.4;
/// Units above and below the water's level the ground moves, less
/// further from it: the bank's face round the waterline, not its top or
/// the bed.
pub const RAGGED_BAND: f32 = 0.8;
/// Units across the noise's bumps, the bays and spits along a bank.
pub const RAGGED_SIZE: f32 = 10.0;
/// Cells from the new water a sample may be to move.
pub const RAGGED_REACH: usize = 2;
/// Cells a sample keeps clear of water that was there before the step,
/// and of the ground a road laid.
pub const RAGGED_KEEP: usize = 2;

const NOISE_SEED: u64 = 0x7761_7465_726c_696e;

/// Moves the ground near the waterline of the painted water the step
/// `recorder` holds added (cells with no water before and some now), as
/// the module says, and keeps a copy of what it changes in `recorder`, so
/// it's in the same undo step. Leaves alone every sample within
/// [`RAGGED_KEEP`] cells of water there before the step or of ground a
/// road laid, every sample less than [`RAGGED_BAND`] over the terrain's
/// `flood` (world Y, when its Water is on), so the flood's shore stays,
/// and every sample `is_parts` says is under or beside a part (world X, Z
/// and the ground's world Y). Never lowers a sample at the edge of the
/// painted water (a corner of a cell with water and of one without) under
/// that water, which would end the water over the ground, as a step.
/// Returns how many samples moved.
pub fn roughen_new_waterline(
    data: &mut TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    recorder: &mut EditRecorder,
    is_parts: impl Fn(Vec2, f32) -> bool,
) -> usize {
    let (size_x, size_z) = data.size();
    if size_x < 2 || size_z < 2 {
        return 0;
    }
    let had_water = |x: usize, z: usize| match recorder.water_before(x, z) {
        Some(before) => before.is_some(),
        None => data.water_at(x, z).is_some(),
    };
    // The cells the step filled.
    let mut added: Vec<(usize, usize, f32)> = Vec::new();
    for rect in recorder.kept().collect::<Vec<_>>() {
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                if let Some(level) = data.water_at(x, z)
                    && !had_water(x, z)
                {
                    added.push((x, z, level));
                }
            }
        }
    }
    if added.is_empty() {
        return 0;
    }
    let bounds = added.iter().fold(
        (usize::MAX, usize::MAX, 0, 0),
        |(x0, z0, x1, z1), &(x, z, _)| (x0.min(x), z0.min(z), x1.max(x + 1), z1.max(z + 1)),
    );
    let grow = RAGGED_REACH + 1;
    let rect = SampleRect::new(
        bounds.0.saturating_sub(grow),
        bounds.1.saturating_sub(grow),
        (bounds.2 + grow).min(size_x),
        (bounds.3 + grow).min(size_z),
    );
    let (width, depth) = (rect.width(), rect.depth());
    let at = |x: usize, z: usize| (z - rect.z0) * width + (x - rect.x0);
    // Each sample near the new water, and that water's level (in the
    // heights' units): the nearest added cell's.
    let mut level: Vec<Option<(usize, f32)>> = vec![None; width * depth];
    for &(cx, cz, water) in &added {
        let reach = RAGGED_REACH as isize;
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let (x, z) = (cx as isize + dx, cz as isize + dz);
                if x < rect.x0 as isize || z < rect.z0 as isize {
                    continue;
                }
                let (x, z) = (x as usize, z as usize);
                if x >= rect.x1 || z >= rect.z1 {
                    continue;
                }
                let away = dx.unsigned_abs().max(dz.unsigned_abs());
                let slot = &mut level[at(x, z)];
                if slot.is_none_or(|(was, _)| away < was) {
                    *slot = Some((away, water));
                }
            }
        }
    }
    // Samples kept as they are: near water there before the step, or the
    // ground a road laid.
    let kept = data.kept_ground();
    let keep_reach = RAGGED_KEEP as isize;
    let mut keep = vec![false; width * depth];
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let index = (z * size_x + x) as u32;
            if !(had_water(x, z) || kept.samples.contains_key(&index)) {
                continue;
            }
            for dz in -keep_reach..=keep_reach {
                for dx in -keep_reach..=keep_reach {
                    let (kx, kz) = (x as isize + dx, z as isize + dz);
                    if (rect.x0 as isize..rect.x1 as isize).contains(&kx)
                        && (rect.z0 as isize..rect.z1 as isize).contains(&kz)
                    {
                        keep[at(kx as usize, kz as usize)] = true;
                    }
                }
            }
        }
    }
    // Every move worked out from the heights as they are, then made.
    let noise = Noise::new(NOISE_SEED);
    let band = RAGGED_BAND / placement.size.y;
    let flood = flood.map(|y| placement.height_of(y + RAGGED_BAND));
    // The highest water of the cells with sample (`x`, `z`) as a corner,
    // if some of them have none: the painted water's edge.
    let edge_water = |data: &TerrainData, x: usize, z: usize| {
        let mut wettest: Option<f32> = None;
        let mut dry = false;
        for cz in z.saturating_sub(1)..=z.min(size_z - 2) {
            for cx in x.saturating_sub(1)..=x.min(size_x - 2) {
                match data.water_at(cx, cz) {
                    Some(level) => wettest = Some(wettest.map_or(level, |w| w.max(level))),
                    None => dry = true,
                }
            }
        }
        wettest.filter(|_| dry)
    };
    let mut moves: Vec<(usize, usize, f32)> = Vec::new();
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let i = at(x, z);
            let Some((_, water)) = level[i] else {
                continue;
            };
            if keep[i] {
                continue;
            }
            let height = data.height(x as isize, z as isize);
            let off = (height - water).abs();
            if off >= band || flood.is_some_and(|flood| height < flood) {
                continue;
            }
            let xz = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            if is_parts(xz, placement.world_y(height)) {
                continue;
            }
            let bump = noise.fbm(xz.x / RAGGED_SIZE, xz.y / RAGGED_SIZE, 2, 0.45, 2.3);
            let by = RAGGED_HEIGHT / placement.size.y
                * (bump * 1.6).clamp(-1.0, 1.0)
                * (1.0 - smoothstep(0.0, band, off));
            let mut to = height + by;
            if let Some(edge) = edge_water(data, x, z) {
                to = to.max(edge.min(height));
            }
            if (to - height).abs() > 1e-6 {
                moves.push((x, z, to));
            }
        }
    }
    if moves.is_empty() {
        return 0;
    }
    recorder.before_change(data, rect);
    let heights = data.heights_mut_in(rect);
    for &(x, z, height) in &moves {
        heights[z * size_x + x] = height.clamp(0.0, 1.0);
    }
    moves.len()
}

#[cfg(test)]
#[path = "waterline_tests.rs"]
mod tests;
