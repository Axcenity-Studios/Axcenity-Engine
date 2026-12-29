//! Built-in body poses for any humanoid (toolkit P8): whole-body shapes
//! (rest, T-pose, A-pose, standing) and partial ones (arms, hands) that
//! go on whatever skeleton is previewed. Each limb is aimed along a
//! direction in the body's own frame (right, up, forward, worked out from
//! the hips, head and legs), so the same pose fits any proportions and
//! bone axes, as the hand shapes do; the hands take the Hands panel's
//! shapes. A pose can go on only part of the body ([`Scope`]).

use axcenity_anim::anatomy::{Anatomy, Joint};
use axcenity_anim::{HumanBone, HumanoidMap, Side};
use axcenity_assets::{BoneTransform, Rig};
use axcenity_render::glam::{Mat4, Quat, Vec3};

use super::hands::{self, PRESETS};
use super::regions::{Region, regions};

/// Which kind of pose it is, for the library's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Every bone: starts from the rest pose.
    FullBody,
    /// The arms (and hands); the rest of the body as it is.
    Arms,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::FullBody => "Full body",
            Kind::Arms => "Arms",
        }
    }
}

/// A built-in body pose. `aims` are the right side's limbs, each along a
/// direction `[right, up, forward]` in the body's frame, parents first;
/// the left side's are the same, mirrored. `hands` is the right hand's and
/// the left hand's shape, by its Hands panel name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyPose {
    pub name: &'static str,
    pub hover: &'static str,
    pub kind: Kind,
    pub aims: &'static [(HumanBone, [f32; 3])],
    pub hands: Option<(&'static str, &'static str)>,
}

/// The thigh straight down; the shin keeps the knee's own slight bend at
/// rest (aimed straight down too, the knee went 6 degrees past straight).
const LEGS_DOWN: [(HumanBone, [f32; 3]); 1] = [(HumanBone::RightUpperLeg, [0.0, -1.0, 0.0])];

/// The built-in body poses, in the library's order.
pub const BODY_POSES: [BodyPose; 7] = [
    BodyPose {
        name: "Rest",
        hover: "Every bone as the skeleton was made",
        kind: Kind::FullBody,
        aims: &[],
        hands: None,
    },
    BodyPose {
        name: "T-pose",
        hover: "Standing straight, arms out to the sides, hands flat",
        kind: Kind::FullBody,
        aims: &[
            (HumanBone::RightUpperArm, [1.0, 0.0, 0.0]),
            (HumanBone::RightLowerArm, [1.0, 0.0, 0.0]),
            LEGS_DOWN[0],
        ],
        hands: Some(("Flat", "Flat")),
    },
    BodyPose {
        name: "A-pose",
        hover: "Standing straight, arms 45° down from the shoulders",
        kind: Kind::FullBody,
        aims: &[
            (HumanBone::RightUpperArm, [0.71, -0.71, 0.0]),
            (HumanBone::RightLowerArm, [0.71, -0.71, 0.0]),
            LEGS_DOWN[0],
        ],
        hands: Some(("Relaxed", "Relaxed")),
    },
    BodyPose {
        name: "Stand",
        hover: "Standing at ease: arms by the sides, elbows a little bent, hands relaxed",
        kind: Kind::FullBody,
        aims: &[
            (HumanBone::RightUpperArm, [0.12, -0.99, 0.0]),
            (HumanBone::RightLowerArm, [0.06, -0.95, 0.3]),
            LEGS_DOWN[0],
        ],
        hands: Some(("Relaxed", "Relaxed")),
    },
    BodyPose {
        name: "Arms down",
        hover: "Only the arms: straight down by the sides",
        kind: Kind::Arms,
        aims: &[
            (HumanBone::RightUpperArm, [0.1, -1.0, 0.0]),
            (HumanBone::RightLowerArm, [0.1, -1.0, 0.0]),
        ],
        hands: Some(("Relaxed", "Relaxed")),
    },
    BodyPose {
        name: "Hands up",
        hover: "Only the arms: upper arms out, forearms straight up, hands open",
        kind: Kind::Arms,
        aims: &[
            (HumanBone::RightUpperArm, [1.0, 0.1, 0.0]),
            (HumanBone::RightLowerArm, [0.0, 1.0, 0.0]),
        ],
        hands: Some(("Spread", "Spread")),
    },
    BodyPose {
        name: "Two-hand aim",
        hover: "Only the arms: both arms out in front at shoulder height meeting in the middle (isosceles), the right hand's pistol grip held by the left's support grip",
        kind: Kind::Arms,
        aims: &[
            (HumanBone::RightUpperArm, [-0.25, -0.15, 0.95]),
            (HumanBone::RightLowerArm, [-0.3, 0.05, 0.95]),
        ],
        hands: Some(("Pistol grip", "Support grip")),
    },
];

/// Which part of the body a pose goes on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    /// Every bone the pose has.
    #[default]
    All,
    /// Only the selected bones.
    Selected,
    /// The spine, head, arms and hands.
    Upper,
    /// The hips and legs.
    Lower,
    Arm(Side),
    Hands,
}

impl Scope {
    pub const ALL: [Scope; 7] = [
        Scope::All,
        Scope::Selected,
        Scope::Upper,
        Scope::Lower,
        Scope::Arm(Side::Left),
        Scope::Arm(Side::Right),
        Scope::Hands,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Scope::All => "Whole pose",
            Scope::Selected => "Selected bones",
            Scope::Upper => "Upper body",
            Scope::Lower => "Lower body",
            Scope::Arm(Side::Left) => "Left arm and hand",
            Scope::Arm(Side::Right) => "Right arm and hand",
            Scope::Hands => "Both hands",
        }
    }

    /// Whether it needs a humanoid's body regions to know its bones.
    pub fn by_region(self) -> bool {
        !matches!(self, Scope::All | Scope::Selected)
    }

    fn holds(self, region: Region) -> bool {
        match self {
            Scope::All | Scope::Selected => true,
            Scope::Upper => matches!(
                region,
                Region::Spine | Region::Head | Region::Arm(_) | Region::Hand(_)
            ),
            Scope::Lower => matches!(region, Region::Body | Region::Leg(_)),
            Scope::Arm(side) => region == Region::Arm(side) || region == Region::Hand(side),
            Scope::Hands => matches!(region, Region::Hand(_)),
        }
    }

    /// `posed` with only the bones in this part of the body (`selection`
    /// for Selected bones). A region scope on a skeleton without body
    /// regions keeps nothing.
    pub fn keep(
        self,
        rig: &Rig,
        selection: &[usize],
        posed: Vec<(usize, BoneTransform)>,
    ) -> Vec<(usize, BoneTransform)> {
        match self {
            Scope::All => posed,
            Scope::Selected => posed
                .into_iter()
                .filter(|(bone, _)| selection.contains(bone))
                .collect(),
            _ => {
                let Some(regions) = regions(rig) else {
                    return Vec::new();
                };
                posed
                    .into_iter()
                    .filter(|(bone, _)| {
                        regions
                            .get(*bone)
                            .copied()
                            .flatten()
                            .is_some_and(|region| self.holds(region))
                    })
                    .collect()
            }
        }
    }
}

/// The joint a limb bone points at: the next bone down the limb.
fn next_joint(role: HumanBone) -> Option<HumanBone> {
    use HumanBone::*;
    Some(match role {
        LeftUpperArm => LeftLowerArm,
        LeftLowerArm => LeftHand,
        RightUpperArm => RightLowerArm,
        RightLowerArm => RightHand,
        LeftUpperLeg => LeftLowerLeg,
        LeftLowerLeg => LeftFoot,
        RightUpperLeg => RightLowerLeg,
        RightLowerLeg => RightFoot,
        _ => return None,
    })
}

/// The hinge a limb's upper bone carries: its elbow or knee.
fn hinge_below(role: HumanBone) -> Option<Joint> {
    use HumanBone::*;
    Some(match role {
        LeftUpperArm => Joint::Elbow(Side::Left),
        RightUpperArm => Joint::Elbow(Side::Right),
        LeftUpperLeg => Joint::Knee(Side::Left),
        RightUpperLeg => Joint::Knee(Side::Right),
        _ => return None,
    })
}

/// Degrees of bend below which a pose's elbow or knee isn't turned onto its
/// hinge (a straight limb has no plane to bend in), and from which it is
/// wholly: as `assets/characters/human/hinges.py` does to the takes.
const FLAT: f32 = 10.0;
const BENT: f32 = 35.0;

fn rotation(matrix: Mat4) -> Quat {
    let (_, rotation, _) = matrix.to_scale_rotation_translation();
    rotation.normalize()
}

/// The body's right, up and forward in the world, from the joints at rest
/// turned as the hips are turned in `world`.
fn body_frame(map: &HumanoidMap, rest: &[Mat4], world: &[Mat4]) -> Option<[Vec3; 3]> {
    let at = |role| {
        map.get(role)
            .and_then(|bone| rest.get(bone))
            .map(|m| m.w_axis.truncate())
    };
    let (hips, head) = (at(HumanBone::Hips)?, at(HumanBone::Head)?);
    let (left, right) = (at(HumanBone::LeftUpperLeg)?, at(HumanBone::RightUpperLeg)?);
    let up = (head - hips).normalize_or_zero();
    let forward = up.cross(right - left).normalize_or_zero();
    if up == Vec3::ZERO || forward == Vec3::ZERO {
        return None;
    }
    let side = forward.cross(up).normalize_or_zero();
    let hips_bone = map.get(HumanBone::Hips)?;
    let turn = rotation(*world.get(hips_bone)?) * rotation(*rest.get(hips_bone)?).inverse();
    Some([turn * side, turn * up, turn * forward])
}

impl BodyPose {
    /// This pose on `rig`, from `pose`: the bones it sets, with their
    /// transforms. A full-body pose sets every bone (from rest). Nothing on
    /// a skeleton that isn't a humanoid's.
    pub fn on(&self, rig: &Rig, pose: &[BoneTransform]) -> Vec<(usize, BoneTransform)> {
        let map = HumanoidMap::detect(&rig.bones);
        if regions(rig).is_none() {
            return Vec::new();
        }
        let rest_pose = rig.rest_pose();
        let mut work: Vec<BoneTransform> = match self.kind {
            Kind::FullBody => rest_pose.clone(),
            Kind::Arms => (0..rig.bones.len())
                .map(|bone| pose.get(bone).copied().unwrap_or(rig.bones[bone].rest))
                .collect(),
        };
        let rest = rig.world(&rest_pose);
        let mut changed: Vec<usize> = match self.kind {
            Kind::FullBody => (0..rig.bones.len()).collect(),
            Kind::Arms => Vec::new(),
        };
        let Some([right, up, forward]) = body_frame(&map, &rest, &rig.world(&work)) else {
            return Vec::new();
        };
        let aims: Vec<(HumanBone, [f32; 3])> = self
            .aims
            .iter()
            .flat_map(|&(role, [x, y, z])| [(role, [x, y, z]), (role.mirrored(), [-x, y, z])])
            .collect();
        let anatomy = Anatomy::of(rig);
        let way = |[x, y, z]: [f32; 3]| (right * x + up * y + forward * z).normalize_or_zero();
        for &(role, [x, y, z]) in &aims {
            let (Some(bone), Some(next)) =
                (map.get(role), next_joint(role).and_then(|n| map.get(n)))
            else {
                continue;
            };
            let world = rig.world(&work);
            let along = world[next].w_axis.truncate() - world[bone].w_axis.truncate();
            let wanted = (right * x + up * y + forward * z).normalize_or_zero();
            if along.length_squared() < 1e-12 || wanted == Vec3::ZERO {
                continue;
            }
            let turn = Quat::from_rotation_arc(along.normalize(), wanted);
            let frame = rig.bones[bone]
                .parent
                .and_then(|parent| world.get(parent).copied())
                .map_or(Quat::IDENTITY, rotation);
            let local = &mut work[bone];
            local.rotation = (frame.inverse() * turn * frame * local.rotation).normalize();
            changed.push(bone);
            // With the bone below aimed too, the limb turns about its own
            // length so the elbow or knee folds on its hinge toward it:
            // aimed the shortest way from rest, "Hands up"'s forearms bent
            // 67 degrees sideways at the elbow, which no arm does.
            let (Some(hinge), Some(anatomy)) = (hinge_below(role), anatomy.as_ref()) else {
                continue;
            };
            let Some(&(_, below)) = aims.iter().find(|(r, _)| Some(*r) == next_joint(role)) else {
                continue;
            };
            let Some(found) = anatomy.get(hinge) else {
                continue;
            };
            let world = rig.world(&work);
            let turned = rotation(world[bone]);
            let along = wanted;
            let fold = turned * found.neutral.cross(found.rest_dir);
            let to = way(below);
            let across = |v: Vec3| (v - along * v.dot(along)).normalize_or_zero();
            let (fold, to) = (across(fold), across(to));
            if fold == Vec3::ZERO || to == Vec3::ZERO {
                continue;
            }
            let bent = wanted.angle_between(way(below)).to_degrees();
            let share = ((bent - FLAT) / (BENT - FLAT)).clamp(0.0, 1.0);
            let share = share * share * (3.0 - 2.0 * share);
            let roll = along.dot(fold.cross(to)).atan2(fold.dot(to)) * share;
            let spin = Quat::from_axis_angle(along, roll);
            let local = &mut work[bone];
            local.rotation = (frame.inverse() * spin * frame * local.rotation).normalize();
        }
        if let Some((right_hand, left_hand)) = self.hands {
            for hand in hands::hands(rig) {
                let name = match hand.side {
                    Side::Right => right_hand,
                    Side::Left => left_hand,
                };
                if let Some(shape) = PRESETS.iter().find(|p| p.name == name) {
                    changed.extend(hand.set(rig, &mut work, &shape.on(&hand)));
                }
            }
        }
        changed.sort_unstable();
        changed.dedup();
        changed.into_iter().map(|bone| (bone, work[bone])).collect()
    }
}

/// A hand shape from the Hands panel on both hands (`side` `None`) or one.
pub fn hand_shape_on(
    rig: &Rig,
    pose: &[BoneTransform],
    shape: &str,
    side: Option<Side>,
) -> Vec<(usize, BoneTransform)> {
    let Some(shape) = PRESETS.iter().find(|p| p.name == shape) else {
        return Vec::new();
    };
    let mut work: Vec<BoneTransform> = (0..rig.bones.len())
        .map(|bone| pose.get(bone).copied().unwrap_or(rig.bones[bone].rest))
        .collect();
    let mut changed = Vec::new();
    for hand in hands::hands(rig) {
        if side.is_none_or(|side| side == hand.side) {
            changed.extend(hand.set(rig, &mut work, &shape.on(&hand)));
        }
    }
    changed.sort_unstable();
    changed.dedup();
    changed.into_iter().map(|bone| (bone, work[bone])).collect()
}

/// The library folder a pose of `bones` (every bone if empty) is saved
/// in, by the part of the body they're in: `Full body`, `Hands`, `Arms`,
/// `Legs` or `Partial`.
pub fn category_of(rig: &Rig, bones: &[usize]) -> &'static str {
    if bones.is_empty() {
        return "Full body";
    }
    let Some(regions) = regions(rig) else {
        return "Partial";
    };
    let of: Vec<Option<Region>> = bones
        .iter()
        .map(|&bone| regions.get(bone).copied().flatten())
        .collect();
    let all = |test: fn(Region) -> bool| of.iter().all(|r| r.is_some_and(test));
    if all(|r| matches!(r, Region::Hand(_))) {
        "Hands"
    } else if all(|r| matches!(r, Region::Arm(_) | Region::Hand(_))) {
        "Arms"
    } else if all(|r| matches!(r, Region::Leg(_) | Region::Body)) {
        "Legs"
    } else {
        "Partial"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default humanoid's rig.
    fn humanoid() -> Rig {
        let project =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/humanoid");
        let model = axcenity_assets::Assets::new(project)
            .model_blocking("assets/models/Humanoid/Humanoid.glb")
            .unwrap();
        model.rig.as_deref().unwrap().clone()
    }

    fn joints(rig: &Rig, pose: &[BoneTransform]) -> Vec<Vec3> {
        rig.world(pose)
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect()
    }

    fn put(
        rig: &Rig,
        pose: &[BoneTransform],
        set: &[(usize, BoneTransform)],
    ) -> Vec<BoneTransform> {
        let mut out: Vec<BoneTransform> = (0..rig.bones.len())
            .map(|bone| pose.get(bone).copied().unwrap_or(rig.bones[bone].rest))
            .collect();
        for (bone, at) in set {
            out[*bone] = *at;
        }
        out
    }

    /// Every built-in pose bends the elbows and knees within the joint
    /// table, on their hinges ("Hands up" bent the forearms 67 degrees
    /// sideways; the standing poses' knees went 6 degrees past straight).
    #[test]
    fn every_body_pose_bends_its_elbows_and_knees_within_their_limits() {
        let rig = humanoid();
        let anatomy = Anatomy::of(&rig).unwrap();
        let rest = rig.rest_pose();
        for pose in &BODY_POSES {
            let posed = put(&rig, &rest, &pose.on(&rig, &rest));
            let past: Vec<_> = anatomy
                .violations(&rig, &posed)
                .into_iter()
                .filter(|(joint, degrees)| {
                    matches!(joint, Joint::Elbow(_) | Joint::Knee(_)) && *degrees > 0.5
                })
                .collect();
            assert_eq!(past, vec![], "{}", pose.name);
            if let Ok(out) = std::env::var("ZZ_POSES") {
                let data: Vec<u8> = rig
                    .world(&posed)
                    .iter()
                    .flat_map(|m| m.to_cols_array())
                    .flat_map(|v| v.to_le_bytes())
                    .collect();
                std::fs::write(format!("{out}/{}.bin", pose.name), data).unwrap();
            }
        }
    }

    #[test]
    fn a_t_pose_puts_both_arms_out_level_and_the_legs_straight_down() {
        let rig = humanoid();
        let map = HumanoidMap::detect(&rig.bones);
        let rest = rig.rest_pose();
        let t = BODY_POSES.iter().find(|p| p.name == "T-pose").unwrap();
        let posed = put(&rig, &rest, &t.on(&rig, &rest));
        let at = joints(&rig, &posed);
        let joint = |role| at[map.get(role).unwrap()];
        let [right, up, _] = body_frame(&map, &rig.world(&rest), &rig.world(&posed)).unwrap();
        for (upper, hand, side) in [
            (HumanBone::RightUpperArm, HumanBone::RightHand, right),
            (HumanBone::LeftUpperArm, HumanBone::LeftHand, -right),
        ] {
            let arm = (joint(hand) - joint(upper)).normalize();
            assert!(arm.dot(side) > 0.99, "{upper:?} out to the side: {arm}");
            assert!(arm.dot(up).abs() < 0.05, "{upper:?} level: {arm}");
        }
        let leg = (joint(HumanBone::LeftFoot) - joint(HumanBone::LeftUpperLeg)).normalize();
        assert!(leg.dot(-up) > 0.99, "the leg straight down: {leg}");
    }

    #[test]
    fn an_arms_pose_leaves_the_legs_and_spine_as_they_were() {
        let rig = humanoid();
        let map = HumanoidMap::detect(&rig.bones);
        let mut pose = rig.rest_pose();
        let knee = map.get(HumanBone::LeftLowerLeg).unwrap();
        pose[knee].rotation = Quat::from_rotation_x(0.7) * pose[knee].rotation;
        let aim = BODY_POSES
            .iter()
            .find(|p| p.name == "Two-hand aim")
            .unwrap();
        let set = aim.on(&rig, &pose);
        assert!(!set.is_empty());
        let regions = regions(&rig).unwrap();
        for (bone, _) in &set {
            assert!(
                matches!(regions[*bone], Some(Region::Arm(_) | Region::Hand(_))),
                "only arms and hands: {}",
                rig.bones[*bone].name
            );
        }
        // Both hands meet in front of the chest.
        let posed = put(&rig, &pose, &set);
        let at = joints(&rig, &posed);
        let (l, r) = (
            at[map.get(HumanBone::LeftHand).unwrap()],
            at[map.get(HumanBone::RightHand).unwrap()],
        );
        let shoulders = at[map.get(HumanBone::LeftUpperArm).unwrap()]
            .distance(at[map.get(HumanBone::RightUpperArm).unwrap()]);
        assert!(
            l.distance(r) < shoulders * 0.6,
            "hands together: {}",
            l.distance(r)
        );
    }

    #[test]
    fn scopes_keep_only_their_part_of_the_body_and_categories_name_it() {
        let rig = humanoid();
        let rest = rig.rest_pose();
        let every: Vec<(usize, BoneTransform)> = rest.iter().copied().enumerate().collect();
        let regions = regions(&rig).unwrap();
        let hands = Scope::Hands.keep(&rig, &[], every.clone());
        assert!(!hands.is_empty());
        assert!(
            hands
                .iter()
                .all(|(b, _)| matches!(regions[*b], Some(Region::Hand(_))))
        );
        let lower = Scope::Lower.keep(&rig, &[], every.clone());
        assert!(
            lower
                .iter()
                .all(|(b, _)| matches!(regions[*b], Some(Region::Leg(_) | Region::Body)))
        );
        assert_eq!(Scope::Selected.keep(&rig, &[3, 5], every.clone()).len(), 2);
        assert_eq!(Scope::All.keep(&rig, &[], every.clone()).len(), every.len());
        let hand_bones: Vec<usize> = hands.iter().map(|(b, _)| *b).collect();
        assert_eq!(category_of(&rig, &hand_bones), "Hands");
        assert_eq!(category_of(&rig, &[]), "Full body");
        let leg_bones: Vec<usize> = lower.iter().map(|(b, _)| *b).collect();
        assert_eq!(category_of(&rig, &leg_bones), "Legs");
    }

    #[test]
    fn both_fists_curl_every_finger_of_both_hands_and_nothing_else() {
        let rig = humanoid();
        let rest = rig.rest_pose();
        let set = hand_shape_on(&rig, &rest, "Fist", None);
        let regions = regions(&rig).unwrap();
        let sides: std::collections::BTreeSet<_> = set
            .iter()
            .map(|(b, _)| match regions[*b] {
                Some(Region::Hand(side)) => side as u8,
                other => panic!("not a hand: {other:?}"),
            })
            .collect();
        assert_eq!(sides.len(), 2, "both hands");
        let right = hand_shape_on(&rig, &rest, "Fist", Some(Side::Right));
        assert_eq!(right.len() * 2, set.len());
    }
}
