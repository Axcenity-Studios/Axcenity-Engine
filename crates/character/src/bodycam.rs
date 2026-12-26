//! The body camera (Paul, 2026-12-25: a bodycam look in first person): a
//! first-person camera that moves as one worn on the chest does. It rocks
//! with each step (a dip a step, a sway a stride, bigger the faster the
//! character goes), leans into strafes and turns, trails a fast turn a
//! little, dips on landing (more after a longer fall) and breathes while
//! standing. The controller's `BodyCamera` (0 to 1; 0, off, is the class
//! default) sets how much, and the player's `UserGameSettings.CameraMotion`
//! (0 to 1, 1 by default; the game menu's Camera motion) scales it, so a
//! player who feels sick turns it down or off.
//!
//! It only ever adds to the camera at the eyes; where the character goes
//! and where it aims are the same at any strength. All of it is worked out
//! from the controller's movement record ([`MoveFrame`]) and the camera's
//! yaw, for the character that takes input only.

use axcenity_core::locomotion::{MoveFrame, MoveKind};
use axcenity_core::{InstanceId, Vector3, World};

use crate::number;

/// One camera's motion, kept between steps.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Bodycam {
    /// The character it follows; another one starts over.
    of: Option<InstanceId>,
    /// Seconds since it started, for the breathing.
    time: f32,
    /// Steps taken: each whole number is a foot coming down.
    steps: f32,
    /// 0 to 1: how much of the steps' rocking shows (eased, so starting
    /// and stopping don't jump).
    stepping: f32,
    /// Units a second across the ground, eased.
    speed: f32,
    /// Degrees of lean into a strafe and into a turn, eased.
    lean: f32,
    turn_lean: f32,
    /// Degrees the camera trails a turn.
    trail: f32,
    /// The camera's yaw at the last step (radians).
    yaw: Option<f32>,
    /// The landing's dip and how fast it moves (a damped spring).
    dip: f32,
    dip_speed: f32,
    /// Whether it stood on the ground at the last step, and how fast it
    /// was going down.
    grounded: bool,
    falling: f32,
}

/// What the body camera adds to the camera at the eyes: degrees of pitch
/// (up), yaw (left) and roll (positive tips the right side up), and units
/// to the camera's right and up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Sway {
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub right: f32,
    pub up: f32,
}

/// Seconds the steps' rocking eases in and out over.
const STEP_EASE: f32 = 0.15;
/// Seconds the leans ease over.
const LEAN_EASE: f32 = 0.18;
const TURN_EASE: f32 = 0.12;
/// Degrees of roll a unit a second of strafing gives, and the most.
const STRAFE_LEAN: f32 = 0.12;
const MOST_LEAN: f32 = 2.5;
/// Degrees of roll a degree a second of turning gives, and the most.
const TURN_LEAN: f32 = 0.008;
const MOST_TURN_LEAN: f32 = 3.0;
/// Seconds of a turn the camera trails by, and the most degrees.
const TRAIL: f32 = 0.012;
const MOST_TRAIL: f32 = 2.5;
/// The landing's spring: how stiff (radians a second) and how damped.
const DIP_STIFFNESS: f32 = 12.0;
const DIP_DAMPING: f32 = 0.7;
/// A landing faster than this (units a second down) dips; how much of the
/// speed goes into the dip, and the most it counts.
const DIP_FROM: f32 = 6.0;
const DIP_SHARE: f32 = 0.6;
const DIP_MOST: f32 = 60.0;
/// What a dip of 1 is: degrees down and units down.
const DIP_PITCH: f32 = 3.0;
const DIP_DROP: f32 = 0.35;

/// How much a controller's camera moves with the body: its `BodyCamera`,
/// 0 to 1.
pub(crate) fn strength(world: &World, id: InstanceId) -> f32 {
    number(world, id, "BodyCamera")
        .filter(|n| n.is_finite())
        .map_or(0.0, |n| n.clamp(0.0, 1.0))
}

/// Eases `value` toward `target` over about `seconds`.
fn ease(value: f32, target: f32, seconds: f32, dt: f32) -> f32 {
    value + (target - value) * (1.0 - (-dt / seconds.max(1e-3)).exp())
}

/// How far a step goes at `speed` units a second: about 0.8 m at a walk,
/// 1.05 m at a jog.
fn step_length(speed: f32) -> f32 {
    1.8 + 0.1 * speed
}

impl Bodycam {
    /// One step: `frame` is the character's movement record after it
    /// moved, `yaw` the camera's (radians).
    pub(crate) fn step(&mut self, id: InstanceId, frame: Option<&MoveFrame>, yaw: f32, dt: f32) {
        if self.of != Some(id) {
            *self = Self {
                of: Some(id),
                grounded: true,
                ..Self::default()
            };
        }
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.time += dt;
        let (velocity, grounded, kind) = frame
            .map_or((Vector3::new(0.0, 0.0, 0.0), true, MoveKind::Idle), |f| {
                (f.velocity, f.grounded, f.kind)
            });
        let across = velocity.x.hypot(velocity.z);
        let walking = grounded
            && across > 0.5
            && matches!(kind, MoveKind::Walk | MoveKind::Run | MoveKind::CrouchWalk);
        self.speed = ease(
            self.speed,
            if walking { across } else { 0.0 },
            STEP_EASE,
            dt,
        );
        self.stepping = ease(
            self.stepping,
            if walking { 1.0 } else { 0.0 },
            STEP_EASE,
            dt,
        );
        if walking {
            self.steps += across * dt / step_length(across);
        }
        // Strafing: the speed along the camera's right.
        let (sin, cos) = yaw.sin_cos();
        let right = velocity.x * cos - velocity.z * sin;
        let lean = (-right * STRAFE_LEAN).clamp(-MOST_LEAN, MOST_LEAN);
        self.lean = ease(self.lean, if grounded { lean } else { 0.0 }, LEAN_EASE, dt);
        // Turning: degrees a second, positive to the left.
        let turning = self.yaw.map_or(0.0, |last| {
            let mut turned = (yaw - last).to_degrees();
            turned = (turned + 180.0).rem_euclid(360.0) - 180.0;
            turned / dt
        });
        self.yaw = Some(yaw);
        let turn_lean = (turning * TURN_LEAN).clamp(-MOST_TURN_LEAN, MOST_TURN_LEAN);
        self.turn_lean = ease(self.turn_lean, turn_lean, TURN_EASE, dt);
        self.trail = ease(
            self.trail,
            (-turning * TRAIL).clamp(-MOST_TRAIL, MOST_TRAIL),
            TURN_EASE,
            dt,
        );
        // Landing: the fall's speed kicks the spring down.
        if grounded && !self.grounded && self.falling > DIP_FROM {
            self.dip_speed += self.falling.min(DIP_MOST) * DIP_SHARE;
        }
        self.grounded = grounded;
        self.falling = (-velocity.y).max(0.0);
        let pull = -DIP_STIFFNESS * DIP_STIFFNESS * self.dip
            - 2.0 * DIP_DAMPING * DIP_STIFFNESS * self.dip_speed;
        self.dip_speed += pull * dt;
        self.dip += self.dip_speed * dt;
        if !self.dip.is_finite() || !self.dip_speed.is_finite() {
            self.dip = 0.0;
            self.dip_speed = 0.0;
        }
    }

    /// What it adds at `strength` (0 to 1). `posed` is whether the camera
    /// sits at posed eyes, whose animation already bobs it up and down.
    pub(crate) fn sway(&self, strength: f32, posed: bool) -> Sway {
        if strength <= 0.0 {
            return Sway::default();
        }
        let tau = std::f32::consts::TAU;
        let half = std::f32::consts::PI * self.steps;
        let step = tau * self.steps;
        let speed = self.speed;
        let rock = self.stepping;
        let (pitch_size, roll_size) = (0.5 + 0.06 * speed, 0.6 + 0.07 * speed);
        // A step dips the view as the foot comes down, and a stride rocks
        // it from one side to the other.
        let mut pitch = -pitch_size * rock * (0.5 - 0.5 * step.cos());
        let mut roll = roll_size * rock * half.sin();
        let mut yaw = 0.35 * roll_size * rock * (half + 0.5).sin();
        // Breathing, less of it while walking.
        let t = self.time;
        let calm = 1.0 - 0.5 * rock;
        pitch += calm * (0.3 * (tau * 0.23 * t).sin() + 0.12 * (tau * 0.61 * t).sin());
        yaw += calm * (0.25 * (tau * 0.17 * t + 1.0).sin() + 0.1 * (tau * 0.47 * t).sin());
        roll += calm * 0.2 * (tau * 0.13 * t + 2.0).sin();
        roll += self.lean + self.turn_lean;
        yaw += self.trail;
        pitch -= DIP_PITCH * self.dip;
        let right = 0.05 * rock * (speed / 10.0).min(1.0) * half.sin();
        let mut up = -DIP_DROP * self.dip;
        if !posed {
            up -= 0.08 * rock * (0.5 - 0.5 * step.cos());
        }
        Sway {
            pitch: pitch * strength,
            yaw: yaw * strength,
            roll: roll * strength,
            right: right * strength,
            up: up * strength,
        }
    }
}
