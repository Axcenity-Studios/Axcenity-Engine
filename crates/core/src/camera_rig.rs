//! Camera rigs (engineering toolkit M5): a Camera that follows a target,
//! looks at one, and shakes like a handheld camera, a dolly or a drone.
//!
//! `FollowTarget` (an Instance) puts the Camera at the target's place plus
//! `FollowOffset` (world axes, units), catching up over `FollowDamping`
//! seconds (0 is rigid). `LookAtTarget` turns it to face that Instance's
//! place, keeping its roll. [`step`] moves every rigged Camera in the
//! Workspace by writing its `Position` and `Orientation`, so everything
//! that reads a Camera (scripts, Sequence cuts, Look through) sees the rig.
//!
//! `ShakeStyle` (`CameraShake`) with `ShakeAmount` and `ShakeSeed` is never
//! written to the Camera: [`shake`] is a pure function of time, applied to
//! the picture when it's drawn through the Camera, so it can't build up,
//! replicates as three numbers and looks the same in every frame of a film
//! however it's rendered. A Sequence can key `ShakeAmount`.

use crate::{ClassName, InstanceId, Value, Vector3, World};

/// How a rigged Camera shakes (`CameraShake`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShakeProfile {
    #[default]
    None,
    /// A camera held in the hands: a slow sway and a little breathing.
    Handheld,
    /// A camera on a dolly or a slider: small quick bumps from the track.
    Dolly,
    /// A camera on a drone: a slow drift and a wind-blown roll.
    Drone,
}

impl ShakeProfile {
    pub const NAMES: [&'static str; 4] = ["None", "Handheld", "Dolly", "Drone"];

    pub fn from_name(name: &str) -> Option<ShakeProfile> {
        Some(match name {
            "None" => ShakeProfile::None,
            "Handheld" => ShakeProfile::Handheld,
            "Dolly" => ShakeProfile::Dolly,
            "Drone" => ShakeProfile::Drone,
            _ => return None,
        })
    }

    /// Its waves at amount 1: for each of the position's three axes (units)
    /// and the pitch, yaw and roll (degrees), its size and its two
    /// frequencies (hertz), summed as two sines.
    fn waves(self) -> [(f64, f64, f64); 6] {
        match self {
            ShakeProfile::None => [(0.0, 0.0, 0.0); 6],
            ShakeProfile::Handheld => [
                (0.03, 0.31, 0.83),
                (0.04, 0.27, 0.61),
                (0.02, 0.23, 0.71),
                (0.7, 0.41, 1.13),
                (0.9, 0.29, 0.97),
                (0.5, 0.19, 0.67),
            ],
            ShakeProfile::Dolly => [
                (0.005, 2.9, 5.3),
                (0.012, 3.7, 6.1),
                (0.005, 3.1, 4.7),
                (0.12, 3.3, 5.9),
                (0.08, 2.7, 4.3),
                (0.05, 3.9, 6.7),
            ],
            ShakeProfile::Drone => [
                (0.15, 0.07, 0.17),
                (0.1, 0.09, 0.21),
                (0.15, 0.05, 0.13),
                (0.3, 0.11, 0.37),
                (0.4, 0.06, 0.19),
                (0.8, 0.13, 0.31),
            ],
        }
    }
}

/// How far the shake moves the view at `seconds`: a position offset
/// (units, world axes) and a turn (pitch, yaw and roll, degrees). The same
/// for the same profile, amount, seed and time.
pub fn shake(profile: ShakeProfile, amount: f64, seed: f64, seconds: f64) -> (Vector3, Vector3) {
    let mut out = [0.0f64; 6];
    for (axis, (size, slow, fast)) in profile.waves().into_iter().enumerate() {
        // A phase for each axis and wave from the seed, so two cameras
        // with different seeds don't shake together.
        let phase = |wave: f64| {
            let n = (seed * 12.9898 + axis as f64 * 78.233 + wave * 37.719).sin() * 43758.5453;
            n.fract() * std::f64::consts::TAU
        };
        let t = seconds * std::f64::consts::TAU;
        out[axis] = size
            * amount
            * (0.65 * (slow * t + phase(1.0)).sin() + 0.35 * (fast * t + phase(2.0)).sin());
    }
    let v = |a: f64, b: f64, c: f64| Vector3::new(a as f32, b as f32, c as f32);
    (v(out[0], out[1], out[2]), v(out[3], out[4], out[5]))
}

/// A Camera's rig settings, read from its properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    pub follow: Option<InstanceId>,
    pub offset: Vector3,
    /// Seconds to catch up about two thirds of the way; 0 is rigid.
    pub damping: f64,
    pub look_at: Option<InstanceId>,
    pub shake: ShakeProfile,
    pub amount: f64,
    pub seed: f64,
}

impl Rig {
    /// The rig of `camera` in `world`, if it's a Camera.
    pub fn of(world: &World, camera: InstanceId) -> Option<Rig> {
        let camera = world
            .get(camera)
            .filter(|i| i.class() == ClassName::Camera)?;
        let number = |name: &str, default: f64| {
            camera
                .property(name)
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let target = |name: &str| {
            camera
                .property(name)
                .and_then(Value::as_instance)
                .filter(|&id| world.contains(id))
        };
        Some(Rig {
            follow: target("FollowTarget"),
            offset: camera
                .property("FollowOffset")
                .and_then(Value::as_vector3)
                .unwrap_or(Vector3::new(0.0, 0.0, 0.0)),
            damping: number("FollowDamping", 0.3).clamp(0.0, 10.0),
            look_at: target("LookAtTarget"),
            shake: match camera.property("ShakeStyle") {
                Some(Value::EnumItem(item)) => {
                    ShakeProfile::from_name(&item.item).unwrap_or_default()
                }
                _ => ShakeProfile::None,
            },
            amount: number("ShakeAmount", 1.0).clamp(0.0, 10.0),
            seed: number("ShakeSeed", 0.0),
        })
    }

    /// The shake at `seconds`, as [`shake`] gives it.
    pub fn shake_at(&self, seconds: f64) -> (Vector3, Vector3) {
        shake(self.shake, self.amount, self.seed, seconds)
    }
}

/// Where an Instance a rig follows or looks at is: its `Position`, or for
/// one without (a Model, a Folder) the middle of the box round the parts
/// in it.
pub fn target_position(world: &World, id: InstanceId) -> Option<Vector3> {
    let instance = world.get(id)?;
    if let Some(position) = instance.property("Position").and_then(Value::as_vector3) {
        return Some(position);
    }
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for part in world.all_below(id, ClassName::is_base_part) {
        let Some(p) = world
            .get(part)
            .and_then(|part| part.property("Position"))
            .and_then(Value::as_vector3)
        else {
            continue;
        };
        for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
            low[axis] = low[axis].min(value);
            high[axis] = high[axis].max(value);
        }
    }
    low[0].is_finite().then(|| {
        Vector3::new(
            0.5 * (low[0] + high[0]),
            0.5 * (low[1] + high[1]),
            0.5 * (low[2] + high[2]),
        )
    })
}

/// The Orientation (degrees, as a Camera's) that looks from `from` toward
/// `to`, with `roll` kept. `None` when the two are the same point.
pub fn orientation_toward(from: Vector3, to: Vector3, roll: f32) -> Option<Vector3> {
    let (x, y, z) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let length = (x * x + y * y + z * z).sqrt();
    if length < 1e-6 {
        return None;
    }
    let pitch = (y / length).clamp(-1.0, 1.0).asin().to_degrees();
    let yaw = (-x).atan2(-z).to_degrees();
    Some(Vector3::new(pitch, yaw, roll))
}

/// Where a rigged Camera is after `seconds` from `position`: at its
/// follow target plus offset, caught up by its damping (all the way when
/// `seconds` is `None`, as for a frame shown on its own), and the way it
/// looks. `None` for a Camera with no follow or look-at target.
pub fn placed(
    world: &World,
    camera: InstanceId,
    (position, orientation): (Vector3, Vector3),
    seconds: Option<f64>,
) -> Option<(Vector3, Vector3)> {
    let rig = Rig::of(world, camera)?;
    if rig.follow.is_none() && rig.look_at.is_none() {
        return None;
    }
    let mut at = position;
    if let Some(goal) = rig.follow.and_then(|id| target_position(world, id)) {
        let goal = Vector3::new(
            goal.x + rig.offset.x,
            goal.y + rig.offset.y,
            goal.z + rig.offset.z,
        );
        // The share of the way it catches up: exponential, so it's the
        // same however the time is split into steps.
        let share = match seconds {
            Some(dt) if rig.damping > 0.0 => 1.0 - (-dt.max(0.0) / rig.damping).exp(),
            _ => 1.0,
        } as f32;
        at = Vector3::new(
            at.x + (goal.x - at.x) * share,
            at.y + (goal.y - at.y) * share,
            at.z + (goal.z - at.z) * share,
        );
    }
    let turned = rig
        .look_at
        .and_then(|id| target_position(world, id))
        .and_then(|target| orientation_toward(at, target, orientation.z))
        .unwrap_or(orientation);
    Some((at, turned))
}

/// Moves every rigged Camera in the Workspace on by `seconds` (`None`:
/// straight to where its targets put it), writing its `Position` and
/// `Orientation`. Unchanged values aren't written.
pub fn step(world: &mut World, seconds: Option<f64>) {
    let cameras = world.all_below(world.workspace(), |class| class == ClassName::Camera);
    for id in cameras {
        let Some(camera) = world.get(id) else {
            continue;
        };
        let vector = |name| camera.property(name).and_then(Value::as_vector3);
        let (Some(position), Some(orientation)) = (vector("Position"), vector("Orientation"))
        else {
            continue;
        };
        let Some((at, turned)) = placed(world, id, (position, orientation), seconds) else {
            continue;
        };
        if at != position {
            let _ = world.set_property(id, "Position", Value::Vector3(at));
        }
        if turned != orientation {
            let _ = world.set_property(id, "Orientation", Value::Vector3(turned));
        }
    }
}

#[cfg(test)]
#[path = "camera_rig_tests.rs"]
mod tests;
