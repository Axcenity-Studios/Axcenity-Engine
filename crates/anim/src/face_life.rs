//! A character's own life between what is played on it (character life):
//! the small, never-repeating movements that make a face and body read as
//! alive and not as a mannequin holding a pose.
//!
//! Each FaceControls works it out with its blinks and gaze
//! ([`crate::face_play::FaceMotion`]) from its **Liveliness** (0, the
//! default, is none of it; 1 is all of it), which also varies the blinks
//! (some longer, some short of shut, short waits likelier) and moves the
//! face by itself: the mouth's corners and the lids never quite still, now
//! and then the lips pressing together. Three shares of it (each 0 to 1,
//! all 1 by default) say how much goes to:
//!
//! - **GlanceAway**: how often the eyes, looking at something (a gaze
//!   target, the camera), glance away from it for a moment and come back,
//!   as people do when they talk to someone. A big glance often comes with
//!   a blink.
//! - **HeadMotion**: how much the head turns with the eyes (it trails them,
//!   slower) and drifts by itself.
//! - **Breathing**: the chest rising and falling, the shoulders with it,
//!   and the upper body's small sway.
//!
//! Everything comes from a seeded random stream and the time, so a face
//! moves the same way every run and two faces never move together. The
//! face parts are worked out with the face's other layers; the body parts
//! turn bones in the finished pose ([`FaceRig::live`]), before the eyes
//! are aimed, so the eyes still land on what they look at.
//!
//! Speech (`lip_sync.rs` and the speech module) gives cues through
//! [`Life::set_talking`], [`Life::cue_phrase_start`],
//! [`Life::cue_phrase_end`] and [`Life::cue_emphasis`], and accents through
//! [`Accent`]: this module is the one place that moves the head and the
//! brows' procedural part.

use axcenity_assets::{Pose, Rig};
use glam::{Quat, Vec2, Vec3};

use crate::face::FaceRig;
use crate::retarget::{HumanBone, HumanoidMap};

/// How lively a face is, from its FaceControls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LifeSettings {
    /// Liveliness up close: the face's own small movements.
    pub idle: f32,
    /// GlanceAway: glances away from what the eyes look at.
    pub glance: f32,
    /// HeadMotion: the head following the eyes and drifting.
    pub head: f32,
    /// Breathing: the chest, shoulders and the upper body's sway.
    pub breathing: f32,
    /// The body may be moved (not a ragdoll, and near enough to see it).
    pub body: bool,
}

/// What speech adds over the face's own life this frame: a brow raise or
/// inner-brow lift and a nod or tilt on a stressed word. Speech fills it;
/// the brows are control amounts added to what is under them, the head
/// turns are degrees added to its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Accent {
    /// Added to both Brow_Raise controls; below 0, to both Brow_Lower
    /// controls instead (an angry or determined stress).
    pub brow_raise: f32,
    /// Added to both Brow_Inward controls (the inner ends up).
    pub brow_inner: f32,
    /// Degrees the head nods down (negative: up).
    pub head_pitch: f32,
    /// Degrees the head tilts toward its left shoulder (negative: right).
    pub head_roll: f32,
}

/// What a face's life does this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LifeFrame {
    /// Amounts added to controls over what is under them, by control.
    pub face: Vec<(usize, f32)>,
    /// Degrees the eyes look away from what they look at (toward the
    /// face's left, up): a glance.
    pub away: Vec2,
    /// Where the head turns toward (the model file's space), and the share
    /// of the way it goes (0 to 1).
    pub head_point: Option<(Vec3, f32)>,
    /// Degrees the head turns by itself: toward its left, down, and tilted
    /// toward its left shoulder.
    pub head_turn: Vec3,
    /// How far into a breath the chest is, 0 (out) to 1 (in), times
    /// Breathing.
    pub breath: f32,
    /// Degrees the upper body sways: toward its left, forward, and leaning
    /// toward its left.
    pub sway: Vec3,
}

/// The face looks at something whose gaze has at least this much weight.
const LOOKING: f32 = 0.05;

/// A glance shifting the eyes this many degrees or more may come with a
/// blink (gaze-evoked blinks).
const BIG_SHIFT: f32 = 8.0;

/// A face's life between frames.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Life {
    random: u64,
    time: f64,
    /// Each slow wobble's own phase, so no two faces drift together.
    phases: [f64; 9],
    /// Glancing away (else looking), and the seconds left of it.
    away: bool,
    glance_left: f64,
    /// Where the eyes glance to, where they are on the way, and where the
    /// head (slower) is.
    away_target: Vec2,
    eyes_away: Vec2,
    head_away: Vec2,
    /// The point the head turns toward, trailing the eyes', and how much.
    head_point: Option<Vec3>,
    head_amount: f32,
    /// Seconds into this breath, and how long it is.
    breath_time: f64,
    breath_length: f64,
    /// How out of breath the character is, 0 to 1 (`face_react.rs`): its
    /// breaths come quicker and deeper.
    pace: f32,
    /// Seconds to the next press of the lips, and how far into one.
    press_wait: f64,
    pressing: Option<f64>,
    /// How much the face is talking (speech's cue).
    talking: f32,
    /// A blink is wanted now (a big glance, the end of a phrase).
    blink_wanted: bool,
}

impl Life {
    pub fn new(seed: u64) -> Self {
        let mut life = Self {
            random: (seed ^ 0xA076_1D64_78BD_642F).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            time: 0.0,
            phases: [0.0; 9],
            away: false,
            glance_left: 0.0,
            away_target: Vec2::ZERO,
            eyes_away: Vec2::ZERO,
            head_away: Vec2::ZERO,
            head_point: None,
            head_amount: 0.0,
            breath_time: 0.0,
            breath_length: 4.2,
            pace: 0.0,
            press_wait: 0.0,
            pressing: None,
            talking: 0.0,
            blink_wanted: false,
        };
        for phase in 0..life.phases.len() {
            life.phases[phase] = life.next() * 100.0;
        }
        life.glance_left = 1.0 + 2.0 * life.next();
        life.breath_time = life.next() * life.breath_length;
        life.press_wait = 4.0 + 8.0 * life.next();
        life
    }

    /// How out of breath the character is, 0 to 1: from the next breath
    /// on, they come up to three times as often and nearly twice as deep.
    pub fn set_pace(&mut self, pace: f32) {
        self.pace = if pace.is_finite() {
            pace.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    /// 0 to 1 (xorshift64*).
    fn next(&mut self) -> f64 {
        self.random ^= self.random >> 12;
        self.random ^= self.random << 25;
        self.random ^= self.random >> 27;
        let bits = self.random.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        bits as f64 / (1u64 << 53) as f64
    }

    /// A slow wobble from -1 to 1 that never quite repeats: three waves at
    /// rates that don't divide one another, about `rate` times a second.
    fn wobble(&self, which: usize, rate: f64) -> f32 {
        let t = self.time * rate * std::f64::consts::TAU + self.phases[which];
        ((t.sin() + 0.6 * (t * 2.137 + 1.1).sin() + 0.35 * (t * 3.711 + 2.3).sin()) / 1.95) as f32
    }

    /// How much the face is talking now, 0 to 1 (speech's cue): the lips
    /// stop pressing by themselves and the eyes dart less.
    pub fn set_talking(&mut self, amount: f32) {
        self.talking = amount.clamp(0.0, 1.0);
    }

    /// A phrase starts: the eyes often glance away for a moment as the
    /// thought starts, then come back to the listener.
    pub fn cue_phrase_start(&mut self) {
        if !self.away && self.next() < 0.6 {
            self.glance_to(true);
            self.glance_left = 0.5 + 0.4 * self.next();
        }
    }

    /// A phrase ends: the face usually blinks, and looks back.
    pub fn cue_phrase_end(&mut self) {
        if self.next() < 0.7 {
            self.blink_wanted = true;
        }
        if self.away {
            self.glance_to(false);
        }
    }

    /// A stressed word, `strength` 0 to 1: sometimes a blink just after.
    pub fn cue_emphasis(&mut self, strength: f32) {
        if self.next() < 0.3 * f64::from(strength.clamp(0.0, 1.0)) {
            self.blink_wanted = true;
        }
    }

    /// Whether a blink is wanted now; asking clears it.
    pub fn take_blink(&mut self) -> bool {
        std::mem::take(&mut self.blink_wanted)
    }

    /// The eyes talking less than half the time dart this much (speech
    /// calms the darts).
    pub fn dart_scale(&self) -> f32 {
        1.0 - 0.5 * self.talking
    }

    /// Starts glancing away (`away`) or back.
    fn glance_to(&mut self, away: bool) {
        let before = self.away_target;
        self.away = away;
        self.away_target = if away {
            // Mostly sideways and a little down, as a person looking away
            // to think does; now and then up.
            let side = if self.next() < 0.5 { -1.0 } else { 1.0 };
            Vec2::new(
                side * (9.0 + 13.0 * self.next() as f32),
                -9.0 + 13.0 * self.next() as f32,
            )
        } else {
            Vec2::ZERO
        };
        if (self.away_target - before).length() >= BIG_SHIFT && self.next() < 0.5 {
            self.blink_wanted = true;
        }
    }

    /// Moves the life on by `dt` seconds. `gaze` is where the eyes look and
    /// how much (from [`crate::face_play::FaceMotion::gaze`]).
    pub fn step(
        &mut self,
        settings: &LifeSettings,
        gaze: Option<(Vec3, f32)>,
        dt: f64,
    ) -> LifeFrame {
        self.time += dt;
        let mut frame = LifeFrame::default();

        // Glances: while the eyes are on something, now and then away.
        let looking = gaze.is_some_and(|(_, amount)| amount > LOOKING);
        if looking && settings.glance > 0.0 {
            self.glance_left -= dt;
            if self.glance_left <= 0.0 {
                let away = !self.away;
                self.glance_to(away);
                let glance = f64::from(settings.glance.clamp(0.0, 1.0));
                self.glance_left = if away {
                    0.4 + 0.9 * self.next()
                } else {
                    (1.5 + 3.0 * self.next()) / (0.4 + glance)
                };
            }
        } else if self.away || self.away_target != Vec2::ZERO {
            self.away = false;
            self.away_target = Vec2::ZERO;
            self.glance_left = 1.0 + 2.0 * self.next();
        }
        // The eyes jump in about 35 ms; the head takes about a third of a
        // second to come after them.
        let eyes = 1.0 - (-dt / 0.035).exp() as f32;
        let head = 1.0 - (-dt / 0.3).exp() as f32;
        self.eyes_away += (self.away_target - self.eyes_away) * eyes;
        self.head_away += (self.away_target - self.head_away) * head;
        frame.away = self.eyes_away * settings.glance.clamp(0.0, 1.0).sqrt().min(1.0);

        if settings.body {
            // The head trails the eyes to what they look at.
            match gaze {
                Some((point, amount)) => {
                    let trail = self.head_point.get_or_insert(point);
                    *trail += (point - *trail) * head;
                    self.head_amount = amount;
                }
                None => {
                    self.head_amount = (self.head_amount - dt as f32 * 2.0).max(0.0);
                    if self.head_amount <= 0.0 {
                        self.head_point = None;
                    }
                }
            }
            let share = HEAD_SHARE * settings.head.clamp(0.0, 1.0) * self.head_amount;
            frame.head_point = self
                .head_point
                .filter(|_| share > 0.0)
                .map(|point| (point, share));
            let head_amount = settings.head.clamp(0.0, 1.0);
            let drift = Vec3::new(
                2.0 * self.wobble(0, 0.07),
                1.2 * self.wobble(1, 0.09),
                1.4 * self.wobble(2, 0.06),
            );
            // A glance takes the head part of the way (yaw toward the left,
            // down is the glance's up turned over).
            let glance = Vec3::new(self.head_away.x, -self.head_away.y, 0.0) * 0.35;
            frame.head_turn = (drift + glance) * head_amount;

            // Breathing: in over two fifths of a breath, out over a little
            // less than half, then a short rest.
            let breathing = settings.breathing.clamp(0.0, 1.0);
            self.breath_time += dt;
            if self.breath_time >= self.breath_length {
                self.breath_time -= self.breath_length;
                self.breath_length = (3.6 + 1.6 * self.next()) / (1.0 + 2.2 * self.pace as f64);
            }
            let at = self.breath_time / self.breath_length;
            let filled = if at < 0.4 {
                smooth(at / 0.4)
            } else if at < 0.85 {
                1.0 - smooth((at - 0.4) / 0.45)
            } else {
                0.0
            } as f32;
            frame.breath = filled * breathing * (1.0 + 0.8 * self.pace);
            frame.sway = Vec3::new(
                1.0 * self.wobble(3, 0.05),
                0.5 * self.wobble(4, 0.04),
                0.7 * self.wobble(5, 0.045),
            ) * breathing;
        }

        // The face's own small movements.
        let idle = settings.idle.clamp(0.0, 1.0) * 1.5;
        if idle > 0.0 {
            let control = |name| axcenity_core::face::face_control(name).expect("standard");
            let smile = 0.03 * (0.5 + 0.5 * self.wobble(6, 0.11));
            let lean = 0.4 * self.wobble(7, 0.08);
            let squint = 0.035 * (0.5 + 0.5 * self.wobble(8, 0.13));
            frame.face.extend([
                (control("Mouth_Smile_Left"), smile * (1.0 + lean) * idle),
                (control("Mouth_Smile_Right"), smile * (1.0 - lean) * idle),
                (control("Eye_Squint_Left"), squint * idle),
                (control("Eye_Squint_Right"), squint * idle),
            ]);
            // Now and then the lips press together for a moment (holding a
            // thought, swallowing), never while talking.
            match self.pressing {
                Some(time) => {
                    let time = time + dt;
                    const PRESS: f64 = 0.8;
                    if time >= PRESS {
                        self.pressing = None;
                        self.press_wait = 5.0 + 9.0 * self.next();
                    } else {
                        self.pressing = Some(time);
                        let bump = (std::f64::consts::PI * time / PRESS).sin().powi(2) as f32;
                        frame
                            .face
                            .push((control("Mouth_Press"), 0.22 * bump * idle.min(1.0)));
                    }
                }
                None if self.talking < 0.2 => {
                    self.press_wait -= dt;
                    if self.press_wait <= 0.0 {
                        self.pressing = Some(0.0);
                    }
                }
                None => {}
            }
        }
        frame
    }
}

/// Eases 0 to 1 in and out.
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A bone a face's life turns, with its parent's resting turn in the
/// model file's space (so a turn about the body's axes can be made in the
/// bone's own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LiveBone {
    bone: usize,
    parent_rest: Quat,
    rest: Quat,
}

/// The bones a face's life turns: found once, when the face is matched to
/// its model.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LifeBones {
    spine: Option<LiveBone>,
    chest: Option<LiveBone>,
    neck: Option<LiveBone>,
    head: Option<LiveBone>,
    shoulders: [Option<LiveBone>; 2],
}

impl LifeBones {
    /// The head's and neck's bones, those found.
    pub(crate) fn head_and_neck(&self) -> impl Iterator<Item = usize> + '_ {
        [&self.head, &self.neck]
            .into_iter()
            .flatten()
            .map(|bone| bone.bone)
    }

    /// The humanoid bones of `rig` a life turns; none for a skeleton that
    /// isn't a humanoid's.
    pub fn find(rig: &Rig) -> Self {
        let map = HumanoidMap::detect(&rig.bones);
        let world = rig.world(&rig.rest_pose());
        let rotation = |bone: usize| world[bone].to_scale_rotation_translation().1.normalize();
        let live = |role: HumanBone| {
            let bone = map.get(role)?;
            let parent_rest = rig.bones[bone].parent.map_or(Quat::IDENTITY, &rotation);
            Some(LiveBone {
                bone,
                parent_rest,
                rest: rotation(bone),
            })
        };
        Self {
            spine: live(HumanBone::Spine),
            chest: live(HumanBone::UpperChest).or_else(|| live(HumanBone::Chest)),
            neck: live(HumanBone::Neck),
            head: live(HumanBone::Head),
            shoulders: [
                live(HumanBone::LeftShoulder),
                live(HumanBone::RightShoulder),
            ],
        }
    }
}

/// Turns `bone` in `pose` by `turn` (a turn about the body's axes, as its
/// parent carries them).
fn turn_bone(pose: &mut Pose, bone: Option<LiveBone>, turn: Quat) {
    let Some(bone) = bone else {
        return;
    };
    if turn == Quat::IDENTITY {
        return;
    }
    if let Some(local) = pose.get_mut(bone.bone) {
        let own = bone.parent_rest.inverse() * turn * bone.parent_rest;
        local.rotation = (own * local.rotation).normalize();
    }
}

/// The share of the way the head turns toward what the eyes look at: the
/// eyes do most of a look, the head a third of it. (Half, on Paul's PC,
/// swung the whole head after the pointer in Character Studio.)
const HEAD_SHARE: f32 = 0.35;

/// The most the head turns toward what it looks at, in degrees: sideways,
/// up and down.
const HEAD_YAW: f32 = 30.0;
const HEAD_PITCH: f32 = 18.0;

impl FaceRig {
    /// Turns the body in `pose` (of `rig`, done) by its life this frame:
    /// the breath in the chest and shoulders, the upper body's sway, the
    /// head after the eyes and by itself, and speech's nod or tilt.
    /// Before the eyes are aimed, so they still land on what they look at.
    pub(crate) fn live(&self, rig: &Rig, pose: &mut Pose, life: &LifeFrame, accent: &Accent) {
        let bones = &self.life;
        let [left, up, forward] = self.axes.to_cols_array_2d().map(Vec3::from);
        // Toward the left about up; down about left; a lean toward the
        // left (the top going left) about forward the other way.
        let turn = |yaw: f32, down: f32, lean: f32| {
            Quat::from_axis_angle(up, yaw.to_radians())
                * Quat::from_axis_angle(left, down.to_radians())
                * Quat::from_axis_angle(forward, -lean.to_radians())
        };
        let breath = life.breath;
        if breath != 0.0 || life.sway != Vec3::ZERO {
            let sway = life.sway;
            // The chest lifts back a little on the breath in, the spine
            // less; the sway is shared between them.
            turn_bone(
                pose,
                bones.spine,
                turn(sway.x * 0.4, sway.y * 0.4 - 0.4 * breath, sway.z * 0.4),
            );
            turn_bone(
                pose,
                bones.chest,
                turn(sway.x * 0.6, sway.y * 0.6 - 1.5 * breath, sway.z * 0.6),
            );
            // The shoulders rise with it.
            let rise = 2.0 * breath;
            turn_bone(pose, bones.shoulders[0], turn(0.0, 0.0, -rise));
            turn_bone(pose, bones.shoulders[1], turn(0.0, 0.0, rise));
            // The neck takes the chest's lift back out, so the head stays
            // level.
            turn_bone(
                pose,
                bones.neck,
                turn(-sway.x * 0.5, 1.7 * breath - sway.y * 0.6, -sway.z * 0.6),
            );
        }

        // The head: after what the eyes look at, by itself, and speech's.
        let mut head = life.head_turn + Vec3::new(0.0, accent.head_pitch, accent.head_roll);
        if let (Some((point, share)), Some(bone)) = (life.head_point, bones.head) {
            let world = rig.world(pose);
            if let Some(now) = world.get(bone.bone) {
                let (_, rotation, at) = now.to_scale_rotation_translation();
                // In the head's own axes as it is turned now: what is left
                // to turn.
                let carried = rotation.normalize() * bone.rest.inverse();
                let along = carried.inverse() * (point - at);
                let (x, y, z) = (along.dot(left), along.dot(up), along.dot(forward));
                if along.length_squared() > 1e-8 {
                    let yaw = x.atan2(z).to_degrees();
                    let pitch = y.atan2((x * x + z * z).sqrt()).to_degrees();
                    // Round behind, the head gives up and faces ahead.
                    let facing = ((110.0 - yaw.abs()) / 30.0).clamp(0.0, 1.0);
                    let share = share * facing;
                    head.x += (yaw * share).clamp(-HEAD_YAW, HEAD_YAW);
                    head.y += (-pitch * share).clamp(-HEAD_PITCH, HEAD_PITCH);
                }
            }
        }
        if head != Vec3::ZERO && head.is_finite() {
            // The neck carries two fifths, the head the rest.
            turn_bone(
                pose,
                bones.neck,
                turn(head.x * 0.4, head.y * 0.4, head.z * 0.4),
            );
            turn_bone(
                pose,
                bones.head,
                turn(head.x * 0.6, head.y * 0.6, head.z * 0.6),
            );
        }
    }
}

/// `axes` (left, up, forward) as a matrix, for tests.
#[cfg(test)]
pub(crate) fn axes(left: Vec3, up: Vec3, forward: Vec3) -> glam::Mat3 {
    glam::Mat3::from_cols(left, up, forward)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> LifeSettings {
        LifeSettings {
            idle: 0.5,
            glance: 0.5,
            head: 0.5,
            breathing: 0.5,
            body: true,
        }
    }

    #[test]
    fn a_life_is_the_same_every_run_and_differs_between_faces() {
        let run = |seed| {
            let mut life = Life::new(seed);
            (0..600)
                .map(|_| life.step(&settings(), None, 1.0 / 60.0))
                .collect::<Vec<_>>()
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }

    #[test]
    fn breaths_come_twelve_to_seventeen_times_a_minute() {
        let mut life = Life::new(9);
        let step = 1.0 / 60.0;
        let mut breaths = 0;
        let mut was = 0.0;
        for _ in 0..(60 * 60) {
            let breath = life.step(&settings(), None, step).breath;
            if was < 0.25 && breath >= 0.25 {
                breaths += 1;
            }
            was = breath;
        }
        assert!((12..=17).contains(&breaths), "{breaths} a minute");
        let still = LifeSettings {
            breathing: 0.0,
            ..settings()
        };
        let frame = life.step(&still, None, step);
        assert_eq!((frame.breath, frame.sway), (0.0, Vec3::ZERO));
    }

    #[test]
    fn eyes_on_something_glance_away_and_come_back() {
        let mut life = Life::new(5);
        let gaze = Some((Vec3::new(0.0, 1.6, 2.0), 1.0));
        let step = 1.0 / 60.0;
        let (mut away, mut back) = (0, 0);
        let mut was_away = false;
        for _ in 0..(60 * 60) {
            let frame = life.step(&settings(), gaze, step);
            let now_away = frame.away.length() > 5.0;
            if now_away && !was_away {
                away += 1;
            }
            if !now_away && was_away {
                back += 1;
            }
            was_away = now_away;
            assert!(frame.away.x.abs() <= 22.0 && frame.away.y.abs() <= 9.0);
        }
        // About every two to six seconds at GlanceAway 0.5.
        assert!((8..=40).contains(&away), "{away} glances a minute");
        assert!(back + 1 >= away);

        // Without anything to look at, or GlanceAway 0, the eyes stay.
        let steady = LifeSettings {
            glance: 0.0,
            ..settings()
        };
        for _ in 0..120 {
            life.step(&steady, gaze, step);
        }
        assert!(life.step(&steady, gaze, step).away.length() < 0.01);
    }

    #[test]
    fn a_phrase_end_asks_for_a_blink_and_talking_stops_the_lip_presses() {
        let mut life = Life::new(11);
        let asked = (0..50)
            .filter(|_| {
                life.cue_phrase_end();
                life.take_blink()
            })
            .count();
        assert!((20..=48).contains(&asked), "{asked} of 50");
        assert!(!life.take_blink(), "asking clears it");

        life.set_talking(1.0);
        let press = axcenity_core::face::face_control("Mouth_Press").unwrap();
        for _ in 0..(60 * 30) {
            let frame = life.step(&settings(), None, 1.0 / 60.0);
            assert!(frame.face.iter().all(|(control, _)| *control != press));
        }
    }

    #[test]
    fn the_head_turns_part_of_the_way_toward_what_the_eyes_look_at() {
        use axcenity_assets::{Bone, BoneTransform};
        // A neck and a head over a hips bone, looking down +Z.
        let bone = |name: &str, parent: Option<usize>, y: f32| Bone {
            name: name.into(),
            parent,
            rest: BoneTransform {
                translation: Vec3::new(0.0, y, 0.0),
                ..BoneTransform::IDENTITY
            },
        };
        let rig = Rig {
            bones: vec![
                bone("Hips", None, 1.0),
                bone("Spine", Some(0), 0.1),
                bone("Chest", Some(1), 0.15),
                bone("Neck", Some(2), 0.3),
                bone("Head", Some(3), 0.1),
            ],
            joints: Vec::new(),
            fit: glam::Mat4::IDENTITY,
        };
        let face = FaceRig::for_life_test(&rig, axes(Vec3::X, Vec3::Y, Vec3::Z));
        let mut pose = rig.rest_pose();
        let life = LifeFrame {
            head_point: Some((Vec3::new(5.0, 1.65, 5.0), HEAD_SHARE)),
            ..LifeFrame::default()
        };
        face.live(&rig, &mut pose, &life, &Accent::default());
        let world = rig.world(&pose);
        let facing = world[4].transform_vector3(Vec3::Z);
        let yaw = facing.x.atan2(facing.z).to_degrees();
        let expected = 45.0 * HEAD_SHARE;
        assert!((yaw - expected).abs() < 1.0, "a third of 45 degrees: {yaw}");
    }
}
