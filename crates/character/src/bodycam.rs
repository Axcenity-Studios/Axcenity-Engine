//! The body camera (Paul, 2026-12-25: a bodycam look in first person): a
//! first-person camera that moves as one worn on the chest does. It rocks
//! with each step (a dip a step, a sway a stride, bigger the faster the
//! character goes), leans into strafes and turns, trails a fast turn a
//! little, dips on landing (more after a longer fall) and breathes while
//! standing. Each footfall lands with a thud and a small sideways jolt,
//! heavier at a jog or sprint; a landing or a sudden stop overshoots a
//! little and settles; and an uneven hand-held drift keeps it from ever
//! looking like a repeating wave. A blow in a fight (`Controllers::jolt`)
//! snaps it the way the blow pushed and lets it settle. The controller's `BodyCamera` (0 to 1; 0, off, is the class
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
    /// Each footfall's thud (down) and sideways jolt, springs too.
    thud: f32,
    thud_speed: f32,
    jolt: f32,
    jolt_speed: f32,
    /// The nod of a start or a stop (positive tips the view down), and
    /// the speed toward where the camera looks at the last step.
    nod: f32,
    nod_speed: f32,
    ahead: Option<f32>,
    /// Whether it stood on the ground at the last step, and how fast it
    /// was going down.
    grounded: bool,
    falling: f32,
    /// A blow's springs (`Controllers::jolt`): degrees of pitch (up),
    /// yaw (left) and roll, and how fast each moves.
    blow: [f32; 3],
    blow_speed: [f32; 3],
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

/// How much bigger everything is than the first tuning (Paul's bodycam
/// look wants full strength clearly strong; the first tuning's 1 is now
/// 0.5, the new default character's strength).
const SIZE: f32 = 2.0;
/// Seconds the steps' rocking eases in and out over.
const STEP_EASE: f32 = 0.15;
/// Seconds the leans ease over.
const LEAN_EASE: f32 = 0.18;
const TURN_EASE: f32 = 0.12;
/// Degrees of roll a unit a second of strafing gives, and the most.
const STRAFE_LEAN: f32 = 0.12;
const MOST_LEAN: f32 = 2.0;
/// Degrees of roll a degree a second of turning gives, and the most.
const TURN_LEAN: f32 = 0.008;
const MOST_TURN_LEAN: f32 = 2.0;
/// Seconds of a turn the camera trails by, and the most degrees.
const TRAIL: f32 = 0.012;
const MOST_TRAIL: f32 = 2.0;
/// The landing's spring: how stiff (radians a second) and how damped.
/// Damped under 1 so it overshoots a little and settles.
const DIP_STIFFNESS: f32 = 14.0;
const DIP_DAMPING: f32 = 0.42;
/// A landing faster than this (units a second down) dips; how much of the
/// speed goes into the dip, and the most it counts.
const DIP_FROM: f32 = 6.0;
const DIP_SHARE: f32 = 0.6;
const DIP_MOST: f32 = 60.0;
/// What a dip of 1 is: degrees down and units down.
const DIP_PITCH: f32 = 3.0;
const DIP_DROP: f32 = 0.25;
/// A footfall's springs: stiffness, damping, the kick of the heaviest
/// footfall (a thud of about 1 at its deepest), and what a thud and a jolt
/// of 1 are (degrees of pitch and roll, units down and across).
const THUD_STIFFNESS: f32 = 26.0;
const THUD_DAMPING: f32 = 0.45;
const THUD_KICK: f32 = 42.0;
const THUD_PITCH: f32 = 0.7;
const THUD_DROP: f32 = 0.06;
const JOLT_ROLL: f32 = 0.45;
const JOLT_ACROSS: f32 = 0.03;
/// Units a second where footfalls start getting heavier and where they
/// are heaviest (the Natural preset walks at 5, jogs at 12, sprints at 17).
const LIGHT_UNTIL: f32 = 5.0;
const HEAVIEST_FROM: f32 = 16.0;
/// How light a walking footfall is next to the heaviest.
const LIGHTEST: f32 = 0.25;
/// The nod's spring, how much of a change in speed (units a second)
/// kicks it, the most change a step counts, and what a nod of 1 is
/// (degrees down).
const NOD_STIFFNESS: f32 = 9.0;
const NOD_DAMPING: f32 = 0.35;
const NOD_SHARE: f32 = 0.45;
const NOD_MOST: f32 = 4.0;
const NOD_PITCH: f32 = 1.25;
/// A blow's springs: stiffness and damping (under 1: the head snaps with
/// it and comes back a little past), and how fast a blow of strength 1
/// kicks them (about 5 degrees at the most, at full strength).
const BLOW_STIFFNESS: f32 = 18.0;
const BLOW_DAMPING: f32 = 0.38;
const BLOW_KICK: f32 = 130.0;
/// The hand-held drift: degrees of pitch, yaw and roll standing, how much
/// more at full speed, and its two speeds (changes a second).
const DRIFT: [f32; 3] = [0.18, 0.24, 0.12];
const DRIFT_MOVING: f32 = 1.8;
const DRIFT_RATES: [f32; 2] = [0.55, 1.7];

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

/// A number from -1 to 1 for whole number `n`, the same each time.
fn hashed(n: i64, seed: u32) -> f32 {
    let mut x = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(seed).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Smooth noise from -1 to 1 along `t`: hashed values at whole numbers,
/// eased between, so it wanders without repeating.
fn noise(t: f32, seed: u32) -> f32 {
    let whole = t.floor();
    let along = t - whole;
    let eased = along * along * (3.0 - 2.0 * along);
    let at = whole as i64;
    let (a, b) = (hashed(at, seed), hashed(at + 1, seed));
    a + (b - a) * eased
}

/// One step of a damped spring at `value` moving at `speed`.
fn spring(value: &mut f32, speed: &mut f32, stiffness: f32, damping: f32, dt: f32) {
    let pull = -stiffness * stiffness * *value - 2.0 * damping * stiffness * *speed;
    *speed += pull * dt;
    *value += *speed * dt;
    if !value.is_finite() || !speed.is_finite() {
        *value = 0.0;
        *speed = 0.0;
    }
}

/// How heavy a footfall is at `speed` units a second: [`LIGHTEST`] at a
/// walk to 1 at a sprint.
fn weight(speed: f32) -> f32 {
    let t = ((speed - LIGHT_UNTIL) / (HEAVIEST_FROM - LIGHT_UNTIL)).clamp(0.0, 1.0);
    LIGHTEST + (1.0 - LIGHTEST) * t * t * (3.0 - 2.0 * t)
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
            let before = self.steps.floor();
            self.steps += across * dt / step_length(across);
            if self.steps.floor() > before {
                // A foot comes down: a thud, and a jolt toward its side,
                // each a little different.
                let foot = self.steps.floor() as i64;
                let kick = THUD_KICK * weight(across) * (1.0 + 0.2 * hashed(foot, 1));
                self.thud_speed += kick;
                let side = if foot % 2 == 0 { 1.0 } else { -1.0 };
                self.jolt_speed += side * kick * (0.8 + 0.2 * hashed(foot, 2));
            }
        }
        spring(
            &mut self.thud,
            &mut self.thud_speed,
            THUD_STIFFNESS,
            THUD_DAMPING,
            dt,
        );
        spring(
            &mut self.jolt,
            &mut self.jolt_speed,
            THUD_STIFFNESS,
            THUD_DAMPING,
            dt,
        );
        // Strafing: the speed along the camera's right.
        let (sin, cos) = yaw.sin_cos();
        let right = velocity.x * cos - velocity.z * sin;
        // Starting and stopping: a change in the speed toward where the
        // camera looks nods it (a stop tips it down, then back past level).
        let ahead = -velocity.x * sin - velocity.z * cos;
        if grounded && let Some(last) = self.ahead {
            let change = (ahead - last).clamp(-NOD_MOST, NOD_MOST);
            self.nod_speed -= change * NOD_SHARE * NOD_STIFFNESS;
        }
        self.ahead = grounded.then_some(ahead);
        spring(
            &mut self.nod,
            &mut self.nod_speed,
            NOD_STIFFNESS,
            NOD_DAMPING,
            dt,
        );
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
        spring(
            &mut self.dip,
            &mut self.dip_speed,
            DIP_STIFFNESS,
            DIP_DAMPING,
            dt,
        );
        for (value, speed) in self.blow.iter_mut().zip(&mut self.blow_speed) {
            spring(value, speed, BLOW_STIFFNESS, BLOW_DAMPING, dt);
        }
    }

    /// A blow the body felt (`Controllers::jolt`): `push` is which way it
    /// pushed across the ground, `strength` how hard, 0 to 1 (a heavy hit
    /// taken is about 1, a jab landed on someone else a tenth). Pushed
    /// back, the view snaps up; pushed aside, it turns and tips away; a
    /// blow of one's own that lands tips it down a little as the body
    /// stops. Nothing for another character's camera.
    pub(crate) fn blow(&mut self, id: InstanceId, push: Vector3, strength: f32) {
        if self.of != Some(id) || !strength.is_finite() || strength <= 0.0 {
            return;
        }
        let across = push.x.hypot(push.z);
        let (ahead, right) = match self.yaw {
            Some(yaw) if across > 1e-4 => {
                let (sin, cos) = yaw.sin_cos();
                let (x, z) = (push.x / across, push.z / across);
                (-x * sin - z * cos, x * cos - z * sin)
            }
            _ => (-1.0, 0.0),
        };
        let kick = BLOW_KICK * strength.min(1.5);
        // Pushed back (ahead < 0), the head goes back and the view up.
        self.blow_speed[0] -= ahead * kick;
        // Pushed to the right, the view turns right (negative yaw) and
        // tips that way.
        self.blow_speed[1] -= right * 0.6 * kick;
        self.blow_speed[2] -=
            right * 0.5 * kick + 0.15 * kick * hashed(self.time.to_bits() as i64, 7);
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
        // Each stride a little bigger or smaller than the last.
        let uneven = 1.0 + 0.18 * noise(0.5 * self.steps, 3);
        let (pitch_size, roll_size) =
            (uneven * (0.5 + 0.06 * speed), uneven * (0.6 + 0.04 * speed));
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
        // Hand-held drift: slow and a little faster wandering, more of it
        // on the move.
        let drift = 1.0 + (DRIFT_MOVING - 1.0) * rock * (speed / HEAVIEST_FROM).min(1.0);
        let wander = |seed: u32| {
            0.7 * noise(DRIFT_RATES[0] * t, seed) + 0.3 * noise(DRIFT_RATES[1] * t, seed + 10)
        };
        pitch += drift * DRIFT[0] * wander(4);
        yaw += drift * DRIFT[1] * wander(5);
        roll += drift * DRIFT[2] * wander(6);
        roll += self.lean + self.turn_lean;
        yaw += self.trail;
        pitch -= DIP_PITCH * self.dip + THUD_PITCH * self.thud + NOD_PITCH * self.nod;
        roll -= JOLT_ROLL * self.jolt;
        pitch += self.blow[0];
        yaw += self.blow[1];
        roll += self.blow[2];
        let right = 0.05 * rock * (speed / 10.0).min(1.0) * half.sin() + JOLT_ACROSS * self.jolt;
        let mut up = -DIP_DROP * self.dip - THUD_DROP * self.thud;
        if !posed {
            up -= 0.08 * rock * (0.5 - 0.5 * step.cos());
        }
        let strength = strength * SIZE;
        Sway {
            pitch: pitch * strength,
            yaw: yaw * strength,
            roll: roll * strength,
            right: right * strength,
            up: up * strength,
        }
    }
}
