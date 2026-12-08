//! Whole-body tracking: solving a tracked [`Body`] onto the rig, making one
//! from a posed rig for tests, and locking limbs.
//!
//! A headset with body tracking (`XR_FB_body_tracking`) reports the torso
//! and arms; with `XR_META_body_tracking_full_body`, the legs too. The
//! solver reads joint *positions*, as for fingers:
//!
//! - **Hips** go where the tracked hips are, turned to match the line
//!   between the hip joints and the way the spine rises.
//! - **Spine, neck and shoulders** swing each bone onto the direction
//!   between its two tracked joints. The head still turns with the
//!   headset, which is measured better.
//! - **Arms** reach the tracked hand's wrist (or the body's, when the hand
//!   isn't tracked), the elbow pointing at the tracked elbow.
//! - **Legs** reach the ankles, the knees pointing at the tracked knees,
//!   and each foot swings onto the ankle-to-ball direction.
//!
//! A Quest sees no legs: Meta's runtime estimates them ("generative
//! legs"), so they look plausible but aren't the wearer's own steps.
//!
//! [`LimbLock`] holds a limb (a leg, an arm, the spine) in the shape it had
//! relative to the hips, as a grip lock holds a hand.

use axcenity_anim::{HumanBone, ik};
use axcenity_assets::BoneTransform;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::frame::{ALL_BODY_JOINTS, BODY_JOINTS, Body, BodyJoint, HandSide, Pose, TrackedFrame};
use crate::solve::{Calibration, Solver, frame_match, position, rotation, set_world_rotation};

/// Which tracked joint stands for where each rig bone starts.
const AT: [(HumanBone, BodyJoint); 22] = {
    use BodyJoint as J;
    use HumanBone as B;
    [
        (B::Hips, J::Hips),
        (B::Spine, J::SpineLower),
        (B::Chest, J::SpineUpper),
        (B::UpperChest, J::Chest),
        (B::Neck, J::Neck),
        (B::Head, J::Head),
        (B::LeftShoulder, J::LeftShoulder),
        (B::LeftUpperArm, J::LeftUpperArm),
        (B::LeftLowerArm, J::LeftLowerArm),
        (B::LeftHand, J::LeftWrist),
        (B::RightShoulder, J::RightShoulder),
        (B::RightUpperArm, J::RightUpperArm),
        (B::RightLowerArm, J::RightLowerArm),
        (B::RightHand, J::RightWrist),
        (B::LeftUpperLeg, J::LeftUpperLeg),
        (B::LeftLowerLeg, J::LeftLowerLeg),
        (B::LeftFoot, J::LeftAnkle),
        (B::LeftToes, J::LeftBall),
        (B::RightUpperLeg, J::RightUpperLeg),
        (B::RightLowerLeg, J::RightLowerLeg),
        (B::RightFoot, J::RightAnkle),
        (B::RightToes, J::RightBall),
    ]
};

fn joint_of(role: HumanBone) -> Option<BodyJoint> {
    AT.iter().find(|(r, _)| *r == role).map(|(_, joint)| *joint)
}

/// The spine from the hips up, each bone swung onto its tracked direction.
const SPINE: [HumanBone; 5] = [
    HumanBone::Spine,
    HumanBone::Chest,
    HumanBone::UpperChest,
    HumanBone::Neck,
    HumanBone::Head,
];

impl Solver {
    /// Whether `body` has what the solver needs to place the hips.
    pub(crate) fn can_follow(&self, body: &Body) -> bool {
        body.has_all(&[
            BodyJoint::Hips,
            BodyJoint::SpineUpper,
            BodyJoint::LeftUpperLeg,
            BodyJoint::RightUpperLeg,
        ])
    }

    /// The tracked direction from `role`'s joint to `end`'s, in file space.
    fn tracked_between(
        &self,
        body: &Body,
        role: HumanBone,
        end: HumanBone,
        calibration: &Calibration,
    ) -> Option<Vec3> {
        let (from, to) = (joint_of(role)?, joint_of(end)?);
        (body.has(from) && body.has(to))
            .then(|| calibration.direction(body.position(to) - body.position(from)))
    }

    /// Swings `role`'s bone so it points from itself toward `end`'s bone
    /// along the tracked direction between their joints.
    fn swing_onto(
        &self,
        body: &Body,
        role: HumanBone,
        end: HumanBone,
        calibration: &Calibration,
        pose: &mut [BoneTransform],
    ) {
        let (Some(bone), Some(end_bone)) = (self.bone(role), self.bone(end)) else {
            return;
        };
        let Some(tracked) = self
            .tracked_between(body, role, end, calibration)
            .and_then(Vec3::try_normalize)
        else {
            return;
        };
        let world = self.rig.world(pose);
        let now = (position(&world, end_bone) - position(&world, bone)).try_normalize();
        if let Some(now) = now {
            let swing = Quat::from_rotation_arc(now, tracked);
            set_world_rotation(
                &self.rig,
                pose,
                &world,
                bone,
                swing * rotation(&world[bone]),
            );
        }
    }

    /// Places the hips and bends the spine (and shoulders) to `body`.
    pub(crate) fn solve_torso(
        &self,
        body: &Body,
        calibration: &Calibration,
        pose: &mut [BoneTransform],
    ) {
        let Some(hips) = self.bone(HumanBone::Hips) else {
            return;
        };
        let at = |role| self.bone(role).map(|bone| position(&self.rest_world, bone));
        // Up the spine (to the chest) and across the hips, at rest and now.
        let up_end = [HumanBone::Chest, HumanBone::Spine]
            .into_iter()
            .find(|role| self.bone(*role).is_some())
            .unwrap_or(HumanBone::Head);
        let rest = (|| {
            let hips_at = position(&self.rest_world, hips);
            Some((
                at(up_end)? - hips_at,
                at(HumanBone::LeftUpperLeg)? - at(HumanBone::RightUpperLeg)?,
            ))
        })();
        let tracked = (|| {
            Some((
                self.tracked_between(body, HumanBone::Hips, up_end, calibration)?,
                calibration.direction(
                    body.position(BodyJoint::LeftUpperLeg)
                        - body.position(BodyJoint::RightUpperLeg),
                ),
            ))
        })();
        let turn = match (rest, tracked) {
            (Some((up0, across0)), Some((up1, across1))) => {
                frame_match(up0, across0, up1, across1).unwrap_or(Quat::IDENTITY)
            }
            _ => Quat::IDENTITY,
        };
        let world = self.rig.world(pose);
        let target = calibration.point(body.position(BodyJoint::Hips));
        let parent = self.rig.bones[hips].parent.map(|parent| world[parent]);
        pose[hips].translation =
            parent.map_or(target, |parent| parent.inverse().transform_point3(target));
        set_world_rotation(
            &self.rig,
            pose,
            &world,
            hips,
            turn * rotation(&self.rest_world[hips]),
        );

        // Each spine bone swings toward the next one the rig has.
        let chain: Vec<HumanBone> = SPINE
            .into_iter()
            .filter(|role| self.bone(*role).is_some())
            .collect();
        for pair in chain.windows(2) {
            self.swing_onto(body, pair[0], pair[1], calibration, pose);
        }
        for (shoulder, upper) in [
            (HumanBone::LeftShoulder, HumanBone::LeftUpperArm),
            (HumanBone::RightShoulder, HumanBone::RightUpperArm),
        ] {
            self.swing_onto(body, shoulder, upper, calibration, pose);
        }
    }

    /// Where `body` says `side`'s elbow is, in file space.
    pub(crate) fn tracked_elbow(
        &self,
        body: &Body,
        side: HandSide,
        calibration: &Calibration,
    ) -> Option<Vec3> {
        let joint = match side {
            HandSide::Left => BodyJoint::LeftLowerArm,
            HandSide::Right => BodyJoint::RightLowerArm,
        };
        body.has(joint)
            .then(|| calibration.point(body.position(joint)))
    }

    /// An arm without a tracked hand reaches the body's wrist.
    pub(crate) fn reach_with_body(
        &self,
        body: &Body,
        side: HandSide,
        calibration: &Calibration,
        pose: &mut [BoneTransform],
    ) {
        let wrist = match side {
            HandSide::Left => BodyJoint::LeftWrist,
            HandSide::Right => BodyJoint::RightWrist,
        };
        if body.has(wrist) {
            let elbow = self.tracked_elbow(body, side, calibration);
            self.reach_arm(side, calibration.point(body.position(wrist)), elbow, pose);
        }
    }

    /// Each leg reaches its ankle, the knee toward the tracked knee, and
    /// the foot swings toward the ball of the foot.
    pub(crate) fn solve_legs(
        &self,
        body: &Body,
        calibration: &Calibration,
        pose: &mut [BoneTransform],
    ) {
        if !body.has_legs() {
            return;
        }
        for (upper, lower, foot, toes, knee, ankle) in [
            (
                HumanBone::LeftUpperLeg,
                HumanBone::LeftLowerLeg,
                HumanBone::LeftFoot,
                HumanBone::LeftToes,
                BodyJoint::LeftLowerLeg,
                BodyJoint::LeftAnkle,
            ),
            (
                HumanBone::RightUpperLeg,
                HumanBone::RightLowerLeg,
                HumanBone::RightFoot,
                HumanBone::RightToes,
                BodyJoint::RightLowerLeg,
                BodyJoint::RightAnkle,
            ),
        ] {
            let (Some(upper_bone), Some(lower_bone), Some(foot_bone)) =
                (self.bone(upper), self.bone(lower), self.bone(foot))
            else {
                continue;
            };
            ik::reach_toward(
                &self.rig,
                pose,
                &[lower_bone, upper_bone],
                foot_bone,
                calibration.point(body.position(ankle)),
                Some(calibration.point(body.position(knee))),
            );
            self.swing_onto(body, foot, toes, calibration, pose);
        }
    }

    /// The leg bones (both legs): the legs layer.
    pub fn leg_bone_names(&self) -> Vec<&str> {
        [
            HumanBone::LeftUpperLeg,
            HumanBone::LeftLowerLeg,
            HumanBone::LeftFoot,
            HumanBone::LeftToes,
            HumanBone::RightUpperLeg,
            HumanBone::RightLowerLeg,
            HumanBone::RightFoot,
            HumanBone::RightToes,
        ]
        .into_iter()
        .filter_map(|role| self.bone(role))
        .map(|bone| self.rig.bones[bone].name.as_str())
        .collect()
    }
}

/// What body tracking would report if the wearer stood in `pose` (the
/// solver's rig): each joint where its bone starts, with the legs.
pub(crate) fn synth_body(solver: &Solver, pose: &[BoneTransform]) -> Option<Body> {
    let world = solver.rig.world(pose);
    let mut joints = [Pose::IDENTITY; BODY_JOINTS];
    let mut valid = 0;
    for (role, joint) in AT {
        if let Some(bone) = solver.bone(role) {
            joints[joint as usize] = Pose::new(position(&world, bone), rotation(&world[bone]));
            valid |= joint.bit();
        }
    }
    // The middle of the spine, between the joints either side.
    let (lower, upper) = (BodyJoint::SpineLower, BodyJoint::SpineUpper);
    if valid & lower.bit() != 0 && valid & upper.bit() != 0 {
        let middle = joints[lower as usize].lerp(&joints[upper as usize], 0.5);
        joints[BodyJoint::SpineMiddle as usize] = middle;
        valid |= BodyJoint::SpineMiddle.bit();
    }
    // No upper chest bone: the chest joint sits a third of the way from the
    // spine's top to the neck.
    if valid & BodyJoint::Chest.bit() == 0
        && valid & upper.bit() != 0
        && valid & BodyJoint::Neck.bit() != 0
    {
        joints[BodyJoint::Chest as usize] =
            joints[upper as usize].lerp(&joints[BodyJoint::Neck as usize], 1.0 / 3.0);
        valid |= BodyJoint::Chest.bit();
    }
    (valid & BodyJoint::Hips.bit() != 0).then_some(Body {
        joints,
        valid,
        tracked: valid,
    })
}

/// A frame from a posed rig with its body tracked too ([`synth::frame`]
/// plus [`Body`]).
///
/// [`synth::frame`]: crate::synth::frame
pub fn synth_frame(solver: &Solver, pose: &[BoneTransform], time: f64) -> TrackedFrame {
    let mut frame = crate::synth::frame(solver, pose, time);
    frame.body = synth_body(solver, pose);
    frame
}

/// A limb, for locking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Limb {
    /// The spine, neck and shoulders.
    Spine,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl Limb {
    pub const ALL: [Limb; 5] = [
        Limb::Spine,
        Limb::LeftArm,
        Limb::RightArm,
        Limb::LeftLeg,
        Limb::RightLeg,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Limb::Spine => "Spine",
            Limb::LeftArm => "Left arm",
            Limb::RightArm => "Right arm",
            Limb::LeftLeg => "Left leg",
            Limb::RightLeg => "Right leg",
        }
    }

    /// The body joints it holds (bits, as in [`Body::valid`]).
    pub fn joints(self) -> u32 {
        use BodyJoint::*;
        let of = |joints: &[BodyJoint]| joints.iter().fold(0, |bits, joint| bits | joint.bit());
        match self {
            Limb::Spine => of(&[SpineLower, SpineMiddle, SpineUpper, Chest, Neck, Head]),
            Limb::LeftArm => of(&[LeftShoulder, LeftUpperArm, LeftLowerArm, LeftWrist]),
            Limb::RightArm => of(&[RightShoulder, RightUpperArm, RightLowerArm, RightWrist]),
            Limb::LeftLeg => of(&[LeftUpperLeg, LeftLowerLeg, LeftAnkle, LeftBall]),
            Limb::RightLeg => of(&[RightUpperLeg, RightLowerLeg, RightAnkle, RightBall]),
        }
    }

    /// The same limb on the other side.
    pub fn mirrored(self) -> Limb {
        match self {
            Limb::LeftArm => Limb::RightArm,
            Limb::RightArm => Limb::LeftArm,
            Limb::LeftLeg => Limb::RightLeg,
            Limb::RightLeg => Limb::LeftLeg,
            Limb::Spine => Limb::Spine,
        }
    }
}

/// A body's joints relative to its hips: a limb's shape, kept while the
/// hips move on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyShape {
    pub joints: [Pose; BODY_JOINTS],
}

impl BodyShape {
    pub fn of(body: &Body) -> Self {
        let hips = body.joint(BodyJoint::Hips).inverse();
        Self {
            joints: body.joints.map(|joint| hips.then(&joint)),
        }
    }

    /// `body` with `limb`'s joints put back in this shape on its hips.
    pub fn lock(&self, body: &Body, limb: Limb) -> Body {
        let hips = *body.joint(BodyJoint::Hips);
        let joints = limb.joints();
        let mut locked = *body;
        for (i, joint) in locked.joints.iter_mut().enumerate() {
            if joints & (1 << i) != 0 {
                *joint = hips.then(&self.joints[i]);
            }
        }
        locked.valid |= joints & ALL_BODY_JOINTS;
        locked.tracked |= joints & ALL_BODY_JOINTS;
        locked
    }
}

impl Serialize for BodyShape {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        crate::hands::poses_to_values(&self.joints).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for BodyShape {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = Vec::<[f32; 7]>::deserialize(deserializer)?;
        Ok(Self {
            joints: crate::hands::values_to_poses(&values)
                .ok_or_else(|| serde::de::Error::invalid_length(values.len(), &"23 body joints"))?,
        })
    }
}

/// A limb held in a captured shape for a stretch of a take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimbLock {
    pub limb: Limb,
    pub from: f64,
    pub to: f64,
    pub shape: BodyShape,
}

/// `frames` (as recorded) with each locked limb held while its lock does.
pub fn apply_limb_locks(frames: &mut [TrackedFrame], locks: &[LimbLock]) {
    if locks.is_empty() {
        return;
    }
    for frame in frames {
        let Some(body) = &mut frame.body else {
            continue;
        };
        for lock in locks
            .iter()
            .filter(|lock| frame.time >= lock.from && frame.time <= lock.to)
        {
            *body = lock.shape.lock(body, lock.limb);
        }
    }
}
