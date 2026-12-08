//! One moment of headset tracking, as plain data, and how it's packed into
//! a take file's raw rows.
//!
//! Everything is in the headset's tracking space, as OpenXR reports it:
//! metres, +Y up, the floor at y = 0 (OpenXR's stage space), and the
//! wearer starting out looking along -Z.

use glam::{Quat, Vec3};

/// Where something is and which way it's turned, in tracking space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub orientation: Quat,
}

impl Pose {
    pub const IDENTITY: Self = Self {
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
    };

    pub fn new(position: Vec3, orientation: Quat) -> Self {
        Self {
            position,
            orientation,
        }
    }

    /// `other` (given relative to this pose) in this pose's space.
    pub fn then(&self, other: &Pose) -> Pose {
        Pose {
            position: self.position + self.orientation * other.position,
            orientation: (self.orientation * other.orientation).normalize(),
        }
    }

    /// The pose that undoes this one: `p.inverse().then(&p)` is the identity.
    pub fn inverse(&self) -> Pose {
        let turn = self.orientation.inverse();
        Pose {
            position: turn * -self.position,
            orientation: turn,
        }
    }

    /// Between this pose and `other`, `t` from 0 to 1.
    pub fn lerp(&self, other: &Pose, t: f32) -> Pose {
        Pose {
            position: self.position.lerp(other.position, t),
            orientation: self.orientation.slerp(other.orientation, t).normalize(),
        }
    }
}

/// Which hand: left first, as everywhere in this crate (`[left, right]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum HandSide {
    Left,
    Right,
}

impl HandSide {
    pub const BOTH: [HandSide; 2] = [HandSide::Left, HandSide::Right];

    pub fn index(self) -> usize {
        match self {
            HandSide::Left => 0,
            HandSide::Right => 1,
        }
    }

    pub fn other(self) -> Self {
        match self {
            HandSide::Left => HandSide::Right,
            HandSide::Right => HandSide::Left,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            HandSide::Left => "Left",
            HandSide::Right => "Right",
        }
    }
}

/// The 26 joints of a tracked hand, in OpenXR's order
/// (`XR_EXT_hand_tracking`, `XrHandJointEXT`): the palm, the wrist, then
/// each finger from the hand out, the thumb first. A thumb has no
/// intermediate joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum HandJoint {
    Palm = 0,
    Wrist,
    ThumbMetacarpal,
    ThumbProximal,
    ThumbDistal,
    ThumbTip,
    IndexMetacarpal,
    IndexProximal,
    IndexIntermediate,
    IndexDistal,
    IndexTip,
    MiddleMetacarpal,
    MiddleProximal,
    MiddleIntermediate,
    MiddleDistal,
    MiddleTip,
    RingMetacarpal,
    RingProximal,
    RingIntermediate,
    RingDistal,
    RingTip,
    LittleMetacarpal,
    LittleProximal,
    LittleIntermediate,
    LittleDistal,
    LittleTip,
}

/// How many joints a tracked hand has.
pub const HAND_JOINTS: usize = 26;

/// A tracked hand: each [`HandJoint`]'s pose, in OpenXR's order. A joint's
/// -Z points along its bone toward the fingertip and +Y out of the back of
/// the hand. The solver reads only positions, so a runtime's own
/// orientation conventions can't turn a finger the wrong way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub joints: [Pose; HAND_JOINTS],
    /// Which joints the headset really sees this moment, a bit each
    /// (`1 << joint`). A joint it doesn't see is the runtime's guess:
    /// OpenXR marks a location *valid* but not *tracked* when it keeps
    /// reporting a hand that's out of the cameras' view.
    pub tracked: u32,
}

/// Every joint of a hand tracked: [`Hand::tracked`] for a hand seen whole.
pub const ALL_JOINTS: u32 = (1 << HAND_JOINTS) - 1;

impl Hand {
    /// A hand with every joint tracked.
    pub fn new(joints: [Pose; HAND_JOINTS]) -> Self {
        Self {
            joints,
            tracked: ALL_JOINTS,
        }
    }

    pub fn is_tracked(&self, joint: HandJoint) -> bool {
        self.tracked & (1 << joint as u32) != 0
    }

    /// How many of `joints` (bits, as in [`tracked`](Self::tracked)) the
    /// headset sees, over how many there are.
    pub fn seen(&self, joints: u32) -> (u32, u32) {
        ((self.tracked & joints).count_ones(), joints.count_ones())
    }

    /// Whether the headset really sees this hand, rather than guessing it:
    /// the wrist and at least three in four of `joints` tracked. Pass
    /// [`ALL_JOINTS`] for the whole hand, or leave out the fingers a grip
    /// lock holds.
    pub fn trusted(&self, joints: u32) -> bool {
        let (seen, of) = self.seen(joints & !(1 << HandJoint::Wrist as u32));
        self.is_tracked(HandJoint::Wrist) && seen * 4 >= of * 3
    }

    pub fn joint(&self, joint: HandJoint) -> &Pose {
        &self.joints[joint as usize]
    }

    pub fn position(&self, joint: HandJoint) -> Vec3 {
        self.joints[joint as usize].position
    }
}

/// The body joints a recording keeps, from a headset's body tracking
/// (`XR_FB_body_tracking`, and `XR_META_body_tracking_full_body` for the
/// legs): where each bone starts, so the solver reads directions between
/// them as it does a finger's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum BodyJoint {
    Hips = 0,
    SpineLower,
    SpineMiddle,
    SpineUpper,
    Chest,
    Neck,
    Head,
    LeftShoulder,
    /// The shoulder joint, where the upper arm starts.
    LeftUpperArm,
    /// The elbow.
    LeftLowerArm,
    LeftWrist,
    RightShoulder,
    RightUpperArm,
    RightLowerArm,
    RightWrist,
    /// The hip joint, where the thigh starts.
    LeftUpperLeg,
    /// The knee.
    LeftLowerLeg,
    LeftAnkle,
    LeftBall,
    RightUpperLeg,
    RightLowerLeg,
    RightAnkle,
    RightBall,
}

/// How many joints a tracked body has.
pub const BODY_JOINTS: usize = 23;

impl BodyJoint {
    pub const ALL: [BodyJoint; BODY_JOINTS] = {
        use BodyJoint::*;
        [
            Hips,
            SpineLower,
            SpineMiddle,
            SpineUpper,
            Chest,
            Neck,
            Head,
            LeftShoulder,
            LeftUpperArm,
            LeftLowerArm,
            LeftWrist,
            RightShoulder,
            RightUpperArm,
            RightLowerArm,
            RightWrist,
            LeftUpperLeg,
            LeftLowerLeg,
            LeftAnkle,
            LeftBall,
            RightUpperLeg,
            RightLowerLeg,
            RightAnkle,
            RightBall,
        ]
    };

    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    /// The same joint on the other side (itself in the middle).
    pub fn mirrored(self) -> BodyJoint {
        let i = self as usize;
        let other = match i {
            7..=10 => i + 4,
            11..=14 => i - 4,
            15..=18 => i + 4,
            19..=22 => i - 4,
            _ => i,
        };
        BodyJoint::ALL[other]
    }
}

/// A tracked body: each [`BodyJoint`]'s pose, in tracking space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub joints: [Pose; BODY_JOINTS],
    /// The joints the runtime gave (a bit each, `1 << joint`): without
    /// full-body tracking, no legs.
    pub valid: u32,
    /// The joints it really sees rather than infers. A Quest never sees
    /// the legs: Meta's "generative legs" estimate them from the rest.
    pub tracked: u32,
}

/// Every body joint: [`Body::valid`] for a whole body.
pub const ALL_BODY_JOINTS: u32 = (1 << BODY_JOINTS) - 1;

impl Body {
    pub fn joint(&self, joint: BodyJoint) -> &Pose {
        &self.joints[joint as usize]
    }

    pub fn position(&self, joint: BodyJoint) -> Vec3 {
        self.joints[joint as usize].position
    }

    pub fn has(&self, joint: BodyJoint) -> bool {
        self.valid & joint.bit() != 0
    }

    /// Whether it has every one of `joints`.
    pub fn has_all(&self, joints: &[BodyJoint]) -> bool {
        joints.iter().all(|joint| self.has(*joint))
    }

    /// Whether it has the legs (full-body tracking).
    pub fn has_legs(&self) -> bool {
        self.has_all(&[
            BodyJoint::LeftUpperLeg,
            BodyJoint::LeftLowerLeg,
            BodyJoint::LeftAnkle,
            BodyJoint::RightUpperLeg,
            BodyJoint::RightLowerLeg,
            BodyJoint::RightAnkle,
        ])
    }
}

/// A tracked controller: OpenXR's grip pose (in the closed hand, -Z along
/// the handle's axis) and aim pose (pointing forward), and its inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controller {
    pub grip: Pose,
    pub aim: Pose,
    /// 0 (released) to 1 (pulled).
    pub trigger: f32,
    /// 0 to 1.
    pub squeeze: f32,
    /// Pressed buttons, one bit each ([`buttons`]).
    pub buttons: u32,
}

impl Default for Pose {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// Controller button bits.
pub mod buttons {
    /// A on the right controller, X on the left.
    pub const PRIMARY: u32 = 1;
    /// B on the right controller, Y on the left.
    pub const SECONDARY: u32 = 1 << 1;
    pub const THUMBSTICK: u32 = 1 << 2;
    pub const MENU: u32 = 1 << 3;
}

/// One moment of tracking. A part that isn't tracked this moment (a hand
/// out of the cameras' view, a controller put down) is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackedFrame {
    /// Seconds, from when tracking started (or from a take's start).
    pub time: f64,
    /// The headset: between the eyes, -Z the way they look, +Y up.
    pub head: Option<Pose>,
    /// `[left, right]`.
    pub hands: [Option<Hand>; 2],
    /// `[left, right]`.
    pub controllers: [Option<Controller>; 2],
    /// The whole body, from a headset with body tracking.
    pub body: Option<Body>,
}

/// The name of the raw row layout below, kept in each take file.
pub const RAW_LAYOUT: &str = "axcenity-xr-2";
/// The first layout: as [`RAW_LAYOUT`] without the tracked joints, which
/// read as all tracked. Still read.
pub const RAW_LAYOUT_1: &str = "axcenity-xr-1";

const POSE: usize = 7;
const CONTROLLER: usize = 2 * POSE + 3;
/// Numbers in a row of [`RAW_LAYOUT_1`].
pub const RAW_STRIDE_1: usize = 2 + POSE + 2 * HAND_JOINTS * POSE + 2 * CONTROLLER;
/// Numbers in one raw row: time, flags, head, two hands, two controllers,
/// then each hand's tracked joints as two 13-bit halves (an `f32` holds
/// whole numbers exactly only to 2^24), then the body's joints and its
/// valid and tracked joints.
pub const RAW_STRIDE: usize = RAW_STRIDE_1 + 4 + BODY_JOINTS * POSE + 2;
const HALF: u32 = 13;
const BODY: u32 = 1 << 5;

const HEAD: u32 = 1;
const LEFT_HAND: u32 = 1 << 1;
const RIGHT_HAND: u32 = 1 << 2;
const LEFT_CONTROLLER: u32 = 1 << 3;
const RIGHT_CONTROLLER: u32 = 1 << 4;

impl TrackedFrame {
    /// Appends this frame as one raw row ([`RAW_LAYOUT`]): its time, which
    /// parts are tracked (as bits in a whole number), then each part
    /// (position, then orientation `x y z w`), zeros for an untracked one.
    pub fn pack(&self, row: &mut Vec<f32>) {
        let mut flags = 0;
        if self.head.is_some() {
            flags |= HEAD;
        }
        if self.hands[0].is_some() {
            flags |= LEFT_HAND;
        }
        if self.hands[1].is_some() {
            flags |= RIGHT_HAND;
        }
        if self.controllers[0].is_some() {
            flags |= LEFT_CONTROLLER;
        }
        if self.controllers[1].is_some() {
            flags |= RIGHT_CONTROLLER;
        }
        if self.body.is_some() {
            flags |= BODY;
        }
        row.push(self.time as f32);
        row.push(flags as f32);
        pack_pose(row, self.head.unwrap_or_default());
        for hand in &self.hands {
            match hand {
                Some(hand) => hand.joints.iter().for_each(|&pose| pack_pose(row, pose)),
                None => row.extend([0.0; HAND_JOINTS * POSE]),
            }
        }
        for controller in &self.controllers {
            let controller = controller.unwrap_or_default();
            pack_pose(row, controller.grip);
            pack_pose(row, controller.aim);
            row.push(controller.trigger);
            row.push(controller.squeeze);
            // Exact for every button bit: an f32 holds whole numbers to 2^24.
            row.push((controller.buttons & 0xFF_FFFF) as f32);
        }
        for hand in &self.hands {
            let tracked = hand.map_or(0, |hand| hand.tracked);
            row.push((tracked & ((1 << HALF) - 1)) as f32);
            row.push((tracked >> HALF) as f32);
        }
        match &self.body {
            Some(body) => {
                body.joints.iter().for_each(|&pose| pack_pose(row, pose));
                row.push((body.valid & ALL_BODY_JOINTS) as f32);
                row.push((body.tracked & ALL_BODY_JOINTS) as f32);
            }
            None => row.extend([0.0; BODY_JOINTS * POSE + 2]),
        }
    }

    /// Reads one raw row written by [`pack`](Self::pack), or a row of
    /// [`RAW_LAYOUT_1`]. `None` if it's neither length.
    pub fn unpack(row: &[f32]) -> Option<Self> {
        if row.len() != RAW_STRIDE && row.len() != RAW_STRIDE_1 {
            return None;
        }
        let tracked =
            |side: usize| match row.get(RAW_STRIDE_1 + 2 * side..RAW_STRIDE_1 + 2 * side + 2) {
                Some(halves) => ((halves[0] as u32) | ((halves[1] as u32) << HALF)) & ALL_JOINTS,
                None => ALL_JOINTS,
            };
        let flags = row[1] as u32;
        let mut at = 2;
        let mut next = |count: usize| {
            let slice = &row[at..at + count];
            at += count;
            slice
        };
        let head = unpack_pose(next(POSE));
        let mut hands = [None, None];
        for (side, bit) in [(0, LEFT_HAND), (1, RIGHT_HAND)] {
            let values = next(HAND_JOINTS * POSE);
            if flags & bit != 0 {
                let mut joints = [Pose::IDENTITY; HAND_JOINTS];
                for (joint, values) in joints.iter_mut().zip(values.chunks_exact(POSE)) {
                    *joint = unpack_pose(values);
                }
                hands[side] = Some(Hand {
                    joints,
                    tracked: tracked(side),
                });
            }
        }
        let mut controllers = [None, None];
        for (side, bit) in [(0, LEFT_CONTROLLER), (1, RIGHT_CONTROLLER)] {
            let values = next(CONTROLLER);
            if flags & bit != 0 {
                controllers[side] = Some(Controller {
                    grip: unpack_pose(&values[..POSE]),
                    aim: unpack_pose(&values[POSE..2 * POSE]),
                    trigger: values[2 * POSE],
                    squeeze: values[2 * POSE + 1],
                    buttons: values[2 * POSE + 2] as u32,
                });
            }
        }
        let at = RAW_STRIDE_1 + 4;
        let body = (flags & BODY != 0 && row.len() == RAW_STRIDE).then(|| {
            let values = &row[at..];
            let mut joints = [Pose::IDENTITY; BODY_JOINTS];
            for (joint, values) in joints.iter_mut().zip(values.chunks_exact(POSE)) {
                *joint = unpack_pose(values);
            }
            Body {
                joints,
                valid: values[BODY_JOINTS * POSE] as u32 & ALL_BODY_JOINTS,
                tracked: values[BODY_JOINTS * POSE + 1] as u32 & ALL_BODY_JOINTS,
            }
        });
        Some(Self {
            time: f64::from(row[0]),
            head: (flags & HEAD != 0).then_some(head),
            hands,
            controllers,
            body,
        })
    }
}

fn pack_pose(row: &mut Vec<f32>, pose: Pose) {
    row.extend(pose.position.to_array());
    row.extend(pose.orientation.to_array());
}

fn unpack_pose(values: &[f32]) -> Pose {
    let orientation = Quat::from_xyzw(values[3], values[4], values[5], values[6]);
    Pose {
        position: Vec3::new(values[0], values[1], values[2]),
        // A zero (untracked) or damaged orientation reads as unturned.
        orientation: if orientation.length_squared() > 1e-6 && orientation.is_finite() {
            orientation.normalize()
        } else {
            Quat::IDENTITY
        },
    }
}

/// Every frame in raw rows of [`RAW_LAYOUT`] (or [`RAW_LAYOUT_1`]);
/// `None` for another layout.
pub fn unpack_all(layout: &str, values: &[f32]) -> Option<Vec<TrackedFrame>> {
    let stride = match layout {
        RAW_LAYOUT => RAW_STRIDE,
        RAW_LAYOUT_1 => RAW_STRIDE_1,
        _ => return None,
    };
    Some(
        values
            .chunks_exact(stride)
            .filter_map(TrackedFrame::unpack)
            .collect(),
    )
}

/// Every frame packed into raw rows of [`RAW_LAYOUT`].
pub fn pack_all(frames: &[TrackedFrame]) -> Vec<f32> {
    let mut values = Vec::with_capacity(frames.len() * RAW_STRIDE);
    for frame in frames {
        frame.pack(&mut values);
    }
    values
}
