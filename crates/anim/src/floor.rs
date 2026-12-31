//! Keeping a sliding body on top of the floor (2026-12-29).
//!
//! The library's slide takes were made on a figure shaped unlike ours, and
//! their blends mix poses far apart: on the default character the drop
//! into a slide put both feet 18 cm into the floor, the hand it slides on
//! 6 cm, and the blend from a slide into a crouch a shoe 30 cm. While the
//! movement record says the character slides along the ground
//! (`MoveKind::Slide`), or lands or rolls on it (`Land`, `Roll`: the blend
//! from a fall into a landing put a shoe 4 cm in, 2026-12-29), and for a
//! moment after so the blends out are covered, each hand and foot that goes under the floor is lifted back
//! onto it: the knee or the elbow bends (`ik::reach_toward`, toward where
//! it bends already), the hand or the foot keeps its turn in the world.
//! Nothing else moves, and a limb above the floor is left alone, so the
//! pass changes nothing while the take keeps clear of the floor.
//!
//! The floor is the bottom of the character's MeshPart, where its feet
//! stand at rest: the ground under a controller standing on it. Foot
//! placement, after this, still moves the feet onto ground that is higher
//! or lower than that.
//!
//! How far under a limb is: the lowest of its contact points. A foot's are
//! on its sole (the heel, the ball and the toes' end, where they are at
//! rest on the floor, carried as the foot and toes turn), so a foot tipped
//! onto its heel or its toes is lifted by the corner that went in. The
//! wrist, the fingers, the elbow and the knee, and the forearm and the shin
//! halfway down, are balls as thick as the limb there with its clothes
//! (shares of the bones' lengths: a sleeve lying on the floor is looser
//! than the arm in it). The hand or
//! foot is lifted first, by its two bones; then an elbow or a knee still
//! under swings up on its shoulder or hip.

use axcenity_assets::{Pose, Rig};
use axcenity_core::{InstanceId, Value, World};
use glam::{Mat4, Vec3};

use crate::ik;
use crate::ragdoll::{self, Side, bone_kind};

/// How long after the slide ends the pass still holds, in seconds: the
/// blend out into a crouch or the getting up (`SlideEnd` is half a second).
const HOLD_AFTER: f32 = 0.7;
/// How quickly it comes on and goes off, in seconds to most of the way.
const EASE_IN: f32 = 0.03;
const EASE_OUT: f32 = 0.15;
/// How thick the limb is at a joint with its clothes, as a share of a
/// bone's length: the wrist and a finger's joints of the hand's (wrist to
/// fingertip), the elbow of the forearm's, the knee of the shin's.
const WRIST_SHARE: f32 = 0.3;
const FINGER_SHARE: f32 = 0.12;
const ELBOW_SHARE: f32 = 0.3;
const KNEE_SHARE: f32 = 0.2;
/// How far behind the ankle the heel reaches, and past the toes' joint
/// their end, as shares of the foot's length (ankle to toes).
const HEEL_SHARE: f32 = 0.3;
const TOE_END_SHARE: f32 = 0.45;
/// Under the floor by less than this (units) is left: a sole's edge.
const LEAVE: f32 = 0.01;
/// A foot standing on a top this far over it (shares of the shin's
/// length: about 13 cm on the default body) or less is brought down onto
/// it, all the way from up to [`SETTLE_FULL`] (7 cm) and less and less
/// further up.
const SETTLE_MOST: f32 = 0.3;
const SETTLE_FULL: f32 = 0.16;

/// A place on a limb that may meet the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Contact {
    /// A ball round a bone's joint, its radius in the file's space.
    Ball(usize, f32),
    /// A point on the sole, carried by a bone: where it is at rest across
    /// the ground (the file's X and Z), on the floor.
    Sole(usize, [f32; 2]),
}

/// A hand or a foot, and the two bones above it.
#[derive(Clone, Debug, PartialEq)]
struct Limb {
    end: usize,
    /// The knee or elbow's bone, then the hip or shoulder's.
    chain: [usize; 2],
    /// The hand or foot's own contacts.
    contacts: Vec<Contact>,
    /// How thick the knee or elbow is, and the shin or forearm halfway
    /// down (file space).
    middle: f32,
}

/// A two-legged, two-armed skeleton's hands and feet.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FloorBones {
    limbs: Vec<Limb>,
    /// Each bone at rest, in the file's space.
    rest: Vec<Mat4>,
}

impl FloorBones {
    /// The skeleton's hands and feet (bones named such as `LeftHand` and
    /// `RightFoot`), or `None` without both feet.
    pub(crate) fn find(rig: &Rig) -> Option<Self> {
        let rest = rig.world(&rig.rest_pose());
        let at = |bone: usize| rest[bone].w_axis.truncate();
        let find = |kinds: &[&str], side: Side| {
            rig.bones.iter().position(|bone| {
                let (kind, on) = bone_kind(&bone.name);
                on == Some(side) && kinds.contains(&kind.as_str())
            })
        };
        let below = |bone: usize| -> Vec<usize> {
            let mut found = Vec::new();
            let mut open = vec![bone];
            while let Some(at) = open.pop() {
                for (child, b) in rig.bones.iter().enumerate() {
                    if b.parent == Some(at) {
                        found.push(child);
                        open.push(child);
                    }
                }
            }
            found
        };
        let chain = |end: usize| {
            let above = ik::chain(rig, end, 2, |_| true);
            Some([*above.first()?, *above.get(1)?])
        };
        let mut limbs = Vec::new();
        for side in [Side::Left, Side::Right] {
            let foot = find(&["foot", "ankle"], side)?;
            let [calf, thigh] = chain(foot)?;
            let ankle = at(foot);
            let toe = rig.bones.iter().position(|bone| bone.parent == Some(foot));
            let toes = toe.map_or(ankle, at);
            let along = Vec3::new(toes.x - ankle.x, 0.0, toes.z - ankle.z);
            let ground = |point: Vec3| [point.x, point.z];
            let mut contacts = vec![
                Contact::Sole(foot, ground(ankle - along * HEEL_SHARE)),
                Contact::Sole(foot, ground(toes)),
            ];
            if let Some(toe) = toe {
                contacts.push(Contact::Sole(toe, ground(toes + along * TOE_END_SHARE)));
            }
            limbs.push(Limb {
                end: foot,
                chain: [calf, thigh],
                contacts,
                middle: at(calf).distance(ankle) * KNEE_SHARE,
            });
        }
        for side in [Side::Left, Side::Right] {
            let Some(hand) = find(&["hand", "wrist"], side) else {
                continue;
            };
            let Some([forearm, upper]) = chain(hand) else {
                continue;
            };
            let fingers = below(hand);
            let length = fingers
                .iter()
                .map(|&finger| at(finger).distance(at(hand)))
                .fold(0.0, f32::max);
            if length <= 0.0 {
                continue;
            }
            let mut contacts = vec![Contact::Ball(hand, length * WRIST_SHARE)];
            contacts.extend(
                fingers
                    .into_iter()
                    .map(|finger| Contact::Ball(finger, length * FINGER_SHARE)),
            );
            limbs.push(Limb {
                end: hand,
                chain: [forearm, upper],
                contacts,
                middle: at(forearm).distance(at(hand)) * ELBOW_SHARE,
            });
        }
        Some(Self { limbs, rest })
    }
}

/// What the pass carries from frame to frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Run {
    /// How much it holds, 0 to 1.
    weight: f32,
    /// Seconds since the character last slid.
    since: f32,
}

impl Run {
    /// Whether it still has limbs to let go of.
    pub(crate) fn busy(&self) -> bool {
        self.weight > 0.0
    }
}

/// Lifts the hands and feet of the skinned MeshPart `owner` that `pose`
/// puts under the floor, while `sliding` (the movement record says it
/// slides along the ground) and for [`HOLD_AFTER`] after.
#[allow(clippy::too_many_arguments)]
pub(crate) fn keep_on_top(
    world: &World,
    owner: InstanceId,
    rig: &Rig,
    bones: &FloorBones,
    pose: &mut Pose,
    run: &mut Run,
    sliding: bool,
    dt: f64,
) {
    let seconds = (dt as f32).max(0.0);
    run.since = if sliding { 0.0 } else { run.since + seconds };
    let (wanted, time) = if run.since <= HOLD_AFTER {
        (1.0, EASE_IN)
    } else {
        (0.0, EASE_OUT)
    };
    run.weight += (wanted - run.weight) * (1.0 - (-seconds / time).exp());
    if run.weight <= 1e-3 && wanted == 0.0 {
        run.weight = 0.0;
        return;
    }
    let Some(place) = ragdoll::placement(world, owner, rig) else {
        return;
    };
    let Some(floor) = bottom_of(world, owner) else {
        return;
    };
    lift(rig, bones, pose, place, floor, run.weight);
}

/// [`keep_on_top`]'s lifting, by `weight`, with the file's space put in the
/// world by `place` and the floor at height `floor`.
pub(crate) fn lift(
    rig: &Rig,
    bones: &FloorBones,
    pose: &mut Pose,
    place: Mat4,
    floor: f32,
    weight: f32,
) {
    let place_inv = place.inverse();
    // The floor in the file's space, under the character, and how big a
    // unit of the file's is in the world.
    let floor_in_file = place_inv
        .transform_point3(Vec3::new(place.w_axis.x, floor, place.w_axis.z))
        .y;
    let scale = place.determinant().abs().cbrt();
    // A unit up in the world, in the file's space.
    let up = place_inv.transform_vector3(Vec3::Y);
    for limb in &bones.limbs {
        // The hand or foot first; then the knee or elbow (which may carry
        // the hand or foot down again as it swings up), then the hand or
        // foot once more.
        lift_end(
            rig,
            bones,
            limb,
            pose,
            place,
            floor_in_file,
            floor,
            scale,
            up,
            weight,
        );
        lift_middle(rig, limb, pose, place, floor, scale, weight);
        lift_end(
            rig,
            bones,
            limb,
            pose,
            place,
            floor_in_file,
            floor,
            scale,
            up,
            weight,
        );
    }
}

/// Lifts each foot of `pose` (its file's space put in the world by
/// `place`, its soles at rest at the height `floor`) whose ankle `over`
/// says is over a top at height `top` and that is under it back onto it,
/// the knee bending, and the left foot (the one a step over's take stands
/// on the top) down onto it from up to [`SETTLE_MOST`] over it: stepping
/// over a box,
/// the take is keyed for one box, and over a taller one the foot on the
/// top sank into it as the body went down beyond, over a lower or a
/// deeper one it stood a few centimetres over it (2026-12-31).
pub(crate) fn lift_feet_onto(
    rig: &Rig,
    bones: &FloorBones,
    pose: &mut Pose,
    place: Mat4,
    (floor, top): (f32, f32),
    over: impl Fn(Vec3) -> bool,
) {
    let place_inv = place.inverse();
    let floor_in_file = place_inv
        .transform_point3(Vec3::new(place.w_axis.x, floor, place.w_axis.z))
        .y;
    let scale = place.determinant().abs().cbrt();
    let up = place_inv.transform_vector3(Vec3::Y);
    // The feet are the first two limbs, the left first (`FloorBones::find`).
    for (k, limb) in bones.limbs.iter().take(2).enumerate() {
        let now = rig.world(pose);
        let ankle = place.transform_point3(now[limb.end].w_axis.truncate());
        if !over(ankle) {
            continue;
        }
        if k == 0 {
            // Its sole's lowest point over the top: brought down onto it.
            let shin = now[limb.chain[0]]
                .w_axis
                .truncate()
                .distance(now[limb.end].w_axis.truncate())
                * scale;
            let gap = limb
                .contacts
                .iter()
                .map(|&contact| {
                    lowest(&now, &bones.rest, place, floor_in_file, scale, contact) - top
                })
                .fold(f32::INFINITY, f32::min);
            let (full, most) = (SETTLE_FULL * shin, SETTLE_MOST * shin);
            if gap > 0.0 && gap < most {
                let u = ((gap - full) / (most - full)).clamp(0.0, 1.0);
                let down = gap * (1.0 - u * u * (3.0 - 2.0 * u));
                let joints: Vec<Vec3> = now.iter().map(|m| m.w_axis.truncate()).collect();
                let turn = now[limb.end].to_scale_rotation_translation().1;
                let [mid, hip] = limb.chain;
                let middle = (joints[hip] + joints[limb.end]) * 0.5;
                let pole = Some(joints[mid] + (joints[mid] - middle));
                ik::reach_toward(
                    rig,
                    pose,
                    &[mid, hip],
                    limb.end,
                    joints[limb.end] - up * down,
                    pole,
                );
                let after = rig.world(pose);
                let parent = ik::parent_turn(rig, &after, limb.end);
                pose[limb.end].rotation = (parent.inverse() * turn).normalize();
            }
        }
        {
            lift_end(
                rig,
                bones,
                limb,
                pose,
                place,
                floor_in_file,
                top,
                scale,
                up,
                1.0,
            );
        }
    }
}

/// Lifts `limb`'s hand or foot by its two bones as far as it is under.
#[allow(clippy::too_many_arguments)]
fn lift_end(
    rig: &Rig,
    bones: &FloorBones,
    limb: &Limb,
    pose: &mut Pose,
    place: Mat4,
    floor_in_file: f32,
    floor: f32,
    scale: f32,
    up: Vec3,
    weight: f32,
) {
    let now = rig.world(pose);
    let depth = limb
        .contacts
        .iter()
        .map(|&contact| floor - lowest(&now, &bones.rest, place, floor_in_file, scale, contact))
        .fold(f32::NEG_INFINITY, f32::max);
    let depth = (depth - LEAVE).max(0.0) * weight;
    let [mid, top] = limb.chain;
    if depth.is_finite() && depth > 0.0 {
        let joints: Vec<Vec3> = now.iter().map(|m| m.w_axis.truncate()).collect();
        let turn = now[limb.end].to_scale_rotation_translation().1;
        // Bend on toward where it bends now.
        let middle = (joints[top] + joints[limb.end]) * 0.5;
        let pole = Some(joints[mid] + (joints[mid] - middle));
        let target = joints[limb.end] + up * depth;
        ik::reach_toward(rig, pose, &[mid, top], limb.end, target, pole);
        let after = rig.world(pose);
        let parent = ik::parent_turn(rig, &after, limb.end);
        pose[limb.end].rotation = (parent.inverse() * turn).normalize();
    }
}

/// Swings `limb`'s knee or elbow up on its hip or shoulder as far as it, or
/// the shin or forearm halfway down, is under.
fn lift_middle(
    rig: &Rig,
    limb: &Limb,
    pose: &mut Pose,
    place: Mat4,
    floor: f32,
    scale: f32,
    weight: f32,
) {
    let [mid, top] = limb.chain;
    let place_inv = place.inverse();
    let now = rig.world(pose);
    let (bend, end) = (now[mid].w_axis.truncate(), now[limb.end].w_axis.truncate());
    let depth = [bend, bend.lerp(end, 0.5)]
        .into_iter()
        .map(|at| floor - (place.transform_point3(at).y - limb.middle * scale))
        .fold(f32::NEG_INFINITY, f32::max);
    let depth = (depth - LEAVE).max(0.0) * weight;
    if depth.is_finite() && depth > 0.0 {
        // Up by as much, the elbow or knee keeping its distance from
        // the shoulder or hip, and its way round it across the ground.
        let shoulder = place.transform_point3(now[top].w_axis.truncate());
        let bend = place.transform_point3(bend);
        let length = shoulder.distance(bend);
        let rise = (bend.y + depth - shoulder.y).clamp(-length, length);
        let across = Vec3::new(bend.x - shoulder.x, 0.0, bend.z - shoulder.z)
            .try_normalize()
            .unwrap_or(Vec3::X);
        let wanted =
            shoulder + across * (length * length - rise * rise).max(0.0).sqrt() + Vec3::Y * rise;
        ik::reach_toward(
            rig,
            pose,
            &[top],
            mid,
            place_inv.transform_point3(wanted),
            None,
        );
    }
}

/// How high a contact's lowest point is in the world, with the bones at
/// `now` (`rest` at rest), the file's space put in the world by `place`,
/// the floor at `floor_in_file` in the file's space, and a file unit
/// `scale` units in the world.
fn lowest(
    now: &[Mat4],
    rest: &[Mat4],
    place: Mat4,
    floor_in_file: f32,
    scale: f32,
    contact: Contact,
) -> f32 {
    match contact {
        Contact::Ball(bone, radius) => {
            place.transform_point3(now[bone].w_axis.truncate()).y - radius * scale
        }
        Contact::Sole(bone, [x, z]) => {
            let at_rest = Vec3::new(x, floor_in_file, z);
            let carried = now[bone] * rest[bone].inverse();
            place.transform_point3(carried.transform_point3(at_rest)).y
        }
    }
}

/// The height of the bottom of a part's box.
pub(crate) fn bottom_of(world: &World, part: InstanceId) -> Option<f32> {
    let instance = world.get(part)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    Some(vector("Position")?.y - vector("Size")?.y.abs() * 0.5)
}
