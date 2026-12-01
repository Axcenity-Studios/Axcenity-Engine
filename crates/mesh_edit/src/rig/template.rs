//! The Humanoid template rig: the engine's own Humanoid skeleton (the
//! default humanoid's, `assets/characters/human/Humanoid.glb`, made by
//! `rig.py`), by its bone names (`Hips`, `LeftUpperArm` and so on), so
//! the starter animations play on it and Phase 41's ragdoll preset finds
//! its bones.
//!
//! The rest offsets and turns are that skeleton's own (metres, as its glTF
//! file keys them), without the fingers, twist bones, jaw and eyes, under
//! the same `Root` bone, so a take keyed on the default humanoid (its
//! hips' offset as well as every turn) plays without retargeting; the
//! template is fitted to a model by the root bone's place and scale alone.

use glam::{Quat, Vec3};

use super::{ArmBone, Armature};
use crate::half_edge::EditMesh;

/// One template bone: its name, its parent's, where it rests in its parent
/// (metres) and how it's turned there (x, y, z, w), its length, and
/// whether it deforms.
type TemplateBone = (&'static str, &'static str, [f32; 3], [f32; 4], f32, bool);

/// The template's bones, parents first: generated from `Humanoid.glb`'s
/// nodes. `HeadTop` is the template's own end bone at the top of the head
/// (1.75 m), which the fit measures the height by.
// The values are the file's own, digit for digit (0.7071068 is a quarter turn).
#[allow(clippy::approx_constant)]
#[rustfmt::skip]
const BONES: &[TemplateBone] = &[
    ("Root", "", [0.0, 0.0, 0.0], [0.0, 0.7071068, 0.7071068, 0.0], 0.1, false),
    ("Hips", "Root", [0.0, 0.0031987, 0.904465], [0.0, 0.7071068, 0.7071068, 0.0], 0.03, true),
    ("Spine", "Hips", [0.0, 0.03, 0.0], [-0.0718089, 0.0000002, 0.0, 0.9974184], 0.1603197, true),
    ("Chest", "Spine", [0.0, 0.1603197, 0.0], [-0.0045722, -0.0000001, 0.0, 0.9999896], 0.2005615, true),
    ("UpperChest", "Chest", [0.0, 0.2005615, 0.0], [0.218557, 0.0000001, 0.0, 0.9758242], 0.2182479, true),
    ("Neck", "UpperChest", [0.0, 0.218248, 0.0], [0.0333317, -0.0000001, 0.0, 0.9994443], 0.1043735, true),
    ("Head", "Neck", [0.0, 0.1043735, 0.0], [-0.176304, 0.0, 0.0, 0.9843358], 0.1514893, true),
    ("LeftShoulder", "UpperChest", [0.0230798, 0.1492891, 0.0323463], [-0.1013989, -0.0986504, -0.7615164, 0.6325181], 0.1682085, true),
    ("LeftUpperArm", "LeftShoulder", [0.0, 0.1682085, 0.0], [0.0143804, 0.0044889, -0.2979433, 0.9544647], 0.2547133, true),
    ("LeftLowerArm", "LeftUpperArm", [-0.0000001, 0.2547133, 0.0], [0.0, 0.0000001, 0.0000001, 1.0], 0.270198, true),
    ("LeftHand", "LeftLowerArm", [0.0, 0.270198, 0.0], [0.0378335, -0.0009963, -0.0263061, 0.9989373], 0.2273537, true),
    ("RightShoulder", "UpperChest", [-0.0230799, 0.1492891, 0.0323463], [-0.1013991, 0.0986502, 0.7615164, 0.6325182], 0.1682085, true),
    ("RightUpperArm", "RightShoulder", [0.0000001, 0.1682085, 0.0], [0.0143804, -0.0044889, 0.2979433, 0.9544647], 0.2547133, true),
    ("RightLowerArm", "RightUpperArm", [0.0, 0.2547133, 0.0], [0.0, -0.0000001, 0.0, 1.0], 0.2701979, true),
    ("RightHand", "RightLowerArm", [0.0000001, 0.2701979, 0.0], [0.0378335, 0.0009963, 0.0263061, 0.9989373], 0.2273538, true),
    ("LeftUpperLeg", "Hips", [0.1097866, 0.0247657, -0.0107205], [0.0021236, -0.0411288, -0.9978226, 0.051516], 0.4225006, true),
    ("LeftLowerLeg", "LeftUpperLeg", [0.0, 0.4225007, 0.0], [-0.054805, 0.0000556, 0.0020198, 0.998495], 0.4407547, true),
    ("LeftFoot", "LeftLowerLeg", [0.0, 0.4407547, 0.0], [0.5715476, -0.0429102, -0.0358714, 0.8186607], 0.1366155, true),
    ("LeftToes", "LeftFoot", [0.0, 0.1366155, 0.0], [0.1875338, 0.0037546, -0.0196619, 0.9820542], 0.06, true),
    ("RightUpperLeg", "Hips", [-0.1097866, 0.0247657, -0.0107205], [0.0021235, 0.0411288, 0.9978226, 0.051516], 0.4225007, true),
    ("RightLowerLeg", "RightUpperLeg", [0.0, 0.4225007, 0.0], [-0.054805, -0.0000557, -0.0020198, 0.998495], 0.4407547, true),
    ("RightFoot", "RightLowerLeg", [0.0, 0.4407547, 0.0], [0.5715476, 0.0429102, 0.0358714, 0.8186607], 0.1366154, true),
    ("RightToes", "RightFoot", [0.0, 0.1366154, 0.0], [0.1875338, -0.0037546, 0.0196619, 0.9820542], 0.06, true),
    ("HeadTop", "Head", [0.0, 0.1514893, 0.0], [0.0, 0.0, 0.0, 1.0], 0.05, false),
];

/// The template's bone names, parents first.
pub const HUMANOID_BONES: [&str; 24] = {
    let mut names = [""; 24];
    let mut k = 0;
    while k < BONES.len() {
        names[k] = BONES[k].0;
        k += 1;
    }
    names
};

impl Armature {
    /// The Humanoid template fitted to a model standing in the box from
    /// `min` to `max` (Y up, facing +Z, its left at +X): the ground at the
    /// bottom, the head's tip at the top, in the middle across.
    pub fn humanoid(min: Vec3, max: Vec3) -> Armature {
        // Each bone's place and frame in the template's metres.
        let mut world: Vec<(Vec3, Quat)> = Vec::with_capacity(BONES.len());
        for &(_, parent, translation, rotation, _, _) in BONES {
            let local = (
                Vec3::from(translation),
                Quat::from_array(rotation).normalize(),
            );
            let placed = match BONES.iter().position(|bone| bone.0 == parent) {
                Some(p) => {
                    let (head, turn) = world[p];
                    (head + turn * local.0, (turn * local.1).normalize())
                }
                None => local,
            };
            world.push(placed);
        }
        let top = BONES
            .iter()
            .position(|bone| bone.0 == "HeadTop")
            .map_or(1.0, |k| world[k].0.y);
        let height = (max.y - min.y).max(1e-3);
        let unit = height / top;
        let origin = Vec3::new((min.x + max.x) / 2.0, min.y, (min.z + max.z) / 2.0);
        let bones = BONES
            .iter()
            .zip(&world)
            .map(
                |(&(name, parent, _, _, length, deform), &(head, rotation))| ArmBone {
                    name: name.to_owned(),
                    parent: BONES.iter().position(|bone| bone.0 == parent),
                    head: origin + head * unit,
                    rotation,
                    length: length * unit,
                    deform,
                },
            )
            .collect();
        Armature {
            bones,
            origin,
            unit,
        }
    }
}

/// How thick the stand-in body is round each template bone, as a share of
/// the height (a sphere for the head). The legs are thin enough to stay
/// apart.
const BODY: &[(&str, f32)] = &[
    ("Hips", 0.085),
    ("Spine", 0.08),
    ("Chest", 0.085),
    ("UpperChest", 0.09),
    ("Neck", 0.035),
    ("LeftShoulder", 0.035),
    ("LeftUpperArm", 0.033),
    ("LeftLowerArm", 0.028),
    ("LeftHand", 0.022),
    ("RightShoulder", 0.035),
    ("RightUpperArm", 0.033),
    ("RightLowerArm", 0.028),
    ("RightHand", 0.022),
    ("LeftUpperLeg", 0.036),
    ("LeftLowerLeg", 0.03),
    ("LeftFoot", 0.024),
    ("LeftToes", 0.02),
    ("RightUpperLeg", 0.036),
    ("RightLowerLeg", 0.03),
    ("RightFoot", 0.024),
    ("RightToes", 0.02),
];

impl Armature {
    /// A plain closed body round a [`humanoid`](Armature::humanoid)
    /// template (capsules along its bones blended together, a ball for the
    /// head, cut off at the ground), sampled `size` apart: a model to rig
    /// in tests. `None` if this isn't the template.
    #[doc(hidden)]
    pub fn stand_in_body(&self, size: f32) -> Option<EditMesh> {
        let find = |name: &str| self.bone(name);
        let ground = self.origin.y;
        let top = self.bones[find("HeadTop")?].head.y;
        let height = top - ground;
        let mut capsules = Vec::new();
        for &(name, radius) in BODY {
            let bone = &self.bones[find(name)?];
            capsules.push((bone.head, bone.tail(), radius * height));
        }
        let head = &self.bones[find("Head")?];
        let ball = (head.head + head.tail()) / 2.0;
        let ball_radius = top - ball.y;
        let blend = 0.02 * height;
        let distance = |p: Vec3| {
            let mut d = p.distance(ball) - ball_radius;
            for &(a, b, r) in &capsules {
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                let e = p.distance(a + ab * t) - r;
                // A smooth minimum, so limbs join the body without a crease.
                let h = (0.5 + 0.5 * (e - d) / blend).clamp(0.0, 1.0);
                d = e + (d - e) * h - blend * h * (1.0 - h);
            }
            d.max(ground - p.y)
        };
        let (min, max) = capsules.iter().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(lo, hi), &(a, b, r)| (lo.min(a.min(b) - r), hi.max(a.max(b) + r)),
        );
        let min = min
            .min(ball - ball_radius)
            .max(Vec3::new(f32::MIN, ground, f32::MIN));
        let max = max.max(ball + ball_radius);
        crate::remesh::field_mesh(min, max, size, distance).ok()
    }
}
