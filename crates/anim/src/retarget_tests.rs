use std::sync::Arc;

use axcenity_assets::{Bone, BoneTransform, Keys, RigDefinition, RigDefinitions, Take, Track};
use glam::{Mat4, Quat, Vec3};

use super::*;
use crate::Clip;
use crate::files::ClipFile;

/// A humanoid's bones: name, parent and where it rests in the world (a
/// T-pose facing +Z, Y up, left along +X, hips 1 high).
const BODY: [(&str, Option<usize>, [f32; 3]); 22] = [
    ("Hips", None, [0.0, 1.0, 0.0]),
    ("Spine", Some(0), [0.0, 1.1, 0.0]),
    ("Spine1", Some(1), [0.0, 1.25, 0.0]),
    ("Spine2", Some(2), [0.0, 1.4, 0.0]),
    ("Neck", Some(3), [0.0, 1.55, 0.0]),
    ("Head", Some(4), [0.0, 1.65, 0.0]),
    ("LeftShoulder", Some(3), [0.05, 1.5, 0.0]),
    ("LeftArm", Some(6), [0.2, 1.5, 0.0]),
    ("LeftForeArm", Some(7), [0.45, 1.5, 0.0]),
    ("LeftHand", Some(8), [0.7, 1.5, 0.0]),
    ("RightShoulder", Some(3), [-0.05, 1.5, 0.0]),
    ("RightArm", Some(10), [-0.2, 1.5, 0.0]),
    ("RightForeArm", Some(11), [-0.45, 1.5, 0.0]),
    ("RightHand", Some(12), [-0.7, 1.5, 0.0]),
    ("LeftUpLeg", Some(0), [0.1, 0.95, 0.0]),
    ("LeftLeg", Some(14), [0.1, 0.5, 0.0]),
    ("LeftFoot", Some(15), [0.1, 0.08, 0.0]),
    ("LeftToeBase", Some(16), [0.1, 0.0, 0.12]),
    ("RightUpLeg", Some(0), [-0.1, 0.95, 0.0]),
    ("RightLeg", Some(18), [-0.1, 0.5, 0.0]),
    ("RightFoot", Some(19), [-0.1, 0.08, 0.0]),
    ("RightToeBase", Some(20), [-0.1, 0.0, 0.12]),
];

/// Unreal's names for [`BODY`]'s bones, in the same order.
const UNREAL: [&str; 22] = [
    "pelvis",
    "spine_01",
    "spine_02",
    "spine_03",
    "neck_01",
    "head",
    "clavicle_l",
    "upperarm_l",
    "lowerarm_l",
    "hand_l",
    "clavicle_r",
    "upperarm_r",
    "lowerarm_r",
    "hand_r",
    "thigh_l",
    "calf_l",
    "foot_l",
    "ball_l",
    "thigh_r",
    "calf_r",
    "foot_r",
    "ball_r",
];

/// Bones named `names`, resting where `world` puts each (positions and
/// turns in the world), their local rests worked out from their parents'.
fn skeleton(names: &[String], world: &[(Vec3, Quat)]) -> Vec<Bone> {
    let matrices: Vec<Mat4> = world
        .iter()
        .map(|&(at, turn)| Mat4::from_rotation_translation(turn, at))
        .collect();
    BODY.iter()
        .enumerate()
        .map(|(index, &(_, parent, _))| {
            let local = match parent {
                Some(parent) => matrices[parent].inverse() * matrices[index],
                None => matrices[index],
            };
            let (scale, rotation, translation) = local.to_scale_rotation_translation();
            Bone {
                name: names[index].clone(),
                parent,
                rest: BoneTransform {
                    translation,
                    rotation,
                    scale,
                },
            }
        })
        .collect()
}

fn namespaced() -> Vec<Bone> {
    let names: Vec<String> = BODY
        .iter()
        .map(|(name, ..)| format!("myrig:{name}"))
        .collect();
    let world: Vec<(Vec3, Quat)> = BODY
        .iter()
        .map(|&(_, _, at)| (Vec3::from_array(at), Quat::IDENTITY))
        .collect();
    skeleton(&names, &world)
}

/// [`BODY`] 1.2 times as big, Z up instead of Y (turned by `world_turn`),
/// and every bone's own axes turned some other way.
pub(crate) fn unreal(world_turn: Quat) -> Rig {
    let names: Vec<String> = UNREAL.iter().map(|name| (*name).to_owned()).collect();
    let world: Vec<(Vec3, Quat)> = BODY
        .iter()
        .enumerate()
        .map(|(index, &(_, _, at))| {
            let own = Quat::from_euler(glam::EulerRot::XYZ, 0.3 * index as f32, 0.7, -0.2);
            (world_turn * (Vec3::from_array(at) * 1.2), world_turn * own)
        })
        .collect();
    Rig {
        bones: skeleton(&names, &world),
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    }
}

/// A take on [`namespaced`]'s skeleton: the left forearm turns 1.2 radians
/// about Y (its own axes are the world's) and the hips go 0.5 forward.
fn walk() -> Take {
    let skeleton = Arc::new(namespaced());
    let forearm = skeleton[8].rest;
    let hips = skeleton[0].rest;
    Take {
        name: "Walk".into(),
        duration: 1.0,
        frame_rate: 30.0,
        tracks: vec![
            Track {
                bone: "myrig:LeftForeArm".into(),
                rotation: Keys {
                    times: vec![0.0, 1.0],
                    values: vec![forearm.rotation, Quat::from_rotation_y(1.2)],
                },
                ..Track::default()
            },
            Track {
                bone: "myrig:Hips".into(),
                translation: Keys {
                    times: vec![0.0, 1.0],
                    values: vec![hips.translation, hips.translation + Vec3::Z * 0.5],
                },
                ..Track::default()
            },
        ],
        skeleton,
        clip: Default::default(),
    }
}

fn world_position(rig: &Rig, pose: &Pose, bone: usize) -> Vec3 {
    rig.world(pose)[bone].w_axis.truncate()
}

#[test]
fn bone_names_from_common_tools_are_matched_to_roles() {
    let map = HumanoidMap::detect(&namespaced());
    assert!(map.missing().is_empty(), "{:?}", map.missing());
    assert_eq!(map.get(HumanBone::LeftLowerArm), Some(8));
    assert_eq!(map.get(HumanBone::RightToes), Some(21));
    assert_eq!(
        [HumanBone::Spine, HumanBone::Chest, HumanBone::UpperChest].map(|role| map.get(role)),
        [Some(1), Some(2), Some(3)]
    );

    let map = HumanoidMap::detect(&unreal(Quat::IDENTITY).bones);
    assert!(map.missing().is_empty(), "{:?}", map.missing());
    assert_eq!(map.get(HumanBone::LeftUpperLeg), Some(14));
    assert_eq!(map.get(HumanBone::LeftToes), Some(17));

    for (name, role) in [
        ("DEF-forearm.L", HumanBone::LeftLowerArm),
        ("DEF-shin.R", HumanBone::RightLowerLeg),
        ("Bip01 L UpperArm", HumanBone::LeftUpperArm),
        ("Bip01 R Calf", HumanBone::RightLowerLeg),
        ("upper_arm.L", HumanBone::LeftUpperArm),
        ("Thigh_R", HumanBone::RightUpperLeg),
        ("Armature|LeftHand", HumanBone::LeftHand),
    ] {
        let bones = [Bone {
            name: name.into(),
            parent: None,
            rest: BoneTransform::IDENTITY,
        }];
        assert_eq!(HumanoidMap::detect(&bones).get(role), Some(0), "{name}");
    }
    // End bones, metacarpals and unsided limbs play no role.
    for name in [
        "myrig:LeftHandIndex4",
        "myrig:HeadTop_End",
        "index_metacarpal_l",
        "Bip01 L Finger0Nub",
        "UpperArm",
    ] {
        let bones = [Bone {
            name: name.into(),
            parent: None,
            rest: BoneTransform::IDENTITY,
        }];
        assert_eq!(
            HumanoidMap::detect(&bones),
            HumanoidMap::default(),
            "{name}"
        );
    }
}

#[test]
fn a_take_plays_on_a_skeleton_with_other_names_axes_and_proportions() {
    let take = walk();
    let source = Rig {
        bones: take.skeleton.to_vec(),
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    };
    // Z up: the target's world is the source's turned -90° about X.
    let world_turn = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let rig = unreal(world_turn);
    let retarget = Retarget::new(&take, &rig, &RigDefinitions::default(), None).unwrap();
    assert_eq!(retarget.targets().collect::<Vec<_>>(), [0, 8]);

    let mut source_pose = source.rest_pose();
    take.sample(1.0, &take.bind(&source), &source, &mut source_pose);
    let mut pose = rig.rest_pose();
    retarget.sample(&take, 1.0, &rig, &mut pose);

    // The forearm points the way the source's does, in the target's world.
    let direction = |rig: &Rig, pose: &Pose| {
        (world_position(rig, pose, 9) - world_position(rig, pose, 8)).normalize()
    };
    let wanted = world_turn * direction(&source, &source_pose);
    let got = direction(&rig, &pose);
    assert!(got.abs_diff_eq(wanted, 1e-4), "{got} != {wanted}");
    // It really turned (not the rest).
    assert!(!got.abs_diff_eq(direction(&rig, &rig.rest_pose()), 0.1));

    // The hips travel 0.5 forward, scaled with the bigger body.
    let hips = world_position(&rig, &pose, 0);
    let expected = world_turn * (Vec3::new(0.0, 1.0, 0.5) * 1.2);
    assert!(hips.abs_diff_eq(expected, 1e-4), "{hips} != {expected}");

    // Bones the take doesn't move keep what the pose had.
    let rest = rig.rest_pose();
    for bone in [5, 12, 19] {
        assert_eq!(pose[bone], rest[bone]);
    }
    // The upper arm keeps its rest turn, so the elbow only travels with the
    // hips.
    let elbow = |pose: &Pose| world_position(&rig, pose, 8) - world_position(&rig, pose, 0);
    assert!(elbow(&pose).abs_diff_eq(elbow(&rest), 1e-4));
}

#[test]
fn a_clip_linked_to_another_skeletons_take_binds_through_roles_or_says_why_not() {
    let takes = Arc::new(vec![walk()]);
    let mut file = ClipFile::linked("assets/anims/walk.fbx", "Walk", 0.0, 1.0);
    // Held at its end, so sampling at 1 is the take's last frame.
    file.looping = false;
    let rig = unreal(Quat::IDENTITY);
    let clip = Clip::bind(file.clone(), Some(takes.clone()), Some(&rig)).unwrap();
    let animated: Vec<usize> = (0..rig.bones.len())
        .filter(|&bone| clip.animated_bones()[bone])
        .collect();
    assert_eq!(animated, [0, 8]);
    let mut pose = rig.rest_pose();
    clip.sample(1.0, &rig, &mut pose);
    assert_ne!(pose[8], rig.bones[8].rest, "the forearm turned");

    // A skeleton that isn't a humanoid's by its names: refused, saying why.
    let mut other = unreal(Quat::IDENTITY);
    for bone in &mut other.bones[6..10] {
        bone.name = format!("wing_{}", bone.name);
    }
    let error = Clip::bind(file, Some(takes), Some(&other)).unwrap_err();
    assert!(error.contains("can't be retargeted"), "{error}");
    assert!(
        error.contains("LeftUpperArm, LeftLowerArm, LeftHand"),
        "{error}"
    );
}

#[test]
fn a_take_for_the_same_skeleton_still_binds_by_name() {
    let take = walk();
    let rig = Rig {
        bones: take.skeleton.to_vec(),
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    };
    let mut file = ClipFile::linked("assets/anims/walk.fbx", "Walk", 0.0, 1.0);
    // Held at its end, so sampling at 1 is the take's last frame.
    file.looping = false;
    let clip = Clip::bind(file, Some(Arc::new(vec![take.clone()])), Some(&rig)).unwrap();
    let mut pose = rig.rest_pose();
    clip.sample(1.0, &rig, &mut pose);
    // By name, the track's own values land as they are.
    assert!(
        pose[8]
            .rotation
            .abs_diff_eq(Quat::from_rotation_y(1.2), 1e-5)
    );
}

fn one_bone(name: &str) -> [Bone; 1] {
    [Bone {
        name: name.into(),
        parent: None,
        rest: BoneTransform::IDENTITY,
    }]
}

#[test]
fn finger_bone_names_from_common_tools_are_matched_to_finger_roles() {
    use HumanBone::Finger;
    let (l, r) = (Side::Left, Side::Right);
    for (name, role) in [
        (
            "myrig:LeftHandIndex1",
            Finger(l, Digit::Index, Segment::Proximal),
        ),
        (
            "myrig:RightHandPinky3",
            Finger(r, Digit::Little, Segment::Distal),
        ),
        (
            "myrig:LeftHandThumb2",
            Finger(l, Digit::Thumb, Segment::Intermediate),
        ),
        // A rig prefix whose namespace colon became an underscore.
        (
            "myrig_RightHandIndex2",
            Finger(r, Digit::Index, Segment::Intermediate),
        ),
        ("index_01_l", Finger(l, Digit::Index, Segment::Proximal)),
        ("middle_03_r", Finger(r, Digit::Middle, Segment::Distal)),
        ("ring_02_l", Finger(l, Digit::Ring, Segment::Intermediate)),
        (
            "DEF-f_pinky.01.R",
            Finger(r, Digit::Little, Segment::Proximal),
        ),
        ("thumb.03.L", Finger(l, Digit::Thumb, Segment::Distal)),
        (
            "LeftLittleIntermediate",
            Finger(l, Digit::Little, Segment::Intermediate),
        ),
        (
            "J_Bip_R_Middle1",
            Finger(r, Digit::Middle, Segment::Proximal),
        ),
        (
            "Bip01 L Finger0",
            Finger(l, Digit::Thumb, Segment::Proximal),
        ),
        ("Bip01 R Finger12", Finger(r, Digit::Index, Segment::Distal)),
        (
            "Bip01 L Finger41",
            Finger(l, Digit::Little, Segment::Intermediate),
        ),
        ("lMid1", Finger(l, Digit::Middle, Segment::Proximal)),
        ("rThumb3", Finger(r, Digit::Thumb, Segment::Distal)),
    ] {
        assert_eq!(
            HumanoidMap::detect(&one_bone(name)).get(role),
            Some(0),
            "{name}"
        );
    }
    // DAZ's glued sides work for limbs too, and don't eat real names.
    for (name, role) in [
        ("lForearmBend", HumanBone::LeftLowerArm),
        ("rShin", HumanBone::RightLowerLeg),
        ("lShldrBend", HumanBone::LeftUpperArm),
        ("leg_l", HumanBone::LeftLowerLeg),
    ] {
        assert_eq!(
            HumanoidMap::detect(&one_bone(name)).get(role),
            Some(0),
            "{name}"
        );
    }
}

#[test]
fn every_role_has_a_name_that_reads_back_and_a_place() {
    let all: Vec<HumanBone> = HumanBone::all().collect();
    assert_eq!(all.len(), ROLE_COUNT);
    for (index, role) in all.iter().enumerate() {
        assert_eq!(role.index(), index);
        assert_eq!(HumanBone::from_name(role.name()), Some(*role));
        assert_eq!(role.mirrored().mirrored(), *role);
    }
    assert_eq!(
        HumanBone::from_name("lefthand"),
        Some(HumanBone::LeftHand),
        "any case"
    );
    assert_eq!(HumanBone::fingers(Side::Right).count(), 15);
}

/// [`BODY`] with odd names a rig definition maps, and an extra spine bone
/// names alone would call the Chest.
fn odd_skeleton() -> (Vec<Bone>, RigDefinition) {
    let names: Vec<String> = (0..BODY.len()).map(|i| format!("b{i:02}")).collect();
    let world: Vec<(Vec3, Quat)> = BODY
        .iter()
        .map(|&(_, _, at)| (Vec3::from_array(at), Quat::IDENTITY))
        .collect();
    let mut bones = skeleton(&names, &world);
    // `b02` looks like nothing; call it a spine so names alone pick it.
    bones[2].name = "spine_extra".into();
    let mut definition = RigDefinition::new();
    for (index, &(name, ..)) in BODY.iter().enumerate() {
        let role = HumanoidMap::detect(&one_bone(name))
            .roles()
            .next()
            .map(|(role, _)| role);
        if let Some(role) = role {
            definition
                .bones
                .insert(role.name().into(), bones[index].name.clone());
        }
    }
    // Spine1 isn't a role on its own; Chest is set to none.
    definition.bones.insert("Chest".into(), String::new());
    (bones, definition)
}

#[test]
fn a_rig_definition_maps_bones_names_cant_and_wins_over_names() {
    let (bones, definition) = odd_skeleton();
    assert!(!HumanoidMap::detect(&bones).missing().is_empty());
    let map = HumanoidMap::with_definition(&bones, &definition);
    assert!(map.missing().is_empty(), "{:?}", map.missing());
    assert_eq!(map.get(HumanBone::LeftLowerArm), Some(8));
    // Set to none: the name match `spine_extra` doesn't take Chest back.
    assert_eq!(map.get(HumanBone::Chest), None);

    // The project's definition is picked because it fits the skeleton.
    let rigs = RigDefinitions {
        definitions: vec![("assets/rigs/odd.rig.json".into(), definition.clone())],
        problems: Vec::new(),
    };
    let (found, path) = HumanoidMap::for_skeleton(&bones, &rigs);
    assert_eq!(found, map);
    assert_eq!(path.as_deref(), Some("assets/rigs/odd.rig.json"));
    // A skeleton it doesn't fit is matched by names.
    let (by_name, path) = HumanoidMap::for_skeleton(&namespaced(), &rigs);
    assert_eq!(by_name, HumanoidMap::detect(&namespaced()));
    assert!(path.is_none());

    // A definition round-trips a map.
    assert_eq!(
        HumanoidMap::with_definition(&bones, &map.to_definition(&bones)),
        map
    );
}

#[test]
fn a_take_retargets_onto_a_skeleton_only_its_rig_definition_maps() {
    let (bones, definition) = odd_skeleton();
    let rig = Rig {
        bones,
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    };
    let mut file = ClipFile::linked("assets/anims/walk.fbx", "Walk", 0.0, 1.0);
    file.looping = false;
    let takes = Arc::new(vec![walk()]);
    let error = Clip::bind(file.clone(), Some(takes.clone()), Some(&rig)).unwrap_err();
    assert!(error.contains("can't be retargeted"), "{error}");
    let rigs = RigDefinitions {
        definitions: vec![("assets/rigs/odd.rig.json".into(), definition)],
        problems: Vec::new(),
    };
    let clip = Clip::bind_with(file, Some(takes), Some(&rig), &rigs, None).unwrap();
    let mut pose = rig.rest_pose();
    clip.sample(1.0, &rig, &mut pose);
    assert_ne!(pose[8], rig.bones[8].rest, "the forearm turned");
}

/// [`BODY`] plus a hand's index finger, three bones along +X from the left
/// hand, named with a rig namespace.
fn with_fingers(mut bones: Vec<Bone>, names: [&str; 3]) -> Vec<Bone> {
    let hand = 9;
    for (i, name) in names.into_iter().enumerate() {
        bones.push(Bone {
            name: name.into(),
            parent: Some(if i == 0 { hand } else { bones.len() - 1 }),
            rest: BoneTransform {
                translation: Vec3::X * 0.04,
                ..BoneTransform::IDENTITY
            },
        });
    }
    bones
}

#[test]
fn fingers_retarget_like_any_other_bone() {
    let source = with_fingers(
        namespaced(),
        [
            "myrig:LeftHandIndex1",
            "myrig:LeftHandIndex2",
            "myrig:LeftHandIndex3",
        ],
    );
    let names: Vec<String> = UNREAL.iter().map(|name| (*name).to_owned()).collect();
    let world: Vec<(Vec3, Quat)> = BODY
        .iter()
        .map(|&(_, _, at)| (Vec3::from_array(at), Quat::IDENTITY))
        .collect();
    let target = Rig {
        bones: with_fingers(
            skeleton(&names, &world),
            ["index_01_l", "index_02_l", "index_03_l"],
        ),
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    };
    // The take curls the first index bone 1 radian about Z.
    let curl = Quat::from_rotation_z(-1.0);
    let take = Take {
        name: "Grip".into(),
        duration: 1.0,
        frame_rate: 30.0,
        tracks: vec![Track {
            bone: "myrig:LeftHandIndex1".into(),
            rotation: Keys {
                times: vec![0.0],
                values: vec![curl],
            },
            ..Track::default()
        }],
        skeleton: Arc::new(source),
        clip: Default::default(),
    };
    let retarget = Retarget::new(&take, &target, &RigDefinitions::default(), None).unwrap();
    let mut pose = target.rest_pose();
    retarget.sample(&take, 0.0, &target, &mut pose);
    assert!(pose[22].rotation.abs_diff_eq(curl, 1e-5), "{:?}", pose[22]);
    // The tip follows, bent down.
    let tip = world_position(&target, &pose, 24) - world_position(&target, &pose, 22);
    assert!(tip.y < -0.05, "{tip}");
}

#[test]
fn checking_a_skeleton_finds_missing_swapped_and_misplaced_roles() {
    let rigs = RigDefinitions::default();
    let report = check_rig(&namespaced(), None, &rigs);
    assert!(report.usable(), "{:?}", report.problems);
    let notes: Vec<&str> = report.problems.iter().map(|p| p.message.as_str()).collect();
    assert!(notes.iter().any(|n| n.contains("T-pose")), "{notes:?}");
    assert!(
        notes.iter().any(|n| n.contains("left hand has no finger")),
        "{notes:?}"
    );
    assert!(
        report.problems.iter().all(|p| p.severity == Severity::Note),
        "{:?}",
        report.problems
    );

    // Missing roles are an error naming them.
    let mut no_arm = namespaced();
    no_arm[8].name = "elbow_thing_x".into();
    let report = check_rig(&no_arm, None, &rigs);
    assert!(!report.usable());
    assert!(report.problems[0].message.contains("LeftLowerArm"));

    // Left and right swapped by a definition.
    let mut swap = HumanoidMap::detect(&namespaced()).to_definition(&namespaced());
    for (left, right) in [
        ("LeftUpperLeg", "RightUpperLeg"),
        ("LeftLowerLeg", "RightLowerLeg"),
        ("LeftFoot", "RightFoot"),
        ("LeftToes", "RightToes"),
    ] {
        let (a, b) = (swap.bones[left].clone(), swap.bones[right].clone());
        swap.bones.insert(left.into(), b);
        swap.bones.insert(right.into(), a);
    }
    let report = check_rig(&namespaced(), Some(&swap), &rigs);
    assert!(
        report
            .problems
            .iter()
            .any(|p| p.message.contains("look swapped")),
        "{:?}",
        report.problems
    );

    // A hand mapped to a bone outside its arm, and one bone in two roles.
    let mut wrong = HumanoidMap::detect(&namespaced()).to_definition(&namespaced());
    wrong
        .bones
        .insert("LeftHand".into(), "myrig:RightHand".into());
    wrong.bones.insert("Nonsense".into(), "x".into());
    let report = check_rig(&namespaced(), Some(&wrong), &rigs);
    let messages: Vec<&str> = report.problems.iter().map(|p| p.message.as_str()).collect();
    assert!(
        messages.iter().any(|m| m.contains("isn't below")),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|m| m.contains("plays both")),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|m| m.contains("`Nonsense`")),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|m| m.contains("doesn't have")),
        "{messages:?}"
    );
}

#[test]
fn comparing_skeletons_finds_different_rest_poses_and_proportions() {
    let rigs = RigDefinitions::default();
    // An A-pose: the arms turned 45° down from the shoulders.
    let names: Vec<String> = BODY.iter().map(|(name, ..)| (*name).to_owned()).collect();
    let down = |side: f32| Quat::from_rotation_z(-side * std::f32::consts::FRAC_PI_4);
    let world: Vec<(Vec3, Quat)> = BODY
        .iter()
        .enumerate()
        .map(|(index, &(_, _, at))| {
            let at = Vec3::from_array(at);
            let (shoulder, side) = match index {
                7..=9 => (Vec3::from_array(BODY[7].2), 1.0),
                11..=13 => (Vec3::from_array(BODY[11].2), -1.0),
                _ => return (at * 1.5, Quat::IDENTITY),
            };
            (
                (shoulder + down(side) * (at - shoulder)) * 1.5,
                Quat::IDENTITY,
            )
        })
        .collect();
    let a_pose = skeleton(&names, &world);
    let angle = rest_arm_angle(&a_pose, &HumanoidMap::detect(&a_pose)).unwrap();
    assert!((angle - 45.0).abs() < 0.5, "{angle}");
    let problems = check_pair(&namespaced(), &a_pose, &rigs);
    let messages: Vec<&str> = problems.iter().map(|p| p.message.as_str()).collect();
    assert!(messages[0].contains("off by 45°"), "{messages:?}");
    assert!(
        messages.iter().any(|m| m.contains("1.50 times")),
        "{messages:?}"
    );
    assert!(check_pair(&namespaced(), &namespaced(), &rigs).is_empty());
}

/// [`BODY`] named Unreal's way, resting in an A-pose (arms 45° down from
/// the shoulders), `size` times as big.
fn unreal_a_pose(size: f32) -> Rig {
    let names: Vec<String> = UNREAL.iter().map(|name| (*name).to_owned()).collect();
    let down = |side: f32| Quat::from_rotation_z(-side * std::f32::consts::FRAC_PI_4);
    let world: Vec<(Vec3, Quat)> = BODY
        .iter()
        .enumerate()
        .map(|(index, &(_, _, at))| {
            let at = Vec3::from_array(at);
            let (shoulder, side) = match index {
                7..=9 => (Vec3::from_array(BODY[7].2), 1.0),
                11..=13 => (Vec3::from_array(BODY[11].2), -1.0),
                _ => return (at * size, Quat::IDENTITY),
            };
            (
                (shoulder + down(side) * (at - shoulder)) * size,
                Quat::IDENTITY,
            )
        })
        .collect();
    Rig {
        bones: skeleton(&names, &world),
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    }
}

/// A take on [`namespaced`] that keys every bone where it rests, and moves the
/// hips by `hips` over its second.
fn hold(hips: Vec3) -> Take {
    let skeleton = Arc::new(namespaced());
    let tracks = skeleton
        .iter()
        .enumerate()
        .map(|(index, bone)| Track {
            bone: bone.name.clone(),
            rotation: Keys {
                times: vec![0.0],
                values: vec![bone.rest.rotation],
            },
            translation: Keys {
                times: vec![0.0, 1.0],
                values: if index == 0 {
                    vec![bone.rest.translation, bone.rest.translation + hips]
                } else {
                    vec![bone.rest.translation; 2]
                },
            },
            ..Track::default()
        })
        .collect();
    Take {
        name: "Hold".into(),
        duration: 1.0,
        frame_rate: 30.0,
        tracks,
        skeleton,
        clip: Default::default(),
    }
}

fn arm_direction(rig: &Rig, pose: &Pose) -> Vec3 {
    // Unreal order: upperarm_l 7, lowerarm_l 8.
    (world_position(rig, pose, 8) - world_position(rig, pose, 7)).normalize()
}

#[test]
fn matching_rest_poses_plays_a_t_pose_take_right_on_an_a_pose_model() {
    let take = hold(Vec3::ZERO);
    let rig = unreal_a_pose(1.0);
    let rigs = RigDefinitions::default();
    // Matched (the default): the take's own pose is a T-pose, so the arms
    // come up level.
    let retarget = Retarget::new(&take, &rig, &rigs, None).unwrap();
    let mut pose = rig.rest_pose();
    retarget.sample(&take, 0.5, &rig, &mut pose);
    let level = arm_direction(&rig, &pose);
    assert!(level.abs_diff_eq(Vec3::X, 1e-4), "{level}");
    // The hand follows its forearm instead of keeping the A-pose's bend.
    let hand = (world_position(&rig, &pose, 9) - world_position(&rig, &pose, 8)).normalize();
    assert!(hand.abs_diff_eq(Vec3::X, 1e-4), "{hand}");
    // Not matched: the difference plays as motion, so the arms stay down.
    let unmatched = RetargetProfile {
        match_rest_pose: false,
        ..RetargetProfile::default()
    };
    let retarget = Retarget::new(&take, &rig, &rigs, Some(&unmatched)).unwrap();
    let mut pose = rig.rest_pose();
    retarget.sample(&take, 0.5, &rig, &mut pose);
    let down = arm_direction(&rig, &pose);
    assert!(down.y < -0.6, "{down}");
}

#[test]
fn a_profile_sets_how_the_hips_travel_and_each_roles_weight_and_offset() {
    let take = hold(Vec3::new(0.0, -0.1, 0.5));
    let rig = unreal(Quat::IDENTITY);
    let rigs = RigDefinitions::default();
    let hips_at = |profile: &RetargetProfile| {
        let retarget = Retarget::new(&take, &rig, &rigs, Some(profile)).unwrap();
        let mut pose = rig.rest_pose();
        retarget.sample(&take, 1.0, &rig, &mut pose);
        world_position(&rig, &pose, 0)
    };
    let rest = Vec3::new(0.0, 1.2, 0.0);
    let scaled = hips_at(&RetargetProfile::default());
    assert!(
        scaled.abs_diff_eq(rest + Vec3::new(0.0, -0.12, 0.6), 1e-4),
        "{scaled}"
    );
    let unscaled = hips_at(&RetargetProfile {
        hips: HipsTravel::Unscaled,
        ..RetargetProfile::default()
    });
    assert!(
        unscaled.abs_diff_eq(rest + Vec3::new(0.0, -0.1, 0.5), 1e-4),
        "{unscaled}"
    );
    // In place: the hips still bob, but don't travel.
    let in_place = hips_at(&RetargetProfile {
        hips: HipsTravel::InPlace,
        ..RetargetProfile::default()
    });
    assert!(
        in_place.abs_diff_eq(rest + Vec3::new(0.0, -0.12, 0.0), 1e-4),
        "{in_place}"
    );

    // A role with no weight is left to other layers; an offset turns the
    // bone about its own axes.
    let walk = walk();
    let mut profile = RetargetProfile::default();
    profile.set_role(
        HumanBone::LeftLowerArm,
        RoleSetting {
            weight: 0.0,
            ..RoleSetting::default()
        },
    );
    let retarget = Retarget::new(&walk, &rig, &rigs, Some(&profile)).unwrap();
    assert_eq!(retarget.targets().collect::<Vec<_>>(), [0]);
    let mut pose = rig.rest_pose();
    retarget.sample(&walk, 1.0, &rig, &mut pose);
    assert_eq!(pose[8], rig.bones[8].rest);

    let mut turned = RetargetProfile::default();
    turned.set_role(
        HumanBone::LeftLowerArm,
        RoleSetting {
            offset: [0.0, 0.0, 90.0],
            ..RoleSetting::default()
        },
    );
    let plain = Retarget::new(&walk, &rig, &rigs, None).unwrap();
    let offset = Retarget::new(&walk, &rig, &rigs, Some(&turned)).unwrap();
    let (mut a, mut b) = (rig.rest_pose(), rig.rest_pose());
    plain.sample(&walk, 1.0, &rig, &mut a);
    offset.sample(&walk, 1.0, &rig, &mut b);
    let extra = a[8].rotation.inverse() * b[8].rotation;
    assert!(
        extra.abs_diff_eq(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), 1e-4),
        "{extra:?}"
    );
}

#[test]
fn planted_feet_stay_put_when_the_legs_are_another_shape() {
    // The take crouches: its hips drop 0.2 and its feet stay on the ground.
    let crouch = {
        let mut take = hold(Vec3::new(0.0, -0.2, 0.0));
        // Bend the knees so the feet stay where they were: the thigh turns
        // forward and the shin back, by IK on the take's own skeleton.
        let source = Rig {
            bones: take.skeleton.to_vec(),
            joints: Vec::new(),
            fit: Mat4::IDENTITY,
        };
        let mut pose = source.rest_pose();
        pose[0].translation.y -= 0.2;
        for (foot, chain) in [(16, [15, 14]), (20, [19, 18])] {
            let at = world_position(&source, &source.rest_pose(), foot);
            // Bend toward +Z so the knees go forward.
            let pole = at + Vec3::new(0.0, 0.5, 1.0);
            crate::ik::reach_toward(&source, &mut pose, &chain, foot, at, Some(pole));
        }
        for track in &mut take.tracks {
            let bone = source.bone(&track.bone).unwrap();
            track.rotation.values = vec![pose[bone].rotation];
        }
        take
    };
    // Longer shins, shorter thighs: the same leg length, another shape.
    let mut rig = unreal(Quat::IDENTITY);
    for knee in [15, 19] {
        rig.bones[knee].rest.translation *= 0.7;
    }
    for foot in [16, 20] {
        rig.bones[foot].rest.translation *= 1.3;
    }
    let rigs = RigDefinitions::default();
    let rest = rig.rest_pose();
    let foot_drift = |profile: &RetargetProfile| {
        let retarget = Retarget::new(&crouch, &rig, &rigs, Some(profile)).unwrap();
        let mut pose = rig.rest_pose();
        retarget.sample(&crouch, 1.0, &rig, &mut pose);
        (world_position(&rig, &pose, 16) - world_position(&rig, &rest, 16)).length()
    };
    let loose = foot_drift(&RetargetProfile::default());
    let planted = foot_drift(&RetargetProfile {
        plant_feet: true,
        ..RetargetProfile::default()
    });
    assert!(loose > 0.02, "without IK the foot moves: {loose}");
    assert!(planted < 1e-3, "planted: {planted}");
}

#[test]
fn a_clip_with_a_profile_retargets_even_onto_a_skeleton_named_like_its_own() {
    let take = walk();
    let rig = Rig {
        bones: take.skeleton.to_vec(),
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    };
    let mut file = ClipFile::linked("assets/anims/walk.fbx", "Walk", 0.0, 1.0);
    file.looping = false;
    file.link.as_mut().unwrap().retarget = Some("assets/rigs/InPlace.retarget.json".into());
    let profile = RetargetProfile {
        hips: HipsTravel::InPlace,
        ..RetargetProfile::default()
    };
    let rigs = RigDefinitions::default();
    let takes = Some(Arc::new(vec![take]));
    let clip = Clip::bind_with(file, takes, Some(&rig), &rigs, Some(&profile)).unwrap();
    let mut pose = rig.rest_pose();
    clip.sample(1.0, &rig, &mut pose);
    // By name the hips would be 0.5 forward; in place they aren't.
    let hips = world_position(&rig, &pose, 0);
    assert!(hips.abs_diff_eq(Vec3::new(0.0, 1.0, 0.0), 1e-4), "{hips}");
}

#[test]
fn load_clip_reads_the_links_retarget_profile_or_says_why_it_cant() {
    let project = std::env::temp_dir().join(format!(
        "axcenity-retarget-profile-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&project);
    std::fs::create_dir_all(project.join("assets/rigs")).unwrap();
    std::fs::create_dir_all(project.join("assets/animations")).unwrap();
    let mut file = ClipFile::linked("assets/models/x.fbx", "Walk", 0.0, 1.0);
    file.link.as_mut().unwrap().retarget = Some("assets/rigs/Hero.retarget.json".into());
    std::fs::write(
        project.join("assets/animations/Walk.anim.json"),
        file.to_json(),
    )
    .unwrap();
    let assets = axcenity_assets::Assets::new(&project);
    let error = crate::load_clip(&assets, "assets/animations/Walk.anim.json").unwrap_err();
    assert!(
        error.contains("`assets/rigs/Hero.retarget.json` can't be read"),
        "{error}"
    );
    let profile = RetargetProfile {
        plant_feet: true,
        ..RetargetProfile::default()
    };
    std::fs::write(
        project.join("assets/rigs/Hero.retarget.json"),
        profile.to_json(),
    )
    .unwrap();
    let loaded = crate::load_clip(&assets, "assets/animations/Walk.anim.json").unwrap();
    assert_eq!(loaded.profile.as_deref(), Some(&profile));
    // The link keeps its profile through saving.
    assert_eq!(
        ClipFile::from_json(&loaded.file.to_json()).unwrap(),
        loaded.file
    );
    let _ = std::fs::remove_dir_all(&project);
}

#[test]
fn convert_to_keys_bakes_the_retargeted_motion_onto_the_models_own_bones() {
    let mut file = ClipFile::linked("assets/anims/walk.fbx", "Walk", 0.0, 1.0);
    file.looping = false;
    let rig = unreal(Quat::IDENTITY);
    let takes = Arc::new(vec![walk()]);
    let clip = Clip::bind(file.clone(), Some(takes.clone()), Some(&rig)).unwrap();
    assert!(clip.retargeted());
    let moved: Vec<usize> = (0..rig.bones.len())
        .filter(|&bone| clip.take_bones()[bone])
        .collect();
    assert_eq!(moved, [0, 8]);
    let keyed = crate::convert_to_keys(&file, takes, &rig).unwrap();
    assert!(keyed.link.is_none());
    let targets: Vec<&str> = keyed.tracks.iter().map(|t| t.target.as_str()).collect();
    assert_eq!(targets.len(), 2, "{targets:?}");
    assert!(
        targets.iter().any(|t| t.ends_with("lowerarm_l")),
        "{targets:?}"
    );
    // Played back, the keys pose the forearm as the retargeted take does.
    let baked = Clip::bind(keyed, None, Some(&rig)).unwrap();
    let (mut a, mut b) = (rig.rest_pose(), rig.rest_pose());
    clip.sample(1.0, &rig, &mut a);
    baked.sample(1.0, &rig, &mut b);
    assert!(a[8].rotation.abs_diff_eq(b[8].rotation, 1e-3));
}

#[test]
fn a_take_named_like_a_body_of_other_proportions_keeps_that_bodys_bones() {
    let mut take = walk();
    // The same skeleton, a third longer in every bone: another base model of
    // the character library, whose bones are named alike.
    let mut bones = take.skeleton.to_vec();
    for bone in &mut bones {
        bone.rest.translation *= 1.3;
    }
    let rig = Rig {
        bones,
        joints: Vec::new(),
        fit: Mat4::IDENTITY,
    };
    let mut file = ClipFile::linked("assets/anims/walk.fbx", "Walk", 0.0, 1.0);
    file.looping = false;
    // A take that keys no bone offsets leaves the body's own: by name.
    let clip = Clip::bind(file.clone(), Some(Arc::new(vec![take.clone()])), Some(&rig)).unwrap();
    assert!(!clip.retargeted());
    // One that keys them, as glTF and FBX exports do, would bring its own.
    let offset = take.skeleton[8].rest.translation;
    take.tracks[0].translation = Keys {
        times: vec![0.0, 1.0],
        values: vec![offset, offset],
    };
    let clip = Clip::bind(file, Some(Arc::new(vec![take])), Some(&rig)).unwrap();
    assert!(clip.retargeted(), "by name, the take's offsets would win");
    let mut pose = rig.rest_pose();
    clip.sample(1.0, &rig, &mut pose);
    assert_ne!(pose[8].rotation, rig.bones[8].rest.rotation, "it moved");
    for (bone, (posed, rest)) in pose.iter().zip(&rig.bones).enumerate().skip(1) {
        assert!(
            posed.translation.abs_diff_eq(rest.rest.translation, 1e-5),
            "{} (bone {bone}) keeps its length",
            rest.name
        );
    }
}

/// The starter animations are baked on the human base's own skeleton
/// (`assets/characters/human/animations.py`): a clip plays on it by name,
/// with nothing retargeted, and moves no bone from its place on its
/// parent but the hips.
#[test]
fn the_starter_animations_play_on_the_human_bases_own_skeleton() {
    use axcenity_assets::{ModelFormat, Pick, load_models, load_takes};
    use std::path::Path;

    let human = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human");
    let takes = std::fs::read(human.join("HumanoidAnimations.glb")).unwrap();
    let takes = Arc::new(load_takes(&takes, ModelFormat::Gltf).unwrap());
    assert_eq!(takes.len(), 117);
    for file in ["HumanParts.glb", "Humanoid.glb"] {
        let bytes = std::fs::read(human.join(file)).unwrap();
        let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
        let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
        let rig = models[0].rig.clone().unwrap();
        let hips = rig.bone("Hips").unwrap();
        for take in takes.iter() {
            let linked = ClipFile::linked(
                "HumanoidAnimations.glb",
                &take.name,
                0.0,
                take.duration.into(),
            );
            let clip = Clip::bind(linked, Some(takes.clone()), Some(&rig)).unwrap();
            assert!(!clip.retargeted(), "{file} {}: by name", take.name);
            let mut moved = false;
            for step in 0..4 {
                let mut pose = rig.rest_pose();
                clip.sample(f64::from(step) / 4.0, &rig, &mut pose);
                for (bone, (posed, rest)) in pose.iter().zip(&rig.bones).enumerate() {
                    moved |= !posed.rotation.abs_diff_eq(rest.rest.rotation, 1e-3);
                    // The hips travel, and the root in the takes with
                    // root motion.
                    if bone == hips || rest.parent.is_none() || rest.name == "Root" {
                        continue;
                    }
                    assert!(
                        posed.translation.abs_diff_eq(rest.rest.translation, 1e-4),
                        "{file} {}: {} keeps its place on its parent",
                        take.name,
                        rest.name
                    );
                }
            }
            assert!(moved, "{} moves the body", take.name);
        }
    }
}

/// A runner's back keeps about its standing curve: the lean comes from the
/// hips, about 15 degrees from vertical between the low back and the base
/// of the neck at an easy run. The library's jog bent the chest and the top
/// of the back 35 to 45 degrees past standing, so a running character's
/// shoulders curled over and a shirt showed a hump between the shoulder
/// blades (Paul, 2026-12-24; `assets/characters/human/posture.py`
/// straightens the walk, run and sprint).
#[test]
fn a_running_back_keeps_about_its_standing_curve() {
    use axcenity_assets::{ModelFormat, Pick, load_models, load_takes};
    use std::path::Path;

    let human = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human");
    let takes = std::fs::read(human.join("HumanoidAnimations.glb")).unwrap();
    let takes = Arc::new(load_takes(&takes, ModelFormat::Gltf).unwrap());
    let bytes = std::fs::read(human.join("HumanParts.glb")).unwrap();
    let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
    let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
    let model = &models[0];
    let rig = model.rig.clone().unwrap();
    let chain =
        ["Hips", "Spine", "Chest", "UpperChest", "Neck"].map(|name| rig.bone(name).unwrap());
    // Each bone's head in the file's space, which faces +Z with Y up.
    let unfit = rig.fit.inverse();
    let heads = |pose: &[BoneTransform]| {
        let posed = model.pose(pose).unwrap();
        chain.map(|bone| unfit.transform_point3(posed.bones()[bone].position))
    };
    // How far forward of upright a segment leans, and each upper back
    // joint bends forward (degrees).
    let lean = |from: Vec3, to: Vec3| (to.z - from.z).atan2(to.y - from.y).to_degrees();
    let bends = |at: [Vec3; 5]| {
        [2, 3].map(|joint| lean(at[joint], at[joint + 1]) - lean(at[joint - 1], at[joint]))
    };
    let standing = bends(heads(&rig.rest_pose()));
    for name in ["Walk", "Run", "Sprint"] {
        let take = takes.iter().find(|take| take.name == name).unwrap();
        let linked = ClipFile::linked("HumanoidAnimations.glb", name, 0.0, take.duration.into());
        let clip = Clip::bind(linked, Some(takes.clone()), Some(&rig)).unwrap();
        let mut trunk = 0.0;
        for step in 0..8 {
            let mut pose = rig.rest_pose();
            clip.sample(
                f64::from(step) / 8.0 * f64::from(take.duration),
                &rig,
                &mut pose,
            );
            let at = heads(&pose);
            for (bend, rest) in bends(at).iter().zip(standing) {
                assert!(
                    bend - rest < 12.0,
                    "{name} at {step}/8: the upper back bends {:.1} degrees past standing",
                    bend - rest
                );
            }
            trunk += lean(at[0], at[4]) / 8.0;
        }
        if name == "Run" {
            assert!(
                (10.0..22.0).contains(&trunk),
                "a run leans {trunk:.1} degrees from the hips to the neck"
            );
        }
    }
}

/// A finger turns at its knuckle, which is inside the hand: about a
/// quarter of the first finger bone lies under the skin of the palm, behind
/// the web between the fingers. MakeHuman's skeleton has that joint at the
/// web, which left the human base's fingers a third short of a hand of its
/// size from knuckle to tip (the index 70 mm where a hand has 85 to 90), so
/// a fist folded at the webs and a hand couldn't wrap what it held
/// (`assets/characters/human/knuckles.py` moves the joints; Paul,
/// 2026-12-08). A first bone as long as real is 1.5 to 2 times the middle
/// one; with the joint at the web it was 1.1 to 1.4 times.
#[test]
fn the_human_bases_fingers_turn_at_the_knuckles() {
    use axcenity_assets::{ModelFormat, Pick, load_models};
    use std::path::Path;

    let human = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human");
    for file in ["HumanParts.glb", "Humanoid.glb"] {
        let bytes = std::fs::read(human.join(file)).unwrap();
        let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
        let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
        let rig = models[0].rig.clone().unwrap();
        let length = |name: &str| {
            let bone = rig
                .bone(name)
                .unwrap_or_else(|| panic!("{file} has {name}"));
            rig.bones[bone].rest.translation.length()
        };
        for side in ["Left", "Right"] {
            for finger in ["Index", "Middle", "Ring", "Little"] {
                // A bone's place on its parent is its parent's length.
                let first = length(&format!("{side}{finger}Intermediate"));
                let middle = length(&format!("{side}{finger}Distal"));
                assert!(
                    first >= 1.5 * middle && first <= 2.1 * middle,
                    "{file}: {side}{finger}'s first bone is {:.1} mm, its middle one {:.1} mm",
                    first * 1000.0,
                    middle * 1000.0
                );
            }
            // And no further into the hand than a knuckle is: the index
            // finger's first bone is about two fifths of the way from the
            // wrist to its knuckle.
            let palm = length(&format!("{side}IndexProximal"));
            let first = length(&format!("{side}IndexIntermediate"));
            assert!(
                first > 0.35 * palm && first < 0.45 * palm,
                "{file}: {side} {first} of {palm}"
            );
        }
    }
}

/// `refine.py` divides the human base's hands and feet (26,756 triangles
/// became 58,602) and `skin_detail.py` gives its skin a normal map: the
/// base's own at 4096, the default model's (built into the program) at
/// 2048. Without a normal map the Skin model draws no pores.
#[test]
fn the_human_bases_hands_and_feet_are_finer_and_its_skin_has_a_normal_map() {
    use axcenity_assets::{ModelFormat, Pick, load_models};
    use std::path::Path;

    let human = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human");
    for (file, size) in [("HumanParts.glb", 4096), ("Humanoid.glb", 2048)] {
        let bytes = std::fs::read(human.join(file)).unwrap();
        let picks = [Pick::Objects(vec!["AxcenityHuman/Body".to_owned()])];
        let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
        let skin = models[0]
            .primitives
            .iter()
            .find(|p| p.material.name == "Skin")
            .unwrap_or_else(|| panic!("{file} has a Skin"));
        let triangles = skin.indices.len() / 3;
        // 26,756 as MakeHuman made it; 54,516 with the hands and toes divided.
        assert!(
            triangles > 50_000,
            "{file}: the body has {triangles} triangles"
        );
        let normal = skin
            .material
            .normal_texture
            .as_ref()
            .unwrap_or_else(|| panic!("{file}: the skin has no normal map"));
        assert_eq!((normal.width, normal.height), (size, size), "{file}");
        assert!(!skin.material.normal_flip_green, "{file}");
        assert!(
            !skin.tangents.is_empty(),
            "{file}: the skin has no tangents"
        );
    }
}

/// `hair_detail.py` gives each of the human base's hairstyles a normal map
/// (without one the engine works out no tangents, and the Hair model lit
/// every strand along one fixed direction) and a data map (root to tip,
/// a value per strand, streaks, occlusion). 29 pieces: MakeHuman's ten
/// hairstyles, Margaret Toigo's six bobs, eleven cut from MakeHuman's
/// (`hair_variants.py`) and our beard and moustache (`beards.py`).
#[test]
fn every_hairstyle_has_a_normal_map_and_a_data_map() {
    use axcenity_assets::{ModelFormat, Pick, load_models};
    use std::path::Path;

    let hair = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human/hair");
    let mut seen = 0;
    for entry in std::fs::read_dir(&hair).unwrap() {
        let folder = entry.unwrap().path();
        if !folder.is_dir() {
            continue;
        }
        for file in std::fs::read_dir(&folder).unwrap() {
            let file = file.unwrap().path();
            if file.extension().and_then(|e| e.to_str()) != Some("glb") {
                continue;
            }
            let bytes = std::fs::read(&file).unwrap();
            let stem = file.file_stem().unwrap().to_str().unwrap();
            let picks = [Pick::Objects(vec![format!("AxcenityHuman/{stem}")])];
            let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
            let primitives: Vec<_> = models.iter().flat_map(|m| &m.primitives).collect();
            assert!(!primitives.is_empty(), "{}: no mesh", file.display());
            for primitive in primitives {
                let name = file.display();
                assert!(
                    primitive.material.normal_texture.is_some(),
                    "{name}: no normal map"
                );
                assert!(
                    primitive.material.hair_data_texture.is_some(),
                    "{name}: no data map"
                );
                assert!(!primitive.tangents.is_empty(), "{name}: no tangents");
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 29);
}

/// `hair_cards.py` (2026-12-19) laid hair cards over the six hairstyles
/// that read as helmets or slabs: each has many more corners than its
/// MakeHuman mesh alone (the largest of those, the first bob, has 5,432),
/// every corner of it skinned, and the body's shapes move the cards too.
#[test]
fn the_rebuilt_hairstyles_are_cards_that_follow_the_body() {
    use axcenity_assets::{ModelFormat, Pick, load_models};
    use std::path::Path;

    let hair = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human/hair");
    for (folder, file) in [
        ("bob01", "HairBob01"),
        ("bob02", "HairBob02"),
        ("braid01", "HairBraid01"),
        ("long01", "HairLong01"),
        ("short03", "HairShort03"),
        ("short04", "HairShort04"),
    ] {
        let bytes = std::fs::read(hair.join(folder).join(format!("{file}.glb"))).unwrap();
        let picks = [Pick::Objects(vec![format!("AxcenityHuman/{file}")])];
        let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks).unwrap();
        let primitive = &models[0].primitives[0];
        let corners = primitive.positions.len();
        assert!(corners > 7_000, "{file}: no cards ({corners} corners)");
        assert_eq!(
            primitive.weights.len(),
            corners,
            "{file}: corners without weights"
        );
        assert!(
            primitive
                .weights
                .iter()
                .all(|w| (w.iter().sum::<f32>() - 1.0).abs() < 1e-3),
            "{file}: weights that don't add up to 1"
        );
        assert!(
            primitive.material.hair_flow_texture.is_some(),
            "{file}: no flow map"
        );
        // The cards are the corners after the MakeHuman mesh's; a shape
        // that moves the head moves some of them.
        let last = corners as u32 - 1;
        let moving = primitive
            .morphs
            .iter()
            .filter(|m| m.corners.last() == Some(&last) || m.corners.len() > corners / 2);
        assert!(
            moving.count() > 10,
            "{file}: the body's shapes don't move the cards"
        );
    }
}
