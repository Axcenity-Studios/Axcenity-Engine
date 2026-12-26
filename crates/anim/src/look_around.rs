//! A character controller's `LookAround` and `LookTarget` (2026-12-25,
//! characters reacting to their surroundings): where a character's head and
//! eyes look while it plays, so it doesn't stare ahead like a mannequin.
//!
//! What it looks at, first that applies:
//!
//! 1. **`LookTarget`**: a Part, an Attachment or a Model (its head), set by
//!    a script or a fight's lock-on. It wins over everything else, even
//!    with LookAround off.
//! 2. **Into a turn**: a character turning as it moves looks the way it's
//!    going before its body gets there.
//! 3. **The player's own character** (the one the device's input moves,
//!    given by the host with [`crate::Animators::set_own_character`]) looks
//!    where the camera looks, while that's ahead of it; behind it, ahead.
//! 4. **Any other character** looks at what's around it: every few seconds
//!    it picks someone nearby in front of it (nearer and more in front is
//!    likelier; now and then no one), and follows them with its eyes and
//!    head until it picks again. Running, it looks where it's going.
//!
//! The turn is shared from the spine up (the head most, the neck less, the
//! chest a little), held within how far a body turns to look (75° to the
//! side, 35° up or down), and eased: the head trails the eyes. A point
//! behind the character is given up on, easing back ahead. The eyes of a
//! FaceControls whose GazeMode is Animation look at the same point
//! (`face_world.rs`), so eyes lead and the head follows.

use std::collections::HashMap;

use axcenity_assets::{Assets, Pose, Rig};
use axcenity_core::{InstanceId, Value, World};
use glam::{Quat, Vec2, Vec3};

use crate::ragdoll;
use crate::retarget::{HumanBone, HumanoidMap};

/// The most the whole upper body turns to look, in radians: to the side,
/// and up or down.
const MOST_YAW: f32 = 1.31;
const MOST_PITCH: f32 = 0.61;
/// A point this far round from ahead (radians) is behind: given up on.
const BEHIND: f32 = 1.92;
/// Shares of a look: spine, chest, neck, head (they add up to 1).
const SHARES: [f32; 4] = [0.08, 0.14, 0.3, 0.48];
/// How quickly the head follows a look, in seconds; a LookTarget's faster.
const FOLLOW_TIME: f32 = 0.28;
const TARGET_TIME: f32 = 0.16;
/// How far a character notices others, in units.
const NOTICE_RANGE: f32 = 30.0;
/// How long a character looks at what it picked, in seconds (from, to).
const DWELL: (f32, f32) = (2.0, 5.0);
/// A turn this far between the way the character goes and the way it
/// faces (radians) is looked into.
const TURN_LOOK: f32 = 0.3;
/// Faster than this share of its controller's WalkSpeed (Classic: 24 units
/// a second) it looks where it's going.
const RUNNING: f32 = 1.5;
/// Slower than this share (Classic: 3), it isn't going anywhere.
const MOVING: f32 = 0.19;
/// How far ahead a look along the way it goes or the camera's points.
const AHEAD: f32 = 30.0;

/// The bones a look turns, found once per model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LookBones {
    /// Spine, chest (upper chest), neck, head; a skeleton may lack some.
    bones: [Option<usize>; 4],
    head: usize,
    /// The way the toes point at rest, in the file's space.
    forward: Vec3,
}

impl LookBones {
    /// A humanoid skeleton's, or `None` for one with no head.
    pub(crate) fn find(rig: &Rig) -> Option<Self> {
        let map = HumanoidMap::detect(&rig.bones);
        let head = map.get(HumanBone::Head)?;
        Some(Self {
            bones: [
                map.get(HumanBone::Spine),
                map.get(HumanBone::UpperChest)
                    .or_else(|| map.get(HumanBone::Chest)),
                map.get(HumanBone::Neck),
                Some(head),
            ],
            head,
            forward: crate::feet::rig_forward(rig).unwrap_or(Vec3::Z),
        })
    }
}

/// What a character looks at with: its controller's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Wanted {
    /// LookAround is on.
    pub around: bool,
    /// Its LookTarget, if it has one.
    pub target: Option<InstanceId>,
    /// What the controller's parts are in (the character).
    pub holder: Option<InstanceId>,
}

impl Wanted {
    pub(crate) fn any(&self) -> bool {
        self.around || self.target.is_some()
    }
}

/// The controller's look settings for the skinned MeshPart `owner`.
pub(crate) fn wanted(world: &World, owner: InstanceId) -> Wanted {
    let mut at = Some(owner);
    while let Some(id) = at.filter(|&id| id != world.workspace()) {
        let Some(instance) = world.get(id) else {
            break;
        };
        for &child in instance.children() {
            let Some(controller) = world.get(child) else {
                continue;
            };
            if controller.class().is_character_controller() {
                return Wanted {
                    around: controller.property("LookAround").and_then(Value::as_bool)
                        == Some(true),
                    target: controller
                        .property("LookTarget")
                        .and_then(Value::as_instance)
                        .filter(|&target| world.contains(target)),
                    holder: Some(id),
                };
            }
        }
        at = instance.parent();
    }
    Wanted::default()
}

/// What's going on around the character, from the host.
pub(crate) struct Around<'a> {
    /// Which way the camera looks.
    pub look: Option<Vec3>,
    /// The character the device's player moves.
    pub own: Option<InstanceId>,
    /// Resting heads by model key (shared with faces).
    pub heads: &'a mut HashMap<u64, Option<Vec3>>,
}

/// Where a character's looking has got to.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Run {
    /// The point it looks at this frame, in the world, if any.
    pub point: Option<Vec3>,
    /// Who it picked to look at, and for how much longer.
    picked: Option<InstanceId>,
    dwell: f32,
    /// Where its box was, and how fast it's going.
    last: Option<Vec3>,
    velocity: Vec3,
    /// The look now: to the left (positive) and up, in radians.
    turn: Vec2,
    seed: u32,
}

impl Run {
    /// Whether the head still turns, so it's posed until it faces ahead.
    pub(crate) fn busy(&self) -> bool {
        self.point.is_some() || self.turn.length() > 1e-4
    }

    fn random(&mut self) -> f32 {
        // xorshift32: the same each run, different per character.
        let mut x = if self.seed == 0 {
            0x9e37_79b9
        } else {
            self.seed
        };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Where the character's head is now, roughly (its resting head, placed).
fn head_of(world: &World, owner: InstanceId, rig: &Rig, bones: &LookBones) -> Option<Vec3> {
    let rest = rig.world(&rig.rest_pose())[bones.head].w_axis.truncate();
    ragdoll::placement(world, owner, rig).map(|place| place.transform_point3(rest))
}

/// The way the character faces, flat, in the world.
fn facing(world: &World, owner: InstanceId, rig: &Rig, bones: &LookBones) -> Option<Vec3> {
    let place = ragdoll::placement(world, owner, rig)?;
    let (_, turned, _) = place.to_scale_rotation_translation();
    let forward = turned * bones.forward;
    Vec3::new(forward.x, 0.0, forward.z).try_normalize()
}

/// Works out what the character in `owner` looks at this frame, before its
/// face and pose are made (`run.point`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn choose(
    world: &World,
    assets: &Assets,
    owner: InstanceId,
    rig: &Rig,
    bones: &LookBones,
    wanted: Wanted,
    around: Around,
    run: &mut Run,
    dt: f64,
) {
    let seconds = (dt as f32).max(0.0);
    if run.seed == 0 {
        run.seed = (owner.to_bits() as u32) ^ ((owner.to_bits() >> 32) as u32) | 1;
    }
    let (Some(head), Some(ahead)) = (
        head_of(world, owner, rig, bones),
        facing(world, owner, rig, bones),
    ) else {
        run.point = None;
        return;
    };
    // How fast it's going (a box put somewhere isn't going anywhere).
    let at = world
        .get(owner)
        .and_then(|part| part.property("Position"))
        .and_then(Value::as_vector3)
        .map(ragdoll::to_vec3);
    if let (Some(at), true) = (at, seconds > 0.0) {
        let moved = run.last.map_or(Vec3::ZERO, |last| (at - last) / seconds);
        let moved = if moved.length() > 400.0 {
            Vec3::ZERO
        } else {
            moved
        };
        run.velocity += (moved - run.velocity) * (1.0 - (-seconds / 0.1).exp());
        run.last = Some(at);
    }

    let point = |world: &World, heads: &mut HashMap<u64, Option<Vec3>>, target| {
        crate::face_world::look_point(world, assets, heads, target)
    };
    run.point = if let Some(target) = wanted.target {
        point(world, around.heads, target)
    } else if !wanted.around {
        None
    } else {
        let flat = Vec3::new(run.velocity.x, 0.0, run.velocity.z);
        let speed = flat.length();
        let going = flat / speed.max(1e-6);
        let mine = wanted.holder.is_some() && wanted.holder == around.own;
        let walk = crate::pace::Pace::of(world, owner).walk;
        if speed > MOVING * walk && going.dot(ahead) < TURN_LOOK.cos() && going.dot(ahead) > 0.0 {
            // Into the turn, ahead of the body.
            Some(head + going * AHEAD)
        } else if mine {
            around
                .look
                .filter(|look| {
                    Vec3::new(look.x, 0.0, look.z)
                        .normalize_or_zero()
                        .dot(ahead)
                        > 0.0
                })
                .map(|look| head + look * AHEAD)
        } else if speed > RUNNING * walk {
            None
        } else {
            run.dwell -= seconds;
            let gone = run.picked.is_some_and(|picked| !world.contains(picked));
            if run.dwell <= 0.0 || gone {
                run.picked = pick(world, wanted.holder, head, ahead, run);
                run.dwell = DWELL.0 + (DWELL.1 - DWELL.0) * run.random();
            }
            run.picked
                .and_then(|picked| point(world, around.heads, picked))
                .filter(|seen| seen.distance(head) <= NOTICE_RANGE * 1.2)
        }
    }
    .filter(|point| point.is_finite());

    // The look, eased, about the way the character faces.
    let wanted_turn = run.point.map_or(Vec2::ZERO, |point| {
        let to = point - head;
        let left = Vec3::Y.cross(ahead);
        let (x, y, z) = (to.dot(left), to.y, to.dot(ahead));
        let yaw = x.atan2(z);
        if yaw.abs() > BEHIND || to.length_squared() < 1e-6 {
            return Vec2::ZERO;
        }
        let pitch = y.atan2((x * x + z * z).sqrt());
        Vec2::new(
            yaw.clamp(-MOST_YAW, MOST_YAW),
            pitch.clamp(-MOST_PITCH, MOST_PITCH),
        )
    });
    let time = if wanted.target.is_some() {
        TARGET_TIME
    } else {
        FOLLOW_TIME
    };
    run.turn += (wanted_turn - run.turn) * (1.0 - (-seconds / time).exp());
    if run.turn.length() <= 1e-4 {
        run.turn = Vec2::ZERO;
    }
}

/// Someone near the character, in front of it, to look at: a character
/// with a controller, chosen at random, nearer and more in front likelier;
/// sometimes no one.
fn pick(
    world: &World,
    me: Option<InstanceId>,
    head: Vec3,
    ahead: Vec3,
    run: &mut Run,
) -> Option<InstanceId> {
    let mut seen: Vec<(InstanceId, f32)> = Vec::new();
    for id in world.descendants_iter(world.workspace()) {
        let Some(instance) = world.get(id) else {
            continue;
        };
        if !instance.class().is_character_controller() {
            continue;
        }
        let Some(character) = instance.parent().filter(|&parent| Some(parent) != me) else {
            continue;
        };
        let Some(at) = crate::ik_control::frame_of(world, character)
            .map(|frame| frame.position)
            .or_else(|| {
                world
                    .get(character)
                    .and_then(|model| model.property("PrimaryPart"))
                    .and_then(Value::as_instance)
                    .and_then(|part| crate::ik_control::frame_of(world, part))
                    .map(|frame| frame.position)
            })
        else {
            continue;
        };
        let to = at - head;
        let distance = to.length();
        if !(1e-3..=NOTICE_RANGE).contains(&distance) {
            continue;
        }
        let front = Vec3::new(to.x, 0.0, to.z).normalize_or_zero().dot(ahead);
        if front < -0.2 {
            continue;
        }
        let score = (1.0 - distance / NOTICE_RANGE) * (0.4 + 0.6 * front.max(0.0));
        seen.push((character, score));
    }
    // No one, a share of the time (more when there's little to see).
    let total: f32 = seen.iter().map(|(_, score)| score).sum::<f32>() + 0.35;
    let mut roll = run.random() * total;
    for (character, score) in seen {
        if roll < score {
            return Some(character);
        }
        roll -= score;
    }
    None
}

/// Turns the spine, neck and head of `pose` by the look worked out in
/// [`choose`].
pub(crate) fn turn(
    world: &World,
    owner: InstanceId,
    rig: &Rig,
    bones: &LookBones,
    pose: &mut Pose,
    run: &Run,
) {
    if run.turn == Vec2::ZERO {
        return;
    }
    let Some(place) = ragdoll::placement(world, owner, rig) else {
        return;
    };
    let (_, turned, _) = place.to_scale_rotation_translation();
    let Some(ahead) = facing(world, owner, rig, bones) else {
        return;
    };
    // In the file's axes: up, and the character's left.
    let up = (turned.inverse() * Vec3::Y).normalize_or_zero();
    let left = (turned.inverse() * Vec3::Y.cross(ahead)).normalize_or_zero();
    if up == Vec3::ZERO || left == Vec3::ZERO {
        return;
    }
    let world_pose = rig.world(pose);
    for (share, bone) in SHARES.iter().zip(bones.bones) {
        let Some(bone) = bone else {
            continue;
        };
        let yaw = Quat::from_axis_angle(up, run.turn.x * share);
        // Up is a turn back about the left, carried round by the yaw.
        let pitch = Quat::from_axis_angle(yaw * left, -run.turn.y * share);
        let here = pitch * yaw;
        let parent = rig.bones[bone].parent.map_or(Quat::IDENTITY, |parent| {
            world_pose[parent].to_scale_rotation_translation().1
        });
        if let Some(local) = pose.get_mut(bone) {
            let own = parent.inverse() * here * parent;
            local.rotation = (own * local.rotation).normalize();
        }
    }
}
