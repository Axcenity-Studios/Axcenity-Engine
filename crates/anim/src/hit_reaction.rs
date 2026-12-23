//! Hit reactions: a character that isn't ragdolling flinches from a blow
//! (`ragdoll:Hit`) and recovers, with no physics.
//!
//! A blow of impulse `J` landing at `p` on a body turns each joint from that
//! body up toward the hips by what it would turn a free chain: the angular
//! impulse about the joint, `(p - joint) × J`, over the moment of inertia of
//! everything beyond the joint (each body as a point at its middle, plus a
//! rod's own `L² / 12` along it). Each joint's turn then springs back to the
//! animation as muscles pull it, quickly and a little under critically
//! damped, so a hit reads as a jolt away from the blow and a recovery within
//! about half a second. The hips are left alone: the feet stay planted, and
//! the waist above them takes the body's share.
//!
//! [`Flinch`] is pure: the host gives it the bodies (where they are and how
//! heavy) and the pose, and lays the turns over the animated pose after
//! everything else but IK.

use axcenity_assets::{Pose, Rig};
use glam::{Mat4, Quat, Vec3};

/// How fast (radians a second) a flinched joint springs back.
pub const RECOVERY: f32 = 9.0;
/// How damped the spring back is, of critical.
const RECOVERY_DAMPING: f32 = 0.7;
/// The most any one joint is kicked (radians a second) and turned
/// (radians), so even a huge blow stays a flinch: a script that wants a
/// knock-down turns the ragdoll on.
const MOST_SPIN: f32 = 8.0;
const MOST_TURN: f32 = 0.6;

/// A body of the character, as a hit sees it.
#[derive(Clone, Copy, Debug)]
pub struct HitBody {
    /// The bone it poses.
    pub bone: usize,
    /// Its middle, in the world.
    pub centre: Vec3,
    pub mass: f32,
    /// Its length, end to end.
    pub length: f32,
}

/// A blow: to the body that poses `bone`, landing at `point`, of `impulse`
/// (mass times velocity), all in the world.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub bone: usize,
    pub point: Vec3,
    pub impulse: Vec3,
}

/// One joint's flinch: its turn (an axis times radians, in the world) and
/// how fast that changes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    bone: usize,
    angle: Vec3,
    spin: Vec3,
}

/// The joints a character is flinching at, springing back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flinch {
    turns: Vec<Turn>,
}

impl Flinch {
    /// Whether nothing is flinching.
    pub fn is_still(&self) -> bool {
        self.turns.is_empty()
    }

    /// The bones flinching now and how far each is turned (radians).
    pub fn angles(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.turns
            .iter()
            .map(|turn| (turn.bone, turn.angle.length()))
    }

    /// A `blow`, scaled by `strength` (the Ragdoll's `HitReaction`).
    /// `joints` are the bones' places in the world now (`place *
    /// rig.world(pose)`); `bodies` every body of the character.
    pub fn hit(
        &mut self,
        rig: &Rig,
        joints: &[Mat4],
        bodies: &[HitBody],
        blow: Blow,
        strength: f32,
    ) {
        let Blow {
            bone,
            point,
            impulse,
        } = blow;
        if !(strength > 0.0 && impulse.is_finite() && point.is_finite()) {
            return;
        }
        let is_body = |b: usize| bodies.iter().any(|body| body.bone == b);
        // The hit body's joint, then each body's above it, short of the
        // first body (the hips).
        let root = bodies.iter().map(|body| body.bone).min();
        let mut at = Some(bone);
        while let Some(joint) = at {
            if Some(joint) == root {
                break;
            }
            if is_body(joint) {
                self.kick(rig, joints, bodies, joint, point, impulse * strength);
            }
            at = rig.bones[joint].parent;
        }
    }

    fn kick(
        &mut self,
        rig: &Rig,
        joints: &[Mat4],
        bodies: &[HitBody],
        joint: usize,
        point: Vec3,
        impulse: Vec3,
    ) {
        let Some(pivot) = joints.get(joint).map(|m| m.w_axis.truncate()) else {
            return;
        };
        let inertia: f32 = bodies
            .iter()
            .filter(|body| is_within(rig, joint, body.bone))
            .map(|body| {
                body.mass * (body.centre.distance_squared(pivot) + body.length * body.length / 12.0)
            })
            .sum();
        if inertia.is_nan() || inertia <= 1.0e-6 {
            return;
        }
        let spin = ((point - pivot).cross(impulse) / inertia).clamp_length_max(MOST_SPIN);
        if !spin.is_finite() {
            return;
        }
        match self.turns.iter_mut().find(|turn| turn.bone == joint) {
            Some(turn) => turn.spin = (turn.spin + spin).clamp_length_max(MOST_SPIN),
            None => self.turns.push(Turn {
                bone: joint,
                angle: Vec3::ZERO,
                spin,
            }),
        }
    }

    /// Moves every flinch on by `dt` seconds, springing back, and forgets
    /// the ones that are back.
    pub fn step(&mut self, dt: f32) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let steps = (dt * 240.0).ceil().clamp(1.0, 64.0);
        let h = dt / steps;
        let (k, c) = (RECOVERY * RECOVERY, 2.0 * RECOVERY_DAMPING * RECOVERY);
        for turn in &mut self.turns {
            for _ in 0..steps as u32 {
                turn.spin += (-k * turn.angle - c * turn.spin) * h;
                turn.angle = (turn.angle + turn.spin * h).clamp_length_max(MOST_TURN);
            }
        }
        self.turns
            .retain(|turn| turn.angle.length() > 1.0e-4 || turn.spin.length() > 1.0e-3);
    }

    /// Lays the flinch over `pose`: each flinching joint's bone turned in
    /// the world by its turn about where it is. `place` is the rig's place in
    /// the world (its scale, if any, uniform).
    pub fn apply(&self, rig: &Rig, place: Mat4, pose: &mut Pose) {
        if self.turns.is_empty() {
            return;
        }
        let (_, placed, _) = place.to_scale_rotation_translation();
        let mut world: Vec<Quat> = Vec::with_capacity(rig.bones.len());
        for (i, bone) in rig.bones.iter().enumerate() {
            let parent = bone.parent.filter(|&p| p < i).map_or(placed, |p| world[p]);
            if let (Some(turn), Some(local)) = (
                self.turns.iter().find(|turn| turn.bone == i),
                pose.get_mut(i),
            ) {
                let delta = Quat::from_scaled_axis(turn.angle);
                let turned = (parent.inverse() * delta * parent * local.rotation).normalize();
                if turned.is_finite() {
                    local.rotation = turned;
                }
            }
            let local = pose.get(i).map_or(bone.rest.rotation, |b| b.rotation);
            world.push((parent * local).normalize());
        }
    }
}

/// Whether `bone` is `joint` or below it.
fn is_within(rig: &Rig, joint: usize, mut bone: usize) -> bool {
    loop {
        if bone == joint {
            return true;
        }
        match rig.bones.get(bone).and_then(|b| b.parent) {
            Some(parent) if parent != bone => bone = parent,
            _ => return false,
        }
    }
}
