//! Pose-driven corrective shapes (Character Studio overhaul, CO5): blend
//! shapes a body leans on as a bone turns, which put back what skinning
//! loses at a joint. The human base has fourteen since 2026-12-22 (Paul,
//! after comparing Humanoit's characters; `assets/characters/human/
//! correctives.py`): each shoulder raised to level, raised on above it and
//! lowered to hang, and each elbow and knee bent and folded. A body that
//! carries shapes of these names leans on them.
//!
//! **The rule.** A shape's weight is how far its bone has turned from rest
//! about an axis, from 0 at `start` degrees to 1 at `full` and beyond. The
//! turn is the bone's own, in its parent's space (its rotation now times
//! the inverse of its rest rotation), and its angle about the axis is its
//! twist about it ([`crate::twist::twist_angle`]): an arm swung forward
//! leans on a shape made for raising it only as far as it is also raised.
//! The axis is in the space of the bone's parent at rest.
//!
//! These are **live** shapes, unlike the ones a character's description
//! drives (identity, baked into its model, ADR-0038): they are set on every
//! pose, after the face's. A character's parts take the body's shape
//! weights by name, so a garment that has a shape of the same name follows.
//!
//! The rules are constants here because `anim` doesn't read manifests; a
//! test holds them to the build data's (`Human.build.json`'s
//! `correctives`, which the generator writes). Architecture.md section 7
//! keeps the same form for a manifest field (`correctives`), which would
//! replace the constants.

use axcenity_assets::{Model, Pose, Posed, Rig};
use glam::{Quat, Vec3};

use crate::twist::twist_angle;

/// A corrective shape's rule: (shape, bone, axis in the space of the
/// bone's parent at rest, degrees at which it starts, degrees at which it
/// is full).
pub type Rule = (&'static str, &'static str, [f32; 3], f32, f32);

/// The human base's corrective shapes (`correctives.py`): each made
/// where dual quaternion skinning puts the joint's skin, where linear
/// skinning thins it.
///
/// - **Shoulder**: the upper arm raised from rest (45° below level) to
///   level (`Level`, full at 45°) and on to 60° above level (`Raised`, 45°
///   to 105°, what `Level` doesn't already give), on the top of the
///   shoulder only, and lowered to hang (`Lowered`, full at 35°: about the
///   raise axis reversed).
/// - **Elbow** and **knee**, on the outside of the bend only: `Bent` from
///   30° to 90° and `Folded` from 90° to 135° on top of it. The skin's
///   correction grows faster than the angle, which two ramps follow where
///   one eased from 0 overshot in the first half of the bend.
pub const CORRECTIVES: [Rule; 38] = [
    (
        "Corrective_Shoulder_Level_Left",
        "LeftUpperArm",
        [0.0, -0.03013, 0.99955],
        0.0,
        45.0,
    ),
    (
        "Corrective_Shoulder_Level_Right",
        "RightUpperArm",
        [0.0, 0.03013, -0.99955],
        0.0,
        45.0,
    ),
    (
        "Corrective_Shoulder_Raised_Left",
        "LeftUpperArm",
        [0.0, -0.03013, 0.99955],
        45.0,
        105.0,
    ),
    (
        "Corrective_Shoulder_Raised_Right",
        "RightUpperArm",
        [0.0, 0.03013, -0.99955],
        45.0,
        105.0,
    ),
    (
        "Corrective_Shoulder_Lowered_Left",
        "LeftUpperArm",
        [0.0, 0.03013, -0.99955],
        0.0,
        35.0,
    ),
    (
        "Corrective_Shoulder_Lowered_Right",
        "RightUpperArm",
        [0.0, -0.03013, 0.99955],
        0.0,
        35.0,
    ),
    (
        "Corrective_Elbow_Bent_Left",
        "LeftLowerArm",
        [1.0, 0.0, 0.0],
        30.0,
        90.0,
    ),
    (
        "Corrective_Elbow_Bent_Right",
        "RightLowerArm",
        [1.0, 0.0, 0.0],
        30.0,
        90.0,
    ),
    (
        "Corrective_Elbow_Folded_Left",
        "LeftLowerArm",
        [1.0, 0.0, 0.0],
        90.0,
        135.0,
    ),
    (
        "Corrective_Elbow_Folded_Right",
        "RightLowerArm",
        [1.0, 0.0, 0.0],
        90.0,
        135.0,
    ),
    (
        "Corrective_Knee_Bent_Left",
        "LeftLowerLeg",
        [-0.99999, -0.00403, 0.00033],
        30.0,
        90.0,
    ),
    (
        "Corrective_Knee_Bent_Right",
        "RightLowerLeg",
        [-0.99999, 0.00403, -0.00033],
        30.0,
        90.0,
    ),
    (
        "Corrective_Knee_Folded_Left",
        "LeftLowerLeg",
        [-0.99999, -0.00403, 0.00033],
        90.0,
        135.0,
    ),
    (
        "Corrective_Knee_Folded_Right",
        "RightLowerLeg",
        [-0.99999, 0.00403, -0.00033],
        90.0,
        135.0,
    ),
    (
        "Corrective_Index_Proximal_Left",
        "LeftIndexProximal",
        [0.01516, 0.1507, -0.98846],
        0.0,
        90.0,
    ),
    (
        "Corrective_Index_Proximal_Right",
        "RightIndexProximal",
        [0.01517, -0.15071, 0.98846],
        0.0,
        90.0,
    ),
    (
        "Corrective_Index_Intermediate_Left",
        "LeftIndexIntermediate",
        [-0.99994, 0.0, 0.01133],
        0.0,
        110.0,
    ),
    (
        "Corrective_Index_Intermediate_Right",
        "RightIndexIntermediate",
        [-0.99994, 0.0, -0.01133],
        0.0,
        110.0,
    ),
    (
        "Corrective_Index_Distal_Left",
        "LeftIndexDistal",
        [-0.99877, 0.0376, 0.03228],
        0.0,
        70.0,
    ),
    (
        "Corrective_Index_Distal_Right",
        "RightIndexDistal",
        [-0.99877, -0.0376, -0.03228],
        0.0,
        70.0,
    ),
    (
        "Corrective_Middle_Proximal_Left",
        "LeftMiddleProximal",
        [0.01836, -0.14005, -0.98997],
        0.0,
        90.0,
    ),
    (
        "Corrective_Middle_Proximal_Right",
        "RightMiddleProximal",
        [0.01837, 0.14005, 0.98997],
        0.0,
        90.0,
    ),
    (
        "Corrective_Middle_Intermediate_Left",
        "LeftMiddleIntermediate",
        [-0.99997, 0.0, 0.00821],
        0.0,
        110.0,
    ),
    (
        "Corrective_Middle_Intermediate_Right",
        "RightMiddleIntermediate",
        [-0.99997, 0.0, -0.0082],
        0.0,
        110.0,
    ),
    (
        "Corrective_Middle_Distal_Left",
        "LeftMiddleDistal",
        [-0.99804, -0.05936, -0.01967],
        0.0,
        70.0,
    ),
    (
        "Corrective_Middle_Distal_Right",
        "RightMiddleDistal",
        [-0.99804, 0.05936, 0.01967],
        0.0,
        70.0,
    ),
    (
        "Corrective_Ring_Proximal_Left",
        "LeftRingProximal",
        [0.01958, -0.31579, -0.94863],
        0.0,
        90.0,
    ),
    (
        "Corrective_Ring_Proximal_Right",
        "RightRingProximal",
        [0.01958, 0.31579, 0.94863],
        0.0,
        90.0,
    ),
    (
        "Corrective_Ring_Intermediate_Left",
        "LeftRingIntermediate",
        [-0.99998, 0.0, 0.00569],
        0.0,
        110.0,
    ),
    (
        "Corrective_Ring_Intermediate_Right",
        "RightRingIntermediate",
        [-0.99998, 0.0, -0.00569],
        0.0,
        110.0,
    ),
    (
        "Corrective_Ring_Distal_Left",
        "LeftRingDistal",
        [-0.99679, -0.07494, -0.02833],
        0.0,
        70.0,
    ),
    (
        "Corrective_Ring_Distal_Right",
        "RightRingDistal",
        [-0.99679, 0.07494, 0.02834],
        0.0,
        70.0,
    ),
    (
        "Corrective_Little_Proximal_Left",
        "LeftLittleProximal",
        [0.02004, -0.43011, -0.90255],
        0.0,
        90.0,
    ),
    (
        "Corrective_Little_Proximal_Right",
        "RightLittleProximal",
        [0.02004, 0.43011, 0.90255],
        0.0,
        90.0,
    ),
    (
        "Corrective_Little_Intermediate_Left",
        "LeftLittleIntermediate",
        [-0.99999, 0.0, 0.00404],
        0.0,
        110.0,
    ),
    (
        "Corrective_Little_Intermediate_Right",
        "RightLittleIntermediate",
        [-0.99999, 0.0, -0.00404],
        0.0,
        110.0,
    ),
    (
        "Corrective_Little_Distal_Left",
        "LeftLittleDistal",
        [-0.99876, -0.04426, -0.02271],
        0.0,
        70.0,
    ),
    (
        "Corrective_Little_Distal_Right",
        "RightLittleDistal",
        [-0.99876, 0.04426, 0.02271],
        0.0,
        70.0,
    ),
];

/// Corrective shapes a garment makes for itself, which the body hasn't
/// got, so a garment worn over it leans on them by its own bones
/// ([`drive_own`]) rather than taking the body's weight of the name.
///
/// - **Back bent** (the default shirt's, `back_bent.py`): its back pulled
///   taut as the chest bends forward, from 12° (a standing chest is bent
///   about 11) to 30° (a landing's crouch). Its modelled folds there
///   flatten; skinned alone they stayed, and one showed as a diagonal
///   crease from the right shoulder blade in a landing (Paul, 2026-12-25).
pub const GARMENT_CORRECTIVES: [Rule; 1] = [(
    "Corrective_Back_Bent",
    "UpperChest",
    [1.0, 0.0, 0.0],
    12.0,
    30.0,
)];

/// Every corrective shape's name starts with this.
pub const PREFIX: &str = "Corrective_";

/// A rule found on a model: which of its blend shapes, which bone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub morph: usize,
    pub bone: usize,
    pub axis: Vec3,
    pub start: f32,
    pub full: f32,
}

/// The corrective shapes of one model on its skeleton.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Correctives(pub Vec<Found>);

impl Correctives {
    /// The rules of [`CORRECTIVES`] whose shape `model` has and whose bone
    /// `rig` has. Nearly every model has none, which costs a look at each
    /// of its blend shapes' names.
    pub fn detect(model: &Model, rig: &Rig) -> Self {
        Self::detect_in(model, rig, &[&CORRECTIVES, &GARMENT_CORRECTIVES])
    }

    /// The rules of [`GARMENT_CORRECTIVES`] that `model` and `rig` have:
    /// the shapes a garment leans on by itself.
    pub fn detect_own(model: &Model, rig: &Rig) -> Self {
        Self::detect_in(model, rig, &[&GARMENT_CORRECTIVES])
    }

    fn detect_in(model: &Model, rig: &Rig, lists: &[&[Rule]]) -> Self {
        let mut found = Vec::new();
        for (morph, target) in model.morph_targets.iter().enumerate() {
            if !target.name.starts_with(PREFIX) {
                continue;
            }
            let Some(&(_, bone, axis, start, full)) = lists
                .iter()
                .flat_map(|list| list.iter())
                .find(|rule| rule.0 == target.name)
            else {
                continue;
            };
            if let Some(bone) = rig.bone(bone).filter(|_| start < full) {
                found.push(Found {
                    morph,
                    bone,
                    axis: Vec3::from(axis).normalize_or_zero(),
                    start,
                    full,
                });
            }
        }
        Self(found)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Each found shape's index and weight for `pose`.
    pub fn weights<'a>(
        &'a self,
        rig: &'a Rig,
        pose: &'a Pose,
    ) -> impl Iterator<Item = (usize, f32)> + 'a {
        self.0.iter().map(|rule| {
            let rest = rig.bones[rule.bone].rest.rotation;
            let now = pose[rule.bone].rotation;
            (
                rule.morph,
                weight(rest, now, rule.axis, rule.start, rule.full),
            )
        })
    }
}

/// A corrective shape's weight (0 to 1) for a bone whose rotation in its
/// parent is `posed` and was `rest`: how far it has turned about `axis`
/// (in the parent's space), from 0 at `start` degrees to 1 at `full`.
///
/// The ramp between is smooth (`ramp`): it starts and ends level, so a
/// joint turning steadily through `start` or `full` (an arm swinging
/// through hanging, from its Back shape to its Forward one, in every step
/// of a walk) eases the shape in and out instead of starting it at full
/// speed, which made cloth carrying a large copy of the shape jolt in that
/// frame (CO9 part 2, the motion check).
pub fn weight(rest: Quat, posed: Quat, axis: Vec3, start: f32, full: f32) -> f32 {
    // The bone's turn from rest, in its parent's axes.
    let turn = posed * rest.inverse();
    let angle = twist_angle(turn, axis).to_degrees();
    ramp((angle - start) / (full - start))
}

/// `t` clamped to 0 to 1 and eased at both ends (smoothstep): 0, 0.5 and 1
/// where a straight ramp is, with no change of slope at the ends.
pub fn ramp(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Leans `posed` (the skin of `model` in `pose`) on the model's corrective
/// shapes. The other shapes' weights (the face's) are kept. A model
/// without corrective shapes is left alone.
pub fn drive(model: &Model, rig: &Rig, pose: &Pose, posed: &mut Posed) {
    lean(model, &Correctives::detect(model, rig), rig, pose, posed);
}

/// Leans `posed` (a garment worn over a body, in `pose`, its own bones)
/// on the garment's own corrective shapes ([`GARMENT_CORRECTIVES`]); the
/// shapes it shares with the body take the body's weights as they did.
/// Weights are written only when one changes, so a garment standing still
/// isn't skinned again.
pub fn drive_own(model: &Model, rig: &Rig, pose: &Pose, posed: &mut Posed) {
    let found = Correctives::detect_own(model, rig);
    if found.is_empty() {
        return;
    }
    let now = posed.morph_weights();
    if found
        .weights(rig, pose)
        .all(|(morph, value)| now.get(morph).copied().unwrap_or(0.0) == value)
    {
        return;
    }
    lean(model, &found, rig, pose, posed);
}

fn lean(model: &Model, found: &Correctives, rig: &Rig, pose: &Pose, posed: &mut Posed) {
    if found.is_empty() {
        return;
    }
    let mut weights = posed.morph_weights().to_vec();
    weights.resize(model.morph_targets.len(), 0.0);
    for (morph, value) in found.weights(rig, pose) {
        weights[morph] = value;
    }
    posed.set_morph_weights(&weights);
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_assets::{ModelFormat, Pick, load_models};
    use std::path::Path;

    const AXIS: Vec3 = Vec3::new(0.0, -0.37768, 0.92594);

    fn turned(rest: Quat, axis: Vec3, degrees: f32) -> Quat {
        Quat::from_axis_angle(axis.normalize(), degrees.to_radians()) * rest
    }

    fn shipped(object: &str) -> Model {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/human/HumanParts.glb");
        let bytes = axcenity_platform::fs::read(file).unwrap();
        let picks = [Pick::Objects(vec![format!("AxcenityHuman/{object}")])];
        load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks)
            .unwrap()
            .remove(0)
    }

    #[test]
    fn a_shape_leans_in_as_its_bone_turns_about_the_axis() {
        let rest = Quat::from_rotation_z(0.4) * Quat::from_rotation_x(-0.2);
        let at = |degrees: f32| weight(rest, turned(rest, AXIS, degrees), AXIS, 45.0, 105.0);
        assert_eq!(at(0.0), 0.0);
        // (Floats: the axis is a rounded unit vector.)
        assert!(at(45.0) < 1e-4);
        assert!((at(75.0) - 0.5).abs() < 1e-4);
        assert!((at(105.0) - 1.0).abs() < 1e-4);
        // Past full it stays full; turned the other way it stays out.
        assert_eq!(at(140.0), 1.0);
        assert_eq!(at(-60.0), 0.0);
    }

    /// The ramp is level at both ends: a joint turning steadily through a
    /// shape's start or full angle doesn't start or stop the shape at
    /// speed (the motion check's pops), and it is half way at half way.
    #[test]
    fn the_ramp_eases_in_and_out() {
        assert_eq!(
            (ramp(-1.0), ramp(0.0), ramp(1.0), ramp(2.0)),
            (0.0, 0.0, 1.0, 1.0)
        );
        assert!((ramp(0.5) - 0.5).abs() < 1e-6);
        // The slope by each end is near none (a straight ramp's is 1).
        let slope = |t: f32| (ramp(t + 1e-3) - ramp(t)) / 1e-3;
        assert!(slope(0.0) < 0.01 && slope(1.0 - 1e-3) < 0.01);
        assert!((slope(0.5) - 1.5).abs() < 0.01);
    }

    #[test]
    fn a_turn_about_another_axis_doesnt_lean() {
        let rest = Quat::from_rotation_y(0.3);
        let other = AXIS.normalize().any_orthonormal_vector();
        let swung = turned(rest, other, 90.0);
        assert!(weight(rest, swung, AXIS, 0.0, 45.0) < 1e-4);
        // Swung and raised: only the raise counts.
        let both = Quat::from_axis_angle(other, 0.5) * turned(rest, AXIS, 22.5);
        assert!((weight(rest, both, AXIS, 0.0, 45.0) - 0.5).abs() < 0.02);
    }

    /// The rules are the ones the build made the shapes for, and the
    /// human base's body has every one of them.
    #[test]
    fn the_human_base_leans_on_every_rule_its_build_made() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/human/Human.build.json");
        let data: serde_json::Value =
            serde_json::from_str(&axcenity_platform::fs::read_to_string(file).unwrap()).unwrap();
        let built = data["correctives"]
            .as_object()
            .expect("the build's correctives");
        assert_eq!(built.len(), CORRECTIVES.len());
        for (shape, bone, axis, start, full) in CORRECTIVES {
            let rule = &built[shape];
            assert_eq!(rule["bone"], bone, "{shape}");
            let read: Vec<f32> = rule["axis"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(read, axis, "{shape}");
            assert_eq!(rule["start"].as_f64().unwrap() as f32, start, "{shape}");
            assert_eq!(rule["full"].as_f64().unwrap() as f32, full, "{shape}");
        }
        let body = shipped("Body");
        let rig = body.rig.clone().unwrap();
        let found = Correctives::detect(&body, &rig);
        assert_eq!(found.0.len(), CORRECTIVES.len());

        // An elbow bent 135° leans fully on both of its shapes and on
        // nothing else; at rest nothing leans.
        let elbow = rig.bone("LeftLowerArm").unwrap();
        let mut pose = rig.rest_pose();
        assert!(found.weights(&rig, &pose).all(|(_, w)| w == 0.0));
        let axis = Vec3::from(CORRECTIVES[6].2);
        pose[elbow].rotation = turned(pose[elbow].rotation, axis, 135.0);
        let leaning: Vec<String> = found
            .weights(&rig, &pose)
            .filter(|(_, w)| *w > 0.999)
            .map(|(morph, _)| body.morph_targets[morph].name.clone())
            .collect();
        assert_eq!(
            leaning,
            ["Corrective_Elbow_Bent_Left", "Corrective_Elbow_Folded_Left"]
        );
    }

    /// The shapes' normals turn with them: at an elbow, a knee and a
    /// shoulder at the angle its shapes are full at, a corner the shapes
    /// move is shaded within a few degrees of the normal its posed faces
    /// have (averaged once with their neighbours, so a fold of the coarse
    /// mesh doesn't shade as a crease). The
    /// first shapes took their normals from the rest mesh with the moves
    /// on, which neighbouring corners turned differently: off by 20° at
    /// the middle and 90° at worst, so a bent elbow showed a bright patch
    /// on its shaded side.
    #[test]
    fn the_human_bases_shaped_joints_are_shaded_as_their_faces_turn() {
        let body = shipped("Body");
        let rig = body.rig.clone().unwrap();
        let primitive = &body.primitives[0];
        // Corners in the same place (a texture seam) share a normal.
        let mut place = std::collections::HashMap::new();
        let welded: Vec<usize> = primitive
            .positions
            .iter()
            .map(|p| {
                let key = p.map(|c| (c * 1e5).round() as i64);
                let next = place.len();
                *place.entry(key).or_insert(next)
            })
            .collect();
        for (bone, rule, degrees) in [
            ("LeftLowerArm", 6, 135.0),
            ("RightLowerLeg", 11, 135.0),
            ("LeftUpperArm", 2, 90.0),
        ] {
            let index = rig.bone(bone).unwrap();
            let mut pose = rig.rest_pose();
            let axis = Vec3::from(CORRECTIVES[rule].2);
            pose[index].rotation = turned(pose[index].rotation, axis, degrees);
            let plain = body
                .pose(&pose)
                .unwrap()
                .primitive(&body, 0, 0)
                .positions
                .clone();
            let mut posed = body.pose(&pose).unwrap();
            drive(&body, &rig, &pose, &mut posed);
            let shaded = posed.primitive(&body, 0, 0);
            let mut faces = vec![Vec3::ZERO; place.len()];
            for triangle in primitive.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|k| Vec3::from(shaded.positions[triangle[k] as usize]));
                let face = (b - a).cross(c - a);
                for &corner in triangle {
                    faces[welded[corner as usize]] += face;
                }
            }
            let mut off: Vec<f32> = (0..plain.len())
                .filter(|&v| Vec3::from(plain[v]).distance(Vec3::from(shaded.positions[v])) > 1e-4)
                .map(|v| {
                    let normal = Vec3::from(shaded.normals[v]).normalize();
                    normal
                        .angle_between(faces[welded[v]].normalize())
                        .to_degrees()
                })
                .collect();
            assert!(off.len() > 50, "{bone}: {} corners moved", off.len());
            off.sort_by(f32::total_cmp);
            let middle = off[off.len() / 2];
            let most = off[off.len() * 95 / 100];
            assert!(
                middle < 8.0 && most < 20.0,
                "{bone} at {degrees}°: normals off by {middle:.1}° (middle), {most:.1}° (95%)"
            );
        }
    }

    /// A closed hand (each finger at its knuckle 90°, middle joint 110° and
    /// tip 70°) leans fully on its fingers' twelve shapes, which fill out
    /// the backs of the fingers by a couple of millimetres and leave the
    /// palm side, which holds a grip, within about a millimetre of where it
    /// was (agreed with the pistol work, 2026-12-22: the back of the
    /// firing hand's fingers is a contact surface in two-hand holds, so
    /// its numbers are in the PR). The thumb has none.
    #[test]
    fn a_closed_hand_fills_out_the_backs_of_its_fingers_only() {
        let body = shipped("Body");
        let rig = body.rig.clone().unwrap();
        let primitive = &body.primitives[0];
        let head = |name: &str| {
            let world = rig.world(&rig.rest_pose());
            world[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let knuckles: Vec<Vec3> = ["Index", "Middle", "Ring", "Little"]
            .iter()
            .map(|f| head(&format!("Left{f}Proximal")))
            .collect();
        let along = (knuckles.iter().copied().sum::<Vec3>() / 4.0 - head("LeftHand")).normalize();
        let palm = along.cross(knuckles[0] - knuckles[3]).normalize();
        let mut pose = rig.rest_pose();
        let mut fist = Vec::new();
        for &(shape, bone, axis, _, full) in &CORRECTIVES {
            if bone.starts_with("Left") && !bone.contains("Arm") && !bone.contains("Leg") {
                let index = rig.bone(bone).unwrap();
                pose[index].rotation = turned(pose[index].rotation, Vec3::from(axis), full);
                fist.push(shape);
            }
        }
        assert_eq!(fist.len(), 12);
        assert!(fist.iter().all(|shape| !shape.contains("Thumb")));
        let found = Correctives::detect(&body, &rig);
        let leaning: Vec<&str> = found
            .weights(&rig, &pose)
            .filter(|(_, w)| *w > 0.999)
            .map(|(morph, _)| body.morph_targets[morph].name.as_str())
            .collect();
        assert_eq!(leaning, fist);
        let plain = body
            .pose(&pose)
            .unwrap()
            .primitive(&body, 0, 0)
            .positions
            .clone();
        let mut posed = body.pose(&pose).unwrap();
        drive(&body, &rig, &pose, &mut posed);
        let shaped = &posed.primitive(&body, 0, 0).positions;
        let (mut back, mut front) = (0.0f32, 0.0f32);
        for (v, normal) in primitive.normals.iter().enumerate() {
            let moved = Vec3::from(plain[v]).distance(Vec3::from(shaped[v]));
            let facing = Vec3::from(*normal).dot(palm);
            if facing > 0.5 {
                front = front.max(moved);
            } else if facing < -0.5 {
                back = back.max(moved);
            }
        }
        assert!(back > 0.0015 && back < 0.003, "the backs move {back} m");
        assert!(front < 0.0015, "the palm side moves {front} m");
    }

    /// The default shirt's own shape (`back_bent.py`) has the rule
    /// [`GARMENT_CORRECTIVES`] holds, and the shirt leans on it as its
    /// chest bends forward, by itself: the body hasn't got it.
    #[test]
    fn the_default_shirt_pulls_its_back_taut_as_the_chest_bends() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/human/wardrobe/male-casualsuit01-shirt");
        let bytes = axcenity_platform::fs::read(folder.join("MaleCasualsuit01Shirt.glb")).unwrap();
        // The rule the generator wrote, in the mesh's extras.
        let json_length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let data: serde_json::Value = serde_json::from_slice(&bytes[20..20 + json_length]).unwrap();
        let own = &data["meshes"][0]["extras"]["axcenity_own_correctives"];
        for (shape, bone, axis, start, full) in GARMENT_CORRECTIVES {
            let rule = &own[shape];
            assert_eq!(rule["bone"], bone, "{shape}");
            let read: Vec<f32> = rule["axis"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect();
            assert_eq!(read, axis, "{shape}");
            assert_eq!(rule["start"].as_f64().unwrap() as f32, start, "{shape}");
            assert_eq!(rule["full"].as_f64().unwrap() as f32, full, "{shape}");
        }
        // The body hasn't got it.
        let body = shipped("Body");
        assert!(Correctives::detect_own(&body, &body.rig.clone().unwrap()).is_empty());

        let picks = [Pick::Objects(vec![
            "AxcenityHuman/MaleCasualsuit01Shirt".to_owned(),
        ])];
        let shirt = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks)
            .unwrap()
            .remove(0);
        let rig = shirt.rig.clone().unwrap();
        let own = Correctives::detect_own(&shirt, &rig);
        assert_eq!(own.0.len(), GARMENT_CORRECTIVES.len());
        let chest = rig.bone("UpperChest").unwrap();
        let mut pose = rig.rest_pose();
        let mut posed = shirt.pose_shaped(&pose, &[]).unwrap();
        // Standing (11°) it doesn't lean; in a landing's crouch (30°) fully.
        let axis = Vec3::from(GARMENT_CORRECTIVES[0].2);
        pose[chest].rotation = turned(pose[chest].rotation, axis, 11.0);
        let version = posed.version;
        drive_own(&shirt, &rig, &pose, &mut posed);
        assert_eq!(posed.version, version, "nothing changed, nothing set");
        pose[chest].rotation = turned(rig.bones[chest].rest.rotation, axis, 30.0);
        drive_own(&shirt, &rig, &pose, &mut posed);
        assert_eq!(posed.morph_weights()[own.0[0].morph], 1.0);
    }

    #[test]
    fn a_model_without_corrective_shapes_is_left_alone() {
        let model = shipped("Eyes");
        let rig = model.rig.clone().unwrap();
        assert!(Correctives::detect(&model, &rig).is_empty());
        let pose = rig.rest_pose();
        let mut posed = model.pose_shaped(&pose, &[]).unwrap();
        let version = posed.version;
        drive(&model, &rig, &pose, &mut posed);
        assert_eq!(posed.version, version);
    }
}
