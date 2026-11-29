//! Playing a Motion Matching state (MM4): which frame of its Motion Set's
//! database plays, moving on from there, and every so often a search for a
//! frame that fits better, with an inertialized jump to it.
//!
//! A [`Matcher`] belongs to one state of a [`crate::Machine`]. Each frame it
//! plays on through its clip (a little faster or slower to keep up with the
//! character, up to the state's `warp`); every `search_every` seconds, or
//! when a clip that doesn't loop runs out, it builds a query from the frame
//! playing now (its pose features) and where the character means to go
//! ([`Desired`], from the predicted path), and jumps to the best frame
//! unless that's where it already is. A jump takes the pose it leaves and
//! how fast it moved, and lets the difference die away on a spring (MM1's
//! [`Offsets`]), so nothing pops.

use axcenity_assets::{Pose, Rig};
use glam::{Mat4, Quat, Vec3};

use crate::clip::RootMotion;
use crate::controller::Parameters;
use crate::files::{MotionMatching, TagFilter};
use crate::inertialize::{Offsets, VELOCITY_STEP, half_life};
use crate::motion_db::{DbClip, GROUPS, MotionDatabase, TRAJECTORY_FEATURES, trajectory_features};
use crate::trajectory::{TIMES, direction_of};

/// A frame this close (seconds) to the one playing, in the same clip, is
/// where it already is: playing on is better than a jump.
const SAME_PLACE: f64 = 0.2;

/// How much lower (in the database's normalised squared distance) another
/// frame's cost must be than the frame playing now's for a jump.
const BETTER_BY: f32 = 0.01;

/// Where the character means to go, as a search wants it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Desired {
    /// The predicted path's raw features ([`trajectory_features`]).
    pub path: [f32; TRAJECTORY_FEATURES],
    /// How fast it moves across the ground, in the model file's units a
    /// second (as the database's root motion is).
    pub speed: f32,
}

impl Desired {
    /// Standing still, facing the way it faces.
    pub fn standing() -> Self {
        Self {
            path: trajectory_features(&[], Quat::IDENTITY, Vec3::ONE, Mat4::IDENTITY),
            speed: 0.0,
        }
    }

    /// Moving `speed` (the model file's units a second) the way `db`'s
    /// clips travel ([`MotionDatabase::forward`]), turned `turn` radians to
    /// the left: the path heads that way and the facing turns to it over the
    /// second ahead. The editor's preview, which has no controller, plays
    /// from this.
    pub fn ahead(db: &MotionDatabase, speed: f32, turn: f32) -> Self {
        let forward = db.forward();
        let mut path = [0.0; TRAJECTORY_FEATURES];
        let last = TIMES[TIMES.len() - 1];
        for (k, &time) in TIMES.iter().enumerate() {
            let through = time / last;
            let way = Quat::from_rotation_y(turn * through) * forward;
            let offset = way * speed.max(0.0) * time;
            path[k * 2] = offset.x;
            path[k * 2 + 1] = offset.z;
            let facing = direction_of(turn * through);
            path[6 + k * 2] = facing.x;
            path[6 + k * 2 + 1] = facing.z;
        }
        Self {
            path,
            speed: speed.max(0.0),
        }
    }
}

/// Which clips a state's tag `filters` let through with `parameters` as
/// they are (MM6): a clip must have each tag whose parameter is on and
/// none whose parameter is off.
pub fn allowed(filters: &[TagFilter], parameters: &Parameters) -> impl Fn(&DbClip) -> bool {
    let wanted: Vec<(String, bool)> = filters
        .iter()
        .map(|filter| {
            let on = match parameters.get(&filter.parameter) {
                Some(axcenity_core::Parameter::Bool(on)) => *on,
                Some(axcenity_core::Parameter::Number(value)) => *value > 0.5,
                Some(axcenity_core::Parameter::Trigger(set)) => *set,
                None => false,
            };
            (filter.tag.clone(), on)
        })
        .collect();
    move |clip: &DbClip| {
        wanted
            .iter()
            .all(|(tag, on)| clip.tags.iter().any(|t| t == tag) == *on)
    }
}

/// A jump to another frame settling: what's left of the old pose's offsets.
#[derive(Clone, Debug, PartialEq)]
pub struct Jump {
    pub offsets: Offsets,
    pub elapsed: f64,
    pub duration: f64,
}

/// What the last search found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Searched {
    /// The best frame (an index into the database's frames).
    pub frame: usize,
    pub cost: f32,
    /// How much each feature group added, in [`GROUPS`] order.
    pub costs: [f32; GROUPS.len()],
    /// It was where it already played, so it played on.
    pub stayed: bool,
}

/// One Motion Matching state's playback.
#[derive(Clone, Debug, PartialEq)]
pub struct Matcher {
    /// The state (its index in the state machine).
    pub state: usize,
    /// The database clip playing (an index into its clips).
    pub clip: usize,
    /// Seconds into that clip.
    pub time: f64,
    /// How fast the clip plays now: 1 as recorded, warped toward the
    /// character's speed.
    pub rate: f64,
    pub since_search: f64,
    pub jump: Option<Jump>,
    pub last: Option<Searched>,
    pub searches: u64,
    pub jumps: u64,
}

impl Matcher {
    /// Starts at the frame whose path best fits `desired` (there's no pose
    /// to go on yet), in a clip `allowed` lets through. `None` if no frame
    /// may be picked.
    pub fn start(
        state: usize,
        db: &MotionDatabase,
        desired: &Desired,
        allowed: &dyn Fn(&DbClip) -> bool,
    ) -> Option<Self> {
        let query = db.query_path(&desired.path);
        let found = db.search(&query, allowed)?;
        let frame = db.frames[found.frame];
        Some(Self {
            state,
            clip: frame.clip as usize,
            time: f64::from(frame.time),
            rate: 1.0,
            since_search: 0.0,
            jump: None,
            last: Some(Searched {
                frame: found.frame,
                cost: found.cost,
                costs: db.costs(&query, found.frame),
                stayed: false,
            }),
            searches: 1,
            jumps: 0,
        })
    }

    /// The database frame nearest to where it plays.
    pub fn frame(&self, db: &MotionDatabase) -> usize {
        let clip = &db.clips[self.clip];
        let n = (self.time * db.frame_rate).round().max(0.0) as usize;
        let n = if clip.clip.looping() {
            n % clip.count.max(1)
        } else {
            n.min(clip.count.saturating_sub(1))
        };
        clip.first + n
    }

    /// The pose it shows: its clip at its time (mirrored for a mirrored
    /// copy), with what's left of a jump's offsets.
    pub fn pose(&self, db: &MotionDatabase, rig: &Rig) -> Pose {
        let entry = &db.clips[self.clip];
        let mut pose = rig.rest_pose();
        entry
            .clip
            .sample(self.time / entry.clip.duration(), rig, &mut pose);
        if entry.mirrored {
            pose = db.mirror.pose(rig, &pose);
        }
        if let Some(jump) = &self.jump {
            jump.offsets
                .apply(&mut pose, jump.elapsed as f32, half_life(jump.duration));
        }
        pose
    }

    /// Where it will be `seconds` on (back, if negative), at its rate.
    pub fn shifted(&self, db: &MotionDatabase, seconds: f64) -> Self {
        let mut moved = self.clone();
        moved.time = self.wrapped(db, self.time + seconds * self.rate);
        if let Some(jump) = &mut moved.jump {
            jump.elapsed = (jump.elapsed + seconds).max(0.0);
        }
        moved
    }

    /// `time` in its clip: round again for a loop, held at the ends for
    /// one that doesn't.
    fn wrapped(&self, db: &MotionDatabase, time: f64) -> f64 {
        let clip = &db.clips[self.clip].clip;
        let length = clip.duration();
        if !time.is_finite() {
            0.0
        } else if clip.looping() {
            time.rem_euclid(length)
        } else {
            time.clamp(0.0, length)
        }
    }

    /// Plays on `dt` seconds, warped toward `desired`'s speed. Returns how
    /// far root motion moved (in the model file's space, mirrored for a
    /// mirrored copy) and whether a clip that doesn't loop ran out.
    pub fn step(
        &mut self,
        db: &MotionDatabase,
        settings: &MotionMatching,
        rig: &Rig,
        desired: &Desired,
        dt: f64,
    ) -> (RootMotion, bool) {
        if !(dt.is_finite() && dt > 0.0) {
            return (RootMotion::default(), false);
        }
        let entry = &db.clips[self.clip];
        let clip = &entry.clip;
        let length = clip.duration();
        self.rate = 1.0;
        let warp = if settings.warp.is_finite() {
            settings.warp.clamp(0.0, 0.9)
        } else {
            0.0
        };
        if warp > 0.0 {
            // The clip's own speed here, over a short look ahead.
            let probe = 0.1_f64.min(length);
            let travel = clip
                .root_motion(rig, self.time / length, (self.time + probe) / length)
                .travel;
            let speed = Vec3::new(travel.x, 0.0, travel.z).length() as f64 / probe;
            let wanted = f64::from(desired.speed);
            if speed > 1e-3 && wanted > 1e-3 {
                self.rate = (wanted / speed).clamp(1.0 - warp, 1.0 + warp);
            }
        }
        let to = self.time + dt * self.rate;
        let mut motion = clip.root_motion(rig, self.time / length, to / length);
        if entry.mirrored {
            motion = db.mirror.motion(motion);
        }
        let ran_out = !clip.looping() && to >= length;
        self.time = self.wrapped(db, to);
        self.since_search += dt;
        if let Some(jump) = &mut self.jump {
            jump.elapsed += dt;
            if jump.elapsed >= jump.duration {
                self.jump = None;
            }
        }
        (motion, ran_out)
    }

    /// Searches for a better frame in a clip `allowed` lets through when
    /// it's time (or `now`, or when its own clip isn't let through any
    /// more), and jumps there unless it's where it already plays.
    pub fn search(
        &mut self,
        db: &MotionDatabase,
        settings: &MotionMatching,
        rig: &Rig,
        desired: &Desired,
        allowed: &dyn Fn(&DbClip) -> bool,
        now: bool,
    ) {
        let leaving = !allowed(&db.clips[self.clip]);
        let now = now || leaving;
        let every = if settings.search_every.is_finite() {
            settings.search_every.max(0.0)
        } else {
            0.1
        };
        if !now && self.since_search < every {
            return;
        }
        self.since_search = 0.0;
        self.searches += 1;
        let now = self.frame(db);
        let query = db.query(now, &desired.path);
        let Some(found) = db.search(&query, allowed) else {
            return;
        };
        // Playing on from the frame now, if it may be picked, unless the
        // best is clearly better: a frame as good elsewhere (a loop's other
        // step) isn't worth a jump.
        let here =
            (db.frames[now].usable && !leaving).then(|| db.costs(&query, now).iter().sum::<f32>());
        let target = db.frames[found.frame];
        let (clip, time) = (target.clip as usize, f64::from(target.time));
        let apart = {
            let gap = (time - self.time).abs();
            let length = db.clips[clip].clip.duration();
            if db.clips[clip].clip.looping() {
                gap.min(length - gap)
            } else {
                gap
            }
        };
        let stayed = (clip == self.clip && apart < SAME_PLACE && !leaving)
            || here.is_some_and(|here| here <= found.cost + BETTER_BY);
        self.last = Some(Searched {
            frame: found.frame,
            cost: found.cost,
            costs: db.costs(&query, found.frame),
            stayed,
        });
        if !stayed {
            self.jump_to(db, settings, rig, clip, time);
        }
    }

    /// Jumps to `time` in database clip `clip`, inertializing from the pose
    /// shown now.
    fn jump_to(
        &mut self,
        db: &MotionDatabase,
        settings: &MotionMatching,
        rig: &Rig,
        clip: usize,
        time: f64,
    ) {
        let from = self.pose(db, rig);
        let from_before = self.shifted(db, -VELOCITY_STEP).pose(db, rig);
        let mut next = Self {
            clip,
            time,
            jump: None,
            jumps: self.jumps + 1,
            ..self.clone()
        };
        let to = next.pose(db, rig);
        let to_after = next.shifted(db, VELOCITY_STEP).pose(db, rig);
        let blend = if settings.blend.is_finite() {
            settings.blend.max(0.0)
        } else {
            0.0
        };
        next.jump = (blend > 0.0).then(|| Jump {
            offsets: Offsets::between(&from_before, &from, &to, &to_after),
            elapsed: 0.0,
            duration: blend,
        });
        *self = next;
    }
}
