//! A body's measurements in real units (Character Studio's Measurements;
//! Paul, 2026-12-22, from Humanoit's measuring tools): how tall the
//! character stands and how long its arms, legs, hands and feet are, in
//! the model file's metres, at rest with its identity and body sliders.
//!
//! Everything is read from the skin as the renderer would draw it at rest
//! ([`Model::pose_shaped`]), not from the sliders' values, so a slider
//! that moves the feet or the crown (a face shape, a leg length) counts.
//! Lengths along a limb are between the joints the skeleton puts there;
//! a hand's and a foot's reach to the skin farthest out on them.
//!
//! [`height_for`] finds the `BodyHeight` that makes a body a given height,
//! which is how the studio keeps a height while other sliders change and
//! how a typed height ("180 cm", "5'11\"") sets the Height slider.

use axcenity_assets::{Model, Pose, Posed};
use glam::{Mat4, Vec3};

use crate::body_shape::BodyShape;
use crate::retarget::{HumanBone, HumanoidMap};

/// A body's measurements, in metres. A limb's is the mean of its two
/// sides (`*_sides` keeps both, left first, for a body made uneven).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    /// From the soles to the top of the head.
    pub height: f32,
    /// Shoulder joint to wrist joint, along the arm's bones.
    pub arm_sides: [f32; 2],
    /// Hip joint straight down to the soles' floor.
    pub leg_sides: [f32; 2],
    /// Wrist joint to the farthest fingertip.
    pub hand_sides: [f32; 2],
    /// Heel to toe tip, front to back.
    pub foot_sides: [f32; 2],
}

impl Measures {
    pub fn arm(&self) -> f32 {
        mean(self.arm_sides)
    }
    pub fn leg(&self) -> f32 {
        mean(self.leg_sides)
    }
    pub fn hand(&self) -> f32 {
        mean(self.hand_sides)
    }
    pub fn foot(&self) -> f32 {
        mean(self.foot_sides)
    }
}

fn mean([left, right]: [f32; 2]) -> f32 {
    0.5 * (left + right)
}

/// `model`'s measurements at rest, with its identity's bone changes and
/// the body sliders `shape` (`None`: all at 1). `None` for a model without
/// a humanoid skeleton.
pub fn measure(model: &Model, shape: Option<&BodyShape>) -> Option<Measures> {
    let rig = model.rig.as_ref()?;
    let map = HumanoidMap::detect(&rig.bones);
    map.get(HumanBone::Hips)?;
    let (posed, world) = rest_posed(model, shape)?;
    // The posed corners are in the model's fitted space; the file's metres
    // are what a person reads.
    let to_file = rig.fit.inverse();
    let corners = skin_corners(model, &posed, to_file);
    if corners.is_empty() {
        return None;
    }
    let floor = corners
        .iter()
        .map(|corner| corner.at.y)
        .fold(f32::MAX, f32::min);
    let top = corners
        .iter()
        .map(|corner| corner.at.y)
        .fold(f32::MIN, f32::max);
    let joint = |role: HumanBone| {
        map.get(role)
            .and_then(|bone| world.get(bone))
            .map(|matrix| matrix.transform_point3(Vec3::ZERO))
    };
    let chain = |roles: &[HumanBone]| -> f32 {
        roles
            .windows(2)
            .filter_map(|pair| Some(joint(pair[0])?.distance(joint(pair[1])?)))
            .sum()
    };
    let below = |role: HumanBone| -> Vec<bool> {
        let mut below = vec![false; rig.bones.len()];
        if let Some(top) = map.get(role) {
            below[top] = true;
            for (index, bone) in rig.bones.iter().enumerate().skip(top + 1) {
                below[index] = bone.parent.is_some_and(|parent| below[parent]);
            }
        }
        below
    };
    let reach = |role: HumanBone| -> f32 {
        let (Some(from), mask) = (joint(role), below(role)) else {
            return 0.0;
        };
        corners
            .iter()
            .filter(|corner| corner.bone.is_some_and(|bone| mask[bone]))
            .map(|corner| corner.at.distance(from))
            .fold(0.0, f32::max)
    };
    let length = |role: HumanBone| -> f32 {
        let mask = below(role);
        let (near, far) = corners
            .iter()
            .filter(|corner| corner.bone.is_some_and(|bone| mask[bone]))
            .fold((f32::MAX, f32::MIN), |(near, far), corner| {
                (near.min(corner.at.z), far.max(corner.at.z))
            });
        if far > near { far - near } else { 0.0 }
    };
    let leg = |role: HumanBone| joint(role).map_or(0.0, |hip| hip.y - floor);
    use HumanBone::*;
    Some(Measures {
        height: top - floor,
        arm_sides: [
            chain(&[LeftUpperArm, LeftLowerArm, LeftHand]),
            chain(&[RightUpperArm, RightLowerArm, RightHand]),
        ],
        leg_sides: [leg(LeftUpperLeg), leg(RightUpperLeg)],
        hand_sides: [reach(LeftHand), reach(RightHand)],
        foot_sides: [length(LeftFoot), length(RightFoot)],
    })
}

/// The `BodyHeight` (between `range`'s ends) that makes `model` with the
/// body sliders `shape` stand `height` metres tall, or the nearer end when
/// no value there reaches it. `None` for a model [`measure`] can't
/// measure. Taller is monotone in `BodyHeight` (it lengthens the spine and
/// the legs), so it's found by halving the range.
pub fn height_for(model: &Model, shape: &BodyShape, height: f32, range: [f32; 2]) -> Option<f32> {
    let tall =
        |value: f32| measure(model, Some(&shape.with("BodyHeight", value))).map(|m| m.height);
    let (mut low, mut high) = (range[0].min(range[1]), range[0].max(range[1]));
    if tall(low)? >= height {
        return Some(low);
    }
    if tall(high)? <= height {
        return Some(high);
    }
    // 20 halvings of a range under 1 are well under a tenth of a millimetre.
    for _ in 0..20 {
        let middle = 0.5 * (low + high);
        if tall(middle)? < height {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some(0.5 * (low + high))
}

/// One skin corner: where it is in the file's metres, and the bone that
/// moves it most (none for a corner no bone moves).
struct SkinCorner {
    at: Vec3,
    bone: Option<usize>,
}

/// `model` at rest as a body would stand: its identity's bone changes,
/// then the body sliders. Its posed corners, and each bone's transform
/// into the file's space.
fn rest_posed(model: &Model, shape: Option<&BodyShape>) -> Option<(Posed, Vec<Mat4>)> {
    let rig = model.rig.as_ref()?;
    let mut pose: Pose = rig.rest_pose();
    model.settle(&mut pose);
    let scales = match shape {
        Some(shape) => shape.apply(rig, &mut pose),
        None => Vec::new(),
    };
    let posed = model.pose_shaped(&pose, &scales)?;
    Some((posed, rig.world(&pose)))
}

/// Every corner of `model`'s skin as `posed` draws it, in the file's
/// metres. The skin is its skin-shaded primitives, or all of them on a
/// model with none (a body without the Skin shading model).
fn skin_corners(model: &Model, posed: &Posed, to_file: Mat4) -> Vec<SkinCorner> {
    use axcenity_assets::ModelShading;
    let Some(rig) = model.rig.as_ref() else {
        return Vec::new();
    };
    let skin = |index: usize| model.primitives[index].material.shading == ModelShading::Skin;
    let any_skin = (0..model.primitives.len()).any(skin);
    let mut corners = Vec::new();
    for (index, primitive) in model.primitives.iter().enumerate() {
        if any_skin && !skin(index) {
            continue;
        }
        let drawn = &posed.primitive(model, index, 0).positions;
        for (corner, position) in drawn.iter().enumerate() {
            let bone = primitive
                .joints
                .get(corner)
                .zip(primitive.weights.get(corner))
                .and_then(|(joints, weights)| {
                    let (most, weight) =
                        weights
                            .iter()
                            .enumerate()
                            .fold((0, 0.0), |best, (slot, &weight)| {
                                if weight > best.1 {
                                    (slot, weight)
                                } else {
                                    best
                                }
                            });
                    (weight > 0.0).then_some(joints[most])
                })
                .and_then(|joint| rig.joints.get(joint as usize))
                .map(|joint| joint.bone);
            corners.push(SkinCorner {
                at: to_file.transform_point3(Vec3::from(*position)),
                bone,
            });
        }
    }
    corners
}

/// Centimetres, rounded to the millimetre, for showing: "178.4 cm".
pub fn centimetres(metres: f32) -> String {
    format!("{:.1} cm", metres * 100.0)
}

/// Feet and inches to the nearest inch, for showing: "5 ft 10 in".
pub fn feet_and_inches(metres: f32) -> String {
    let inches = (metres / 0.0254).round() as i64;
    format!("{} ft {} in", inches / 12, inches % 12)
}

/// A typed length, in metres: a number of centimetres ("180", "180 cm",
/// "180cm"), metres ("1.8 m"), inches ("71 in", "71\"") or feet and inches
/// ("5'11", "5' 11\"", "5 ft 11 in", "5 ft", "5'"). `None` for anything
/// else, or a length that isn't positive.
pub fn parse_length(text: &str) -> Option<f32> {
    let text = text.trim().to_ascii_lowercase().replace(',', ".");
    let number = |part: &str| part.trim().parse::<f32>().ok().filter(|n| n.is_finite());
    let metres = if let Some((feet, rest)) = text.split_once('\'').or_else(|| text.split_once("ft"))
    {
        let inches = rest
            .trim()
            .trim_end_matches("in")
            .trim_end_matches('"')
            .trim_end_matches("''");
        let inches = if inches.trim().is_empty() {
            0.0
        } else {
            number(inches)?
        };
        (number(feet)? * 12.0 + inches) * 0.0254
    } else if let Some(inches) = text.strip_suffix("in").or_else(|| text.strip_suffix('"')) {
        number(inches)? * 0.0254
    } else if let Some(centimetres) = text.strip_suffix("cm") {
        number(centimetres)? / 100.0
    } else if let Some(metres) = text.strip_suffix('m') {
        number(metres)?
    } else {
        number(&text)? / 100.0
    };
    (metres > 0.0).then_some(metres)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_lengths_are_read_in_every_unit() {
        let close = |text: &str, metres: f32| {
            let read = parse_length(text).unwrap_or_else(|| panic!("{text} wasn't read"));
            assert!((read - metres).abs() < 1e-4, "{text}: {read} not {metres}");
        };
        close("180", 1.8);
        close("180 cm", 1.8);
        close("180cm", 1.8);
        close("178,5 cm", 1.785);
        close("1.8 m", 1.8);
        close("71 in", 71.0 * 0.0254);
        close("71\"", 71.0 * 0.0254);
        close("5'11", 71.0 * 0.0254);
        close("5' 11\"", 71.0 * 0.0254);
        close("5 ft 11 in", 71.0 * 0.0254);
        close("6 ft", 72.0 * 0.0254);
        close("6'", 72.0 * 0.0254);
        for nonsense in ["", "tall", "-180", "0", "5'x", "cm"] {
            assert_eq!(parse_length(nonsense), None, "{nonsense}");
        }
    }

    fn shipped_body() -> Model {
        use axcenity_assets::{ModelFormat, Pick, load_models};
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/human/HumanParts.glb");
        let bytes = axcenity_platform::fs::read(file).unwrap();
        let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
        load_models(&bytes, std::path::Path::new("."), ModelFormat::Gltf, &picks)
            .unwrap()
            .remove(0)
    }

    /// The human base's default body measures as a person of its size:
    /// its height as built (the base is authored at about 1.75 m), its two
    /// sides alike, and its limbs in a person's proportions.
    #[test]
    fn the_human_base_measures_as_a_person() {
        let body = shipped_body();
        let m = measure(&body, None).unwrap();
        assert!((1.65..1.90).contains(&m.height), "height {}", m.height);
        for (what, [left, right]) in [
            ("arm", m.arm_sides),
            ("leg", m.leg_sides),
            ("hand", m.hand_sides),
            ("foot", m.foot_sides),
        ] {
            assert!((left - right).abs() < 0.002, "{what}: {left} and {right}");
        }
        // A person's arm is about a third of their height, the leg (hip
        // joint to the floor) about half, the hand and the foot about a
        // ninth and a seventh.
        let share = |part: f32| part / m.height;
        assert!((0.28..0.40).contains(&share(m.arm())), "arm {}", m.arm());
        assert!((0.43..0.56).contains(&share(m.leg())), "leg {}", m.leg());
        assert!((0.09..0.13).contains(&share(m.hand())), "hand {}", m.hand());
        assert!((0.13..0.17).contains(&share(m.foot())), "foot {}", m.foot());
    }

    /// The height slider's value for a height is found to a millimetre,
    /// and one out of the slider's reach stops at its end.
    #[test]
    fn a_height_is_reached_with_the_height_slider() {
        let body = shipped_body();
        let shape = BodyShape::from_values(|_| None);
        let range = [0.82, 1.13];
        let at = |value: f32| {
            measure(&body, Some(&shape.with("BodyHeight", value)))
                .unwrap()
                .height
        };
        let rest = at(1.0);
        let wanted = rest + 0.08;
        let value = height_for(&body, &shape, wanted, range).unwrap();
        assert!(value > 1.0 && value < range[1], "{value}");
        assert!(
            (at(value) - wanted).abs() < 0.001,
            "{} not {wanted}",
            at(value)
        );
        assert_eq!(height_for(&body, &shape, 3.0, range), Some(range[1]));
        assert_eq!(height_for(&body, &shape, 0.5, range), Some(range[0]));
    }

    #[test]
    fn lengths_are_shown_in_centimetres_and_feet() {
        assert_eq!(centimetres(1.7842), "178.4 cm");
        assert_eq!(feet_and_inches(1.778), "5 ft 10 in");
        assert_eq!(feet_and_inches(1.8288), "6 ft 0 in");
    }
}
