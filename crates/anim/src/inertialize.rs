//! Inertialization (MM1): hiding a jump from one pose to another by letting
//! each bone's offset from the new pose die away, instead of crossfading two
//! poses.
//!
//! When a transition switches, every bone's difference from where the old
//! pose had it (its position, rotation and scale) and how fast that
//! difference was changing are taken once. From then on only the new pose
//! is sampled, and the difference is added on top of it, shrinking along a
//! critically damped spring until it's gone. Feet stay planted (the old
//! pose's motion carries on and slows down, rather than being averaged
//! with a pose that's somewhere else), and it costs one sampled pose a
//! frame, not two. See David Bollo, *Inertialization: High-Performance
//! Animation Transitions in Gears of War* (GDC 2018) and Daniel Holden's
//! articles on spring-based inertialization.
//!
//! Everything here is plain math on poses, so it runs on any thread.

use axcenity_assets::{BoneTransform, Pose};
use glam::{Quat, Vec3};

/// How many of a blend's seconds one half-life of the spring is. After the
/// whole blend about 0.8 % of the offset is left (with no velocity), and the
/// inertialization ends there.
pub const HALF_LIVES_PER_BLEND: f32 = 5.0;

/// The seconds between the two poses that velocities are measured from.
pub const VELOCITY_STEP: f64 = 1.0 / 60.0;

/// One bone's offset from the new pose, and how fast it was changing when
/// it was taken.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoneOffset {
    pub translation: Vec3,
    pub translation_velocity: Vec3,
    /// A rotation as an axis scaled by its angle in radians.
    pub rotation: Vec3,
    pub rotation_velocity: Vec3,
    pub scale: Vec3,
    pub scale_velocity: Vec3,
}

/// Every bone's offset, taken when a transition switched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offsets(pub Vec<BoneOffset>);

impl Offsets {
    /// The offsets of `from` from `to`, where `from` was moving at
    /// `from_before` a [`VELOCITY_STEP`] earlier and `to` will be at
    /// `to_after` a step later. Bones missing from any of them get no
    /// offset.
    pub fn between(from_before: &Pose, from: &Pose, to: &Pose, to_after: &Pose) -> Self {
        let step = VELOCITY_STEP as f32;
        Self(
            from.iter()
                .zip(from_before)
                .zip(to.iter().zip(to_after))
                .map(|((from, before), (to, after))| {
                    let from_v = velocity(before, from, step);
                    let to_v = velocity(to, after, step);
                    BoneOffset {
                        translation: from.translation - to.translation,
                        translation_velocity: from_v.translation - to_v.translation,
                        rotation: turn_between(to.rotation, from.rotation),
                        rotation_velocity: from_v.rotation - to_v.rotation,
                        scale: from.scale - to.scale,
                        scale_velocity: from_v.scale - to_v.scale,
                    }
                })
                .collect(),
        )
    }

    /// Adds what's left of the offsets `elapsed` seconds after they were
    /// taken to `pose`, with a spring of `half_life` seconds.
    pub fn apply(&self, pose: &mut Pose, elapsed: f32, half_life: f32) {
        for (bone, offset) in pose.iter_mut().zip(&self.0) {
            let left = offset.decayed(elapsed, half_life);
            bone.translation += left.translation;
            bone.rotation = (from_scaled_axis(left.rotation) * bone.rotation).normalize();
            bone.scale += left.scale;
        }
    }

    /// The largest translation offset left `elapsed` seconds in, for tests
    /// and the inspector.
    pub fn largest_left(&self, elapsed: f32, half_life: f32) -> f32 {
        self.0
            .iter()
            .map(|offset| offset.decayed(elapsed, half_life))
            .map(|left| left.translation.length().max(left.rotation.length()))
            .fold(0.0, f32::max)
    }
}

impl BoneOffset {
    /// What's left of it `t` seconds in (velocities too).
    pub fn decayed(&self, t: f32, half_life: f32) -> Self {
        let (translation, translation_velocity) =
            spring(self.translation, self.translation_velocity, t, half_life);
        let (rotation, rotation_velocity) =
            spring(self.rotation, self.rotation_velocity, t, half_life);
        let (scale, scale_velocity) = spring(self.scale, self.scale_velocity, t, half_life);
        Self {
            translation,
            translation_velocity,
            rotation,
            rotation_velocity,
            scale,
            scale_velocity,
        }
    }
}

/// A critically damped spring pulling `x` (moving at `v`) to zero: where
/// it is and how fast it moves `t` seconds later. The exact solution, so it
/// doesn't depend on the frame rate: `x(t) = e^(-yt) (x + (v + x y) t)`.
pub fn spring(x: Vec3, v: Vec3, t: f32, half_life: f32) -> (Vec3, Vec3) {
    if !(t.is_finite() && t > 0.0) {
        return (x, v);
    }
    if !(half_life.is_finite() && half_life > 1e-5) {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let y = 2.0 * std::f32::consts::LN_2 / half_life;
    let j = v + x * y;
    let decay = (-y * t).exp();
    (decay * (x + j * t), decay * (v - j * y * t))
}

/// The spring's half-life for a blend of `seconds`.
pub fn half_life(seconds: f64) -> f32 {
    (seconds.max(0.0) as f32) / HALF_LIVES_PER_BLEND
}

/// How fast a bone moves from `a` to `b` in `step` seconds.
fn velocity(a: &BoneTransform, b: &BoneTransform, step: f32) -> BoneOffset {
    BoneOffset {
        translation: (b.translation - a.translation) / step,
        rotation: turn_between(a.rotation, b.rotation) / step,
        scale: (b.scale - a.scale) / step,
        ..BoneOffset::default()
    }
}

/// The turn from `a` to `b` (so `b = turn * a`), the short way round, as an
/// axis scaled by its angle.
fn turn_between(a: Quat, b: Quat) -> Vec3 {
    let mut turn = b * a.inverse();
    if turn.w < 0.0 {
        turn = -turn;
    }
    let (axis, angle) = turn.normalize().to_axis_angle();
    if angle.is_finite() && angle.abs() > 1e-7 {
        axis * angle
    } else {
        Vec3::ZERO
    }
}

fn from_scaled_axis(turn: Vec3) -> Quat {
    let angle = turn.length();
    if angle > 1e-7 {
        Quat::from_axis_angle(turn / angle, angle)
    } else {
        Quat::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bone(x: f32, turn: f32) -> BoneTransform {
        BoneTransform {
            translation: Vec3::new(x, 0.0, 0.0),
            rotation: Quat::from_rotation_y(turn),
            scale: Vec3::ONE,
        }
    }

    #[test]
    fn the_spring_starts_where_it_is_and_settles_at_zero() {
        let x = Vec3::new(1.0, -2.0, 0.5);
        let v = Vec3::new(3.0, 0.0, -1.0);
        assert_eq!(spring(x, v, 0.0, 0.05), (x, v));
        let (left, speed) = spring(x, v, 1.0, 0.05);
        assert!(
            left.length() < 1e-4 && speed.length() < 1e-3,
            "{left} {speed}"
        );
        // It keeps the velocity it was given at the start.
        let (_, start) = spring(x, v, 1e-7, 0.05);
        assert!((start - v).length() < 1e-3, "{start} vs {v}");
    }

    #[test]
    fn the_spring_does_not_depend_on_the_frame_rate() {
        let x = Vec3::X;
        let v = Vec3::Y;
        let (mut a, mut va) = (x, v);
        for _ in 0..30 {
            (a, va) = spring(a, va, 1.0 / 60.0, 0.1);
        }
        let (b, _) = spring(x, v, 0.5, 0.1);
        assert!((a - b).length() < 1e-5, "{a} vs {b}");
        let _ = va;
    }

    #[test]
    fn an_offset_starts_at_the_old_pose_and_ends_at_the_new_one() {
        let from = vec![bone(1.0, 0.8)];
        let to = vec![bone(0.0, -0.2)];
        let offsets = Offsets::between(&from, &from, &to, &to);
        let mut pose = to.clone();
        offsets.apply(&mut pose, 0.0, half_life(0.25));
        assert!((pose[0].translation - from[0].translation).length() < 1e-5);
        assert!(pose[0].rotation.angle_between(from[0].rotation) < 1e-4);
        let mut done = to.clone();
        offsets.apply(&mut done, 0.25, half_life(0.25));
        assert!((done[0].translation - to[0].translation).length() < 0.01);
        assert!(done[0].rotation.angle_between(to[0].rotation) < 0.01);
    }

    #[test]
    fn rotations_take_the_short_way_round() {
        let a = Quat::from_rotation_z(3.0);
        let b = Quat::from_rotation_z(-3.0);
        let turn = turn_between(a, b);
        assert!(
            (turn.length() - (std::f32::consts::TAU - 6.0)).abs() < 1e-4,
            "{turn}"
        );
    }
}
