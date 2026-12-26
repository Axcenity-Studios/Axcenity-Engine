//! Strikes: where the parts of a body that hit (a fist, a forearm, a foot,
//! a shin, or a weapon held in a hand) go through an attack's clip, and
//! whether they touch another body on the way.
//!
//! - [`StrikePath::bake`] plays an attack's clip once on a model's skeleton
//!   ([`BAKE_RATE`] frames a second) and keeps, for each frame, the body
//!   capsules ([`crate::body_capsules`]) of the parts it strikes with and
//!   the bones they move with, in the model file's space. It runs on any
//!   host with the model (a dedicated server too, which poses nothing),
//!   so the side that judges a hit needn't draw the fight.
//! - Its [`Window`] is when the strike can hit. A clip that names it has
//!   `HitStart` and `HitEnd` events; otherwise it is found from the
//!   motion: the frames around the leading part's fastest move away from
//!   the chest (a punch's extension, a slash's arc), and not its wind-up or
//!   its pull back (see [`StrikePath::bake`]).
//! - [`swept_contact`] says whether a striking capsule moving from one
//!   frame's place to the next touches a target's capsule, and where:
//!   swept, so a fast fist can't pass through a thin arm between frames.
//!
//! Everything here is pure: the game's combat (`gameplay::combat`) places
//! a path in the world with the MeshPart's placement and asks.

use axcenity_assets::{Model, Rig};
use glam::{Mat4, Vec3};

use crate::Clip;
use crate::body_capsules::{BodyCapsules, BodyPart, Capsule};

/// Frames a second a strike is baked at: a 0.1 s jab gets six.
pub const BAKE_RATE: f32 = 60.0;
/// The share of the strike's fastest move a frame needs to be part of the
/// found window.
const ACTIVE_SHARE: f32 = 0.45;
/// The clip events that name the window.
pub const HIT_START: &str = "HitStart";
pub const HIT_END: &str = "HitEnd";

/// When a strike can hit, in seconds from the clip's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub start: f32,
    pub end: f32,
    /// Whether the clip's `HitStart`/`HitEnd` events gave it (not the
    /// motion).
    pub from_events: bool,
}

impl Window {
    pub fn contains(&self, time: f32) -> bool {
        (self.start..=self.end).contains(&time)
    }

    pub fn length(&self) -> f32 {
        self.end - self.start
    }
}

/// One frame of a strike: the striking parts' capsules and their bones'
/// transforms (bone space to file space), in the order of
/// [`StrikePath::parts`].
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    capsules: Vec<Capsule>,
    bones: Vec<Mat4>,
    /// The chest capsule's middle, for how far the strike reaches.
    chest: Vec3,
}

/// An attack's striking parts through its clip, baked once per model and
/// clip ([`StrikePath::bake`]).
#[derive(Clone, Debug, PartialEq)]
pub struct StrikePath {
    /// The parts it strikes with, the leading one (whose far end leads the
    /// blow: the knuckles, the toes) first.
    pub parts: Vec<BodyPart>,
    /// Seconds the clip lasts.
    pub duration: f32,
    pub window: Window,
    /// When the leading part moves fastest outward: where the blow lands
    /// hardest.
    pub peak: f32,
    /// How far the leading part's far end gets from the chest's middle in
    /// the window, in the model file's units (metres for the human base).
    pub reach: f32,
    /// The leading part's fastest outward speed, file units a second.
    pub speed: f32,
    frames: Vec<Frame>,
}

impl StrikePath {
    /// Plays `clip` on `model` (its body's capsules `shape`) and keeps the
    /// capsules of `parts`, the leading one first. `None` without a
    /// skeleton, parts the body hasn't got, or a chest.
    ///
    /// The window, if the clip doesn't name it: each frame scores the
    /// leading part's far end's speed (against the chest, so a step or a
    /// lean doesn't count) by how much of it is away from the chest, from
    /// all of it for a straight punch to half for an arc and none for the
    /// pull back. The window is the run of frames around the best that
    /// score at least [`ACTIVE_SHARE`] of it.
    pub fn bake(
        model: &Model,
        shape: &BodyCapsules,
        clip: &Clip,
        parts: &[BodyPart],
    ) -> Option<StrikePath> {
        let rig = model.rig.as_deref()?;
        if parts.is_empty() {
            return None;
        }
        let duration = clip.duration() as f32;
        let count = (duration * BAKE_RATE).ceil().max(1.0) as usize + 1;
        let mut frames = Vec::with_capacity(count);
        for index in 0..count {
            let time = (index as f32 / BAKE_RATE).min(duration);
            frames.push(frame_at(rig, shape, clip, parts, time)?);
        }
        let tip = |frame: &Frame| frame.capsules[0].b;
        // Score each step between frames.
        let mut scores = vec![0.0f32; frames.len()];
        let mut speeds = vec![0.0f32; frames.len()];
        for i in 1..frames.len() {
            let (before, now) = (&frames[i - 1], &frames[i]);
            let moved = (tip(now) - now.chest) - (tip(before) - before.chest);
            let speed = moved.length() * BAKE_RATE;
            let out = (tip(now) - now.chest).normalize_or_zero();
            let outward = if speed > 1.0e-6 {
                (moved.normalize_or_zero().dot(out)).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            speeds[i] = speed;
            scores[i] = speed * (0.5 + 0.5 * outward);
        }
        let best = (1..frames.len()).max_by(|&a, &b| scores[a].total_cmp(&scores[b]))?;
        let peak = best as f32 / BAKE_RATE;
        let window = match named_window(clip) {
            Some(window) => window,
            None => {
                let floor = scores[best] * ACTIVE_SHARE;
                let mut first = best;
                while first > 1 && scores[first - 1] >= floor {
                    first -= 1;
                }
                let mut last = best;
                while last + 1 < frames.len() && scores[last + 1] >= floor {
                    last += 1;
                }
                // A step's score is of the motion into its frame: the
                // window starts at the frame before.
                Window {
                    start: (first - 1) as f32 / BAKE_RATE,
                    end: (last as f32 / BAKE_RATE).min(duration),
                    from_events: false,
                }
            }
        };
        let reach = frames
            .iter()
            .enumerate()
            .filter(|(i, _)| window.contains(*i as f32 / BAKE_RATE))
            .map(|(_, frame)| tip(frame).distance(frame.chest))
            .fold(0.0, f32::max);
        Some(StrikePath {
            parts: parts.to_vec(),
            duration,
            window,
            peak,
            reach,
            speed: speeds[best],
            frames,
        })
    }

    /// The striking capsules at `time` seconds into the clip, carried into
    /// the world (or any space) by `place`: the model file's space to the
    /// world, as the MeshPart has it.
    pub fn capsules_at(&self, time: f32, place: Mat4) -> Vec<Capsule> {
        let (a, b, t) = self.frames_around(time);
        let (scale, _, _) = place.to_scale_rotation_translation();
        let scale = (scale.x.abs() * scale.y.abs() * scale.z.abs()).cbrt();
        a.capsules
            .iter()
            .zip(&b.capsules)
            .map(|(from, to)| Capsule {
                bone: from.bone.clone(),
                a: place.transform_point3(from.a.lerp(to.a, t)),
                b: place.transform_point3(from.b.lerp(to.b, t)),
                radius: from.radius * scale,
            })
            .collect()
    }

    /// The transform of the bone the `index`th part moves with (its own
    /// space into the model file's space) at `time`: where a weapon held in
    /// that hand is.
    pub fn bone_at(&self, index: usize, time: f32) -> Option<Mat4> {
        let (a, b, t) = self.frames_around(time);
        let (from, to) = (a.bones.get(index)?, b.bones.get(index)?);
        let (sa, ra, ta) = from.to_scale_rotation_translation();
        let (sb, rb, tb) = to.to_scale_rotation_translation();
        Some(Mat4::from_scale_rotation_translation(
            sa.lerp(sb, t),
            ra.slerp(rb, t),
            ta.lerp(tb, t),
        ))
    }

    fn frames_around(&self, time: f32) -> (&Frame, &Frame, f32) {
        let at = (time.clamp(0.0, self.duration) * BAKE_RATE).max(0.0);
        let index = (at.floor() as usize).min(self.frames.len() - 1);
        let next = (index + 1).min(self.frames.len() - 1);
        (&self.frames[index], &self.frames[next], at - index as f32)
    }
}

/// The clip's `HitStart`..`HitEnd`, if it names both in that order.
fn named_window(clip: &Clip) -> Option<Window> {
    let time_of = |name: &str| {
        clip.events()
            .iter()
            .find(|event| event.name == name)
            .map(|event| event.time as f32)
    };
    let (start, end) = (time_of(HIT_START)?, time_of(HIT_END)?);
    (end > start).then_some(Window {
        start,
        end,
        from_events: true,
    })
}

fn frame_at(
    rig: &Rig,
    shape: &BodyCapsules,
    clip: &Clip,
    parts: &[BodyPart],
    time: f32,
) -> Option<Frame> {
    let mut pose = rig.rest_pose();
    clip.sample(f64::from(time) / clip.duration(), rig, &mut pose);
    let world = rig.world(&pose);
    let places: Vec<Vec3> = world.iter().map(|m| m.w_axis.truncate()).collect();
    let placed = shape.place_parts(&places, Mat4::IDENTITY);
    let find = |part: BodyPart| placed.iter().find(|(p, _, _)| *p == part);
    let chest = find(BodyPart::Chest)?;
    let chest = (chest.2.a + chest.2.b) / 2.0;
    let mut capsules = Vec::with_capacity(parts.len());
    let mut bones = Vec::with_capacity(parts.len());
    for &part in parts {
        let (_, bone, capsule) = find(part)?;
        capsules.push(capsule.clone());
        bones.push(*world.get(*bone)?);
    }
    Some(Frame {
        capsules,
        bones,
        chest,
    })
}

/// Where a striking capsule touches a target's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// On the target's surface, toward the striker.
    pub point: Vec3,
    /// How far the two overlap.
    pub depth: f32,
    /// The way the striker was going there (unit, or zero if it wasn't
    /// moving).
    pub direction: Vec3,
    /// How far between the two places the touch came, 0 to 1.
    pub at: f32,
}

/// The closest points of the segments `p1`-`q1` and `p2`-`q2`.
pub fn closest_points(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> (Vec3, Vec3) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    const EPS: f32 = 1.0e-9;
    let (s, t) = if a <= EPS && e <= EPS {
        (0.0, 0.0)
    } else if a <= EPS {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= EPS {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s = if denom > EPS {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    (p1 + d1 * s, p2 + d2 * t)
}

/// Whether two capsules overlap, and where on `target`.
pub fn contact(striker: &Capsule, target: &Capsule) -> Option<Contact> {
    let (on_striker, on_target) = closest_points(striker.a, striker.b, target.a, target.b);
    let gap = on_striker - on_target;
    let distance = gap.length();
    let depth = striker.radius + target.radius - distance;
    if depth.is_nan() || depth < 0.0 {
        return None;
    }
    let toward = if distance > 1.0e-6 {
        gap / distance
    } else {
        Vec3::ZERO
    };
    Some(Contact {
        point: on_target + toward * target.radius,
        depth,
        direction: Vec3::ZERO,
        at: 0.0,
    })
}

/// Whether a striking capsule going from `from` to `to` (one frame's place
/// to the next) touches `target` on the way, and where it first does. It
/// steps at most a third of the striker's radius at a time, so nothing
/// thicker than that is passed through.
pub fn swept_contact(from: &Capsule, to: &Capsule, target: &Capsule) -> Option<Contact> {
    let moved = from.a.distance(to.a).max(from.b.distance(to.b));
    let step = (from.radius.min(to.radius) / 3.0).max(1.0e-4);
    let steps = ((moved / step).ceil() as usize).clamp(1, 64);
    let middle = |c: &Capsule| (c.a + c.b) / 2.0;
    let direction = (middle(to) - middle(from)).normalize_or_zero();
    (0..=steps).find_map(|i| {
        let t = i as f32 / steps as f32;
        let between = Capsule {
            bone: from.bone.clone(),
            a: from.a.lerp(to.a, t),
            b: from.b.lerp(to.b, t),
            radius: from.radius + (to.radius - from.radius) * t,
        };
        contact(&between, target).map(|hit| Contact {
            direction,
            at: t,
            ..hit
        })
    })
}
