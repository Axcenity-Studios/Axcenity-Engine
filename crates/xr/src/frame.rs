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
}

/// Which hand: left first, as everywhere in this crate (`[left, right]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
}

impl Hand {
    pub fn joint(&self, joint: HandJoint) -> &Pose {
        &self.joints[joint as usize]
    }

    pub fn position(&self, joint: HandJoint) -> Vec3 {
        self.joints[joint as usize].position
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
}

/// The name of the raw row layout below, kept in each take file.
pub const RAW_LAYOUT: &str = "axcenity-xr-1";

const POSE: usize = 7;
const CONTROLLER: usize = 2 * POSE + 3;
/// Numbers in one raw row: time, flags, head, two hands, two controllers.
pub const RAW_STRIDE: usize = 2 + POSE + 2 * HAND_JOINTS * POSE + 2 * CONTROLLER;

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
    }

    /// Reads one raw row written by [`pack`](Self::pack). `None` if it's
    /// the wrong length.
    pub fn unpack(row: &[f32]) -> Option<Self> {
        if row.len() != RAW_STRIDE {
            return None;
        }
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
                hands[side] = Some(Hand { joints });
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
        Some(Self {
            time: f64::from(row[0]),
            head: (flags & HEAD != 0).then_some(head),
            hands,
            controllers,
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

/// Every frame in raw rows of [`RAW_LAYOUT`]; `None` for another layout.
pub fn unpack_all(layout: &str, values: &[f32]) -> Option<Vec<TrackedFrame>> {
    (layout == RAW_LAYOUT).then(|| {
        values
            .chunks_exact(RAW_STRIDE)
            .filter_map(TrackedFrame::unpack)
            .collect()
    })
}

/// Every frame packed into raw rows of [`RAW_LAYOUT`].
pub fn pack_all(frames: &[TrackedFrame]) -> Vec<f32> {
    let mut values = Vec::with_capacity(frames.len() * RAW_STRIDE);
    for frame in frames {
        frame.pack(&mut values);
    }
    values
}
