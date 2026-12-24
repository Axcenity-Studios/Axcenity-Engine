//! Solving tracked frames onto a humanoid rig.
//!
//! The solver works in the rig's file space (where [`Rig::world`] puts its
//! bones) and reads only what the headset measures well:
//!
//! - **Fingers and hands** from joint *positions* (never a runtime's joint
//!   axes): each finger bone is swung from where it would point if it
//!   followed its parent onto the direction between its two tracked
//!   joints; the hand turns so its middle finger and palm match. Both rest
//!   poses (T or A) work, since every direction is measured against the
//!   rig's own rest.
//! - **Arms** reach the tracked wrist with two-bone IK
//!   ([`ik::reach_toward`]), the elbow pointing down, out and back.
//! - **Head** turns as the headset turns. The hips stay under the head
//!   (facing where the head faces); the spine leans, then the hips drop,
//!   when the head goes lower than standing. Legs are left as they are
//!   (a clip's other layers or a later body-tracking phase move them).
//!
//! A part that isn't tracked in a frame keeps the pose it had, so a hand
//! that drops out of view freezes instead of snapping to rest.

use axcenity_anim::{Digit, HumanBone, HumanoidMap, Segment, Side, ik};
use axcenity_assets::{BoneTransform, Keys, Rig, Take, TakeClip, Track};
use glam::{Mat3, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::frame::{Hand, HandJoint, HandSide, Pose, TrackedFrame};

/// The most the spine leans forward before the hips drop instead.
const MAX_LEAN: f32 = 70.0 * std::f32::consts::PI / 180.0;

/// How tracking space lines up with the rig: which way the wearer faced and
/// where they stood when calibrated, and how much taller or shorter the
/// character is. Positions go through all of it; directions only turn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredCalibration", into = "StoredCalibration")]
pub struct Calibration {
    /// Turns tracking space about +Y so the wearer's facing at calibration
    /// becomes the character's.
    pub turn: Quat,
    /// The point on the floor under the wearer's head at calibration, in
    /// tracking space.
    pub origin: Vec3,
    /// The point on the floor under the character's eyes at rest, in the
    /// rig's file space.
    pub rig_origin: Vec3,
    /// The character's eye height over the wearer's.
    pub scale: f32,
    /// The character's hand length over the wearer's. When the hands are
    /// close (a clap, interlaced fingers, a two-handed grip), the space
    /// between them is scaled by this rather than by height, so hands that
    /// touch on the wearer touch on the character.
    pub hand_scale: f32,
}

impl Calibration {
    /// Tracking space is the rig's file space: for frames made from the rig
    /// itself.
    pub const IDENTITY: Self = Self {
        turn: Quat::IDENTITY,
        origin: Vec3::ZERO,
        rig_origin: Vec3::ZERO,
        scale: 1.0,
        hand_scale: 1.0,
    };

    /// From a frame of the wearer standing straight, looking ahead. `None`
    /// without a head, or with the head below 20 cm.
    pub fn standing(frame: &TrackedFrame, solver: &Solver) -> Option<Self> {
        Self::standing_at(frame, solver, frame.head?.position.y)
    }

    /// Faces the wearer the way `frame`'s head looks and stands them where
    /// it is, sized by `eye_height` (metres, standing) rather than the
    /// head's height in `frame`, which is wrong when they sit or crouch
    /// there. `None` without a head, or below 20 cm.
    pub fn standing_at(frame: &TrackedFrame, solver: &Solver, eye_height: f32) -> Option<Self> {
        let head = frame.head?;
        if eye_height < 0.2 {
            return None;
        }
        let facing = flat(head.orientation * Vec3::NEG_Z)?;
        Some(Self {
            turn: yaw_between(facing, solver.forward),
            origin: Vec3::new(head.position.x, 0.0, head.position.z),
            rig_origin: Vec3::new(solver.eye.x, solver.floor, solver.eye.z),
            scale: (solver.eye.y - solver.floor) / eye_height,
            hand_scale: (solver.eye.y - solver.floor) / eye_height,
        })
    }

    /// Sizes the wearer by their hands when their eye height disagrees: a
    /// wearer seated, or on a runtime whose floor is off, has eyes far
    /// lower than their size, and sizing by eye height alone stretches
    /// their reach until the character's arms can't follow. When the eye
    /// height's size and `hand_scale` (the character's hand length over
    /// the wearer's) differ by more than [`SIZE_AGREES`], the hands' is
    /// taken and the wearer lifted so their eyes land at the character's.
    pub fn size_by_hands(&mut self, solver: &Solver, hand_scale: f32) {
        self.hand_scale = hand_scale;
        if hand_scale <= 0.0 || !hand_scale.is_finite() {
            return;
        }
        let ratio = self.scale / hand_scale;
        if (1.0 / SIZE_AGREES..=SIZE_AGREES).contains(&ratio) {
            return;
        }
        let rig_eyes = solver.eye.y - solver.floor;
        // Where the wearer's eyes are, over their floor.
        let eyes = self.origin.y + rig_eyes / self.scale;
        self.scale = hand_scale;
        self.origin.y = eyes - rig_eyes / hand_scale;
    }

    /// A point in tracking space, in the rig's file space.
    pub fn point(&self, point: Vec3) -> Vec3 {
        self.rig_origin + self.turn * ((point - self.origin) * self.scale)
    }

    /// A direction in tracking space, in the rig's file space.
    pub fn direction(&self, direction: Vec3) -> Vec3 {
        self.turn * direction
    }
}

/// How far sizing by eye height and by hand length may disagree (as a
/// ratio) before the hands' is believed ([`Calibration::size_by_hands`]).
pub const SIZE_AGREES: f32 = 1.12;

/// How a calibration is written in a take file's settings: numbers, since
/// the math types aren't serializable themselves.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct StoredCalibration {
    turn: [f32; 4],
    origin: [f32; 3],
    rig_origin: [f32; 3],
    scale: f32,
    /// Missing in takes from before hand sizing: the body's scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hand_scale: Option<f32>,
}

impl From<Calibration> for StoredCalibration {
    fn from(calibration: Calibration) -> Self {
        Self {
            turn: calibration.turn.to_array(),
            origin: calibration.origin.to_array(),
            rig_origin: calibration.rig_origin.to_array(),
            scale: calibration.scale,
            hand_scale: Some(calibration.hand_scale),
        }
    }
}

impl From<StoredCalibration> for Calibration {
    fn from(stored: StoredCalibration) -> Self {
        let turn = Quat::from_array(stored.turn);
        Self {
            turn: if turn.is_finite() && turn.length_squared() > 1e-6 {
                turn.normalize()
            } else {
                Quat::IDENTITY
            },
            origin: Vec3::from_array(stored.origin),
            rig_origin: Vec3::from_array(stored.rig_origin),
            scale: stored.scale,
            hand_scale: stored.hand_scale.unwrap_or(stored.scale),
        }
    }
}

impl Default for Calibration {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Why a rig can't be solved onto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveError {
    /// The humanoid roles it has no bone for.
    pub missing: Vec<&'static str>,
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "its skeleton has no bone for {}; set them in a rig definition",
            self.missing.join(", ")
        )
    }
}

impl std::error::Error for SolveError {}

/// One finger's bones on the rig, and what ends each of its three segments.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Finger {
    /// Proximal, intermediate, distal.
    pub bones: [Option<usize>; 3],
    /// The bone where each segment ends: the next segment, and for the
    /// distal one its first child (a tip bone), if any.
    pub ends: [Option<usize>; 3],
}

/// One arm to place: its side, tracked hand, where the wrist goes (file
/// space) and where the elbow points, when known.
#[derive(Clone, Copy)]
struct Arm<'a> {
    side: HandSide,
    hand: &'a Hand,
    wrist: Vec3,
    elbow: Option<Vec3>,
}

/// A hand joint this close to the other hand (metres, tracked) counts as
/// touching it when the hand is fitted.
const FIT_REACH: f32 = 0.08;
/// How much more a touching joint weighs than one far from the other hand.
const FIT_CONTACT: f32 = 6.0;

/// Where to look at a posed character from ([`Solver::viewpoints`]), in
/// the rig's own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewpoints {
    /// Between the eyes.
    pub eye: Vec3,
    /// Which way the head faces.
    pub looking: Vec3,
    /// The middle of each palm, `[left, right]` (the character's own).
    pub palms: [Vec3; 2],
    /// Which way the body faces, level.
    pub facing: Vec3,
    pub hips: Vec3,
    /// The floor's height, and the eyes' height above it at rest.
    pub floor: f32,
    pub eye_height: f32,
}

/// Puts tracked frames onto one humanoid rig.
#[derive(Clone, Debug)]
pub struct Solver {
    pub(crate) rig: Rig,
    pub(crate) map: HumanoidMap,
    pub(crate) rest: Vec<BoneTransform>,
    pub(crate) rest_world: Vec<Mat4>,
    /// Which way the character faces at rest, level.
    pub(crate) forward: Vec3,
    /// Between the eyes at rest.
    pub(crate) eye: Vec3,
    /// The height of the lowest joint at rest.
    pub(crate) floor: f32,
    /// `[left, right]` × thumb to little.
    pub(crate) fingers: [[Finger; 5]; 2],
    /// Whether hands near each other are placed by all their joints rather
    /// than by the wrist alone ([`Solver::set_hand_fit`]).
    pub(crate) hand_fit: bool,
    /// Whether overlapping fingers and palms are pushed apart
    /// ([`Solver::set_keep_apart`]).
    pub(crate) keep_apart: bool,
    /// Whether an untracked elbow turns with the palm
    /// ([`Solver::set_turn_forearms`]).
    pub(crate) turn_forearms: bool,
    /// The last frame's fingers, for easing what keeping the hands apart
    /// adds from one frame to the next.
    pub(crate) last_fingers: LastFingers,
}

/// The finger bones' turns the last frame solved: as tracked, and as left
/// after keeping the hands apart. A solver is shared by `&`, so it sits
/// behind a lock; a copied solver starts with a copy of it.
#[derive(Debug, Default)]
pub(crate) struct LastFingers(std::sync::Mutex<Option<(Vec<Quat>, Vec<Quat>)>>);

impl Clone for LastFingers {
    fn clone(&self) -> Self {
        Self(std::sync::Mutex::new(self.take_copy()))
    }
}

impl LastFingers {
    fn take_copy(&self) -> Option<(Vec<Quat>, Vec<Quat>)> {
        self.0.lock().map_or(None, |last| last.clone())
    }

    fn set(&self, last: Option<(Vec<Quat>, Vec<Quat>)>) {
        if let Ok(mut kept) = self.0.lock() {
            *kept = last;
        }
    }
}

/// How far the elbow may turn from its usual place each way to untwist
/// the wrist: steps of so many degrees.
const ELBOW_STEPS: i32 = 5;
const ELBOW_STEP: f32 = 12.0;
/// What turning the elbow costs against the wrist's twist (both radians):
/// it moves only when that takes off more than twice as much twist.
const ELBOW_COST: f32 = 0.5;
/// How much what keeps a finger out of the other hand may change in a
/// frame, degrees.
const CONTACT_EASE: f32 = 3.0;
/// The most keeping the hands apart bends a finger joint, degrees.
const CONTACT_MOST: f32 = 30.0;

const NEEDED: [HumanBone; 8] = [
    HumanBone::Hips,
    HumanBone::Head,
    HumanBone::LeftUpperArm,
    HumanBone::LeftLowerArm,
    HumanBone::LeftHand,
    HumanBone::RightUpperArm,
    HumanBone::RightLowerArm,
    HumanBone::RightHand,
];

impl Solver {
    /// A solver for `rig`, its bones matched to humanoid roles by `map`
    /// (from [`HumanoidMap::for_skeleton`], so a rig definition can name
    /// them). It needs hips, head and both arms; fingers are optional.
    pub fn new(rig: Rig, map: HumanoidMap) -> Result<Self, SolveError> {
        let missing: Vec<&'static str> = NEEDED
            .iter()
            .filter(|role| map.get(**role).is_none())
            .map(|role| role.name())
            .collect();
        if !missing.is_empty() {
            return Err(SolveError { missing });
        }
        let rest = rig.rest_pose();
        let rest_world = rig.world(&rest);
        let at = |role: HumanBone| position(&rest_world, map.get(role).unwrap_or(0));
        let side = at(HumanBone::LeftUpperArm) - at(HumanBone::RightUpperArm);
        let forward = flat(side.cross(Vec3::Y)).unwrap_or(Vec3::Z);
        let floor = rest_world
            .iter()
            .map(|world| world.w_axis.y)
            .fold(f32::INFINITY, f32::min);
        let head = at(HumanBone::Head);
        let eyes: Vec<Vec3> = ["LeftEye", "RightEye"]
            .iter()
            .filter_map(|name| rig.bone(name))
            .map(|bone| position(&rest_world, bone))
            .collect();
        let eye = if eyes.len() == 2 {
            (eyes[0] + eyes[1]) / 2.0
        } else {
            // About 9 cm up and 9 cm forward of the skull's base on a
            // 1.75 m person, scaled to this one.
            let size = (head.y - floor).max(0.1) / 1.6;
            head + (Vec3::Y + forward) * 0.09 * size
        };
        let mut fingers = [[Finger::default(); 5]; 2];
        for (hand, side) in [(0, Side::Left), (1, Side::Right)] {
            for (finger, digit) in Digit::ALL.into_iter().enumerate() {
                let bones =
                    Segment::ALL.map(|segment| map.get(HumanBone::Finger(side, digit, segment)));
                let tip = bones[2].and_then(|distal| {
                    rig.bones
                        .iter()
                        .position(|bone| bone.parent == Some(distal))
                });
                fingers[hand][finger] = Finger {
                    bones,
                    ends: [bones[1], bones[2], tip],
                };
            }
        }
        Ok(Self {
            rig,
            map,
            rest,
            rest_world,
            forward,
            eye,
            floor,
            fingers,
            hand_fit: true,
            keep_apart: true,
            turn_forearms: true,
            last_fingers: LastFingers::default(),
        })
    }

    /// Whether hands near each other (a clap, interlaced fingers, a
    /// two-handed grip) are placed so all their joints land closest to the
    /// tracked ones, the joints touching the other hand counting most, or
    /// by the wrist alone (the old way). On by default; off is for
    /// comparing.
    pub fn set_hand_fit(&mut self, on: bool) {
        self.hand_fit = on;
    }

    /// Whether an elbow nothing tracks turns with the palm, so a palm
    /// turned out or up turns the forearm instead of wringing the wrist
    /// (on by default; off is for comparing).
    pub fn set_turn_forearms(&mut self, on: bool) {
        self.turn_forearms = on;
    }

    /// Each tracked hand joint the rig has a bone at, with that bone: the
    /// wrist on the hand bone, and each finger's four joints on its three
    /// bones and the tip bone past them.
    pub fn hand_joint_bones(&self, side: HandSide) -> Vec<(HandJoint, usize)> {
        let hand = self.bone(match side {
            HandSide::Left => HumanBone::LeftHand,
            HandSide::Right => HumanBone::RightHand,
        });
        let mut pairs: Vec<(HandJoint, usize)> = hand
            .map(|bone| (HandJoint::Wrist, bone))
            .into_iter()
            .collect();
        for (finger, digit) in Digit::ALL.into_iter().enumerate() {
            let chain = &self.fingers[side.index()][finger];
            let joints = finger_joints(digit);
            let bones = [
                chain.bones[0],
                chain.bones[1],
                chain.bones[2],
                chain.ends[2],
            ];
            pairs.extend(
                joints
                    .into_iter()
                    .zip(bones)
                    .filter_map(|(joint, bone)| Some((joint, bone?))),
            );
        }
        pairs
    }

    /// The character's hand length at rest, metres: from the hand bone
    /// along the middle finger to its tip (the last segment taken as long
    /// as the one before when there's no tip bone).
    pub fn hand_length(&self, side: HandSide) -> Option<f32> {
        let hand = self.bone(match side {
            HandSide::Left => HumanBone::LeftHand,
            HandSide::Right => HumanBone::RightHand,
        })?;
        let middle = &self.fingers[side.index()][Digit::Middle as usize];
        let at = |bone: usize| position(&self.rest_world, bone);
        let [proximal, intermediate, distal] = middle.bones;
        let (proximal, intermediate, distal) = (proximal?, intermediate?, distal?);
        let last = match middle.ends[2] {
            Some(tip) => at(tip).distance(at(distal)),
            None => at(distal).distance(at(intermediate)),
        };
        Some(
            at(hand).distance(at(proximal))
                + at(proximal).distance(at(intermediate))
                + at(intermediate).distance(at(distal))
                + last,
        )
    }

    /// The rig it solves onto.
    pub fn rig(&self) -> &Rig {
        &self.rig
    }

    /// Every bone where it rests: where a solve starts.
    pub fn rest_pose(&self) -> Vec<BoneTransform> {
        self.rest.clone()
    }

    pub(crate) fn bone(&self, role: HumanBone) -> Option<usize> {
        self.map.get(role)
    }

    /// Moves `pose` (this rig's, bone by bone) to `frame`. Parts the frame
    /// doesn't track keep their place in `pose`.
    pub fn solve(
        &self,
        frame: &TrackedFrame,
        calibration: &Calibration,
        pose: &mut [BoneTransform],
    ) {
        // The body estimate only as far as it agrees with the headset and
        // the hands.
        let agreeing = frame
            .body
            .as_ref()
            .and_then(|body| self.agreeing_body(body, frame, calibration));
        let body = agreeing.as_ref().filter(|body| self.can_follow(body));
        match body {
            Some(body) => {
                self.solve_torso(body, calibration, pose);
                if let Some(head) = frame.head {
                    self.turn_head(head, calibration, pose);
                }
            }
            None => {
                if let Some(head) = frame.head {
                    self.solve_body(head, calibration, pose);
                }
            }
        }
        // The fingers as the last frame left them (`pose` comes back each
        // frame), for easing what keeping the hands apart adds.
        let fingers: Vec<usize> = HandSide::BOTH
            .into_iter()
            .flat_map(|side| self.finger_bones(side))
            .collect();
        let before: Vec<Quat> = fingers.iter().map(|&bone| pose[bone].rotation).collect();
        let wrists = wrist_targets(&frame.hands, calibration);
        let near = if self.hand_fit {
            closeness(&frame.hands)
        } else {
            0.0
        };
        let mut placed: [Option<Arm>; 2] = [None, None];
        for side in HandSide::BOTH {
            let elbow = body.and_then(|body| self.tracked_elbow(body, side, calibration));
            match (&frame.hands[side.index()], wrists[side.index()]) {
                (Some(hand), Some(wrist)) => {
                    let other = frame.hands[side.other().index()].as_ref();
                    let near = other.map_or(0.0, |_| near);
                    let arm = Arm {
                        side,
                        hand,
                        wrist,
                        elbow,
                    };
                    placed[side.index()] =
                        Some(self.solve_arm(arm, other, near, calibration, pose));
                }
                _ => {
                    if let Some(body) = body {
                        self.reach_with_body(body, side, calibration, pose);
                    }
                }
            }
        }
        if self.keep_apart {
            // Palms that meet move their wrists apart, half each; then
            // fingers that sink into the other hand swing out of it.
            if let [Some(mut left), Some(mut right)] = placed {
                // A wrist moved turns its arm a little, so check again.
                for _ in 0..3 {
                    let Some(push) = self.palms_overlap(pose) else {
                        break;
                    };
                    for (arm, way) in [(&mut left, 0.5), (&mut right, -0.5)] {
                        arm.wrist += push * way;
                        self.place_hand(*arm, calibration, pose);
                    }
                }
            }
            if placed.iter().any(Option::is_some) {
                let tracked: Vec<Quat> = fingers.iter().map(|&bone| pose[bone].rotation).collect();
                self.part_fingers(pose);
                // What the push adds to a finger may change only a little a
                // frame, so a finger near the other hand eases out and back
                // instead of flicking as the overlap comes and goes. Only
                // when `pose` is the one the last frame left (live solving
                // and takes carry it on); a fresh pose takes the push whole.
                // (Compared by their dot: in f32 `angle_between` can't
                // tell turns closer than about 0.07 degrees apart.)
                let last = self.last_fingers.take_copy().filter(|(_, left)| {
                    left.len() == before.len()
                        && left
                            .iter()
                            .zip(&before)
                            .all(|(a, b)| a.dot(*b).abs() > 1.0 - 1e-5)
                });
                let most_push = CONTACT_MOST.to_radians();
                for (i, &bone) in fingers.iter().enumerate() {
                    // A finger pressed hard into the other hand bends only
                    // so far out of it: past that it would fold the wrong
                    // way, and a push that size flips from frame to frame.
                    let mut wants = pose[bone].rotation * tracked[i].inverse();
                    let push = wants.angle_between(Quat::IDENTITY);
                    if push > most_push {
                        wants = Quat::IDENTITY.slerp(wants, most_push / push);
                    }
                    if let Some((last_tracked, last_left)) = &last {
                        let was = last_left[i] * last_tracked[i].inverse();
                        let change = was.angle_between(wants);
                        let most = CONTACT_EASE.to_radians();
                        if change > most {
                            wants = was.slerp(wants, most / change);
                        }
                    }
                    pose[bone].rotation = (wants * tracked[i]).normalize();
                }
                let left = fingers.iter().map(|&bone| pose[bone].rotation).collect();
                self.last_fingers.set(Some((tracked, left)));
            }
            // What the fingers didn't clear by closing (or only eased
            // toward), the wrists do: the hands move apart until they
            // touch, half each, fingers as they are.
            if let [Some(mut left), Some(mut right)] = placed {
                for _ in 0..3 {
                    let Some(push) = self.hands_overlap(pose) else {
                        break;
                    };
                    for (arm, way) in [(&mut left, 0.5), (&mut right, -0.5)] {
                        arm.wrist += push * way;
                        self.place_hand(*arm, calibration, pose);
                    }
                }
            }
        }
        match body {
            Some(body) if body.has_legs() => self.solve_legs(body, calibration, pose),
            // Legs the estimate gave but that didn't agree stand straight,
            // not where an earlier frame left them.
            _ if frame.body.is_some_and(|body| body.has_legs()) => self.stand_legs(pose),
            _ => {}
        }
    }

    fn solve_body(&self, head: Pose, calibration: &Calibration, pose: &mut [BoneTransform]) {
        let (Some(hips), Some(head_bone)) =
            (self.bone(HumanBone::Hips), self.bone(HumanBone::Head))
        else {
            return;
        };
        let looking = calibration.direction(head.orientation * Vec3::NEG_Z);
        let up = calibration.direction(head.orientation * Vec3::Y);
        let turn = frame_match(self.forward, Vec3::Y, looking, up).unwrap_or(Quat::IDENTITY);
        let eye = calibration.point(head.position);
        let head_rest = position(&self.rest_world, head_bone);
        let head_at = eye - turn * (self.eye - head_rest);

        // The hips face where the head faces, under it.
        let facing = flat(turn * self.forward).unwrap_or(self.forward);
        let yaw = yaw_between(self.forward, facing);
        let hips_rest = position(&self.rest_world, hips);
        let offset = yaw * (head_rest - hips_rest);
        let (up_part, forward_part) = (offset.y, offset.dot(facing));
        let reach = (up_part * up_part + forward_part * forward_part).sqrt();
        let height = head_at.y - hips_rest.y;
        let lean = if height >= up_part || reach <= f32::EPSILON {
            0.0
        } else {
            ((height / reach).clamp(-1.0, 1.0).acos() - forward_part.atan2(up_part))
                .clamp(0.0, MAX_LEAN)
        };
        let left = Vec3::Y.cross(facing).normalize_or_zero();
        let hips_at = head_at - Quat::from_axis_angle(left, lean) * offset;

        let world = self.rig.world(pose);
        let parent = self.rig.bones[hips].parent.map(|parent| world[parent]);
        let local = parent.map_or(hips_at, |parent| parent.inverse().transform_point3(hips_at));
        pose[hips].translation = local;
        set_world_rotation(
            &self.rig,
            pose,
            &world,
            hips,
            yaw * rotation(&self.rest_world[hips]),
        );

        // The spine bends evenly to put the head over the hips.
        let spine: Vec<usize> = [
            HumanBone::Spine,
            HumanBone::Chest,
            HumanBone::UpperChest,
            HumanBone::Neck,
        ]
        .iter()
        .filter_map(|role| self.bone(*role))
        .collect();
        let world = self.rig.world(pose);
        let now = (position(&world, head_bone) - hips_at).normalize_or_zero();
        let wanted = (head_at - hips_at).normalize_or_zero();
        if !spine.is_empty() && now != Vec3::ZERO && wanted != Vec3::ZERO {
            let share = Quat::IDENTITY.slerp(
                Quat::from_rotation_arc(now, wanted),
                1.0 / spine.len() as f32,
            );
            for &bone in &spine {
                let world = self.rig.world(pose);
                set_world_rotation(
                    &self.rig,
                    pose,
                    &world,
                    bone,
                    share * rotation(&world[bone]),
                );
            }
        }
        self.turn_head(head, calibration, pose);
    }

    /// Turns the head bone as the headset turns.
    pub(crate) fn turn_head(
        &self,
        head: Pose,
        calibration: &Calibration,
        pose: &mut [BoneTransform],
    ) {
        let Some(head_bone) = self.bone(HumanBone::Head) else {
            return;
        };
        let looking = calibration.direction(head.orientation * Vec3::NEG_Z);
        let up = calibration.direction(head.orientation * Vec3::Y);
        let turn = frame_match(self.forward, Vec3::Y, looking, up).unwrap_or(Quat::IDENTITY);
        let world = self.rig.world(pose);
        set_world_rotation(
            &self.rig,
            pose,
            &world,
            head_bone,
            turn * rotation(&self.rest_world[head_bone]),
        );
    }

    /// Reaches `side`'s arm so the wrist is at `wrist` (file space), the
    /// elbow toward `elbow` when known, else down, out and back.
    pub(crate) fn reach_arm(
        &self,
        side: HandSide,
        wrist: Vec3,
        elbow: Option<Vec3>,
        pose: &mut [BoneTransform],
    ) {
        let Some((upper, lower, hand_bone)) = self.arm_bones(side) else {
            return;
        };
        let pole = elbow.unwrap_or_else(|| self.default_pole(side, pose));
        ik::reach_toward(
            &self.rig,
            pose,
            &[lower, upper],
            hand_bone,
            wrist,
            Some(pole),
        );
        self.hinge_elbow(side, pole, pose);
    }

    /// Turns `side`'s upper arm and forearm about their own lengths so the
    /// elbow bends as a hinge: its axis across the arm's bend, as at rest.
    /// IK only swings bones, leaving their roll wherever the last swing
    /// put it, so the forearm (and the hand's twist on it) drifted; with
    /// the hinge set, what's left between forearm and hand is the wrist's
    /// own turn. `pole` is where the elbow points, for a straight arm.
    fn hinge_elbow(&self, side: HandSide, pole: Vec3, pose: &mut [BoneTransform]) {
        let Some((upper, lower, hand_bone)) = self.arm_bones(side) else {
            return;
        };
        let rest = |bone| position(&self.rest_world, bone);
        let (Some(upper_rest), Some(fore_rest)) = (
            (rest(lower) - rest(upper)).try_normalize(),
            (rest(hand_bone) - rest(lower)).try_normalize(),
        ) else {
            return;
        };
        let rest_pole = self.default_pole(side, &self.rest) - rest(upper);
        let Some(axis_rest) = hinge_axis(upper_rest, fore_rest, rest_pole) else {
            return;
        };
        let world = self.rig.world(pose);
        let (shoulder, elbow, wrist) = (
            position(&world, upper),
            position(&world, lower),
            position(&world, hand_bone),
        );
        let (Some(upper_now), Some(fore_now)) = (
            (elbow - shoulder).try_normalize(),
            (wrist - elbow).try_normalize(),
        ) else {
            return;
        };
        let Some(axis_now) = hinge_axis(upper_now, fore_now, pole - shoulder) else {
            return;
        };
        for (bone, from, to) in [(upper, upper_rest, upper_now), (lower, fore_rest, fore_now)] {
            let Some(turn) = frame_match(from, axis_rest, to, axis_now) else {
                continue;
            };
            let world = self.rig.world(pose);
            set_world_rotation(
                &self.rig,
                pose,
                &world,
                bone,
                turn * rotation(&self.rest_world[bone]),
            );
        }
    }

    /// Reaches `side`'s arm to `wrist` with its elbow turned about the
    /// shoulder-to-wrist line, from the usual down, out and back, to where
    /// the hand turned `hand_turn` (from rest, file space) is least
    /// twisted against the forearm. A palm turned out or up turns the
    /// forearm and the elbow with it, as a real arm does, instead of
    /// wringing the wrist; the elbow moves only as far as it pays.
    fn reach_untwisted(
        &self,
        side: HandSide,
        wrist: Vec3,
        hand_turn: Quat,
        pose: &mut [BoneTransform],
    ) {
        let Some((upper, lower, hand_bone)) = self.arm_bones(side) else {
            return;
        };
        let start = (pose[upper], pose[lower]);
        let shoulder = position(&self.rig.world(pose), upper);
        let Some(axis) = (wrist - shoulder).try_normalize() else {
            self.reach_arm(side, wrist, None, pose);
            return;
        };
        let pole = self.default_pole(side, pose);
        let hand_world = hand_turn * rotation(&self.rest_world[hand_bone]);
        let mut best = (f32::INFINITY, pole);
        for step in -ELBOW_STEPS..=ELBOW_STEPS {
            let turn = step as f32 * ELBOW_STEP.to_radians();
            let candidate = shoulder + Quat::from_axis_angle(axis, turn) * (pole - shoulder);
            (pose[upper], pose[lower]) = start;
            ik::reach_toward(
                &self.rig,
                pose,
                &[lower, upper],
                hand_bone,
                wrist,
                Some(candidate),
            );
            self.hinge_elbow(side, candidate, pose);
            let twist = self.wrist_twist(pose, side, hand_world).abs();
            let cost = twist + ELBOW_COST * turn.abs();
            if cost < best.0 {
                best = (cost, candidate);
            }
        }
        (pose[upper], pose[lower]) = start;
        ik::reach_toward(
            &self.rig,
            pose,
            &[lower, upper],
            hand_bone,
            wrist,
            Some(best.1),
        );
        self.hinge_elbow(side, best.1, pose);
    }

    /// How far, radians, a hand turned to `hand_world` (file space) is
    /// twisted against `side`'s forearm as `pose` places it: about the
    /// forearm, from where the forearm would carry the hand at rest.
    pub(crate) fn wrist_twist(
        &self,
        pose: &[BoneTransform],
        side: HandSide,
        hand_world: Quat,
    ) -> f32 {
        let Some((_, lower, hand_bone)) = self.arm_bones(side) else {
            return 0.0;
        };
        let world = self.rig.world(pose);
        let carried = rotation(&world[lower])
            * rotation(&self.rest_world[lower]).inverse()
            * rotation(&self.rest_world[hand_bone]);
        let Some(along) = (position(&world, hand_bone) - position(&world, lower)).try_normalize()
        else {
            return 0.0;
        };
        axcenity_anim::twist::twist_angle((hand_world * carried.inverse()).normalize(), along)
    }

    /// `side`'s upper arm, forearm and hand bones.
    fn arm_bones(&self, side: HandSide) -> Option<(usize, usize, usize)> {
        let (upper, lower, hand_role) = match side {
            HandSide::Left => (
                HumanBone::LeftUpperArm,
                HumanBone::LeftLowerArm,
                HumanBone::LeftHand,
            ),
            HandSide::Right => (
                HumanBone::RightUpperArm,
                HumanBone::RightLowerArm,
                HumanBone::RightHand,
            ),
        };
        Some((self.bone(upper)?, self.bone(lower)?, self.bone(hand_role)?))
    }

    /// Where `side`'s elbow points with nothing tracking it: down, out and
    /// back from the shoulder, as the hips face.
    fn default_pole(&self, side: HandSide, pose: &[BoneTransform]) -> Vec3 {
        let Some((upper, lower, hand_bone)) = self.arm_bones(side) else {
            return Vec3::ZERO;
        };
        {
            let world = self.rig.world(pose);
            let facing = self
                .bone(HumanBone::Hips)
                .map(|hips| {
                    rotation(&world[hips])
                        * rotation(&self.rest_world[hips]).inverse()
                        * self.forward
                })
                .and_then(flat)
                .unwrap_or(self.forward);
            let outward = match side {
                HandSide::Left => Vec3::Y.cross(facing),
                HandSide::Right => facing.cross(Vec3::Y),
            };
            let shoulder = position(&world, upper);
            let length = position(&self.rest_world, lower)
                .distance(position(&self.rest_world, upper))
                + position(&self.rest_world, hand_bone).distance(position(&self.rest_world, lower));
            shoulder + (Vec3::NEG_Y * 0.6 + outward * 0.3 - facing * 0.5) * length
        }
    }

    /// Places one arm, hand and fingers on its tracked hand. Near the other
    /// hand (`near` over 0) the wrist then moves so the hand's joints land
    /// closest to the tracked ones: the rig's palm and fingers are not the
    /// wearer's shape, so a wrist placed exactly leaves the fingers that
    /// touch the other hand off by a centimetre or two.
    /// Returns the arm as placed (its wrist moved by the fit).
    fn solve_arm<'a>(
        &self,
        arm: Arm<'a>,
        other: Option<&Hand>,
        near: f32,
        calibration: &Calibration,
        pose: &mut [BoneTransform],
    ) -> Arm<'a> {
        self.place_hand(arm, calibration, pose);
        if near <= 0.0 {
            return arm;
        }
        let Some(shift) = self.hand_fit_shift(arm, other, calibration, pose) else {
            return arm;
        };
        let shift = shift * near;
        if shift.length() > 1e-4 {
            let wrist = arm.wrist + shift;
            let arm = Arm { wrist, ..arm };
            self.place_hand(arm, calibration, pose);
            return arm;
        }
        arm
    }

    /// How far the solved hand is from where its joints were tracked, on
    /// average (file space): the joints near `other` weigh most, the
    /// runtime's guesses at hidden joints least. Targets keep the tracked
    /// offsets from the wrist at hand scale.
    fn hand_fit_shift(
        &self,
        arm: Arm,
        other: Option<&Hand>,
        calibration: &Calibration,
        pose: &[BoneTransform],
    ) -> Option<Vec3> {
        let world = self.rig.world(pose);
        let wrist = arm.hand.position(HandJoint::Wrist);
        let (mut sum, mut weights) = (Vec3::ZERO, 0.0);
        for (joint, bone) in self.hand_joint_bones(arm.side) {
            let at = arm.hand.position(joint);
            let target = arm.wrist + calibration.turn * ((at - wrist) * calibration.hand_scale);
            let mut weight = if arm.hand.is_tracked(joint) {
                1.0
            } else {
                0.25
            };
            if let Some(other) = other {
                let gap = other
                    .joints
                    .iter()
                    .map(|pose| pose.position.distance(at))
                    .fold(f32::INFINITY, f32::min);
                let touch = (1.0 - gap / FIT_REACH).clamp(0.0, 1.0);
                weight *= 1.0 + FIT_CONTACT * touch * touch;
            }
            sum += (target - position(&world, bone)) * weight;
            weights += weight;
        }
        (weights > 0.0).then(|| sum / weights)
    }

    fn place_hand(&self, arm: Arm, calibration: &Calibration, pose: &mut [BoneTransform]) {
        let Arm {
            side,
            hand,
            wrist,
            elbow,
        } = arm;
        let Some(hand_bone) = self.bone(match side {
            HandSide::Left => HumanBone::LeftHand,
            HandSide::Right => HumanBone::RightHand,
        }) else {
            return;
        };
        // The hand turns to the tracked palm; without a tracked elbow the
        // elbow goes where that palm leaves the wrist least twisted.
        let rest = self.rig_hand_frame(&self.rest_world, side);
        let tracked = tracked_hand_frame(hand, side, calibration);
        let hand_turn = match (rest, tracked) {
            (Some((d0, s0)), Some((d1, s1))) => frame_match(d0, s0, d1, s1),
            _ => None,
        };
        match (elbow, hand_turn) {
            (None, Some(turn)) if self.turn_forearms => {
                self.reach_untwisted(side, wrist, turn, pose)
            }
            _ => self.reach_arm(side, wrist, elbow, pose),
        }
        let world = self.rig.world(pose);
        if let Some(turn) = hand_turn {
            set_world_rotation(
                &self.rig,
                pose,
                &world,
                hand_bone,
                turn * rotation(&self.rest_world[hand_bone]),
            );
        }

        // Each finger segment swings onto its tracked direction, a segment
        // level at a time so every parent is placed first.
        for segment in 0..3 {
            let world = self.rig.world(pose);
            for (finger, digit) in Digit::ALL.into_iter().enumerate() {
                let chain = &self.fingers[side.index()][finger];
                let Some(bone) = chain.bones[segment] else {
                    continue;
                };
                let joints = finger_joints(digit);
                let tracked = calibration
                    .direction(hand.position(joints[segment + 1]) - hand.position(joints[segment]));
                let Some(rest_direction) = segment_direction(&self.rest_world, chain, segment)
                else {
                    continue;
                };
                let parent = self.rig.bones[bone].parent;
                let follow = parent.map_or(Quat::IDENTITY, |parent| {
                    rotation(&world[parent]) * rotation(&self.rest_world[parent]).inverse()
                });
                let following = (follow * rest_direction).normalize_or_zero();
                let tracked = tracked.normalize_or_zero();
                if following == Vec3::ZERO || tracked == Vec3::ZERO {
                    continue;
                }
                // The rig's fingers curl about their bones' own X axis
                // (back of the hand × the segment, at rest): bend about it
                // and to the side within the joint's reach, never roll, so
                // a finger can't bend where it has no joint or twist about
                // its length.
                let hinge = (follow * -self.rest_world[bone].x_axis.truncate()).normalize_or_zero();
                // The thumb opposes across the palm, about axes the rig
                // doesn't give it (its bones' X is the fingers' curl): it
                // swings straight onto its tracked direction, which can't
                // roll it either.
                let turn = (digit != Digit::Thumb)
                    .then(|| finger_turn(following, hinge, tracked, limits(digit, segment)))
                    .flatten();
                let swing = turn.unwrap_or_else(|| Quat::from_rotation_arc(following, tracked));
                set_world_rotation(
                    &self.rig,
                    pose,
                    &world,
                    bone,
                    swing * follow * rotation(&self.rest_world[bone]),
                );
            }
        }
    }

    /// The character in `pose` as lines seen from the front, as in a
    /// mirror (the wearer's left on the left), fitted into 0..1 by its
    /// height at rest (x right, y up): for the headset's panel.
    pub fn figure(&self, pose: &[BoneTransform]) -> Vec<[glam::Vec2; 2]> {
        use HumanBone::*;
        let world = self.rig.world(pose);
        let fingers = |side: Side| {
            [Digit::Thumb, Digit::Index, Digit::Little].map(|digit| {
                let hand = match side {
                    Side::Left => LeftHand,
                    Side::Right => RightHand,
                };
                vec![
                    hand,
                    Finger(side, digit, Segment::Proximal),
                    Finger(side, digit, Segment::Intermediate),
                    Finger(side, digit, Segment::Distal),
                ]
            })
        };
        let mut chains: Vec<Vec<HumanBone>> = vec![
            vec![Hips, Spine, Chest, UpperChest, Neck, Head],
            vec![
                UpperChest,
                LeftShoulder,
                LeftUpperArm,
                LeftLowerArm,
                LeftHand,
            ],
            vec![
                UpperChest,
                RightShoulder,
                RightUpperArm,
                RightLowerArm,
                RightHand,
            ],
            vec![Hips, LeftUpperLeg, LeftLowerLeg, LeftFoot, LeftToes],
            vec![Hips, RightUpperLeg, RightLowerLeg, RightFoot, RightToes],
        ];
        chains.extend(fingers(Side::Left).map(Vec::from));
        chains.extend(fingers(Side::Right).map(Vec::from));
        // Seen from the front, the character's left is on the right; as a
        // mirror, the wearer's (the character's) left shows on the left.
        let left = Vec3::Y.cross(self.forward);
        let height = (self.eye.y - self.floor).max(0.1) * 1.08;
        let middle = self
            .bone(Hips)
            .map_or(Vec3::ZERO, |hips| position(&self.rest_world, hips));
        let at = |bone: usize| {
            let p = position(&world, bone) - middle;
            glam::Vec2::new(
                0.5 - p.dot(left) / height,
                (p.y + middle.y - self.floor) / height,
            )
        };
        let mut lines = Vec::new();
        for chain in chains {
            let mut last: Option<usize> = None;
            // Chests and shoulders a rig doesn't have are skipped over:
            // the arms then hang from the highest spine bone it has.
            for role in chain {
                let bone = self.bone(role).or(match role {
                    UpperChest => self.bone(Chest).or(self.bone(Spine)),
                    _ => None,
                });
                if let Some(bone) = bone {
                    if let Some(from) = last
                        && from != bone
                    {
                        lines.push([at(from), at(bone)]);
                    }
                    last = Some(bone);
                }
            }
        }
        lines
    }

    /// Where to look at the character in `pose` from, for pictures of it
    /// (the headset's panel), in the rig's own space.
    pub fn viewpoints(&self, pose: &[BoneTransform]) -> Viewpoints {
        use HumanBone::*;
        let world = self.rig.world(pose);
        let at = |role: HumanBone| self.bone(role).map(|bone| position(&world, bone));
        let head = self.bone(Head).unwrap_or(0);
        // The eyes ride on the head: where they are at rest, in the head's
        // own frame, then where the head is now.
        let from_rest = world[head] * self.rest_world[head].inverse();
        let eye = from_rest.transform_point3(self.eye);
        let looking = from_rest
            .transform_vector3(self.forward)
            .try_normalize()
            .unwrap_or(self.forward);
        let palm = |hand: HumanBone, side: Side| {
            let wrist = at(hand).unwrap_or(Vec3::ZERO);
            match at(Finger(side, Digit::Middle, Segment::Proximal)) {
                Some(knuckle) => (wrist + knuckle) / 2.0,
                None => wrist,
            }
        };
        let shoulders = at(LeftUpperArm).zip(at(RightUpperArm));
        let facing = shoulders
            .and_then(|(left, right)| flat((left - right).cross(Vec3::Y)))
            .unwrap_or(self.forward);
        Viewpoints {
            eye,
            looking,
            palms: [palm(LeftHand, Side::Left), palm(RightHand, Side::Right)],
            facing,
            hips: at(Hips).unwrap_or(Vec3::ZERO),
            floor: self.floor,
            eye_height: self.eye.y - self.floor,
        }
    }

    /// The rig's hand frame for `world`: along the middle finger, and out
    /// of the back of the hand. `None` without the three proximal bones.
    pub(crate) fn rig_hand_frame(&self, world: &[Mat4], side: HandSide) -> Option<(Vec3, Vec3)> {
        let (hand, side_role) = match side {
            HandSide::Left => (HumanBone::LeftHand, Side::Left),
            HandSide::Right => (HumanBone::RightHand, Side::Right),
        };
        let at = |digit| {
            self.bone(HumanBone::Finger(side_role, digit, Segment::Proximal))
                .map(|bone| position(world, bone))
        };
        let wrist = position(world, self.bone(hand)?);
        Some(hand_frame(
            wrist,
            at(Digit::Index)?,
            at(Digit::Middle)?,
            at(Digit::Little)?,
            side,
        ))
    }

    /// One hand's finger bones on the rig.
    pub fn finger_bones(&self, side: HandSide) -> Vec<usize> {
        self.fingers[side.index()]
            .iter()
            .flat_map(|finger| finger.bones)
            .flatten()
            .collect()
    }

    /// The names of the rig's finger bones (both hands): the fingers layer.
    pub fn finger_bone_names(&self) -> Vec<&str> {
        self.fingers
            .iter()
            .flatten()
            .flat_map(|finger| finger.bones)
            .flatten()
            .map(|bone| self.rig.bones[bone].name.as_str())
            .collect()
    }

    /// The bones a solve moves without body tracking, parents first.
    pub fn solved_bones(&self) -> Vec<usize> {
        self.solved_bones_with(false, false)
    }

    /// The bones a solve moves, parents first: with body tracking also the
    /// shoulders, and with `legs` the legs.
    pub fn solved_bones_with(&self, body: bool, legs: bool) -> Vec<usize> {
        let mut roles = vec![
            HumanBone::Hips,
            HumanBone::Spine,
            HumanBone::Chest,
            HumanBone::UpperChest,
            HumanBone::Neck,
            HumanBone::Head,
            HumanBone::LeftUpperArm,
            HumanBone::LeftLowerArm,
            HumanBone::LeftHand,
            HumanBone::RightUpperArm,
            HumanBone::RightLowerArm,
            HumanBone::RightHand,
        ];
        for side in [Side::Left, Side::Right] {
            for digit in Digit::ALL {
                for segment in Segment::ALL {
                    roles.push(HumanBone::Finger(side, digit, segment));
                }
            }
        }
        if body {
            roles.extend([HumanBone::LeftShoulder, HumanBone::RightShoulder]);
        }
        if legs {
            roles.extend([
                HumanBone::LeftUpperLeg,
                HumanBone::LeftLowerLeg,
                HumanBone::LeftFoot,
                HumanBone::LeftToes,
                HumanBone::RightUpperLeg,
                HumanBone::RightLowerLeg,
                HumanBone::RightFoot,
                HumanBone::RightToes,
            ]);
        }
        let mut bones: Vec<usize> = roles.iter().filter_map(|role| self.bone(*role)).collect();
        bones.sort_unstable();
        bones.dedup();
        bones
    }

    /// Solves `frames` (times from 0, in order) into a take sampled
    /// `frame_rate` times a second. Each sample solves the newest frame at
    /// or before its time. The hips key their place and turn; the other
    /// solved bones their turn.
    pub fn take(
        &self,
        name: &str,
        frames: &[TrackedFrame],
        calibration: &Calibration,
        frame_rate: f32,
    ) -> Take {
        let frame_rate = if frame_rate > 0.0 { frame_rate } else { 30.0 };
        let duration = frames.last().map_or(0.0, |frame| frame.time.max(0.0)) as f32;
        let samples = (duration * frame_rate).round() as usize + 1;
        let bodies = frames
            .iter()
            .filter_map(|frame| frame.body.as_ref())
            .filter(|body| self.can_follow(body));
        let (body, legs) = bodies.fold((false, false), |(_, legs), body| {
            (true, legs || body.has_legs())
        });
        let bones = self.solved_bones_with(body, legs);
        let hips = self.bone(HumanBone::Hips);
        let mut tracks: Vec<Track> = bones
            .iter()
            .map(|&bone| Track {
                bone: self.rig.bones[bone].name.clone(),
                ..Track::default()
            })
            .collect();
        let mut pose = self.rest_pose();
        let mut next = 0;
        for sample in 0..samples {
            let time = sample as f32 / frame_rate;
            while next + 1 < frames.len() && frames[next + 1].time as f32 <= time + 1e-5 {
                next += 1;
            }
            if let Some(frame) = frames.get(next) {
                self.solve(frame, calibration, &mut pose);
            }
            for (track, &bone) in tracks.iter_mut().zip(&bones) {
                push_key(&mut track.rotation, time, pose[bone].rotation);
                if Some(bone) == hips {
                    push_key(&mut track.translation, time, pose[bone].translation);
                }
            }
        }
        if frames.is_empty() {
            tracks.clear();
        }
        Take {
            name: name.to_owned(),
            duration: (samples - 1) as f32 / frame_rate,
            frame_rate,
            tracks,
            skeleton: std::sync::Arc::new(self.rig.bones.clone()),
            clip: TakeClip::default(),
        }
    }
}

fn push_key<T>(keys: &mut Keys<T>, time: f32, value: T) {
    keys.times.push(time);
    keys.values.push(value);
}

/// The tracked joints along a finger, from the hand out: four for three
/// segments.
pub(crate) fn finger_joints(digit: Digit) -> [HandJoint; 4] {
    use HandJoint::*;
    match digit {
        Digit::Thumb => [ThumbMetacarpal, ThumbProximal, ThumbDistal, ThumbTip],
        Digit::Index => [IndexProximal, IndexIntermediate, IndexDistal, IndexTip],
        Digit::Middle => [MiddleProximal, MiddleIntermediate, MiddleDistal, MiddleTip],
        Digit::Ring => [RingProximal, RingIntermediate, RingDistal, RingTip],
        Digit::Little => [LittleProximal, LittleIntermediate, LittleDistal, LittleTip],
    }
}

/// How far a finger joint bends from its rest pose, degrees: curl
/// (toward the palm) from and to, and to either side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct JointLimits {
    pub curl: (f32, f32),
    pub side: f32,
}

/// The reach of a finger's joint at the start of `segment`: a knuckle
/// curls and spreads, the two joints past it only curl (hinges). Not the
/// thumb's, which swings freely.
pub(crate) fn limits(digit: Digit, segment: usize) -> JointLimits {
    let (curl, side) = match (digit, segment) {
        (Digit::Index, 0) => ((-30.0, 95.0), 22.0),
        (Digit::Little, 0) => ((-30.0, 95.0), 28.0),
        (_, 0) => ((-30.0, 95.0), 16.0),
        (_, 1) => ((-5.0, 115.0), 0.0),
        _ => ((-15.0, 90.0), 0.0),
    };
    JointLimits { curl, side }
}

/// The turn that takes a finger segment from `following` (where its
/// parent carries it) toward `tracked`: a spread to the side, then a curl
/// about `hinge`, each kept within `limits`, with no roll about the
/// segment. `None` when the directions are degenerate.
pub(crate) fn finger_turn(
    following: Vec3,
    hinge: Vec3,
    tracked: Vec3,
    limits: JointLimits,
) -> Option<Quat> {
    let along = following.normalize_or_zero();
    // The hinge square to the segment, and the way a curl moves it.
    let hinge = (hinge - along * hinge.dot(along)).normalize_or_zero();
    let tracked = tracked.normalize_or_zero();
    if along == Vec3::ZERO || hinge == Vec3::ZERO || tracked == Vec3::ZERO {
        return None;
    }
    let palm = hinge.cross(along);
    let side = tracked.dot(hinge).clamp(-1.0, 1.0).asin();
    let flat = tracked - hinge * tracked.dot(hinge);
    let curl = flat.dot(palm).atan2(flat.dot(along));
    let side = side.clamp(-limits.side.to_radians(), limits.side.to_radians());
    let curl = curl.clamp(limits.curl.0.to_radians(), limits.curl.1.to_radians());
    Some(Quat::from_axis_angle(hinge, curl) * Quat::from_axis_angle(palm, -side))
}

/// Which way a finger's segment points in `world`: to the bone that ends it,
/// or (a distal segment with no tip bone) the way the segment before points.
pub(crate) fn segment_direction(world: &[Mat4], finger: &Finger, segment: usize) -> Option<Vec3> {
    let bone = finger.bones[segment]?;
    match finger.ends[segment] {
        Some(end) => Some(position(world, end) - position(world, bone)),
        None if segment > 0 => segment_direction(world, finger, segment - 1),
        None => None,
    }
}

/// A hand's frame from its wrist and three knuckles: along the middle
/// finger, and out of the back of the hand.
pub(crate) fn hand_frame(
    wrist: Vec3,
    index: Vec3,
    middle: Vec3,
    little: Vec3,
    side: HandSide,
) -> (Vec3, Vec3) {
    let across = (index - wrist).cross(little - wrist);
    let back = match side {
        HandSide::Left => across,
        HandSide::Right => -across,
    };
    (middle - wrist, back)
}

/// The tracked hand's frame (along the middle finger, out of the back of
/// the hand), in file space: from the wrist joint's own turn, as the
/// headset draws the hand, unless that disagrees with the knuckles by more
/// than 35° (a runtime with other axes), then from the knuckles.
fn tracked_hand_frame(
    hand: &Hand,
    side: HandSide,
    calibration: &Calibration,
) -> Option<(Vec3, Vec3)> {
    let at = |joint| calibration.direction(hand.position(joint) - hand.position(HandJoint::Wrist));
    let (along, back) = hand_frame(
        Vec3::ZERO,
        at(HandJoint::IndexProximal),
        at(HandJoint::MiddleProximal),
        at(HandJoint::LittleProximal),
        side,
    );
    let wrist = hand.joint(HandJoint::Wrist).orientation;
    let (turned_along, turned_back) = (
        calibration.direction(wrist * Vec3::NEG_Z),
        calibration.direction(wrist * Vec3::Y),
    );
    let agrees = |a: Vec3, b: Vec3| {
        a.try_normalize()
            .zip(b.try_normalize())
            .is_some_and(|(a, b)| a.dot(b) > 35f32.to_radians().cos())
    };
    if hand.is_tracked(HandJoint::Wrist) && agrees(turned_along, along) && agrees(turned_back, back)
    {
        // The wrist's turn, with the knuckles' along direction: OpenXR's
        // wrist points at the middle metacarpal, the rig's frame at the
        // middle knuckle.
        Some((along, turned_back))
    } else {
        Some((along, back))
    }
}

/// How far apart two hands are at their closest joints, metres.
pub(crate) fn hands_apart(a: &Hand, b: &Hand) -> f32 {
    a.joints
        .iter()
        .flat_map(|p| {
            b.joints
                .iter()
                .map(move |q| p.position.distance(q.position))
        })
        .fold(f32::INFINITY, f32::min)
}

/// Hands closer than this (closest joints, metres) keep the wearer's
/// spacing at hand scale.
pub(crate) const HANDS_TOUCH: f32 = 0.10;
/// Hands further apart than this are placed at body scale.
pub(crate) const HANDS_APART: f32 = 0.30;

/// How close the hands are: 0 apart (further than [`HANDS_APART`]), 1
/// touching (within [`HANDS_TOUCH`]), easing between.
pub(crate) fn closeness(hands: &[Option<Hand>; 2]) -> f32 {
    let (Some(left), Some(right)) = (&hands[0], &hands[1]) else {
        return 0.0;
    };
    let t =
        ((HANDS_APART - hands_apart(left, right)) / (HANDS_APART - HANDS_TOUCH)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where each wrist goes in file space. Apart, each is placed at body
/// scale; as the hands come together their middle stays at body scale but
/// the space between them goes to hand scale, so a clap, interlaced
/// fingers or a two-handed grip meet on the character as on the wearer.
pub fn wrist_targets(hands: &[Option<Hand>; 2], calibration: &Calibration) -> [Option<Vec3>; 2] {
    let at = |hand: &Option<Hand>| hand.map(|hand| hand.position(HandJoint::Wrist));
    let placed = [
        at(&hands[0]).map(|p| calibration.point(p)),
        at(&hands[1]).map(|p| calibration.point(p)),
    ];
    let (Some(left), Some(right)) = (&hands[0], &hands[1]) else {
        return placed;
    };
    let t = closeness(hands);
    if t <= 0.0 {
        return placed;
    }
    let (l, r) = (
        left.position(HandJoint::Wrist),
        right.position(HandJoint::Wrist),
    );
    let middle = calibration.point((l + r) * 0.5);
    let scale = calibration.scale + (calibration.hand_scale - calibration.scale) * t;
    let half = calibration.turn * ((r - l) * 0.5 * scale);
    [Some(middle - half), Some(middle + half)]
}

pub(crate) fn position(world: &[Mat4], bone: usize) -> Vec3 {
    world[bone].w_axis.truncate()
}

pub(crate) fn rotation(matrix: &Mat4) -> Quat {
    matrix.to_scale_rotation_translation().1
}

/// Sets `bone`'s local rotation in `pose` so it turns `turn` in the file's
/// space, its parent placed as in `world`.
pub(crate) fn set_world_rotation(
    rig: &Rig,
    pose: &mut [BoneTransform],
    world: &[Mat4],
    bone: usize,
    turn: Quat,
) {
    let parent = rig.bones[bone]
        .parent
        .map_or(Quat::IDENTITY, |parent| rotation(&world[parent]));
    let local = (parent.inverse() * turn).normalize();
    if local.is_finite() {
        pose[bone].rotation = local;
    }
}

/// The turn that takes a frame (a direction, and a second one across it)
/// onto another. `None` if either pair is too short or lies in a line.
/// An elbow's hinge axis, for an upper arm and forearm pointing `upper`
/// and `fore` with the elbow pointing to `pole` (from the shoulder): across
/// the bend, or for an arm (nearly) straight, across the way it would bend,
/// away from the pole.
fn hinge_axis(upper: Vec3, fore: Vec3, pole: Vec3) -> Option<Vec3> {
    let bent = upper.cross(fore);
    let away = -(pole - upper * pole.dot(upper));
    let straight = upper.cross(away).try_normalize();
    let blend = (bent.length() / 0.2).clamp(0.0, 1.0);
    match (bent.try_normalize(), straight) {
        (Some(b), Some(s)) => (b * blend + s * (1.0 - blend)).try_normalize(),
        (Some(b), None) => Some(b),
        (None, s) => s,
    }
}

pub(crate) fn frame_match(
    along: Vec3,
    across: Vec3,
    to_along: Vec3,
    to_across: Vec3,
) -> Option<Quat> {
    let from = basis(along, across)?;
    let to = basis(to_along, to_across)?;
    let turn = Quat::from_mat3(&(to * from.transpose())).normalize();
    turn.is_finite().then_some(turn)
}

fn basis(along: Vec3, across: Vec3) -> Option<Mat3> {
    let x = along.try_normalize()?;
    let z = x.cross(across).try_normalize()?;
    Some(Mat3::from_cols(x, z.cross(x), z))
}

/// `direction` level, or `None` if it's (nearly) straight up or down.
pub(crate) fn flat(direction: Vec3) -> Option<Vec3> {
    Vec3::new(direction.x, 0.0, direction.z).try_normalize()
}

/// The turn about +Y from one level direction to another.
pub(crate) fn yaw_between(from: Vec3, to: Vec3) -> Quat {
    let (Some(from), Some(to)) = (flat(from), flat(to)) else {
        return Quat::IDENTITY;
    };
    let angle = from.cross(to).y.atan2(from.dot(to));
    Quat::from_rotation_y(angle)
}
