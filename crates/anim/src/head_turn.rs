//! Turning a humanoid's head by a turn given in its body's own frame, the
//! neck taking a share: how face capture (`facecap`'s solved head turn)
//! moves a character's head.

use axcenity_assets::{Pose, Rig};
use glam::Quat;

use crate::retarget::{HumanBone, HumanoidMap, body_frame};

/// A bone to turn, and its parent's turn in the resting skeleton.
#[derive(Clone, Copy, Debug)]
struct Turned {
    bone: usize,
    parent_rest: Quat,
}

/// Turns a skeleton's neck and head ([`HeadTurn::turn`]), bound once.
#[derive(Clone, Debug)]
pub struct HeadTurn {
    neck: Option<Turned>,
    head: Turned,
    /// The body's left, up and forward as a turn from the file's axes.
    axes: Quat,
}

impl HeadTurn {
    /// The head (and neck, if it has one) of `rig`, by `map`'s roles;
    /// `None` without a head bone or a body to take its frame from.
    pub fn bind(rig: &Rig, map: &HumanoidMap) -> Option<HeadTurn> {
        let world = rig.world(&rig.rest_pose());
        let axes = body_frame(&world, map)?;
        let turned = |bone: usize| {
            let parent_rest = rig.bones[bone]
                .parent
                .and_then(|p| world.get(p))
                .map_or(Quat::IDENTITY, |m| {
                    m.to_scale_rotation_translation().1.normalize()
                });
            Turned { bone, parent_rest }
        };
        let head = turned(map.get(HumanBone::Head)?);
        let neck = map.get(HumanBone::Neck).map(turned);
        Some(HeadTurn {
            neck,
            head,
            axes: Quat::from_mat3(&axes).normalize(),
        })
    }

    /// Turns the neck and head in `pose` by `turn`, about the body's own
    /// axes (x towards its left, y up, z forward), on top of what `pose`
    /// has them doing. The neck takes `neck_share` (0 to 1) of the turn
    /// and the head the rest, so the head ends up turned by all of it.
    pub fn turn(&self, pose: &mut Pose, turn: Quat, neck_share: f32) {
        let world = (self.axes * turn.normalize() * self.axes.inverse()).normalize();
        let share = if self.neck.is_some() {
            neck_share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let neck_turn = Quat::IDENTITY.slerp(world, share);
        let head_turn = neck_turn.inverse() * world;
        let bones = self
            .neck
            .iter()
            .map(|n| (*n, neck_turn))
            .chain([(self.head, head_turn)]);
        for (bone, turn) in bones {
            if let Some(local) = pose.get_mut(bone.bone) {
                let own = bone.parent_rest.inverse() * turn * bone.parent_rest;
                local.rotation = (own * local.rotation).normalize();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axcenity_assets::Assets;
    use glam::Vec3;

    use super::*;

    /// Turning the head to the character's left (+Z forward, +X left on
    /// the sample Humanoid) points its face there, the neck taking its
    /// share and the head the rest.
    #[test]
    fn a_turn_to_the_left_points_the_face_left_with_the_neck_sharing_it() {
        let assets = Assets::new(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"),
        );
        let model = assets
            .model_blocking("assets/models/Humanoid/Humanoid.glb")
            .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let map = HumanoidMap::detect(&rig.bones);
        let turner = HeadTurn::bind(rig, &map).expect("the Humanoid has a head and a body");
        let head = map.get(HumanBone::Head).unwrap();
        let neck = map.get(HumanBone::Neck).unwrap();
        let rotation =
            |pose: &Pose, bone: usize| rig.world(pose)[bone].to_scale_rotation_translation().1;
        let rest = rig.rest_pose();
        let mut pose = rest.clone();
        let turn = Quat::from_rotation_y(0.5);
        turner.turn(&mut pose, turn, 0.4);
        let head_turned = rotation(&pose, head) * rotation(&rest, head).inverse();
        let neck_turned = rotation(&pose, neck) * rotation(&rest, neck).inverse();
        let forward = head_turned * Vec3::Z;
        assert!((forward.x.atan2(forward.z) - 0.5).abs() < 0.02, "{forward}");
        assert!((neck_turned.angle_between(Quat::IDENTITY) - 0.2).abs() < 0.02);
        // No turn leaves the pose as it was.
        let mut still = rest.clone();
        turner.turn(&mut still, Quat::IDENTITY, 0.4);
        assert!(
            still
                .iter()
                .zip(&rest)
                .all(|(a, b)| a.rotation.dot(b.rotation).abs() > 1.0 - 1e-6)
        );
    }
}
