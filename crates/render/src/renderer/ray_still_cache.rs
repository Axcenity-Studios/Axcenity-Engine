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
//! cache against one without, slot for slot.
//!
//! It's off unless `AXCENITY_RAY_GROUP_CACHE=1`: on the desktop (R17,
//! 2026-12-06) it took 112 of Overgrown Street's 117 groups whole with the
//! camera standing, yet its checks, made on the frame's thread for every
//! draw, cost more than the parallel work they saved (the Ray traced scene
//! section 2.48 → 2.84 ms), and no scene's frame rate moved.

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

/// A margin, in units, kept from each distance a run's ball is tested
/// against: the ball's bounds and each item's own distance are worked out
/// in different orders, so they may round apart.
const MARGIN: f32 = 1.0 / 64.0;

/// Whether the cache is on: only with `AXCENITY_RAY_GROUP_CACHE=1` (see
/// the module docs).
pub(super) fn cache_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("AXCENITY_RAY_GROUP_CACHE").is_ok_and(|value| value.trim() == "1")
    })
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
    /// Each run noted for the next frame (see [`StillCache::misses`]).
    noting: Vec<bool>,
    /// Whether each draw is in a run noted: the draws whose [`Seen`] the
    /// cache is handed, in the order of `todo`.
    pub(super) noted: Vec<bool>,
    /// Whether each draw is in a run with a record of this frame (clean or
    /// noted): only a group of such draws can be noted.
    pub(super) recorded: Vec<bool>,
    /// Groups whose runs were all clean but that weren't taken, something
    /// else changing in their square (see [`StillCache::blocked`]).
    blocked: FxHashSet<GroupKey>,
    /// Whether the cache is on.
    on: bool,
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
    /// Whether it's off: unless [`cache_on`], or turned off by a test
    /// that compares.
    pub(super) off: bool,
    /// Groups taken whole and their items, this frame.
    pub(super) reused: (u32, u32),
    /// Runs found changed frame after frame (a camera walking through
    /// them): how many times in a row, and the frame they are noted again
    /// from. Noting what a run looked at costs a little each item, so one
    /// that keeps changing is noted only every so often (every 16th frame
    /// at most), and has no record in between.
    misses: FxHashMap<usize, (u32, u64)>,
    /// Groups that could have been taken but for something else changing
    /// in their square (the list's own items: a crate carried across it),
    /// counted and noted as runs that keep changing are: noting a group
    /// copies its rows.
    blocked: FxHashMap<GroupKey, (u32, u64)>,
    /// The camera of the last frame: while it stands, every run that
    /// changed is noted at once.
    last_camera: Vec3,
    /// Whether the camera moved into the last frame.
    moved: bool,
    /// Frames in a row that took little whole, and how many times the
    /// cache has rested since one took more.
    fruitless: (u32, u32),
    /// The frame the cache rests until: checking every run's draws costs a
    /// little each draw, wasted while little is taken (a camera walking
    /// through swaying grass; groups whose squares hold the list's own
    /// items). It wakes early when the camera stops.
    rests_until: u64,
}

/// Frames that take little whole before the cache first rests, then
/// after each rest.
const FRUITLESS_FRAMES: [u32; 2] = [8, 2];

/// A frame takes enough whole when the items of the groups it takes are at
/// least this share of the draws it still works out (one in this many).
const FRUITFUL_SHARE: usize = 4;

/// The longest wait between notes of a run that keeps changing, as a power
/// of two frames.
const MOST_MISSES: u32 = 4;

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
    /// A cache, on only if [`cache_on`].
    pub(super) fn new() -> Self {
        Self {
            off: !cache_on(),
            ..Self::default()
        }
    }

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
            noting: vec![false; runs.len()],
            noted: Vec::new(),
            recorded: Vec::new(),
            blocked: FxHashSet::default(),
            on: false,
        };
        let standing = std::mem::replace(&mut self.last_camera, camera) == camera;
        let moved_before = std::mem::replace(&mut self.moved, !standing);
        let stopped = standing && moved_before;
        if stopped {
            self.rests_until = 0;
        }
        if self.off || !usable || frame < self.rests_until {
            self.runs.clear();
            self.groups.clear();
            self.misses.clear();
            self.blocked.clear();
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
        // A run that changed is noted when it's due, or at once when the
        // camera stands.
        let noting: Vec<bool> = runs
            .iter()
            .zip(&states)
            .map(|(run, state)| {
                *state == State::Dirty
                    && clusters.get(run.cluster as usize).is_some_and(|cluster| {
                        standing
                            || self
                                .misses
                                .get(&address(cluster))
                                .is_none_or(|&(_, due)| frame >= due)
                    })
            })
            .collect();
        // Each run's place this frame, by address.
        let place_of: FxHashMap<usize, usize> = runs
            .iter()
            .enumerate()
            .filter_map(|(place, run)| Some((address(clusters.get(run.cluster as usize)?), place)))
            .collect();
        // The groups whose runs are all clean, in order, with their places.
        let candidates: Vec<(&GroupKey, Vec<usize>)> = self
            .groups
            .iter()
            .filter_map(|(key, record)| {
                let places: Vec<usize> = record
                    .feeders
                    .iter()
                    .map(|(run, _)| {
                        let place = *place_of.get(run)?;
                        (states[place] == State::Clean).then_some(place)
                    })
                    .collect::<Option<_>>()?;
                places.is_sorted().then_some((key, places))
            })
            .collect();
        // Where something not clean could be grouped: the squares of the
        // list's own items, and the boxes of the changed groups' items.
        let mut open: FxHashSet<[i32; 3]> = FxHashSet::default();
        let mut open_boxes: Vec<[f32; 4]> = Vec::new();
        if !candidates.is_empty() {
            for (run, state) in runs.iter().zip(&states) {
                if *state != State::Dirty {
                    continue;
                }
                if let Some(cluster) = clusters.get(run.cluster as usize) {
                    open_boxes.push(cluster.ground);
                    continue;
                }
                for draw in &draws[run.start as usize..run.end as usize] {
                    open.insert(group_cell(draw.item.transform.w_axis.truncate(), camera));
                }
            }
        }
        let taken = |&[exponent, x, z]: &[i32; 3]| {
            let side = 2.0_f32.powi(exponent);
            let square = |low: f32, high: f32, at: i32| {
                (low / side).floor() as i32 <= at && at <= (high / side).floor() as i32
            };
            !open.contains(&[exponent, x, z])
                && !open_boxes.iter().any(|ground| {
                    square(ground[0], ground[2], x) && square(ground[1], ground[3], z)
                })
        };
        let mut skip = vec![false; draws.len()];
        let mut reused = Vec::new();
        let mut blocked = FxHashSet::default();
        for (key, places) in candidates {
            let record = &self.groups[key];
            if !taken(&key.3) {
                blocked.insert(*key);
                continue;
            }
            if !groups.keep(key, (record.count, record.print), frame) {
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
        // Rest a while (longer each time) when little has been taken whole
        // (fewer items than a quarter of the draws still worked out) for a few frames.
        let (fruitless, rests) = &mut self.fruitless;
        if (self.reused.1 as usize) * FRUITFUL_SHARE < todo.len() {
            *fruitless += 1;
            if *fruitless >= FRUITLESS_FRAMES[(*rests > 0) as usize] {
                self.rests_until = frame + (16 << (*rests).min(3));
                *fruitless = 0;
                *rests += 1;
            }
        } else {
            self.fruitless = (0, 0);
        }
        let mut noted = vec![false; draws.len()];
        let mut recorded = vec![false; draws.len()];
        for ((run, &noting), state) in runs.iter().zip(&noting).zip(&states) {
            let range = run.start as usize..run.end as usize;
            noted[range.clone()].fill(noting);
            recorded[range].fill(noting || *state == State::Clean);
        }
        Plan {
            todo,
            reused,
            states,
            noting,
            noted,
            recorded,
            blocked,
            on: true,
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
        // Where the next noted run's draws start among `seen`.
        let mut first = 0;
        for ((run, state), &noting) in runs.iter().zip(&plan.states).zip(&plan.noting) {
            let Some(cluster) = clusters.get(run.cluster as usize) else {
                continue;
            };
            let address = address(cluster);
            if *state != State::Dirty {
                if let Some(record) = self.runs.get_mut(&address) {
                    record.last_used = frame;
                }
                self.misses.remove(&address);
                continue;
            }
            // Changed again: noted only when due, with no record between.
            let misses = self.misses.entry(address).or_insert((0, 0));
            if !noting {
                self.runs.remove(&address);
                continue;
            }
            *misses = (misses.0 + 1, frame + (1 << misses.0.min(MOST_MISSES)));
            let range = run.start..run.end;
            // A run worked out whole is in the plan's todo in one piece,
            // and its draws are noted together.
            let seen = &seen[first..first + range.len()];
            first += range.len();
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
                self.blocked.remove(key);
                if let Some(record) = self.groups.remove(key) {
                    groups.insert(*key, record);
                }
                continue;
            }
            if plan.blocked.contains(key) {
                let misses = self.blocked.entry(*key).or_insert((0, 0));
                *misses = (misses.0 + 1, frame + (1 << misses.0.min(MOST_MISSES)));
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
            // Each run that fed it noted as it is now (one changed but not
            // noted has no record).
            if !ok
                || addresses.len() != feeders.len()
                || feeders.is_empty()
                || !addresses
                    .iter()
                    .all(|address| self.runs.contains_key(address))
            {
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
        self.misses
            .retain(|_, &mut (_, due)| frame.saturating_sub(due) < FORGET_AFTER);
        self.blocked
            .retain(|_, &mut (_, due)| frame.saturating_sub(due) < FORGET_AFTER);
    }

    /// Whether a group traced this frame and not taken whole is noted for
    /// the next: not when the cache is off, nor a group found blocked
    /// before it's due again (until it's next taken whole).
    pub(super) fn notes_group(&self, plan: &Plan, key: &GroupKey, frame: u64) -> bool {
        plan.on && self.blocked.get(key).is_none_or(|&(_, due)| frame >= due)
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
