//! A humanoid's body as a few capsules fitted to its skin: the hips, the
//! belly, the chest, the head, and the upper arm, forearm, hand, thigh,
//! shin and foot of each side. Cloth collides with them and the ragdoll
//! is built from them.
//!
//! - [`BodyCapsules::of`] works the capsules out once per model. Each capsule
//!   runs between two points made from the skeleton's joints (a hand's
//!   from the wrist out past the middle knuckle, the hips' across from one
//!   hip joint to the other), so it needs only where the bones are. Its
//!   radius is the middle distance of the skin it covers from its line: the
//!   corners weighted mostly to its bones, in the rest pose.
//! - [`BodyCapsules::place`] puts them where a pose has the bones, as
//!   [`Capsule`]s in whatever space it's given.
//! - [`crate::Animators::body_capsules`] does both for a MeshPart as it was
//!   posed this frame, in the world.

use axcenity_assets::{Model, Rig};
use glam::{Mat4, Vec3};

use crate::retarget::{Digit, HumanBone, HumanoidMap, Segment, Side};

/// One capsule of a body: the segment from `a` to `b`, swept by `radius`.
#[derive(Clone, Debug, PartialEq)]
pub struct Capsule {
    /// The bone it moves with (its body's main bone, such as
    /// `LeftUpperArm`).
    pub bone: String,
    pub a: Vec3,
    pub b: Vec3,
    pub radius: f32,
}

/// The part of the body a capsule stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyPart {
    Hips,
    Waist,
    Chest,
    Head,
    UpperArm(Side),
    Forearm(Side),
    Hand(Side),
    Thigh(Side),
    Shin(Side),
    Foot(Side),
}

/// A point made from bones: the sum of their places times their weights
/// (weights adding up to 1; outside 0..1 it lies past them).
type Mix = Vec<(usize, f32)>;

/// One capsule of a [`BodyCapsules`], in the model file's space.
#[derive(Clone, Debug, PartialEq)]
pub struct CapsuleShape {
    pub part: BodyPart,
    /// The bone it moves with.
    pub bone: usize,
    a: Mix,
    b: Mix,
    /// In the model file's space.
    pub radius: f32,
}

/// A model's body capsules, worked out once ([`BodyCapsules::of`]).
#[derive(Clone, Debug, PartialEq)]
pub struct BodyCapsules {
    pub capsules: Vec<CapsuleShape>,
    names: Vec<String>,
}

/// The share of a capsule's skin closer to its line than its radius: half,
/// but less for a hand, which is flat.
fn radius_share(part: BodyPart) -> f32 {
    match part {
        BodyPart::Hand(_) => 0.3,
        _ => 0.5,
    }
}

fn side_role(side: Side, left: HumanBone, right: HumanBone) -> HumanBone {
    match side {
        Side::Left => left,
        Side::Right => right,
    }
}

/// Where each capsule runs (as mixes of roles) and which roles' bones are
/// its own.
fn layout(map: &HumanoidMap) -> Vec<(BodyPart, HumanBone, Mix, Mix)> {
    use HumanBone::*;
    let at = |role: HumanBone| map.get(role);
    let mut out = Vec::new();
    let mut push = |segment, owner: HumanBone, a: Option<Mix>, b: Option<Mix>| {
        if let (Some(a), Some(b)) = (a, b) {
            out.push((segment, owner, a, b));
        }
    };
    let mix = |parts: &[(HumanBone, f32)]| -> Option<Mix> {
        parts
            .iter()
            .map(|&(role, weight)| Some((at(role)?, weight)))
            .collect()
    };
    let chest = if at(UpperChest).is_some() {
        UpperChest
    } else {
        Chest
    };
    // The hips: across, from one hip joint to the other, raised a little
    // toward the spine.
    push(
        BodyPart::Hips,
        Hips,
        mix(&[(LeftUpperLeg, 0.75), (Spine, 0.25)]),
        mix(&[(RightUpperLeg, 0.75), (Spine, 0.25)]),
    );
    // The waist: across, between the spine and chest joints, as wide as
    // the hip joints are apart.
    push(
        BodyPart::Waist,
        Spine,
        mix(&[
            (Spine, 0.5),
            (chest, 0.5),
            (LeftUpperLeg, 0.3),
            (RightUpperLeg, -0.3),
        ]),
        mix(&[
            (Spine, 0.5),
            (chest, 0.5),
            (RightUpperLeg, 0.3),
            (LeftUpperLeg, -0.3),
        ]),
    );
    // The chest: across, from armpit to armpit.
    push(
        BodyPart::Chest,
        chest,
        mix(&[(LeftUpperArm, 0.6), (chest, 0.4)]),
        mix(&[(RightUpperArm, 0.6), (chest, 0.4)]),
    );
    // The head: from the neck out past the head joint to the crown.
    let neck = if at(Neck).is_some() { Neck } else { chest };
    push(
        BodyPart::Head,
        Head,
        mix(&[(Head, 0.6), (neck, 0.4)]),
        mix(&[(Head, 1.9), (neck, -0.9)]),
    );
    for side in [Side::Left, Side::Right] {
        let upper = side_role(side, LeftUpperArm, RightUpperArm);
        let lower = side_role(side, LeftLowerArm, RightLowerArm);
        let hand = side_role(side, LeftHand, RightHand);
        let knuckle = Finger(side, Digit::Middle, Segment::Proximal);
        push(
            BodyPart::UpperArm(side),
            upper,
            mix(&[(upper, 1.0)]),
            mix(&[(lower, 1.0)]),
        );
        push(
            BodyPart::Forearm(side),
            lower,
            mix(&[(lower, 1.0)]),
            mix(&[(hand, 1.0)]),
        );
        push(
            BodyPart::Hand(side),
            hand,
            mix(&[(hand, 0.8), (knuckle, 0.2)]),
            mix(&[(knuckle, 1.6), (hand, -0.6)]),
        );
        let thigh = side_role(side, LeftUpperLeg, RightUpperLeg);
        let shin = side_role(side, LeftLowerLeg, RightLowerLeg);
        let foot = side_role(side, LeftFoot, RightFoot);
        let toes = side_role(side, LeftToes, RightToes);
        push(
            BodyPart::Thigh(side),
            thigh,
            mix(&[(thigh, 1.0)]),
            mix(&[(shin, 1.0)]),
        );
        push(
            BodyPart::Shin(side),
            shin,
            mix(&[(shin, 1.0)]),
            mix(&[(foot, 1.0)]),
        );
        push(
            BodyPart::Foot(side),
            foot,
            mix(&[(foot, 0.85), (toes, 0.15)]),
            mix(&[(toes, 1.3), (foot, -0.3)]),
        );
    }
    out
}

fn is_trunk(part: BodyPart) -> bool {
    matches!(part, BodyPart::Hips | BodyPart::Waist | BodyPart::Chest)
}

fn point(mix: &[(usize, f32)], places: &[Vec3]) -> Vec3 {
    mix.iter()
        .map(|&(bone, weight)| places[bone] * weight)
        .sum()
}

/// The distance from `p` to the segment `a`-`b`.
fn from_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 0.0 {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * t)
}

impl BodyCapsules {
    /// The capsules of `model`'s body, or `None` if it has no humanoid
    /// skeleton.
    pub fn of(model: &Model) -> Option<BodyCapsules> {
        let rig = model.rig.as_deref()?;
        let map = HumanoidMap::detect(&rig.bones);
        let layout = layout(&map);
        if layout.is_empty() {
            return None;
        }
        let rest = rig.rest_pose();
        // In the file's own space: the fitted one is squashed into a cube,
        // which would make a round arm flat.
        let places: Vec<Vec3> = rig
            .world(&rest)
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect();
        let unfit = rig.fit.inverse();
        // The bones whose skin each capsule covers: its own, and the neck's
        // for the head.
        let mut owners: Vec<(usize, usize)> = layout
            .iter()
            .enumerate()
            .filter_map(|(index, (_, owner, ..))| Some((map.get(*owner)?, index)))
            .collect();
        if let (Some(neck), Some(head)) = (
            map.get(HumanBone::Neck),
            layout.iter().position(|(part, ..)| *part == BodyPart::Head),
        ) {
            owners.push((neck, head));
        }
        // Each bone's capsule: its own, or the nearest above it that is
        // one's (a twist bone's, a finger's, the eyes'; a collarbone's is
        // the chest's).
        let owner_of: Vec<Option<usize>> = (0..rig.bones.len())
            .map(|bone| {
                let mut at = Some(bone);
                while let Some(b) = at {
                    if let Some(&(_, index)) = owners.iter().find(|(owner, _)| *owner == b) {
                        return Some(index);
                    }
                    at = rig.bones[b].parent.filter(|&p| p < b);
                }
                None
            })
            .collect();
        let lines: Vec<(Vec3, Vec3)> = layout
            .iter()
            .map(|(_, _, a, b)| (point(a, &places), point(b, &places)))
            .collect();
        let trunk: Vec<usize> = (0..layout.len())
            .filter(|&i| is_trunk(layout[i].0))
            .collect();
        let mut distances: Vec<Vec<f32>> = vec![Vec::new(); layout.len()];
        let joints = rig.joint_matrices(&rest);
        for primitive in &model.primitives {
            if primitive.weights.len() != primitive.positions.len() {
                continue;
            }
            for ((position, joint), weight) in primitive
                .positions
                .iter()
                .zip(&primitive.joints)
                .zip(&primitive.weights)
            {
                let Some((most, _)) = joint
                    .iter()
                    .zip(weight)
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .filter(|(_, w)| **w > 0.0)
                else {
                    continue;
                };
                let Some(bone) = rig.joints.get(usize::from(*most)).map(|j| j.bone) else {
                    continue;
                };
                let Some(index) = owner_of.get(bone).copied().flatten() else {
                    continue;
                };
                let corner = Vec3::from(*position);
                let at: Vec3 = joint
                    .iter()
                    .zip(weight)
                    .filter_map(|(j, w)| {
                        let matrix = joints.get(usize::from(*j))?;
                        Some(matrix.transform_point3(corner) * *w)
                    })
                    .sum();
                let at = unfit.transform_point3(at);
                // The trunk's three lie across it, one over another: its
                // skin goes to the nearest.
                let index = if is_trunk(layout[index].0) {
                    trunk
                        .iter()
                        .copied()
                        .min_by(|x, y| {
                            let (a, b) = lines[*x];
                            let (c, d) = lines[*y];
                            from_segment(at, a, b).total_cmp(&from_segment(at, c, d))
                        })
                        .unwrap_or(index)
                } else {
                    index
                };
                let (a, b) = lines[index];
                distances[index].push(from_segment(at, a, b));
            }
        }
        let capsules = layout
            .iter()
            .zip(&lines)
            .zip(distances)
            .filter_map(|(((segment, owner, a, b), (start, end)), mut found)| {
                let bone = map.get(*owner)?;
                let radius = if found.len() >= 8 {
                    let middle = ((found.len() - 1) as f32 * radius_share(*segment)) as usize;
                    *found.select_nth_unstable_by(middle, f32::total_cmp).1
                } else {
                    // No skin weighted to it: a quarter of its length.
                    start.distance(*end) * 0.25
                };
                Some(CapsuleShape {
                    part: *segment,
                    bone,
                    a: a.clone(),
                    b: b.clone(),
                    radius,
                })
            })
            .collect();
        let names = rig.bones.iter().map(|bone| bone.name.clone()).collect();
        Some(BodyCapsules { capsules, names })
    }

    /// The capsules where `places` has the bones (each bone's origin, in
    /// the model file's space, as [`Rig::world`] gives them), carried into
    /// another space by `to_space` (for the world, a MeshPart's placement
    /// of its file's space). A radius is scaled by how `to_space` scales
    /// on average.
    pub fn place(&self, places: &[Vec3], to_space: Mat4) -> Vec<Capsule> {
        let (scale, _, _) = to_space.to_scale_rotation_translation();
        let scale = (scale.x.abs() * scale.y.abs() * scale.z.abs()).cbrt();
        self.capsules
            .iter()
            .filter(|shape| {
                shape
                    .a
                    .iter()
                    .chain(&shape.b)
                    .all(|(bone, _)| *bone < places.len())
            })
            .map(|shape| Capsule {
                bone: self.names.get(shape.bone).cloned().unwrap_or_default(),
                a: to_space.transform_point3(point(&shape.a, places)),
                b: to_space.transform_point3(point(&shape.b, places)),
                radius: shape.radius * scale,
            })
            .collect()
    }

    /// The capsules in the rest pose of `rig`, in its file's space.
    pub fn at_rest(&self, rig: &Rig) -> Vec<Capsule> {
        self.parts_at_rest(rig)
            .into_iter()
            .map(|(_, _, capsule)| capsule)
            .collect()
    }

    /// Each capsule in the rest pose of `rig` (file space) with the part it
    /// stands for and its bone's index: what the ragdoll builds from.
    pub fn parts_at_rest(&self, rig: &Rig) -> Vec<(BodyPart, usize, Capsule)> {
        let places: Vec<Vec3> = rig
            .world(&rig.rest_pose())
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect();
        self.place_parts(&places, Mat4::IDENTITY)
    }

    /// [`place`](Self::place), with each capsule's part and its bone's
    /// index: what a strike ([`crate::strike`]) bakes.
    pub fn place_parts(&self, places: &[Vec3], to_space: Mat4) -> Vec<(BodyPart, usize, Capsule)> {
        let kept = self.capsules.iter().filter(|shape| {
            shape
                .a
                .iter()
                .chain(&shape.b)
                .all(|(bone, _)| *bone < places.len())
        });
        kept.zip(self.place(places, to_space))
            .map(|(shape, capsule)| (shape.part, shape.bone, capsule))
            .collect()
    }
}
