//! The still-group cache of the ray traced scene (PI-18,
//! `docs/rendering/ray-tracing.md`): a group of small still items
//! (`ray_groups.rs`) that nothing about has changed since the last frame
//! is taken whole, its rows as they were, and none of its items is worked
//! out again.
//!
//! A frame's draws come as the list's own items, then each kept group of
//! the draw list (`DrawList::chunks`, a [`Cluster`]) together: a *run*.
//! What the ray traced scene makes of a run's items depends on its draws
//! (which items, their level of detail, fade and shadow), on the meshes the
//! GPU has, and on the camera only through a few distances: the ray tracing
//! distance, how far swaying plants bend, how far rays pass through holes,
//! where a small plant's shadow thins out, and the square of ground a still
//! item is grouped by. A run is *clean* when its draws are the ones of the
//! last frame, every mesh it looked at is as it was, and its whole ball is
//! on one side of each of those distances, as it was, and each square of
//! ground its items could be grouped by is as far as it was (near enough or
//! not): then each of its items comes out exactly as it did.
//!
//! A group traced last frame is reused when every run that fed it is clean
//! and in the same order, and no item that isn't clean could join its
//! square. Its items' draws are then passed over, and its slots, cut-out
//! and surface rows are the ones kept; everything else is worked out as
//! before. The test `tests/ray_still_cache.rs` checks a frame with the
//! cache against one without, slot for slot. `AXCENITY_NO_RAY_GROUP_CACHE`
//! turns it off, to compare.

use std::sync::Arc;

use glam::Vec3;
use rustc_hash::{FxHashMap, FxHashSet};

use super::clusters::Cluster;
use super::lod::NO_CLUSTER;
use super::ray_cut_outs::CutOutRaw;
use super::ray_groups::{GroupKey, StillGroups, group_cell};
use super::ray_tracing::{
    BlasKey, SMALL_PLANT_RADIUS, Slot, SurfaceRaw, holes_reach, small_plant_shadow, sway_distance,
};
use super::{Draw, GpuMesh, MeshKey};
use crate::draw_list::DrawItem;

/// A run record nothing has used for this many frames is let go of, and
/// its hold on its items with it.
const FORGET_AFTER: u64 = 120;

/// A margin, in studs, kept from each distance a run's ball is tested
/// against: the ball's bounds and each item's own distance are worked out
/// in different orders, so they may round apart.
const MARGIN: f32 = 1.0 / 64.0;

/// Whether the cache is on (`AXCENITY_NO_RAY_GROUP_CACHE` turns it off).
pub(super) fn cache_on() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !*OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_RAY_GROUP_CACHE").is_some())
}

/// A frame's draws of one kept group, or of the list's own items.
#[derive(Clone, Copy)]
pub(super) struct Run {
    /// Its index in the frame's clusters, or [`NO_CLUSTER`].
    pub(super) cluster: u32,
    pub(super) start: u32,
    pub(super) end: u32,
}

/// Splits `draws` into runs: the list's own items, then each group's.
pub(super) fn runs(draws: &[Draw<'_>]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (index, draw) in draws.iter().enumerate() {
        let index = index as u32;
        match runs.last_mut() {
            Some(run) if run.cluster == draw.cluster => run.end = index + 1,
            _ => runs.push(Run {
                cluster: draw.cluster,
                start: index,
                end: index + 1,
            }),
        }
    }
    runs
}

/// What of a draw decides what the ray traced scene makes of it.
#[derive(Clone, Copy, PartialEq)]
struct DrawSig {
    at: u32,
    level: u32,
    lod: usize,
    fade: u32,
    shadow: u32,
    casts_shadow: bool,
}

impl DrawSig {
    fn of(draw: &Draw<'_>) -> Self {
        Self {
            at: draw.at,
            level: draw.level.map_or(u32::MAX, |level| level as u32),
            lod: draw
                .lod
                .map_or(0, |lod| Arc::as_ptr(lod).cast::<u8>() as usize),
            fade: draw.fade.to_bits(),
            shadow: draw.shadow.to_bits(),
            casts_shadow: draw.casts_shadow,
        }
    }
}

/// What one draw's working out looked at, kept for its run's record: the
/// meshes it asked the GPU for (and their versions, `None` for one not
/// there), and its ball where it reached the distance test.
#[derive(Clone, Copy, Default)]
pub(super) struct Seen {
    pub(super) keys: [Option<(MeshKey, Option<u64>)>; 2],
    pub(super) sphere: Option<(Vec3, f32)>,
}

/// How a run stood against the camera's distances: the same band means
/// each of its items comes out the same.
#[derive(Clone, Copy, PartialEq)]
struct Band {
    /// Every item within the ray tracing distance.
    within: bool,
    /// Every cut-out with holes near enough for rays to pass through them.
    holes: bool,
    /// The share of their shadow its small plants cast, the same for all.
    small: u32,
}

/// One run as the last frame that worked it out saw it.
struct RunRecord {
    /// Its items, held so their address stays theirs.
    items: Arc<[DrawItem]>,
    draws: Vec<DrawSig>,
    /// Every mesh its draws asked for, as the GPU had it.
    meshes: Vec<(MeshKey, Option<u64>)>,
    /// A ball holding every item it traced or found too far away.
    ball: (Vec3, f32),
    /// Each of those items' own ball and band, looked at when the run's
    /// ball is no longer in its band.
    balls: Vec<((Vec3, f32), Option<Band>)>,
    /// The box (across the ground) its items stand in.
    low: (f32, f32),
    high: (f32, f32),
    /// Whether each square of ground its box touches was far enough to
    /// group by (see [`squares`]).
    squares: Vec<bool>,
    /// Its band, if it was in one.
    band: Option<Band>,
    /// The camera and ray tracing distance it was worked out with: a run
    /// in no band is clean only seen from there again.
    seen_from: (Vec3, f32),
    any_holes: bool,
    any_sway: bool,
    any_small: bool,
    any_skinned: bool,
    /// Whether every item it traced had its BLAS.
    all_ready: bool,
    last_used: u64,
}

/// A group traced last frame, kept whole.
struct GroupRecord {
    /// The runs that fed it (by address), in order, each with its items'
    /// places among the run's draws.
    feeders: Vec<(usize, Vec<u32>)>,
    count: usize,
    print: u64,
    slots: Vec<Slot>,
    cut_outs: Vec<CutOutRaw>,
    surfaces: Vec<SurfaceRaw>,
    /// Its items' meshes, whose BLASes it keeps in use.
    meshes: Vec<BlasKey>,
}

/// A group traced this frame: its key, its items' draw indices (none if
/// taken whole), its rows among the slots, its fingerprint, and whether it
/// was taken whole.
pub(super) type Traced = (GroupKey, Vec<u32>, std::ops::Range<usize>, u64, bool);

/// A group taken whole this frame.
pub(super) struct Reused {
    pub(super) key: GroupKey,
    /// Where its first item is among the frame's draws.
    pub(super) first_draw: u32,
}

/// The frame's plan: which draws to work out, and which groups are taken
/// whole.
pub(super) struct Plan {
    pub(super) todo: Vec<u32>,
    pub(super) reused: Vec<Reused>,
    /// Each run's state.
    states: Vec<State>,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    /// The list's own items, or a run without a record that holds.
    Dirty,
    Clean,
    /// Clean and wholly past the ray tracing distance: nothing to trace.
    Out,
}

/// The still-group cache (see the module docs).
#[derive(Default)]
pub(super) struct StillCache {
    runs: FxHashMap<usize, RunRecord>,
    groups: FxHashMap<GroupKey, GroupRecord>,
    /// Whether the records hold surface rows.
    surfaces: bool,
    /// Turned off for tests that compare.
    pub(super) off: bool,
    /// Groups taken whole and their items, this frame.
    pub(super) reused: (u32, u32),
}

/// The address naming a cluster's items.
fn address(cluster: &Cluster) -> usize {
    Arc::as_ptr(cluster.items()).cast::<u8>() as usize
}

/// Walks every square of ground an item in the box from `low` to `high`
/// could be grouped by, telling `each` whether it is far enough from
/// `camera` to group by. An item's square (see [`group_cell`]) is the
/// largest of those holding it that is far enough, so items whose squares
/// all say the same as before are grouped as before.
fn squares(low: (f32, f32), high: (f32, f32), camera: Vec3, mut each: impl FnMut(bool) -> bool) {
    for exponent in 4..=20 {
        let side = 2.0_f32.powi(exponent);
        let (x0, x1) = ((low.0 / side).floor(), (high.0 / side).floor());
        let (z0, z1) = ((low.1 / side).floor(), (high.1 / side).floor());
        let mut x = x0;
        while x <= x1 {
            let mut z = z0;
            while z <= z1 {
                let across = ((x + 0.5) * side - camera.x).hypot((z + 0.5) * side - camera.z);
                if !each(across >= side) {
                    return;
                }
                z += 1.0;
            }
            x += 1.0;
        }
    }
}

/// What [`squares`] tells of the box now.
fn squares_of(low: (f32, f32), high: (f32, f32), camera: Vec3) -> Vec<bool> {
    let mut all = Vec::new();
    squares(low, high, camera, |far| {
        all.push(far);
        true
    });
    all
}

/// Whether [`squares`] tells of the box what it told before.
fn same_squares(low: (f32, f32), high: (f32, f32), camera: Vec3, before: &[bool]) -> bool {
    let mut at = 0;
    let mut same = true;
    squares(low, high, camera, |far| {
        same = before.get(at) == Some(&far);
        at += 1;
        same
    });
    same && at == before.len()
}

/// `ball`'s band from `camera` within `reach`, if each of the distances
/// passes it by.
fn band_of(
    (center, radius): (Vec3, f32),
    camera: Vec3,
    reach: f32,
    (any_holes, any_sway, any_small): (bool, bool, bool),
) -> Option<Band> {
    let distance = center.distance(camera);
    let (low, high) = (distance - radius - MARGIN, distance + radius + MARGIN);
    if high > reach {
        return (low > reach).then_some(Band {
            within: false,
            holes: false,
            small: 0,
        });
    }
    let holes = if !any_holes || low > holes_reach() {
        false
    } else if high <= holes_reach() {
        true
    } else {
        return None;
    };
    if any_sway && low <= sway_distance() {
        return None;
    }
    let small = if any_small {
        let (near, far) = (small_plant_shadow(low), small_plant_shadow(high));
        if near != far {
            return None;
        }
        near.to_bits()
    } else {
        0
    };
    Some(Band {
        within: true,
        holes,
        small,
    })
}

impl StillCache {
    /// Works out which of `draws` to work out this frame and which groups
    /// to take whole, marking those groups traced in `groups` (after its
    /// `begin`). `mesh` finds an uploaded mesh.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan<'a>(
        &mut self,
        (draws, clusters, runs): (&[Draw<'a>], &[&Cluster], &[Run]),
        (camera, reach, surfaces, frame): (Vec3, f32, bool, u64),
        mesh: &impl Fn(MeshKey) -> Option<&'a GpuMesh>,
        groups: &mut StillGroups,
        usable: bool,
    ) -> Plan {
        self.reused = (0, 0);
        let everything = || Plan {
            todo: (0..draws.len() as u32).collect(),
            reused: Vec::new(),
            states: vec![State::Dirty; runs.len()],
        };
        if self.off || !usable {
            self.runs.clear();
            self.groups.clear();
            return everything();
        }
        if self.surfaces != surfaces {
            self.surfaces = surfaces;
            self.groups.clear();
        }
        let states: Vec<State> = runs
            .iter()
            .map(|run| self.state_of(run, (draws, clusters), (camera, reach), mesh))
            .collect();
        // The squares something not clean could be grouped in.
        let mut open: FxHashSet<[i32; 3]> = FxHashSet::default();
        for (run, state) in runs.iter().zip(&states) {
            if *state != State::Dirty {
                continue;
            }
            for draw in &draws[run.start as usize..run.end as usize] {
                let at = match clusters.get(draw.cluster as usize) {
                    Some(cluster) => cluster.transforms[draw.at as usize],
                    None => draw.item.transform,
                };
                open.insert(group_cell(at.w_axis.truncate(), camera));
            }
        }
        // Each run's place this frame, by address.
        let place_of: FxHashMap<usize, usize> = runs
            .iter()
            .enumerate()
            .filter_map(|(place, run)| Some((address(clusters.get(run.cluster as usize)?), place)))
            .collect();
        let mut skip = vec![false; draws.len()];
        let mut reused = Vec::new();
        for (key, record) in &self.groups {
            if open.contains(&key.3) {
                continue;
            }
            let places: Option<Vec<usize>> = record
                .feeders
                .iter()
                .map(|(run, _)| {
                    let place = *place_of.get(run)?;
                    (states[place] == State::Clean).then_some(place)
                })
                .collect();
            let Some(places) = places else {
                continue;
            };
            if !places.is_sorted() || !groups.keep(key, (record.count, record.print), frame) {
                continue;
            }
            for (&place, (_, offsets)) in places.iter().zip(&record.feeders) {
                let start = runs[place].start as usize;
                for &offset in offsets {
                    skip[start + offset as usize] = true;
                }
            }
            let first = &record.feeders[0];
            reused.push(Reused {
                key: *key,
                first_draw: runs[places[0]].start + first.1[0],
            });
            self.reused.0 += 1;
            self.reused.1 += record.count as u32;
        }
        reused.sort_unstable_by_key(|reused| reused.first_draw);
        let mut todo = Vec::with_capacity(draws.len());
        for (run, state) in runs.iter().zip(&states) {
            if *state == State::Out {
                continue;
            }
            todo.extend((run.start..run.end).filter(|&index| !skip[index as usize]));
        }
        Plan {
            todo,
            reused,
            states,
        }
    }

    /// Whether `run` is clean (see the module docs).
    fn state_of<'a>(
        &self,
        run: &Run,
        (draws, clusters): (&[Draw<'a>], &[&Cluster]),
        (camera, reach): (Vec3, f32),
        mesh: &impl Fn(MeshKey) -> Option<&'a GpuMesh>,
    ) -> State {
        let Some(cluster) = clusters.get(run.cluster as usize) else {
            return State::Dirty;
        };
        let Some(record) = self.runs.get(&address(cluster)) else {
            return State::Dirty;
        };
        let range = run.start as usize..run.end as usize;
        if record.any_skinned
            || !record.all_ready
            || !Arc::ptr_eq(&record.items, cluster.items())
            || record.draws.len() != range.len()
        {
            return State::Dirty;
        }
        let kinds = (record.any_holes, record.any_sway, record.any_small);
        let band = band_of(record.ball, camera, reach, kinds);
        // The whole run in the band it was in (or, in none, seen from
        // where it was), else each of its items in its own.
        let whole = band == record.band && (band.is_some() || record.seen_from == (camera, reach));
        if !whole
            && !record
                .balls
                .iter()
                .all(|&(ball, was)| was.is_some() && band_of(ball, camera, reach, kinds) == was)
        {
            return State::Dirty;
        }
        let out = whole && band.is_some_and(|band| !band.within);
        if !out && !same_squares(record.low, record.high, camera, &record.squares) {
            return State::Dirty;
        }
        if !draws[range]
            .iter()
            .zip(&record.draws)
            .all(|(draw, was)| DrawSig::of(draw) == *was)
        {
            return State::Dirty;
        }
        if !record
            .meshes
            .iter()
            .all(|&(key, version)| mesh(key).map(|gpu| gpu.version) == version)
        {
            return State::Dirty;
        }
        if out { State::Out } else { State::Clean }
    }

    /// Notes what this frame made of its runs and groups for the next.
    /// `seen` is what each of the plan's `todo` draws looked at, `ready`
    /// whether each traced draw (by draw index) had its BLAS; `traced`
    /// lists the groups traced this frame with their items' draw indices
    /// and slots, and `rows` are the frame's slot rows.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        plan: &Plan,
        (draws, clusters, runs): (&[Draw<'_>], &[&Cluster], &[Run]),
        (camera, reach, frame): (Vec3, f32, u64),
        (seen, unready): (&[Seen], &FxHashSet<u32>),
        traced: &[Traced],
        (slots, cut_outs, surfaces): (&[Slot], &[CutOutRaw], &[SurfaceRaw]),
    ) {
        if self.off {
            return;
        }
        debug_assert_eq!(plan.todo.len(), seen.len());
        for (run, state) in runs.iter().zip(&plan.states) {
            let Some(cluster) = clusters.get(run.cluster as usize) else {
                continue;
            };
            let address = address(cluster);
            if *state != State::Dirty {
                if let Some(record) = self.runs.get_mut(&address) {
                    record.last_used = frame;
                }
                continue;
            }
            let range = run.start..run.end;
            // A run worked out whole is in the plan's todo in one piece.
            let first = plan.todo.partition_point(|&index| index < run.start);
            let seen = &seen[first..first + range.len()];
            let mut meshes: Vec<(MeshKey, Option<u64>)> = Vec::new();
            let (mut low_ball, mut high_ball) =
                (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
            let mut balls = Vec::new();
            let (mut low, mut high) = (
                (f32::INFINITY, f32::INFINITY),
                (f32::NEG_INFINITY, f32::NEG_INFINITY),
            );
            let (mut any_holes, mut any_sway, mut any_small) = (false, false, false);
            let mut all_ready = true;
            for (index, one) in range.clone().zip(seen) {
                let draw = &draws[index as usize];
                debug_assert_eq!(plan.todo[first + (index - run.start) as usize], index);
                let at = draw.at as usize;
                let position = cluster.transforms[at].w_axis.truncate();
                low = (low.0.min(position.x), low.1.min(position.z));
                high = (high.0.max(position.x), high.1.max(position.z));
                any_sway |= draw.item.sway.is_some();
                for (key, version) in one.keys.into_iter().flatten() {
                    if !meshes.contains(&(key, version)) {
                        meshes.push((key, version));
                    }
                }
                if let Some((center, radius)) = one.sphere {
                    low_ball = low_ball.min(center - Vec3::splat(radius));
                    high_ball = high_ball.max(center + Vec3::splat(radius));
                    balls.push((center, radius));
                    let kind = cluster.ray_kinds[at];
                    any_holes |= kind.holes;
                    any_small |= kind.cut_out && radius <= SMALL_PLANT_RADIUS;
                }
                all_ready &= !unready.contains(&index);
            }
            let center = if balls.is_empty() {
                Vec3::ZERO
            } else {
                (low_ball + high_ball) * 0.5
            };
            let radius = balls
                .iter()
                .map(|&(at, radius)| at.distance(center) + radius)
                .fold(0.0, f32::max);
            let ball = (center, radius);
            let kinds = (any_holes, any_sway, any_small);
            let band = if balls.is_empty() {
                None
            } else {
                band_of(ball, camera, reach, kinds)
            };
            let balls = balls
                .into_iter()
                .map(|ball| (ball, band_of(ball, camera, reach, kinds)))
                .collect();
            self.runs.insert(
                address,
                RunRecord {
                    items: cluster.items().clone(),
                    draws: draws[range.start as usize..range.end as usize]
                        .iter()
                        .map(DrawSig::of)
                        .collect(),
                    meshes,
                    ball,
                    balls,
                    low,
                    high,
                    squares: squares_of(low, high, camera),
                    band,
                    seen_from: (camera, reach),
                    any_holes,
                    any_sway,
                    any_small,
                    any_skinned: cluster.skinned.iter().any(|&skinned| skinned),
                    all_ready,
                    last_used: frame,
                },
            );
        }
        // Each draw's run, by index into `runs`.
        let run_of = |index: u32| runs.partition_point(|run| run.end <= index);
        let mut groups = FxHashMap::default();
        for (key, members, slot_range, print, was_reused) in traced {
            if *was_reused {
                if let Some(record) = self.groups.remove(key) {
                    groups.insert(*key, record);
                }
                continue;
            }
            let mut feeders: Vec<(usize, Vec<u32>)> = Vec::new();
            let mut ok = true;
            for &index in members {
                let run = &runs[run_of(index)];
                let Some(cluster) = clusters.get(run.cluster as usize) else {
                    ok = false;
                    break;
                };
                if run.cluster == NO_CLUSTER {
                    ok = false;
                    break;
                }
                let address = address(cluster);
                let offset = index - run.start;
                match feeders.last_mut() {
                    Some((last, offsets)) if *last == address => offsets.push(offset),
                    _ => feeders.push((address, vec![offset])),
                }
            }
            // A run feeds a group once, its items together.
            let mut addresses: Vec<usize> = feeders.iter().map(|(address, _)| *address).collect();
            addresses.sort_unstable();
            addresses.dedup();
            if !ok || addresses.len() != feeders.len() || feeders.is_empty() {
                continue;
            }
            let rows = slot_range.clone();
            let mut meshes: Vec<BlasKey> = Vec::new();
            for slot in &slots[rows.clone()] {
                if !meshes.contains(&slot.mesh) {
                    meshes.push(slot.mesh);
                }
            }
            groups.insert(
                *key,
                GroupRecord {
                    feeders,
                    count: members.len(),
                    print: *print,
                    slots: slots[rows.clone()].to_vec(),
                    cut_outs: cut_outs[rows.clone()].to_vec(),
                    surfaces: if surfaces.is_empty() {
                        Vec::new()
                    } else {
                        surfaces[rows].to_vec()
                    },
                    meshes,
                },
            );
        }
        self.groups = groups;
        self.runs
            .retain(|_, record| frame.saturating_sub(record.last_used) < FORGET_AFTER);
    }

    /// A reused group's rows.
    pub(super) fn rows(&self, key: &GroupKey) -> (&[Slot], &[CutOutRaw], &[SurfaceRaw]) {
        let record = &self.groups[key];
        (&record.slots, &record.cut_outs, &record.surfaces)
    }

    /// The meshes of the groups taken whole, whose BLASes stay in use.
    pub(super) fn reused_meshes<'r>(
        &'r self,
        reused: &'r [Reused],
    ) -> impl Iterator<Item = BlasKey> + 'r {
        reused
            .iter()
            .flat_map(|reused| self.groups[&reused.key].meshes.iter().copied())
    }

    /// How many items a reused group holds.
    pub(super) fn count(&self, key: &GroupKey) -> usize {
        self.groups[key].count
    }
}
