//! Putting the ground back where a road was (Paul's choice, 2026-12-25:
//! "removing a road smooths its ground back"). Apply levels a strip along a
//! road and paints it; when the road is deleted or moved off it, the strip
//! is laid again between the land on either side ([`smooth_back`]), and the
//! road's paint is taken off it, so no flat trench or painted band is left.
//!
//! Since 2026-12-29 the terrain keeps what the ground was before its roads
//! ([`keep_what_was`], `axcenity_core::kept_ground`), and [`lay_back`]
//! puts that back, painted plants and trees too. For ground a road laid
//! before then, nothing was kept, so the strip is made from what's beside
//! it: across the road, straight from the land
//! just past one side to the land just past the other, eased into the
//! ground round it over the last `EDGE_BLEND` units of its reach. A ridge
//! the road cut through comes back as a saddle between its banks, not as
//! the ridge.

use std::collections::HashSet;

use axcenity_core::kept_ground::{GroundSample, KeptSample};
use axcenity_core::{FoliageInstance, SampleRect, TerrainData};
use axcenity_terrain::Placement;
use axcenity_terrain::brush::{Operation, paint_sample};
use axcenity_terrain::noise::smoothstep;
use glam::{Vec2, Vec3};

use crate::elevation::nearest_on;
use crate::paths::{PathSettings, rect_around, solid_ground_y};
use crate::plan_index::{self, LineBlocks};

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

/// One sample of `data` as [`kept_ground`](axcenity_core::kept_ground)
/// keeps it.
fn sample_of(data: &TerrainData, index: usize) -> GroundSample {
    GroundSample {
        height: data.heights()[index],
        paint: data.paint()[index],
        mown: data.mown().get(index).copied().unwrap_or(0),
        hole: data.holes().get(index).copied().unwrap_or(false),
    }
}

/// Keeps in `after` (a road's Apply on `before`) what each sample it
/// changed was before any road changed it, and what the road laid there,
/// and the painted plants and trees it took away
/// ([`axcenity_core::kept_ground`]). A sample already kept keeps what it
/// was before; only what's laid there now changes.
pub fn keep_what_was(before: &TerrainData, after: &mut TerrainData) {
    if before.size() != after.size() {
        return;
    }
    let count = before.heights().len();
    let changed: Vec<usize> = (0..count)
        .filter(|&index| sample_of(before, index) != sample_of(after, index))
        .collect();
    let gone: Vec<FoliageInstance> = before
        .foliage()
        .iter()
        .filter(|item| !after.foliage().contains(item))
        .cloned()
        .collect();
    if changed.is_empty() && gone.is_empty() {
        return;
    }
    let laid: Vec<(usize, GroundSample, GroundSample)> = changed
        .into_iter()
        .map(|index| (index, sample_of(before, index), sample_of(after, index)))
        .collect();
    let kept = after.kept_ground_mut();
    for (index, was, now) in laid {
        kept.samples
            .entry(index as u32)
            .and_modify(|sample| sample.laid = now)
            .or_insert(KeptSample {
                before: was,
                laid: now,
            });
    }
    for item in gone {
        if !kept.foliage.contains(&item) {
            kept.foliage.push(item);
        }
    }
}

/// What [`lay_back`] did along a road.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaidBack {
    /// The samples it went through (put back, or left as edited since and
    /// forgotten), by index: [`smooth_back`] leaves them alone.
    pub handled: HashSet<usize>,
    /// How many of them it put back as they were before the road.
    pub restored: usize,
    /// How many painted plants and trees it put back.
    pub foliage: usize,
}

/// Puts back the ground `data` kept from before roads along `line`, where
/// `path` was laid, within its reach: each kept sample still as the road
/// laid it goes back to what it was before (one sculpted or painted since
/// keeps that), and each painted plant or tree it took away stands again.
/// Leaves alone (still kept) the ground `kept` says another road still
/// lays. Ground nothing was kept for, such as a road's laid before the
/// ground was kept, is left for [`smooth_back`].
pub fn lay_back(
    data: &mut TerrainData,
    placement: &Placement,
    line: &[Vec3],
    path: &PathSettings,
    kept: &dyn Fn(Vec2) -> bool,
) -> LaidBack {
    lay_back_within(data, placement, line, kept, reach(path))
}

/// [`lay_back`] out to `reach` from `line`: a raised road's sloped sides
/// reach farther than its strip and falloff ([`paths::laid_reach`]).
///
/// [`paths::laid_reach`]: crate::paths::laid_reach
pub fn lay_back_within(
    data: &mut TerrainData,
    placement: &Placement,
    line: &[Vec3],
    kept: &dyn Fn(Vec2) -> bool,
    reach: f32,
) -> LaidBack {
    let mut back = LaidBack::default();
    if line.is_empty() || data.kept_ground().is_empty() {
        return back;
    }
    let (size_x, _) = data.size();
    // Most kept samples are other roads': passed over from the line's
    // blocks' boxes, not measured (a whole town's, measured against every
    // segment, took a second of a let go).
    let blocks = LineBlocks::new(line);
    let near = |at: Vec2| {
        // (A box at `reach` exactly could still hold a point at `reach`.)
        !blocks.all_farther_than(at, reach + 1e-3)
            && plan_index::nearest_on(line, &blocks, at).is_some_and(|(away, ..)| away <= reach)
    };
    let mut put = Vec::new();
    for (&index, sample) in &data.kept_ground().samples {
        let index = index as usize;
        let (x, z) = (index % size_x, index / size_x);
        let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
        if !near(at) || kept(at) {
            continue;
        }
        back.handled.insert(index);
        if sample_of(data, index) == sample.laid {
            put.push((index, sample.before));
        }
    }
    let plants: Vec<FoliageInstance> = data
        .kept_ground()
        .foliage
        .iter()
        .filter(|item| {
            let at = placement.to_world_xz(data, Vec2::new(item.x, item.z));
            near(at) && !kept(at)
        })
        .cloned()
        .collect();
    if back.handled.is_empty() && plants.is_empty() {
        return back;
    }
    if let Some(rect) = rect_of(&back.handled, size_x) {
        let (heights, paints) = data.both_mut_in(rect);
        for &(index, was) in &put {
            heights[index] = was.height;
            paints[index] = was.paint;
        }
        if put
            .iter()
            .any(|(index, was)| was.mown != data.mown().get(*index).copied().unwrap_or(0))
        {
            let mown = data.mown_mut_in(rect);
            for &(index, was) in &put {
                if let Some(slot) = mown.get_mut(index) {
                    *slot = was.mown;
                }
            }
        }
        if put
            .iter()
            .any(|(index, was)| was.hole != data.holes().get(*index).copied().unwrap_or(false))
        {
            let holes = data.holes_mut_in(rect);
            for &(index, was) in &put {
                if let Some(slot) = holes.get_mut(index) {
                    *slot = was.hole;
                }
            }
        }
    }
    back.restored = put.len();
    for item in &plants {
        if !data.foliage().contains(item) {
            data.foliage_mut().push(item.clone());
            back.foliage += 1;
        }
    }
    let ground = data.kept_ground_mut();
    for index in &back.handled {
        ground.samples.remove(&(*index as u32));
    }
    ground.foliage.retain(|item| !plants.contains(item));
    back
}

/// The samples of `data` (`size_x` across) round `indices`, if any.
fn rect_of(indices: &HashSet<usize>, size_x: usize) -> Option<SampleRect> {
    let mut rect: Option<(usize, usize, usize, usize)> = None;
    for &index in indices {
        let (x, z) = (index % size_x, index / size_x);
        rect = Some(match rect {
            None => (x, z, x + 1, z + 1),
            Some((x0, z0, x1, z1)) => (x0.min(x), z0.min(z), x1.max(x + 1), z1.max(z + 1)),
        });
    }
    rect.map(|(x0, z0, x1, z1)| SampleRect::new(x0, z0, x1, z1))
}

/// Whether `path`'s Apply along `line` sets the ground at world `at`
/// (X, Z) all by itself: within its levelled strip. What the editor keeps
/// when another road is taken away beside it. Its falloff isn't kept: Apply
/// eases it from the ground there, so it's put back first and the road
/// laid again over it.
pub fn lays_ground_at(line: &[Vec3], path: &PathSettings, at: Vec2) -> bool {
    path.flatten && nearest_on(line, at).is_some_and(|(away, ..)| away <= path.level_span())
}

/// [`lays_ground_at`], for a line in `blocks` ([`LineBlocks::new`]):
/// what's far from every block is told without measuring.
pub fn lays_ground_at_in(
    line: &[Vec3],
    blocks: &LineBlocks,
    path: &PathSettings,
    at: Vec2,
) -> bool {
    let span = path.level_span();
    path.flatten
        && !blocks.all_farther_than(at, span + 1e-3)
        && plan_index::nearest_on(line, blocks, at).is_some_and(|(away, ..)| away <= span)
}

/// The ground under each point of `line` as it was before the roads laid
/// on it (kept, where a road changed it), in world height: for
/// [`paths::laid_reach`](crate::paths::laid_reach) once the road is laid.
pub fn ground_before(data: &TerrainData, placement: &Placement, line: &[Vec3]) -> Vec<Option<f32>> {
    let (size_x, size_z) = data.size();
    let kept = &data.kept_ground().samples;
    line.iter()
        .map(|p| {
            let grid = placement.to_grid(data, p.x, p.z);
            let inside = grid.x >= 0.0
                && grid.y >= 0.0
                && grid.x <= (size_x - 1) as f32
                && grid.y <= (size_z - 1) as f32;
            if !inside {
                return None;
            }
            let index = grid.y.round() as usize * size_x + grid.x.round() as usize;
            let height = kept
                .get(&(index as u32))
                .map_or(data.heights()[index], |sample| sample.before.height);
            Some(placement.world_y(height))
        })
        .collect()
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

    /// A bumpy slope (which a straight line between banks can't give
    /// back), a painted tree on the road's line and one well off it.
    fn bumpy() -> (TerrainData, Placement, PathSettings) {
        let (mut data, placement, mut path) = slope();
        let all = data.bounds();
        let heights = data.heights_mut_in(all);
        for (i, height) in heights.iter_mut().enumerate() {
            *height += 0.01 * ((i % 7) as f32 - 3.0);
        }
        path.clear_scatter = true;
        for x in [64.0, 10.0] {
            data.foliage_mut().push(FoliageInstance {
                source: axcenity_core::FoliageSource::Plant(axcenity_core::FoliagePlant::Grass),
                x,
                z: 64.0,
                yaw: 0.0,
                scale: 1.0,
                collide: true,
                lean: 0.0,
                sink: 0.0,
                shadow: true,
            });
        }
        (data, placement, path)
    }

    #[test]
    fn the_ground_kept_from_before_a_road_goes_back_as_it_was_trees_and_all() {
        let (mut data, placement, path) = bumpy();
        let before = data.clone();
        let line = across(&placement);
        let mut laid = data.clone();
        apply_line(&mut laid, &placement, &line, &path, Some(1), None);
        keep_what_was(&data, &mut laid);
        assert!(off(&laid, before.heights(), &placement) > 0.3);
        assert_eq!(laid.foliage().len(), 1, "the tree on the line was cleared");
        assert!(!laid.kept_ground().samples.is_empty());
        // Applied again (another leg, a drag): what it was before stays.
        let again = laid.clone();
        apply_line(&mut laid, &placement, &line, &path, Some(1), None);
        keep_what_was(&again, &mut laid);
        data = laid;

        let back = lay_back(&mut data, &placement, &line, &path, &|_| false);
        assert!(back.restored > 0);
        assert_eq!(back.foliage, 1);
        assert_eq!(data.heights(), before.heights(), "every bump as it was");
        assert_eq!(data.paint(), before.paint());
        assert_eq!(data.foliage().len(), 2);
        assert!(data.kept_ground().is_empty(), "nothing left kept");
    }

    #[test]
    fn ground_sculpted_since_the_road_or_another_road_keeps_is_left_as_it_is() {
        let (mut data, placement, path) = bumpy();
        let line = across(&placement);
        let before = data.clone();
        apply_line(&mut data, &placement, &line, &path, None, None);
        keep_what_was(&before, &mut data);
        // Sculpted after the road: sample (64, 60) is raised.
        let (size_x, _) = data.size();
        let sculpted = 60 * size_x + 64;
        let all = data.bounds();
        data.heights_mut_in(all)[sculpted] += 0.05;
        let edited = data.heights()[sculpted];
        // Another road lays the ground at Z under -20.
        let other = |at: Vec2| at.y < -20.0;
        let applied = data.clone();
        lay_back(&mut data, &placement, &line, &path, &other);
        assert_eq!(data.heights()[sculpted], edited, "the sculpting is kept");
        let mut kept_by_other = 0;
        for (index, (now, was)) in data.heights().iter().zip(applied.heights()).enumerate() {
            let at = placement.to_world_xz(
                &data,
                Vec2::new((index % size_x) as f32, (index / size_x) as f32),
            );
            if other(at) {
                assert_eq!(now, was, "the other road's ground stays");
                kept_by_other += 1;
            }
        }
        assert!(kept_by_other > 0);
        // And is still kept, for when that road goes too.
        assert!(!data.kept_ground().samples.is_empty());
    }

    #[test]
    fn lays_ground_at_tells_the_same_from_a_lines_blocks() {
        let (_, placement, path) = slope();
        // A bending line, so some blocks' boxes are near and some far.
        let line: Vec<Vec3> = across(&placement)
            .into_iter()
            .map(|p| Vec3::new((p.z * 0.08).sin() * 20.0, p.y, p.z))
            .collect();
        let blocks = LineBlocks::new(&line);
        let span = path.level_span();
        let mut near = 0;
        for x in -60..=60 {
            for z in -60..=60 {
                let at = Vec2::new(x as f32 * 0.5, z as f32);
                let plain = lays_ground_at(&line, &path, at);
                assert_eq!(lays_ground_at_in(&line, &blocks, &path, at), plain, "{at}");
                near += usize::from(plain);
            }
        }
        assert!(near > 100 && span > 0.0, "some of it is near");
    }
}
