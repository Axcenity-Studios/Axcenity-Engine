//! Putting the ground back where a road was (Paul's choice, 2026-12-25:
//! "removing a road smooths its ground back"). Apply levels a strip along a
//! road and paints it; when the road is deleted or moved off it, the strip
//! is laid again between the land on either side ([`smooth_back`]), and the
//! road's paint is taken off it, so no flat trench or painted band is left.
//!
//! What the ground was before the road isn't kept anywhere, so the strip is
//! made from what's beside it: across the road, straight from the land
//! just past one side to the land just past the other, eased into the
//! ground round it over the last `EDGE_BLEND` units of its reach. A ridge
//! the road cut through comes back as a saddle between its banks, not as
//! the ridge.

use axcenity_core::TerrainData;
use axcenity_terrain::Placement;
use axcenity_terrain::brush::{Operation, paint_sample};
use axcenity_terrain::noise::smoothstep;
use glam::{Vec2, Vec3};

use crate::elevation::nearest_on;
use crate::paths::{PathSettings, rect_around, solid_ground_y};

/// How far past what Apply changed the land either side is read, in units.
const BANK_GAP: f32 = 1.0;
/// Units at the outside of Apply's falloff over which the laid-back
/// ground meets the ground round it.
const EDGE_BLEND: f32 = 2.0;

/// Lays the ground of `data` (placed by `placement`) back along `line`,
/// where `path` was laid (its Apply's strip), between the land on either
/// side, and takes the road's `layers` (its Layer and Shoulder Layer, as
/// the terrain numbers them) off it. Leaves alone the ground `kept`
/// says another road still lays. Returns how many samples changed.
pub fn smooth_back(
    data: &mut TerrainData,
    placement: &Placement,
    line: &[Vec3],
    path: &PathSettings,
    layers: [Option<usize>; 2],
    kept: &dyn Fn(Vec2) -> bool,
) -> usize {
    if line.len() < 2 {
        return 0;
    }
    let half = path.level_span();
    let level_reach = half + path.falloff;
    let paints = layers.iter().any(Option::is_some);
    let reach = if paints {
        level_reach.max(path.paint_reach())
    } else {
        level_reach
    };
    if !path.flatten && !paints {
        return 0;
    }
    let Some(rect) = rect_around(data, placement, line, reach + BANK_GAP) else {
        return 0;
    };
    // Erasing only the road's own layers: the others are locked.
    let mut locked = [true; axcenity_core::MAX_TERRAIN_LAYERS];
    for layer in layers.into_iter().flatten() {
        if let Some(slot) = locked.get_mut(layer) {
            *slot = false;
        }
    }
    let erase = Operation::Erase { locked };
    let (size_x, _) = data.size();
    let mut set = Vec::new();
    // Grass its wheel tracks mowed grows back to its full height.
    let mut unmow = Vec::new();
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let Some((away, _, segment, t)) = nearest_on(line, at) else {
                continue;
            };
            if away > reach || kept(at) {
                continue;
            }
            let index = z * size_x + x;
            if path.has_wheel_tracks() && data.mown().get(index).is_some_and(|&mown| mown > 0) {
                unmow.push(index);
            }
            let was = (data.heights()[index], data.paint()[index]);
            let mut height = was.0;
            if path.flatten
                && away <= level_reach
                && let Some(land) = land_across(data, placement, line, segment, t, at, level_reach)
            {
                // All the way back over what Apply levelled and eased (an
                // eased sample can't be undone exactly: Apply may have run
                // more than once), meeting the untouched ground over the
                // last [`EDGE_BLEND`] units.
                let amount = 1.0 - smoothstep(level_reach - EDGE_BLEND, level_reach, away);
                height += (placement.height_of(land) - height) * amount;
            }
            let mut weights = was.1;
            // All of the road's own paint within its reach: Apply's paint
            // fades out with ragged edges, so any less leaves a faint band.
            if paints {
                weights = paint_sample(weights, &erase, 1.0);
            }
            if (height, weights) != was {
                set.push((index, height, weights));
            }
        }
    }
    if !set.is_empty() {
        let (heights, paints) = data.both_mut_in(rect);
        for &(index, height, weights) in &set {
            heights[index] = height;
            paints[index] = weights;
        }
        data.clamp_heights_in(rect);
    }
    if !unmow.is_empty() {
        let mown = data.mown_mut_in(rect);
        for &index in &unmow {
            mown[index] = 0;
        }
    }
    set.len().max(unmow.len())
}

/// Whether `path`'s Apply along `line` sets the ground at world `at`
/// (X, Z) all by itself: within its levelled strip. What the editor keeps
/// when another road is taken away beside it. Its falloff isn't kept: Apply
/// eases it from the ground there, so it's put back first and the road
/// laid again over it.
pub fn lays_ground_at(line: &[Vec3], path: &PathSettings, at: Vec2) -> bool {
    path.flatten && nearest_on(line, at).is_some_and(|(away, ..)| away <= path.level_span())
}

/// How far from `line` `path`'s Apply changes anything (its strip,
/// falloff and paint), in units.
pub fn reach(path: &PathSettings) -> f32 {
    (path.level_span() + path.falloff).max(path.paint_reach())
}

/// The land's height at world `at` as a straight run across the road from
/// one bank to the other: the ground `reach` + [`BANK_GAP`] out either
/// side of `line`'s stretch from point `segment` (`t` of the way along),
/// square to it. One bank alone, when the other is off the terrain.
fn land_across(
    data: &TerrainData,
    placement: &Placement,
    line: &[Vec3],
    segment: usize,
    t: f32,
    at: Vec2,
    reach: f32,
) -> Option<f32> {
    let i = segment.min(line.len() - 2);
    let (a, b) = (line[i], line[i + 1]);
    let (a, b) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
    let way = (b - a).try_normalize()?;
    let right = Vec2::new(-way.y, way.x);
    let middle = a + (b - a) * t;
    let out = reach + BANK_GAP;
    let bank = |side: f32| {
        let p = middle + right * side * out;
        solid_ground_y(placement, data, p.x, p.y)
    };
    match (bank(1.0), bank(-1.0)) {
        (Some(r), Some(l)) => {
            let across = ((at - middle).dot(right) / out).clamp(-1.0, 1.0);
            Some(l + (r - l) * (across + 1.0) / 2.0)
        }
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::paths::apply_line;
    use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

    /// A 256-unit terrain round the origin (129 samples, 2 apart, 100
    /// units of height) climbing 10% along X from 20 at X = 0, and a road's
    /// settings (a level 8-unit road with a 6-unit falloff).
    fn slope() -> (TerrainData, Placement, PathSettings) {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(world.workspace())).unwrap();
        world
            .set_property(
                terrain,
                "Size",
                Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
            )
            .unwrap();
        let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
        let all = data.bounds();
        let heights = data.heights_mut_in(all);
        for z in 0..129 {
            for x in 0..129 {
                let wx = x as f32 * 2.0 - 128.0;
                heights[z * 129 + x] = (20.0 + wx * 0.1) / 100.0;
            }
        }
        world.set_terrain(terrain, Arc::new(data.clone()));
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let road: InstanceId = world.create(ClassName::TerrainPath).unwrap();
        for (name, value) in [
            ("Width", Value::Number(8.0)),
            ("Falloff", Value::Number(6.0)),
            ("EdgeNoise", Value::Number(0.0)),
        ] {
            world.set_property(road, name, value).unwrap();
        }
        let path = PathSettings::of(world.get(road).unwrap()).unwrap();
        (data, placement, path)
    }

    /// A road across the slope along Z at the land's height at its middle
    /// (20, which the 256-unit terrain's placement puts at world -10),
    /// level across, so Apply cuts into the slope on one side and fills it
    /// on the other.
    fn across(placement: &Placement) -> Vec<Vec3> {
        let y = placement.world_y(0.2);
        (-40..=40).map(|z| Vec3::new(0.0, y, z as f32)).collect()
    }

    /// The most the ground differs from `before`, in units.
    fn off(data: &TerrainData, before: &[f32], placement: &Placement) -> f32 {
        data.heights()
            .iter()
            .zip(before)
            .map(|(h, b)| (placement.world_y(*h) - placement.world_y(*b)).abs())
            .fold(0.0_f32, f32::max)
    }

    #[test]
    fn a_deleted_roads_strip_is_laid_back_between_the_land_either_side() {
        let (mut data, placement, path) = slope();
        let before = data.heights().to_vec();
        let line = across(&placement);
        apply_line(&mut data, &placement, &line, &path, Some(1), None);
        let cut = off(&data, &before, &placement);
        assert!(cut > 0.3, "Apply changed the ground: {cut}");
        assert!(data.paint().iter().any(|w| w[1] > 0), "and painted it");
        let changed = smooth_back(
            &mut data,
            &placement,
            &line,
            &path,
            [Some(1), None],
            &|_| false,
        );
        assert!(changed > 0);
        // On an even slope the land either side runs straight across, so
        // the slope comes back, and so does its paint.
        let left = off(&data, &before, &placement);
        assert!(left < 0.05, "left {left} off the slope");
        assert!(
            data.paint().iter().all(|w| w[1] == 0),
            "the road's paint is gone"
        );
    }

    #[test]
    fn ground_another_road_keeps_is_left_alone() {
        let (mut data, placement, path) = slope();
        let line = across(&placement);
        apply_line(&mut data, &placement, &line, &path, None, None);
        let applied = data.heights().to_vec();
        smooth_back(&mut data, &placement, &line, &path, [None, None], &|_| true);
        assert_eq!(data.heights(), &applied[..]);
    }
}
