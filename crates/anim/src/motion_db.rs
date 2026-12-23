//! The motion matching database (MM3): every frame of a Motion Set's clips
//! (and their mirrored copies) with a short feature vector, normalised, and
//! the search over it.
//!
//! Each frame's features, all in the character's own frame at that moment
//! (the MeshPart's, in the model file's space, before fitting):
//!
//! - where root motion will have taken it a third, two thirds and a whole
//!   second ahead, across the ground (6 numbers), and which way it will
//!   face then (6: a direction across the ground each);
//! - where its feet are (6) and how fast they move, the character's own
//!   travel included, so a planted foot is still (6);
//! - how fast its hips move, travel included (3).
//!
//! That's [`FEATURES`] numbers. Each group is scaled by the spread of its
//! numbers over the whole database, then by its weight from the Motion Set
//! ([`FeatureWeights`]), so a squared distance compares them fairly. The
//! search is brute force over every frame that may be picked (D5).
//!
//! A query takes its pose features from the frame playing now (the
//! database's own row) and its path from the predicted trajectory (MM2),
//! turned into the same frame by [`trajectory_features`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use axcenity_assets::{Assets, Rig, RigDefinitions};
use glam::{Mat4, Quat, Vec3};

use crate::animators::LoadedClip;
use crate::cleanup::PoseMirror;
use crate::clip::{Clip, RootMotion};
use crate::motion_set::{MotionSetFile, SearchKind};
use crate::retarget::{HumanBone, HumanoidMap};
use crate::trajectory::{TIMES, direction_of};

/// Numbers in each frame's features.
pub const FEATURES: usize = 27;

/// The feature groups: where each starts, how many numbers, and its name.
pub const GROUPS: [(usize, usize, &str); 5] = [
    (0, 6, "path"),
    (6, 6, "facing"),
    (12, 6, "foot positions"),
    (18, 6, "foot velocities"),
    (24, 3, "hip velocity"),
];

/// The least spread a feature group is scaled by: a tenth of a metre, of
/// a metre a second, or of a unit direction.
const MIN_SPREAD: f64 = 0.1;

/// Where the path features end (the rest come from the pose).
pub const TRAJECTORY_FEATURES: usize = 12;

/// One clip (or its mirrored copy) in the database.
#[derive(Clone, Debug)]
pub struct DbClip {
    pub path: String,
    pub clip: Arc<Clip>,
    pub tags: Vec<String>,
    pub mirrored: bool,
    /// Its first frame's index in [`MotionDatabase::frames`].
    pub first: usize,
    pub count: usize,
}

/// One frame of the database.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DbFrame {
    /// Its clip's index in [`MotionDatabase::clips`].
    pub clip: u32,
    /// Seconds into the clip.
    pub time: f32,
    /// It may be picked: not in a range the Motion Set leaves out.
    pub usable: bool,
}

/// The best frame a search found, and how far it was from the query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    pub frame: usize,
    pub cost: f32,
}

/// A Motion Set's frames and their features, for one skeleton.
#[derive(Clone, Debug)]
pub struct MotionDatabase {
    pub frame_rate: f64,
    pub clips: Vec<DbClip>,
    pub frames: Vec<DbFrame>,
    /// Normalised and weighted, [`FEATURES`] per frame.
    features: Vec<f32>,
    mean: [f32; FEATURES],
    scale: [f32; FEATURES],
    /// What a mirrored frame reflects travel across (the rig's side axis).
    pub mirror_normal: Vec3,
    /// Mirrors the skeleton's poses, for playing mirrored frames.
    pub mirror: PoseMirror,
    /// How [`search`](Self::search) goes (the set's `search`, MM6).
    pub search_kind: SearchKind,
    /// Boxes around runs of each clip's frames, for [`SearchKind::Boxes`]:
    /// one list of big boxes a clip, each holding its small ones.
    boxes: Vec<Vec<BigBox>>,
}

/// Frames in a small box, and in a big one (MM6).
const SMALL_BOX: usize = 16;
const BIG_BOX: usize = 64;

/// The smallest box around some consecutive frames' features.
#[derive(Clone, Debug)]
struct FeatureBox {
    first: usize,
    count: usize,
    min: [f32; FEATURES],
    max: [f32; FEATURES],
}

impl FeatureBox {
    fn around(features: &[f32], first: usize, count: usize) -> Self {
        let mut min = [f32::INFINITY; FEATURES];
        let mut max = [f32::NEG_INFINITY; FEATURES];
        for frame in first..first + count {
            let row = &features[frame * FEATURES..(frame + 1) * FEATURES];
            for ((min, max), value) in min.iter_mut().zip(&mut max).zip(row) {
                *min = min.min(*value);
                *max = max.max(*value);
            }
        }
        Self {
            first,
            count,
            min,
            max,
        }
    }

    /// The squared distance from `query` to the box's nearest point (no
    /// frame in it is nearer), or `bound` or more once it's that far.
    fn nearest(&self, query: &[f32; FEATURES], bound: f32) -> f32 {
        let mut cost = 0.0;
        for ((min, max), value) in self.min.iter().zip(&self.max).zip(query) {
            let d = (min - value).max(value - max).max(0.0);
            cost += d * d;
            if cost >= bound {
                break;
            }
        }
        cost
    }
}

/// A big box and the small boxes in it.
#[derive(Clone, Debug)]
struct BigBox {
    bounds: FeatureBox,
    small: Vec<FeatureBox>,
}

/// Boxes around each clip's frames, in order, so a search through them
/// meets frames in the same order as one through every frame.
fn boxes(clips: &[DbClip], features: &[f32]) -> Vec<Vec<BigBox>> {
    clips
        .iter()
        .map(|clip| {
            let end = clip.first + clip.count;
            (clip.first..end)
                .step_by(BIG_BOX)
                .map(|first| {
                    let count = BIG_BOX.min(end - first);
                    BigBox {
                        bounds: FeatureBox::around(features, first, count),
                        small: (first..first + count)
                            .step_by(SMALL_BOX)
                            .map(|small| {
                                let n = SMALL_BOX.min(first + count - small);
                                FeatureBox::around(features, small, n)
                            })
                            .collect(),
                    }
                })
                .collect()
        })
        .collect()
}

/// The skeleton's bones features are read from.
#[derive(Clone, Copy, Debug)]
struct FeatureBones {
    hips: usize,
    left_foot: usize,
    right_foot: usize,
}

impl FeatureBones {
    fn find(rig: &Rig, rigs: &RigDefinitions) -> Result<Self, String> {
        let (map, _) = HumanoidMap::for_skeleton(&rig.bones, rigs);
        let role = |role: HumanBone| {
            map.get(role)
                .ok_or_else(|| format!("its skeleton has no {} (motion matching follows the feet and hips): map it in a rig definition", role.name()))
        };
        Ok(Self {
            hips: role(HumanBone::Hips)?,
            left_foot: role(HumanBone::LeftFoot)?,
            right_foot: role(HumanBone::RightFoot)?,
        })
    }
}

impl MotionDatabase {
    /// Builds the database of `set` for `rig`. `load` reads a clip file
    /// (as [`crate::load_clip`] does). A clip that can't be read or bound
    /// is left out and its reason is in the returned list; a skeleton
    /// without hips and feet, or a set with nothing left, can't be built.
    pub fn build(
        set: &MotionSetFile,
        rig: &Rig,
        rigs: &RigDefinitions,
        mut load: impl FnMut(&str) -> Result<LoadedClip, String>,
    ) -> Result<(Self, Vec<String>), String> {
        let bones = FeatureBones::find(rig, rigs)?;
        let rate = set.rate();
        let mirror = PoseMirror::new(rig, rigs);
        let mut problems = Vec::new();
        let mut clips = Vec::new();
        let mut frames = Vec::new();
        let mut raw: Vec<[f32; FEATURES]> = Vec::new();
        for entry in &set.clips {
            let clip = match load(&entry.clip).and_then(|loaded| loaded.bind(Some(rig))) {
                Ok(clip) => Arc::new(clip),
                Err(why) => {
                    problems.push(format!("`{}` is left out: {why}", entry.clip));
                    continue;
                }
            };
            if clip.duration().is_nan() || clip.duration() <= 0.0 {
                problems.push(format!("`{}` is left out: it has no length", entry.clip));
                continue;
            }
            let copies: &[bool] = if entry.mirror {
                &[false, true]
            } else {
                &[false]
            };
            for &mirrored in copies {
                let rows = clip_features(&clip, rig, bones, rate, mirrored.then_some(&mirror));
                let index = clips.len() as u32;
                let first = frames.len();
                // A clip that doesn't loop has no path a whole second on
                // from its last second, so those frames aren't picked
                // (they still play, up to its end).
                let last = if clip.looping() {
                    f64::INFINITY
                } else {
                    clip.duration() - f64::from(TIMES[TIMES.len() - 1]) + 1e-6
                };
                for (time, row) in rows {
                    let time_s = f64::from(time);
                    let usable = time_s <= last
                        && !entry
                            .exclude
                            .iter()
                            .any(|[from, to]| time_s >= *from && time_s <= *to);
                    frames.push(DbFrame {
                        clip: index,
                        time,
                        usable,
                    });
                    raw.push(row);
                }
                clips.push(DbClip {
                    path: entry.clip.clone(),
                    clip: clip.clone(),
                    tags: entry.tags.clone(),
                    mirrored,
                    first,
                    count: frames.len() - first,
                });
            }
        }
        if frames.is_empty() {
            return Err(if problems.is_empty() {
                "it has no clips".to_owned()
            } else {
                format!("none of its clips can be used: {}", problems.join("; "))
            });
        }
        let (mean, scale) = normalisation(&raw, set.weights.by_group());
        let mut features = Vec::with_capacity(raw.len() * FEATURES);
        for row in &raw {
            for (n, value) in row.iter().enumerate() {
                features.push((value - mean[n]) * scale[n]);
            }
        }
        Ok((
            Self {
                frame_rate: rate,
                boxes: boxes(&clips, &features),
                clips,
                frames,
                features,
                mean,
                scale,
                mirror_normal: mirror.normal(),
                mirror,
                search_kind: set.search,
            },
            problems,
        ))
    }

    /// Frame `frame`'s normalised features.
    pub fn row(&self, frame: usize) -> &[f32] {
        &self.features[frame * FEATURES..(frame + 1) * FEATURES]
    }

    /// A query from the frame playing now (its pose features) and a path's
    /// raw [`trajectory_features`].
    pub fn query(&self, frame: usize, path: &[f32; TRAJECTORY_FEATURES]) -> [f32; FEATURES] {
        let mut query = [0.0; FEATURES];
        query.copy_from_slice(self.row(frame));
        for (n, value) in path.iter().enumerate() {
            query[n] = (value - self.mean[n]) * self.scale[n];
        }
        query
    }

    /// A query from a path alone: the pose features at the database's
    /// average, for when there's no frame playing yet.
    pub fn query_path(&self, path: &[f32; TRAJECTORY_FEATURES]) -> [f32; FEATURES] {
        let mut query = [0.0; FEATURES];
        for (n, value) in path.iter().enumerate() {
            query[n] = (value - self.mean[n]) * self.scale[n];
        }
        query
    }

    /// The closest frame to `query` that may be picked and whose clip
    /// `allowed` lets through, by squared distance; `None` if there's none.
    /// Searches as the set says ([`SearchKind`]); both ways find the same.
    pub fn search(
        &self,
        query: &[f32; FEATURES],
        allowed: impl Fn(&DbClip) -> bool,
    ) -> Option<Match> {
        match self.search_kind {
            SearchKind::BruteForce => self.search_every_frame(query, allowed),
            SearchKind::Boxes => self.search_by_boxes(query, allowed),
        }
    }

    /// [`search`](Self::search) through every frame.
    pub fn search_every_frame(
        &self,
        query: &[f32; FEATURES],
        allowed: impl Fn(&DbClip) -> bool,
    ) -> Option<Match> {
        let mut best: Option<Match> = None;
        for clip in &self.clips {
            if !allowed(clip) {
                continue;
            }
            self.search_frames(query, clip.first, clip.count, &mut best);
        }
        best
    }

    /// [`search`](Self::search) by boxes: the same frames in the same
    /// order, but a box no nearer than the best so far is skipped.
    pub fn search_by_boxes(
        &self,
        query: &[f32; FEATURES],
        allowed: impl Fn(&DbClip) -> bool,
    ) -> Option<Match> {
        let mut best: Option<Match> = None;
        for (clip, big_boxes) in self.clips.iter().zip(&self.boxes) {
            if !allowed(clip) {
                continue;
            }
            for big in big_boxes {
                let bound = best.map_or(f32::INFINITY, |best| best.cost);
                if big.bounds.nearest(query, bound) >= bound {
                    continue;
                }
                for small in &big.small {
                    let bound = best.map_or(f32::INFINITY, |best| best.cost);
                    if small.nearest(query, bound) >= bound {
                        continue;
                    }
                    self.search_frames(query, small.first, small.count, &mut best);
                }
            }
        }
        best
    }

    /// Frames `first..first + count` that may be picked, against `best`.
    fn search_frames(
        &self,
        query: &[f32; FEATURES],
        first: usize,
        count: usize,
        best: &mut Option<Match>,
    ) {
        for frame in first..first + count {
            if !self.frames[frame].usable {
                continue;
            }
            let row = self.row(frame);
            let bound = best.map_or(f32::INFINITY, |best| best.cost);
            let mut cost = 0.0;
            for n in 0..FEATURES {
                let d = row[n] - query[n];
                cost += d * d;
                if cost >= bound {
                    break;
                }
            }
            if cost < bound {
                *best = Some(Match { frame, cost });
            }
        }
    }

    /// How much each feature group adds to the distance between `query`
    /// and `frame`, in [`GROUPS`] order.
    pub fn costs(&self, query: &[f32; FEATURES], frame: usize) -> [f32; 5] {
        let row = self.row(frame);
        GROUPS.map(|(start, count, _)| {
            (start..start + count)
                .map(|n| (row[n] - query[n]).powi(2))
                .sum()
        })
    }

    /// How many numbers its features take, for the inspector.
    pub fn bytes(&self) -> usize {
        self.features.len() * std::mem::size_of::<f32>()
    }

    /// Frame `frame`'s path as raw [`trajectory_features`]: where its clip
    /// goes from there, in the model file's space (MM5 draws it beside the
    /// predicted path).
    pub fn path_of(&self, frame: usize) -> [f32; TRAJECTORY_FEATURES] {
        let row = self.row(frame);
        std::array::from_fn(|n| self.raw(n, row[n]))
    }

    /// The way the set's clips travel, on average, in the model file's
    /// space (across the ground, of length 1): what the editor's preview
    /// calls ahead. Straight back (-Z) when they don't travel one way.
    pub fn forward(&self) -> Vec3 {
        let last = TIMES.len() - 1;
        let mut sum = Vec3::ZERO;
        for frame in (0..self.frames.len()).filter(|&f| self.frames[f].usable) {
            let path = self.path_of(frame);
            let way = Vec3::new(path[last * 2], 0.0, path[last * 2 + 1]);
            if way.length() > 1e-3 {
                sum += way.normalize();
            }
        }
        if sum.length() > 1e-3 {
            sum.normalize()
        } else {
            Vec3::NEG_Z
        }
    }

    /// The raw (unscaled) value of feature `n` of a normalised `value`.
    pub fn raw(&self, n: usize, value: f32) -> f32 {
        if self.scale[n].abs() > 0.0 {
            value / self.scale[n] + self.mean[n]
        } else {
            self.mean[n]
        }
    }
}

/// Each frame of `clip` (sampled at `rate`, mirrored by `mirror` if given)
/// with its raw features, and its time in seconds.
fn clip_features(
    clip: &Clip,
    rig: &Rig,
    bones: FeatureBones,
    rate: f64,
    mirror: Option<&PoseMirror>,
) -> Vec<(f32, [f32; FEATURES])> {
    let duration = clip.duration();
    let looping = clip.looping();
    let count = if looping {
        ((duration * rate).round() as usize).max(1)
    } else {
        (duration * rate).floor() as usize + 1
    };
    let time_of = |i: usize| (i as f64 / rate).min(duration);
    let phase_of = |i: usize| i as f64 / rate / duration;
    // Where the character's frame is at each frame, from root motion, far
    // enough on for the path a second ahead.
    let ahead: Vec<usize> = TIMES
        .iter()
        .map(|t| ((f64::from(*t) * rate).round() as usize).max(1))
        .collect();
    let reach = count + ahead.last().copied().unwrap_or(1) + 1;
    let mut root = Vec::with_capacity(reach);
    let (mut at, mut yaw) = (Vec3::ZERO, 0.0_f32);
    root.push((at, yaw));
    for i in 1..reach {
        let mut step = clip.root_motion(rig, phase_of(i - 1), phase_of(i));
        if let Some(mirror) = mirror {
            step = mirror.motion(step);
        }
        at += Quat::from_rotation_y(yaw) * step.travel;
        yaw += step.yaw;
        root.push((at, yaw));
    }
    // Where the feet and hips are at each frame, held over where the root
    // started.
    let positions: Vec<[Vec3; 3]> = (0..count)
        .map(|i| {
            let mut pose = rig.rest_pose();
            clip.sample(phase_of(i), rig, &mut pose);
            if let Some(mirror) = mirror {
                pose = mirror.pose(rig, &pose);
            }
            let world = rig.world(&pose);
            let at = |bone: usize| world[bone].w_axis.truncate();
            [at(bones.left_foot), at(bones.right_foot), at(bones.hips)]
        })
        .collect();
    // Where the frame before the first was, for a loop (a pass back).
    let back = if looping {
        let mut step = clip.root_motion(rig, -phase_of(1), 0.0);
        if let Some(mirror) = mirror {
            step = mirror.motion(step);
        }
        Vec3::ZERO - Quat::from_rotation_y(-step.yaw) * step.travel
    } else {
        Vec3::ZERO
    };
    let neighbour = |i: usize, back: bool| -> usize {
        match (back, looping) {
            (true, true) => (i + count - 1) % count,
            (false, true) => (i + 1) % count,
            (true, false) => i.saturating_sub(1),
            (false, false) => (i + 1).min(count - 1),
        }
    };
    (0..count)
        .map(|i| {
            let (here, facing) = root[i];
            let into_frame = Quat::from_rotation_y(-facing);
            let mut row = [0.0; FEATURES];
            for (k, &steps) in ahead.iter().enumerate() {
                let (there, turned) = root[i + steps];
                let offset = into_frame * (there - here);
                row[k * 2] = offset.x;
                row[k * 2 + 1] = offset.z;
                let way = direction_of(turned - facing);
                row[6 + k * 2] = way.x;
                row[6 + k * 2 + 1] = way.z;
            }
            // Velocities by the frames either side (one side at the ends of
            // a clip that doesn't loop), the travel between them included.
            let (before, after) = (neighbour(i, true), neighbour(i, false));
            let span = if looping {
                2.0
            } else {
                (after - before) as f32
            };
            let seconds = span / rate as f32;
            let travel = {
                let (b, _) = root[if looping { i + 1 } else { after }];
                let a = if looping {
                    if i == 0 { back } else { root[i - 1].0 }
                } else {
                    root[before].0
                };
                into_frame * (b - a)
            };
            let travel = if seconds > 0.0 {
                travel / seconds
            } else {
                Vec3::ZERO
            };
            for (n, (now, (from, to))) in positions[i]
                .iter()
                .zip(positions[before].iter().zip(&positions[after]))
                .enumerate()
            {
                let velocity = if seconds > 0.0 {
                    (*to - *from) / seconds + travel
                } else {
                    Vec3::ZERO
                };
                if n < 2 {
                    row[12 + n * 3..12 + n * 3 + 3].copy_from_slice(&now.to_array());
                    row[18 + n * 3..18 + n * 3 + 3].copy_from_slice(&velocity.to_array());
                } else {
                    row[24..27].copy_from_slice(&velocity.to_array());
                }
            }
            (time_of(i) as f32, row)
        })
        .collect()
}

/// Each feature's mean, and what to multiply it by once the mean is taken
/// off: its weight over its group's spread (the average of its numbers'
/// standard deviations), spread over the group's numbers.
fn normalisation(raw: &[[f32; FEATURES]], weights: [f32; 5]) -> ([f32; FEATURES], [f32; FEATURES]) {
    let count = raw.len().max(1) as f64;
    let mut mean = [0.0; FEATURES];
    for n in 0..FEATURES {
        mean[n] = (raw.iter().map(|row| f64::from(row[n])).sum::<f64>() / count) as f32;
    }
    let mut scale = [0.0; FEATURES];
    for (group, (start, len, _)) in GROUPS.iter().enumerate() {
        let spread: f64 = (*start..start + len)
            .map(|n| {
                let variance = raw
                    .iter()
                    .map(|row| (f64::from(row[n]) - f64::from(mean[n])).powi(2))
                    .sum::<f64>()
                    / count;
                variance.sqrt()
            })
            .sum::<f64>()
            / *len as f64;
        let weight = weights[group].max(0.0);
        // A group that hardly varies (every clip walks straight on, say)
        // can't tell frames apart, so it adds about the same to each; its
        // spread is kept from going below MIN_SPREAD so what it adds stays
        // small enough for the other groups' differences to count.
        let value = (f64::from(weight) / spread.max(MIN_SPREAD) / (*len as f64).sqrt()) as f32;
        scale[*start..start + len].fill(value);
    }
    (mean, scale)
}

/// A predicted path's raw features, in the character's frame like a
/// database's: each point after the first, its offset from the first and
/// the way it faces relative to now. `rotation`, `size` and `fit` are the
/// MeshPart's turn and Size and its skeleton's fit, which put the model
/// file's space into the world. Points missing at the end repeat the last.
pub fn trajectory_features(
    points: &[(Vec3, f32)],
    rotation: Quat,
    size: Vec3,
    fit: Mat4,
) -> [f32; TRAJECTORY_FEATURES] {
    let mut out = [0.0; TRAJECTORY_FEATURES];
    let Some(&(now, facing_now)) = points.first() else {
        for k in 0..TIMES.len() {
            let way = direction_of(0.0);
            out[6 + k * 2] = way.x;
            out[6 + k * 2 + 1] = way.z;
        }
        return out;
    };
    let unfit = fit.inverse();
    let size = Vec3::select(size.abs().cmpgt(Vec3::splat(1e-6)), size, Vec3::ONE);
    for k in 0..TIMES.len() {
        let &(at, facing) = points.get(k + 1).or(points.last()).expect("not empty");
        let local = rotation.inverse() * (at - now) / size;
        let offset = unfit.transform_vector3(local);
        out[k * 2] = offset.x;
        out[k * 2 + 1] = offset.z;
        let way = direction_of(facing - facing_now);
        out[6 + k * 2] = way.x;
        out[6 + k * 2 + 1] = way.z;
    }
    out
}

/// Motion Set databases already built, by the set and the skeleton, kept
/// while their files stay the same; also cached on disk in the project's
/// `.axcenity/imported/` folder, so a game that starts again doesn't build
/// them again.
#[derive(Default)]
pub struct MotionDatabases {
    built: HashMap<(String, u64), (u64, Arc<MotionDatabase>)>,
    /// How many were built (not found in memory or on disk), for tests.
    pub builds: usize,
    /// How many were read from the disk cache, for tests.
    pub reads: usize,
}

impl MotionDatabases {
    /// The database of the Motion Set at `path` for `rig` (of the model
    /// `model_key`): the one already built if its files haven't changed,
    /// else read from the disk cache, else built. Problems with single
    /// clips come back with it.
    pub fn get(
        &mut self,
        assets: &Assets,
        path: &str,
        rig: &Rig,
        model_key: u64,
    ) -> Result<(Arc<MotionDatabase>, Vec<String>), String> {
        let text = assets.read_file(path)?;
        let set = MotionSetFile::from_json(
            std::str::from_utf8(&text).map_err(|_| "it isn't text".to_owned())?,
        )
        .map_err(|err| err.0)?;
        let key = sources_key(assets, &text, &set, rig);
        let slot = (path.to_owned(), model_key);
        if let Some((built_from, db)) = self.built.get(&slot)
            && *built_from == key
        {
            return Ok((db.clone(), Vec::new()));
        }
        let rigs = assets.rig_definitions();
        let load = |clip: &str| crate::load_clip(assets, clip);
        let cache = cache_path(assets, path, model_key);
        if let Some(file) = &cache
            && let Ok(bytes) = axcenity_platform::fs::read(file)
            && let Some(db) = cached::read(&bytes, key, &set, rig, &rigs, load)
        {
            self.reads += 1;
            let db = Arc::new(db);
            self.built.insert(slot, (key, db.clone()));
            return Ok((db, Vec::new()));
        }
        let (db, problems) = MotionDatabase::build(&set, rig, &rigs, load)?;
        self.builds += 1;
        if let Some(file) = &cache {
            cached::write(file, key, &db);
        }
        let db = Arc::new(db);
        self.built.insert(slot, (key, db.clone()));
        Ok((db, problems))
    }

    /// Forgets every database built from `path` (a set or one of its
    /// files changed), so the next `get` looks again.
    pub fn forget(&mut self, path: &str) {
        self.built.retain(|(set, _), _| set != path);
    }
}

/// FNV-1a: the same key for the same sources on every run, unlike std's
/// randomly seeded hasher, so the disk cache is reused.
struct Fnv(u64);

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// A hash of everything a database is built from: the set's text, each
/// clip's text, the files their takes come from (size and time), the
/// project's rig definitions, the skeleton and the features' version.
fn sources_key(assets: &Assets, text: &[u8], set: &MotionSetFile, rig: &Rig) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = Fnv(0xcbf2_9ce4_8422_2325);
    cached::VERSION.hash(&mut hasher);
    text.hash(&mut hasher);
    for entry in &set.clips {
        let clip = assets.read_file(&entry.clip).unwrap_or_default();
        clip.hash(&mut hasher);
        if let Ok(text) = std::str::from_utf8(&clip)
            && let Ok(file) = crate::ClipFile::from_json(text)
            && let Some(link) = &file.link
        {
            link.source.hash(&mut hasher);
            if let Some(folder) = assets.folder()
                && let Ok(meta) = axcenity_platform::fs::metadata(folder.join(&link.source))
            {
                meta.len().hash(&mut hasher);
                if let Ok(modified) = meta.modified()
                    && let Ok(since) = modified.duration_since(std::time::UNIX_EPOCH)
                {
                    since.as_nanos().hash(&mut hasher);
                }
            }
            if let Some(retarget) = &link.retarget {
                assets
                    .read_file(retarget)
                    .unwrap_or_default()
                    .hash(&mut hasher);
            }
        }
    }
    for bone in &rig.bones {
        bone.name.hash(&mut hasher);
        bone.parent.hash(&mut hasher);
        for value in bone
            .rest
            .translation
            .to_array()
            .into_iter()
            .chain(bone.rest.rotation.to_array())
            .chain(bone.rest.scale.to_array())
        {
            value.to_bits().hash(&mut hasher);
        }
    }
    let rigs = assets.rig_definitions();
    format!("{rigs:?}").hash(&mut hasher);
    hasher.finish()
}

/// Where the database of the set at `path` for the model `model_key` is
/// cached, if the assets are a project's folder. The file's header holds
/// the key of the sources it was built from.
fn cache_path(assets: &Assets, path: &str, model_key: u64) -> Option<PathBuf> {
    let folder = assets.folder()?;
    let name: String = path
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    Some(
        folder
            .join(".axcenity/imported")
            .join(format!("{name}-{model_key:016x}.motiondb")),
    )
}

/// The disk cache's file: a header (magic, version, key), then the frames
/// and features as little-endian numbers. The clips themselves are bound
/// again from the set (that's quick); only the sampling is saved.
mod cached {
    use super::*;

    pub(super) const VERSION: u32 = 2;
    const MAGIC: &[u8; 8] = b"AXMMDB\0\x01";

    pub(super) fn write(file: &std::path::Path, key: u64, db: &MotionDatabase) {
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&key.to_le_bytes());
        out.extend_from_slice(&(db.clips.len() as u32).to_le_bytes());
        for clip in &db.clips {
            out.extend_from_slice(&(clip.first as u32).to_le_bytes());
            out.extend_from_slice(&(clip.count as u32).to_le_bytes());
            out.push(u8::from(clip.mirrored));
        }
        out.extend_from_slice(&(db.frames.len() as u32).to_le_bytes());
        for frame in &db.frames {
            out.extend_from_slice(&frame.clip.to_le_bytes());
            out.extend_from_slice(&frame.time.to_le_bytes());
            out.push(u8::from(frame.usable));
        }
        for value in db.mean.iter().chain(&db.scale).chain(&db.features) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in db.mirror_normal.to_array() {
            out.extend_from_slice(&value.to_le_bytes());
        }
        if let Some(parent) = file.parent() {
            let _ = axcenity_platform::fs::create_dir_all(parent);
        }
        let _ = axcenity_platform::fs::write(file, out);
    }

    struct Reader<'a> {
        bytes: &'a [u8],
        at: usize,
    }

    impl Reader<'_> {
        fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
            let out = self.bytes.get(self.at..self.at + N)?.try_into().ok()?;
            self.at += N;
            Some(out)
        }
        fn u32(&mut self) -> Option<u32> {
            self.take().map(u32::from_le_bytes)
        }
        fn f32(&mut self) -> Option<f32> {
            self.take().map(f32::from_le_bytes)
        }
        fn byte(&mut self) -> Option<u8> {
            self.take::<1>().map(|b| b[0])
        }
    }

    /// The database in `bytes` if it was saved with `key`, its clips bound
    /// again from `set`.
    pub(super) fn read(
        bytes: &[u8],
        key: u64,
        set: &MotionSetFile,
        rig: &Rig,
        rigs: &RigDefinitions,
        mut load: impl FnMut(&str) -> Result<LoadedClip, String>,
    ) -> Option<MotionDatabase> {
        let mut r = Reader { bytes, at: 0 };
        if &r.take::<8>()? != MAGIC || r.u32()? != VERSION {
            return None;
        }
        if u64::from_le_bytes(r.take()?) != key {
            return None;
        }
        // The clips that bound when it was built, in the same order.
        let mut bound = Vec::new();
        for entry in &set.clips {
            let Ok(clip) = load(&entry.clip).and_then(|loaded| loaded.bind(Some(rig))) else {
                continue;
            };
            if clip.duration().is_nan() || clip.duration() <= 0.0 {
                continue;
            }
            let clip = Arc::new(clip);
            for mirrored in [false, true]
                .into_iter()
                .take(1 + usize::from(entry.mirror))
            {
                bound.push((entry, clip.clone(), mirrored));
            }
        }
        let clip_count = r.u32()? as usize;
        if clip_count != bound.len() {
            return None;
        }
        let mut clips = Vec::with_capacity(clip_count);
        for (entry, clip, mirrored) in bound {
            let first = r.u32()? as usize;
            let count = r.u32()? as usize;
            if (r.byte()? != 0) != mirrored {
                return None;
            }
            clips.push(DbClip {
                path: entry.clip.clone(),
                clip,
                tags: entry.tags.clone(),
                mirrored,
                first,
                count,
            });
        }
        let frame_count = r.u32()? as usize;
        let mut frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            frames.push(DbFrame {
                clip: r.u32()?,
                time: r.f32()?,
                usable: r.byte()? != 0,
            });
        }
        let mut mean = [0.0; FEATURES];
        for value in &mut mean {
            *value = r.f32()?;
        }
        let mut scale = [0.0; FEATURES];
        for value in &mut scale {
            *value = r.f32()?;
        }
        let mut features = Vec::with_capacity(frame_count * FEATURES);
        for _ in 0..frame_count * FEATURES {
            features.push(r.f32()?);
        }
        let normal = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        Some(MotionDatabase {
            frame_rate: set.rate(),
            boxes: boxes(&clips, &features),
            clips,
            frames,
            features,
            mean,
            scale,
            mirror_normal: normal,
            mirror: PoseMirror::new(rig, rigs),
            search_kind: set.search,
        })
    }
}

impl PoseMirror {
    /// Root motion as in the mirror: travel reflected, turns the other way.
    pub fn motion(&self, motion: RootMotion) -> RootMotion {
        let normal = self.normal();
        RootMotion {
            travel: motion.travel - 2.0 * motion.travel.dot(normal) * normal,
            yaw: if normal.y.abs() > 0.5 {
                motion.yaw
            } else {
                -motion.yaw
            },
        }
    }
}
