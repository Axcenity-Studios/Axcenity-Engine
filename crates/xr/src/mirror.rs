//! Mirroring a recording, so a left-handed wearer's take becomes a
//! right-handed one (and back).
//!
//! The frames are mirrored before solving, across the upright plane
//! through the wearer's head and the way it faces: every place is
//! reflected, the left and right hands (all 26 joints), controllers and
//! body joints swap, and each pose keeps OpenXR's axes (-Z ahead, +Y up) so the
//! solver reads a mirrored frame like any other. A prop that follows a
//! controller follows the hand that now holds it. A take file keeps the
//! frames as recorded, so the other-handed take can always be solved
//! again from the same file.

use glam::{Mat3, Quat, Vec3};

use crate::frame::{BodyJoint, Pose, TrackedFrame};
use crate::solve::flat;

/// An upright mirror: a plane through `origin` with a level `normal`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mirror {
    pub origin: Vec3,
    /// Unit length, level (no Y).
    pub normal: Vec3,
}

impl Mirror {
    /// The mirror through `frame`'s head and the way it faces, so the
    /// wearer stays where they stand. `None` without a head, or looking
    /// straight up or down.
    pub fn facing(frame: &TrackedFrame) -> Option<Self> {
        let head = frame.head?;
        let ahead = flat(head.orientation * Vec3::NEG_Z)?;
        Some(Self {
            origin: Vec3::new(head.position.x, 0.0, head.position.z),
            normal: ahead.cross(Vec3::Y).normalize(),
        })
    }

    /// The mirror for a recording: through the first frame with a head.
    pub fn for_frames(frames: &[TrackedFrame]) -> Option<Self> {
        frames.iter().find_map(Self::facing)
    }

    pub fn point(&self, point: Vec3) -> Vec3 {
        point - 2.0 * (point - self.origin).dot(self.normal) * self.normal
    }

    /// `pose` mirrored: its place reflected and its axes reflected with X
    /// flipped back, so it stays a right-handed frame whose -Z and +Y are
    /// the mirror images of the original's.
    pub fn pose(&self, pose: &Pose) -> Pose {
        let n = self.normal;
        let reflect = Mat3::IDENTITY - 2.0 * Mat3::from_cols(n * n.x, n * n.y, n * n.z);
        let flip_x = Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0));
        let turned = reflect * Mat3::from_quat(pose.orientation) * flip_x;
        Pose {
            position: self.point(pose.position),
            orientation: Quat::from_mat3(&turned).normalize(),
        }
    }

    /// `frame` mirrored, its hands and controllers swapped.
    pub fn frame(&self, frame: &TrackedFrame) -> TrackedFrame {
        let mut mirrored = frame.clone();
        mirrored.head = frame.head.map(|head| self.pose(&head));
        for side in 0..2 {
            mirrored.hands[side] = frame.hands[1 - side].map(|mut hand| {
                for joint in &mut hand.joints {
                    *joint = self.pose(joint);
                }
                hand
            });
            mirrored.controllers[side] = frame.controllers[1 - side].map(|mut controller| {
                controller.grip = self.pose(&controller.grip);
                controller.aim = self.pose(&controller.aim);
                controller
            });
        }
        mirrored.body = frame.body.map(|body| {
            let mut flipped = body;
            flipped.valid = 0;
            flipped.tracked = 0;
            for joint in BodyJoint::ALL {
                let other = joint.mirrored();
                flipped.joints[other as usize] = self.pose(body.joint(joint));
                if body.has(joint) {
                    flipped.valid |= other.bit();
                }
                if body.tracked & joint.bit() != 0 {
                    flipped.tracked |= other.bit();
                }
            }
            flipped
        });
        mirrored
    }
}

/// `frames` mirrored through the wearer's first tracked head (as recorded
/// when nothing had a head).
pub fn mirrored(frames: &[TrackedFrame]) -> Vec<TrackedFrame> {
    match Mirror::for_frames(frames) {
        Some(mirror) => frames.iter().map(|frame| mirror.frame(frame)).collect(),
        None => frames.to_vec(),
    }
}
