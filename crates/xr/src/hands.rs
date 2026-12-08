//! Hands the headset can't see: grip locks and gap filling.
//!
//! A headset's cameras lose a hand that leaves their view or hides behind
//! something (a pistol grip, the other hand), and the runtime keeps
//! reporting a guess. OpenXR says which joints it really sees
//! ([`Hand::tracked`]), so a recording can do better than the guess:
//!
//! - **Grip locks** ([`GripLock`]): the wearer captures a hand's shape
//!   ([`HandShape`], each joint relative to the wrist) while it's in view,
//!   then locks the whole hand or chosen fingers to it. Locked fingers
//!   keep that shape wherever the hand goes; the wrist and unlocked
//!   fingers stay live. Locks are kept with a take and applied to its
//!   frames as recorded ([`apply_locks`]), so they can be changed and the
//!   take solved again.
//! - **Gap filling** ([`fill_gaps`]): a stretch where a hand isn't seen
//!   (lost, or more than a quarter of its unlocked joints guessed) is
//!   blended between the good frames on either side (held at a take's
//!   start and end), and listed as a [`Gap`] for the editor to show.

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::frame::{ALL_JOINTS, HAND_JOINTS, Hand, HandJoint, HandSide, Pose, TrackedFrame};

/// Finger bits for a lock: which fingers it holds.
pub mod fingers {
    pub const THUMB: u8 = 1;
    pub const INDEX: u8 = 1 << 1;
    pub const MIDDLE: u8 = 1 << 2;
    pub const RING: u8 = 1 << 3;
    pub const LITTLE: u8 = 1 << 4;
    /// The whole hand.
    pub const ALL: u8 = 0b1_1111;
    /// Each finger's bit and name, thumb first.
    pub const NAMED: [(u8, &str); 5] = [
        (THUMB, "Thumb"),
        (INDEX, "Index"),
        (MIDDLE, "Middle"),
        (RING, "Ring"),
        (LITTLE, "Little"),
    ];
}

/// The hand joints (bits, as in [`Hand::tracked`]) the `fingers` bits
/// cover: each finger's joints from its metacarpal out, and the palm with
/// the whole hand. Never the wrist, which stays live.
pub fn finger_joints(fingers: u8) -> u32 {
    const THUMB: u32 = 0b1111 << HandJoint::ThumbMetacarpal as u32;
    const FINGER: u32 = 0b1_1111;
    let mut joints = 0;
    if fingers & fingers::THUMB != 0 {
        joints |= THUMB;
    }
    for (bit, first) in [
        (fingers::INDEX, HandJoint::IndexMetacarpal),
        (fingers::MIDDLE, HandJoint::MiddleMetacarpal),
        (fingers::RING, HandJoint::RingMetacarpal),
        (fingers::LITTLE, HandJoint::LittleMetacarpal),
    ] {
        if fingers & bit != 0 {
            joints |= FINGER << first as u32;
        }
    }
    if fingers & fingers::ALL == fingers::ALL {
        joints |= 1 << HandJoint::Palm as u32;
    }
    joints
}

/// A hand's shape: each joint relative to the wrist, so it can be put back
/// on a wrist anywhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandShape {
    pub joints: [Pose; HAND_JOINTS],
}

impl HandShape {
    /// `hand`'s shape now.
    pub fn of(hand: &Hand) -> Self {
        let wrist = hand.joint(HandJoint::Wrist).inverse();
        Self {
            joints: hand.joints.map(|joint| wrist.then(&joint)),
        }
    }

    /// The joint poses of this shape on `wrist`.
    pub fn on(&self, wrist: &Pose) -> [Pose; HAND_JOINTS] {
        self.joints.map(|joint| wrist.then(&joint))
    }

    /// `hand` with the `fingers` it locks in this shape (and marked seen,
    /// since the shape stands in for what the headset can't see).
    pub fn lock(&self, hand: &Hand, fingers: u8) -> Hand {
        let joints = finger_joints(fingers);
        let placed = self.on(hand.joint(HandJoint::Wrist));
        let mut locked = *hand;
        for (i, joint) in locked.joints.iter_mut().enumerate() {
            if joints & (1 << i) != 0 {
                *joint = placed[i];
            }
        }
        locked.tracked |= joints;
        locked
    }
}

impl Serialize for HandShape {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        poses_to_values(&self.joints).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for HandShape {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let values = Vec::<[f32; 7]>::deserialize(deserializer)?;
        Ok(Self {
            joints: values_to_poses(&values)
                .ok_or_else(|| serde::de::Error::invalid_length(values.len(), &"26 hand joints"))?,
        })
    }
}

/// Poses as numbers for a file: position, then orientation `x y z w`.
pub(crate) fn poses_to_values(poses: &[Pose]) -> Vec<[f32; 7]> {
    poses
        .iter()
        .map(|pose| {
            let [x, y, z] = pose.position.to_array();
            let [qx, qy, qz, qw] = pose.orientation.to_array();
            [x, y, z, qx, qy, qz, qw]
        })
        .collect()
}

/// [`poses_to_values`] read back; `None` unless there are exactly `N`.
pub(crate) fn values_to_poses<const N: usize>(values: &[[f32; 7]]) -> Option<[Pose; N]> {
    if values.len() != N {
        return None;
    }
    let mut poses = [Pose::IDENTITY; N];
    for (pose, value) in poses.iter_mut().zip(values) {
        let turn = Quat::from_xyzw(value[3], value[4], value[5], value[6]);
        *pose = Pose::new(
            Vec3::new(value[0], value[1], value[2]),
            if turn.is_normalized() {
                // Kept exactly, so a shape reads back as written.
                turn
            } else if turn.is_finite() && turn.length_squared() > 1e-6 {
                turn.normalize()
            } else {
                Quat::IDENTITY
            },
        );
    }
    Some(poses)
}

/// A hand (as recorded: the wearer's own left or right) held in a
/// captured shape for a stretch of a take: the whole hand, or some
/// fingers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GripLock {
    pub side: HandSide,
    /// Which fingers it holds ([`fingers`]).
    pub fingers: u8,
    /// Seconds into the take.
    pub from: f64,
    pub to: f64,
    pub shape: HandShape,
}

impl GripLock {
    pub fn covers(&self, side: HandSide, time: f64) -> bool {
        self.side == side && time >= self.from && time <= self.to
    }
}

/// `frames` (as recorded) with each lock's fingers put in its shape while
/// it holds. A hand not there at all stays out: [`fill_gaps`] puts one
/// back from its neighbours, which are locked themselves.
pub fn apply_locks(frames: &mut [TrackedFrame], locks: &[GripLock]) {
    if locks.is_empty() {
        return;
    }
    for frame in frames {
        for side in HandSide::BOTH {
            let Some(hand) = &mut frame.hands[side.index()] else {
                continue;
            };
            for lock in locks.iter().filter(|lock| lock.covers(side, frame.time)) {
                *hand = lock.shape.lock(hand, lock.fingers);
            }
        }
    }
}

/// A stretch where a hand wasn't seen and was filled in: as recorded (the
/// wearer's own hand), from the first filled frame's time to the last's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub side: HandSide,
    pub from: f64,
    pub to: f64,
}

impl Gap {
    pub fn seconds(&self) -> f64 {
        self.to - self.from
    }
}

/// A hand's length, metres: from the wrist along the middle finger to its
/// tip.
pub fn hand_length(hand: &Hand) -> f32 {
    use HandJoint::*;
    [
        Wrist,
        MiddleProximal,
        MiddleIntermediate,
        MiddleDistal,
        MiddleTip,
    ]
    .windows(2)
    .map(|pair| hand.position(pair[0]).distance(hand.position(pair[1])))
    .sum()
}

/// The wearer's hand length in a recording: the middle value over the
/// hands seen whole (both sides). `None` without one.
pub fn wearer_hand_length(frames: &[TrackedFrame]) -> Option<f32> {
    let mut lengths: Vec<f32> = frames
        .iter()
        .flat_map(|frame| frame.hands.iter().flatten())
        .filter(|hand| hand.tracked == ALL_JOINTS)
        .map(hand_length)
        .filter(|length| (0.08..0.35).contains(length))
        .collect();
    if lengths.is_empty() {
        return None;
    }
    lengths.sort_by(f32::total_cmp);
    Some(lengths[lengths.len() / 2])
}

/// Whether `frame`'s hand on `side` counts as there for gap filling. Apart
/// from the other hand, it must be seen ([`Hand::trusted`]): a hand out of
/// the cameras' view is the runtime's guess. Close to the other hand (a
/// clap, interlaced fingers, a two-handed grip) one hand hides the other's
/// fingers, and the runtime's estimate (what the headset draws) is better
/// than blending, so a hand there counts if its wrist is seen.
pub fn counts(frame: &TrackedFrame, side: HandSide) -> bool {
    let Some(hand) = &frame.hands[side.index()] else {
        return false;
    };
    if hand.trusted(ALL_JOINTS) {
        return true;
    }
    let near = frame.hands[side.other().index()]
        .is_some_and(|other| crate::solve::hands_apart(hand, &other) < crate::solve::HANDS_APART);
    near && hand.is_tracked(HandJoint::Wrist)
}

/// Fills each stretch of `frames` where a hand doesn't [`count`](counts)
/// (run [`apply_locks`] first so locked fingers count as seen):
/// blended between the good hands on either side, each joint turning and
/// moving with the wrist; at a take's start or end, the nearest good hand
/// held. A filled hand is marked unseen. Returns the stretches, in order.
/// A hand never seen in the whole take is left as it is.
pub fn fill_gaps(frames: &mut [TrackedFrame]) -> Vec<Gap> {
    let mut gaps = Vec::new();
    for side in HandSide::BOTH {
        let s = side.index();
        let good: Vec<bool> = frames.iter().map(|frame| counts(frame, side)).collect();
        if !good.contains(&true) {
            continue;
        }
        let mut at = 0;
        while at < frames.len() {
            if good[at] {
                at += 1;
                continue;
            }
            let start = at;
            while at < frames.len() && !good[at] {
                at += 1;
            }
            let end = at; // exclusive
            let before = start
                .checked_sub(1)
                .and_then(|i| Some((frames[i].time, frames[i].hands[s]?)));
            let after = frames
                .get(end)
                .and_then(|frame| Some((frame.time, frame.hands[s]?)));
            for frame in &mut frames[start..end] {
                let filled = match (before, after) {
                    (Some((t0, a)), Some((t1, b))) => {
                        let span = t1 - t0;
                        let t = if span > 0.0 {
                            ((frame.time - t0) / span) as f32
                        } else {
                            0.0
                        };
                        blend(&a, &b, t)
                    }
                    (Some((_, hand)), None) | (None, Some((_, hand))) => hand,
                    (None, None) => continue,
                };
                frame.hands[s] = Some(Hand {
                    tracked: 0,
                    ..filled
                });
            }
            gaps.push(Gap {
                side,
                from: frames[start].time,
                to: frames[end - 1].time,
            });
        }
    }
    gaps.sort_by(|a, b| a.from.total_cmp(&b.from));
    gaps
}

/// Between two hands, `t` from 0 (`a`) to 1 (`b`): the wrist moves and
/// turns between them, and each joint between its places relative to the
/// wrist, so the hand keeps its size and shape on the way.
pub fn blend(a: &Hand, b: &Hand, t: f32) -> Hand {
    let t = t.clamp(0.0, 1.0);
    let (shape_a, shape_b) = (HandShape::of(a), HandShape::of(b));
    let wrist = a.joint(HandJoint::Wrist).lerp(b.joint(HandJoint::Wrist), t);
    let mut joints = [Pose::IDENTITY; HAND_JOINTS];
    for (i, joint) in joints.iter_mut().enumerate() {
        *joint = wrist.then(&shape_a.joints[i].lerp(&shape_b.joints[i], t));
    }
    Hand {
        joints,
        tracked: a.tracked & b.tracked,
    }
}
