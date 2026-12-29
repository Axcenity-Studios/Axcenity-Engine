//! Blend into Terrain (procedural worlds PW5): the ground under a model's
//! footprint brought to its bottom and painted, so a house stands on a
//! level patch instead of on stilts or half buried. Round it, the ground is
//! cut and filled with sides sloping back to the land at 1 in 2
//! (`terrain::grade`), as earthworks are, so on a hillside the patch has a
//! bank behind it and a slope in front, not a cliff where a fixed fade
//! ran out (until 2026-12-25 the heights faded over the paint's falloff,
//! 6 units, whatever the slope). The paint still fades over the falloff.

use axcenity_core::{SampleRect, TerrainData};
use axcenity_terrain::Placement;
use axcenity_terrain::brush::{Operation, PaintMode, paint_sample};
use axcenity_terrain::grade::{self, Sides};
use axcenity_terrain::noise::smoothstep;
use glam::Vec2;

use crate::obstacles::Obstacle;

/// Sets every sample of `data` under `parts` (seen from above) to world
/// height `height` and paints it with layer `layer` (its place among the
/// terrain's layers; `None` paints nothing). Round it the ground slopes
/// back to the land as [`grade`] grades a pad's sides, and the paint fades
/// out over `falloff` units. Returns how many samples it changed.
pub fn blend_footprint(
    data: &mut TerrainData,
    placement: &Placement,
    parts: &[Obstacle],
    height: f32,
    falloff: f32,
    layer: Option<usize>,
) -> usize {
    if parts.is_empty() {
        return 0;
    }
    let falloff = falloff.max(0.0);
    let (min, max) = parts
        .iter()
        .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(min, max), part| {
            (min.min(part.min), max.max(part.max))
        });
    let (size_x, size_z) = data.size();
    let low = placement
        .to_grid(data, min.x - falloff, min.y - falloff)
        .floor();
    let high = placement
        .to_grid(data, max.x + falloff, max.y + falloff)
        .ceil();
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z);
    let rect = SampleRect::new(
        clamp_x(low.x),
        clamp_z(low.y),
        clamp_x(high.x + 1.0),
        clamp_z(high.y + 1.0),
    );
    if rect.is_empty() {
        return 0;
    }
    // The heights: a level pad under the parts with graded sides.
    let planned = grade::plan_by(data, placement, &Sides::default(), (min, max), |at| {
        let away = parts
            .iter()
            .map(|part| part.distance_from_above(at))
            .fold(f32::INFINITY, f32::min);
        Some((away, height))
    });
    let mut heights: std::collections::HashMap<usize, f32> =
        planned.changes.iter().copied().collect();
    let paint = layer.map(|layer| Operation::Paint {
        layer,
        mode: PaintMode::Blend,
        locked: [false; axcenity_core::MAX_TERRAIN_LAYERS],
    });
    let mut set = Vec::new();
    if let Some(operation) = &paint {
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
                let away = parts
                    .iter()
                    .map(|part| part.distance_from_above(at))
                    .fold(f32::INFINITY, f32::min);
                if away > falloff || (away > 0.0 && falloff <= 0.0) {
                    continue;
                }
                let amount = if away <= 0.0 {
                    1.0
                } else {
                    1.0 - smoothstep(0.0, falloff, away)
                };
                let index = z * size_x + x;
                let new_height = heights.remove(&index).unwrap_or(data.heights()[index]);
                set.push((
                    index,
                    new_height,
                    paint_sample(data.paint()[index], operation, amount),
                ));
            }
        }
    }
    // Graded samples past the paint keep their paint.
    for (index, new_height) in heights {
        set.push((index, new_height, data.paint()[index]));
    }
    if set.is_empty() {
        return 0;
    }
    let rect = if planned.any() {
        rect.union(planned.rect)
    } else {
        rect
    };
    let (heights, paints) = data.both_mut_in(rect);
    for &(index, height, weights) in &set {
        heights[index] = height;
        paints[index] = weights;
    }
    data.clamp_heights_in(rect);
    set.len()
}
